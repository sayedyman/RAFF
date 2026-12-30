//! Fix reading order: put each structure element's children in the order their
//! content is read on the page (page by page, top to bottom, then along the line;
//! right to left in a right-to-left document), by rewriting the parent's `/K`
//! array. Page appearance and content streams are untouched; only the tagged
//! reading order changes. Children whose content cannot be located (an empty tag,
//! text inside a form XObject, an annotation reference) keep their place, and the
//! result says how many those were, so the fix never claims more than it did.

use std::collections::{HashMap, HashSet};

use pdfcraft_content::Matrix;
use pdfcraft_cos::{Dict, Document, ObjRef, Object};

use crate::alt::{self, ContentRef};

/// What [`fix_reading_order`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadingOrderResult {
    /// Parents whose `/K` array changed order.
    pub parents_reordered: usize,
    /// Tags that stand in a different place among their siblings than before.
    pub tags_moved: usize,
    /// Structure tags read.
    pub tags_total: usize,
    /// Tags whose content could not be located on a page, so they kept their place.
    pub tags_without_position: usize,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ReadingOrderError {
    #[error("the document has no tags, so there is no reading order to fix; tag it first (Automatically tag PDF or Make accessible)")]
    Untagged,
    #[error("the structure tree has more than {limit} tags, the most Raff reads, so its reading order was not changed", limit = alt::MAX_STRUCTURE_ELEMENTS)]
    TooLarge,
    #[error(transparent)]
    Cos(#[from] pdfcraft_cos::CosError),
}

/// Where a tag's content sits: page (0-based) and box in user space (y up).
#[derive(Clone, Copy)]
struct Place {
    page: usize,
    bbox: [f64; 4],
}

/// Text origins of the marked content `ids` on one page: where each sequence's
/// first text is drawn (its baseline origin and font size give the box), which is
/// what orders paragraphs and headings. Paths, images and forms are
/// [`alt::content_bboxes`]'s job; this covers the text it does not measure.
fn text_places(doc: &Document, page: &Dict, ids: &HashSet<ContentRef>) -> HashMap<ContentRef, [f64; 4]> {
    let props = alt::page_properties(doc, page);
    let content = alt::page_content(doc, page);
    let mut out: HashMap<ContentRef, [f64; 4]> = HashMap::new();
    let mut ctm = vec![Matrix::IDENTITY];
    // Open marked-content sequences and the id each carries, when it is one of `ids`.
    let mut marks: Vec<Option<ContentRef>> = Vec::new();
    // Text state: line origin, current origin and font size, in text space.
    let (mut line, mut origin, mut size, mut leading) = ((0.0, 0.0), (0.0, 0.0), 12.0, 0.0);
    for op in pdfcraft_content::parse(&content).ops {
        let top = ctm.last().copied().unwrap_or(Matrix::IDENTITY);
        match op.op.as_slice() {
            b"q" => ctm.push(top),
            b"Q" if ctm.len() > 1 => {
                ctm.pop();
            }
            b"cm" => {
                if let Some(m) = Matrix::from_operands(&op.operands)
                    && let Some(t) = ctm.last_mut()
                {
                    *t = m.then(&top);
                }
            }
            b"BMC" => marks.push(None),
            b"BDC" => marks.push(alt::bdc_mcid(doc, &props, &op).map(|n| (None, n)).filter(|id| ids.contains(id))),
            b"EMC" => {
                marks.pop();
            }
            b"BT" => {
                line = (0.0, 0.0);
                origin = (0.0, 0.0);
            }
            b"Tm" => {
                if let Some([_a, _b, _c, _d, e, f]) = op.nums::<6>() {
                    line = (e, f);
                    origin = (e, f);
                }
            }
            b"Td" | b"TD" => {
                if let Some([tx, ty]) = op.nums::<2>() {
                    line = (line.0 + tx, line.1 + ty);
                    origin = line;
                    if op.op.as_slice() == b"TD" {
                        leading = -ty;
                    }
                }
            }
            b"TL" => {
                if let Some([l]) = op.nums::<1>() {
                    leading = l;
                }
            }
            b"T*" => {
                line = (line.0, line.1 - leading);
                origin = line;
            }
            b"Tf" => {
                if let Some(s) = op.operands.get(1).and_then(Object::as_f64).filter(|s| *s > 0.0) {
                    size = s;
                }
            }
            b"Tj" | b"TJ" | b"'" | b"\"" => {
                if op.op.as_slice() == b"'" || op.op.as_slice() == b"\"" {
                    line = (line.0, line.1 - leading);
                    origin = line;
                }
                let (x, y) = top.apply(origin.0, origin.1);
                let h = size.clamp(1.0, 200.0);
                // The innermost marked sequence that is one of `ids` owns this text;
                // outer sequences get it through their children's places.
                if let Some(id) = marks.iter().rev().find_map(|m| *m) {
                    let b = [x, y, x + h, y + h];
                    let e = out.entry(id).or_insert(b);
                    *e = alt::union(Some(*e), b);
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether the document reads right to left: its `/Lang` is a right-to-left
/// language, or it is bound on the right (`/ViewerPreferences /Direction /R2L`).
fn document_is_rtl(doc: &Document) -> bool {
    let Some(root) = doc.root().and_then(|r| doc.get(r).as_dict().cloned()) else { return false };
    if let Some(lang) = root.get(b"Lang").map(|o| doc.resolve(o)).and_then(|o| o.as_string().map(|s| s.to_text())) {
        let lang = lang.trim().to_ascii_lowercase();
        if ["ar", "he", "fa", "ur", "ps", "yi", "dv"].iter().any(|p| lang == *p || lang.starts_with(&format!("{p}-"))) {
            return true;
        }
    }
    root.get(b"ViewerPreferences")
        .map(|o| doc.resolve(o))
        .and_then(|o| o.as_dict().and_then(|vp| vp.get(b"Direction").map(|d| doc.resolve(d)).and_then(|d| d.as_name().map(<[u8]>::to_vec))))
        .is_some_and(|d| d == b"R2L")
}

/// Reorder every structure parent's children into page reading order. See the
/// module note for what is left alone. One call is one edit: on error nothing
/// changes.
pub fn fix_reading_order(doc: &mut Document) -> Result<ReadingOrderResult, ReadingOrderError> {
    let walked = alt::elements(doc);
    if walked.truncated {
        return Err(ReadingOrderError::TooLarge);
    }
    if walked.list.is_empty() {
        return Err(ReadingOrderError::Untagged);
    }
    let elements = walked.list;
    let pages = pdfcraft_model::pages(doc);
    let page_index: HashMap<ObjRef, usize> = pages.iter().enumerate().map(|(i, p)| (p.obj, i)).collect();

    // Each tag's own marked content, by page.
    let mut streams: HashMap<ObjRef, HashSet<ObjRef>> = HashMap::new();
    let mut wanted: HashMap<usize, HashSet<ContentRef>> = HashMap::new();
    let mut own_marks: Vec<Vec<(usize, ContentRef)>> = Vec::with_capacity(elements.len());
    for e in &elements {
        let marks: Vec<(usize, ContentRef)> = alt::mcids(doc, &e.dict, e.page, &pages, &mut streams)
            .into_iter()
            .filter_map(|(pg, id)| Some((page_index.get(&pg?).copied()?, id)))
            .collect();
        for (pg, id) in &marks {
            wanted.entry(*pg).or_default().insert(*id);
        }
        own_marks.push(marks);
    }
    // Where that content is drawn, per page: paths/images/forms and text origins.
    let mut bounds: HashMap<usize, HashMap<ContentRef, [f64; 4]>> = HashMap::new();
    for (pg, ids) in &wanted {
        let Some(page) = pages.get(*pg) else { continue };
        let mut map = alt::content_bboxes(doc, &page.dict, ids);
        for (id, b) in text_places(doc, &page.dict, ids) {
            let e = map.entry(id).or_insert(b);
            *e = alt::union(Some(*e), b);
        }
        bounds.insert(*pg, map);
    }
    // A tag's place: its own content's, else (filled in below) its children's.
    let mut places: Vec<Option<Place>> = elements
        .iter()
        .zip(&own_marks)
        .map(|(e, marks)| {
            let mut place: Option<Place> = None;
            for (pg, id) in marks {
                if let Some(b) = bounds.get(pg).and_then(|m| m.get(id)) {
                    place = Some(match place {
                        None => Place { page: *pg, bbox: *b },
                        Some(p) if *pg < p.page => Place { page: *pg, bbox: *b },
                        Some(p) if *pg == p.page => Place { page: p.page, bbox: alt::union(Some(p.bbox), *b) },
                        Some(p) => p,
                    });
                }
            }
            // A tag that names its page but whose content was not located still
            // orders by page against tags on other pages.
            place.or_else(|| e.page.and_then(|pg| page_index.get(&pg).copied()).map(|page| Place { page, bbox: [0.0, 0.0, 0.0, 0.0] }))
        })
        .collect();
    // Children before parents (the walk is preorder): a container stands where
    // its first-read content stands.
    let index_of: HashMap<ObjRef, usize> = elements.iter().enumerate().map(|(i, e)| (e.object, i)).collect();
    for i in (0..elements.len()).rev() {
        let (Some(place), Some(parent)) = (places[i], elements[i].parent) else { continue };
        let Some(&pi) = index_of.get(&parent) else { continue };
        places[pi] = Some(match places[pi] {
            None => place,
            Some(p) if place.page < p.page => place,
            Some(p) if place.page == p.page && p.bbox != [0.0, 0.0, 0.0, 0.0] && place.bbox != [0.0, 0.0, 0.0, 0.0] => {
                Place { page: p.page, bbox: alt::union(Some(p.bbox), place.bbox) }
            }
            Some(p) if p.bbox == [0.0, 0.0, 0.0, 0.0] && place.page == p.page => place,
            Some(p) => p,
        });
    }
    let located = |i: usize| places[i].is_some_and(|p| p.bbox != [0.0, 0.0, 0.0, 0.0]);
    let tags_without_position = (0..elements.len()).filter(|&i| !located(i)).count();
    let rtl = document_is_rtl(doc);
    // Reading key: page, then line (top edge in 4-point bands, top first), then
    // along the line in the document's direction.
    let key = |i: usize| {
        let p = places[i].unwrap_or(Place { page: usize::MAX, bbox: [0.0; 4] });
        let band = -(p.bbox[3] / 4.0).round() as i64;
        let along = if rtl { -p.bbox[2] } else { p.bbox[0] };
        (p.page, band, (along * 10.0).round() as i64)
    };

    // Children by parent (`None` is the structure tree root).
    let mut children: HashMap<Option<ObjRef>, Vec<usize>> = HashMap::new();
    for (i, e) in elements.iter().enumerate() {
        children.entry(e.parent).or_default().push(i);
    }
    let root_ref = doc
        .root()
        .and_then(|r| doc.get(r).as_dict().and_then(|c| c.get(b"StructTreeRoot").and_then(Object::as_ref)));

    let mut next = doc.clone();
    let mut result = ReadingOrderResult { tags_total: elements.len(), tags_without_position, ..ReadingOrderResult::default() };
    for (parent, kids) in &children {
        if kids.len() < 2 {
            continue;
        }
        let Some(parent_ref) = parent.or(root_ref) else { continue };
        let owner = next.get(parent_ref);
        let Some(owner) = owner.as_dict() else { continue };
        let mut k_obj = owner.get(b"K").cloned();
        for _ in 0..16 {
            let Some(Object::Ref(r)) = k_obj else { break };
            k_obj = Some((*next.get(r)).clone());
        }
        let Some(mut k) = k_obj.and_then(|k| k.as_array().cloned()) else { continue };
        // The slots in `/K` held by located children of this parent, in order.
        let kid_set: HashMap<ObjRef, usize> = kids.iter().map(|&i| (elements[i].object, i)).collect();
        let slots: Vec<usize> = k
            .iter()
            .enumerate()
            .filter_map(|(at, item)| item.as_ref().and_then(|r| kid_set.get(&r).copied()).filter(|&i| located(i)).map(|_| at))
            .collect();
        if slots.len() < 2 {
            continue;
        }
        let mut ordered: Vec<usize> = slots.iter().filter_map(|&at| k[at].as_ref().and_then(|r| kid_set.get(&r).copied())).collect();
        let before = ordered.clone();
        ordered.sort_by_key(|&i| key(i));
        if ordered == before {
            continue;
        }
        for (slot, &i) in slots.iter().zip(&ordered) {
            k[*slot] = Object::Ref(elements[i].object);
        }
        result.parents_reordered += 1;
        result.tags_moved += before.iter().zip(&ordered).filter(|(a, b)| a != b).count();
        next.update_dict(parent_ref, |d| d.set(b"K".to_vec(), Object::Array(k)))?;
    }
    *doc = next;
    Ok(result)
}
