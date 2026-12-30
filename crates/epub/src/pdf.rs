//! Typesetting a book into PDF. Lines are wrapped by measured width; complex-script lines
//! (Arabic above all) are shaped with a real face — contextual glyphs in visual order for
//! rendering, `/ActualText` in logical order for copying and extraction. Latin lines use
//! Helvetica when WinAnsi can hold them and the bundled Inter face otherwise.

use std::collections::HashMap;

use pdfcraft_cos::{Dict, Document, ObjRef, Object, PdfString, SaveOptions, Stream, write_full};
use pdfcraft_fonts::pdf::Metrics;
use pdfcraft_fonts::source_shaping::{ShapedRun, required, shape};

use crate::{Block, EpubBook, EpubError, runs_text, text_is_rtl};

/// How [`book_to_pdf`] typesets.
#[derive(Clone, Debug)]
pub struct PdfOptions {
    /// Page size in points (A4 by default).
    pub page: (f64, f64),
    pub margin: f64,
    pub body_size: f64,
    /// Font program (TTF/OTF bytes) for Arabic and other complex scripts. `None` uses the
    /// build's bundled Arabic face when it has one; a caller with a system font (the UI)
    /// passes its bytes here. Without any face, a book that needs shaping is refused with
    /// [`EpubError::NoFont`] rather than drawn as boxes.
    pub complex_font: Option<Vec<u8>>,
    pub complex_font_family: String,
    /// Put the cover image on its own first page when the book has one.
    pub cover_page: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            page: (595.0, 842.0),
            margin: 56.0,
            body_size: 11.5,
            complex_font: None,
            complex_font_family: "Arabic".into(),
            cover_page: true,
        }
    }
}

/// The finished PDF plus what could not be drawn.
#[derive(Clone, Debug)]
pub struct PdfOutput {
    pub bytes: Vec<u8>,
    pub pages: usize,
    /// Hrefs of images skipped because they cannot be embedded (SVG, WebP, damaged data).
    pub skipped_images: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Helvetica,
    HelveticaBold,
    HelveticaOblique,
    Inter,
    Shaped,
}

struct Line {
    text: String,
    size: f64,
    face: Face,
    rtl: bool,
    indent: f64,
    space_before: f64,
    shaped: Option<ShapedRun>,
    width: f64,
}

enum Item {
    Line(Line),
    Image { asset: usize, width: f64, height: f64 },
    Space(f64),
}

struct Typesetter<'a> {
    book: &'a EpubBook,
    options: &'a PdfOptions,
    complex: Option<(Vec<u8>, String)>,
    measure_cache: HashMap<String, f64>,
}

impl Typesetter<'_> {
    fn text_width(&self) -> f64 {
        self.options.page.0 - 2.0 * self.options.margin
    }

    fn face_for(&self, text: &str, bold: bool, italic: bool) -> Result<Face, EpubError> {
        if required(text) || text_is_rtl(text) {
            if self.complex.is_none() {
                let sample: String = text.chars().take(24).collect();
                return Err(EpubError::NoFont(format!("\"{sample}\"")));
            }
            return Ok(Face::Shaped);
        }
        if pdfcraft_fonts::fits_win_ansi(text) {
            Ok(if bold {
                Face::HelveticaBold
            } else if italic {
                Face::HelveticaOblique
            } else {
                Face::Helvetica
            })
        } else {
            Ok(Face::Inter)
        }
    }

    fn measure(&mut self, text: &str, size: f64, face: Face) -> Result<f64, EpubError> {
        let key = format!("{size:.1}|{text}");
        if let Some(w) = self.measure_cache.get(&key) {
            return Ok(*w);
        }
        let width = match face {
            Face::Shaped => {
                let (bytes, _) = self.complex.as_ref().ok_or_else(|| EpubError::NoFont(text.into()))?;
                shape(bytes, text).map_err(EpubError::Invalid)?.advance * size
            }
            Face::Inter => pdfcraft_fonts::inter_width(text, size),
            _ => pdfcraft_fonts::helvetica_width(text, size),
        };
        self.measure_cache.insert(key, width);
        Ok(width)
    }

    /// Wrap one block's text into lines at `size`, honouring explicit line breaks.
    fn wrap(&mut self, text: &str, size: f64, bold: bool, italic: bool, indent: f64, space_before: f64) -> Result<Vec<Item>, EpubError> {
        let face = self.face_for(text, bold, italic)?;
        let rtl = text_is_rtl(text);
        let available = (self.text_width() - indent).max(40.0);
        let mut items = Vec::new();
        let mut first = true;
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if self.measure(&candidate, size, face)? <= available || line.is_empty() {
                    line = candidate;
                } else {
                    items.push(self.line_item(std::mem::take(&mut line), size, face, rtl, indent, if first { space_before } else { 0.0 })?);
                    first = false;
                    line = word.to_string();
                }
            }
            if !line.is_empty() {
                items.push(self.line_item(line, size, face, rtl, indent, if first { space_before } else { 0.0 })?);
                first = false;
            }
        }
        Ok(items)
    }

    fn line_item(&mut self, text: String, size: f64, face: Face, rtl: bool, indent: f64, space_before: f64) -> Result<Item, EpubError> {
        let width = self.measure(&text, size, face)?;
        let shaped = if face == Face::Shaped {
            let (bytes, _) = self.complex.as_ref().ok_or_else(|| EpubError::NoFont(text.clone()))?;
            Some(shape(bytes, &text).map_err(EpubError::Invalid)?)
        } else {
            None
        };
        Ok(Item::Line(Line { text, size, face, rtl, indent, space_before, shaped, width }))
    }

    fn block_items(&mut self, block: &Block) -> Result<Vec<Item>, EpubError> {
        let body = self.options.body_size;
        match block {
            Block::Heading { level, runs } => {
                let size = match level {
                    1 => body * 1.9,
                    2 => body * 1.55,
                    3 => body * 1.3,
                    _ => body * 1.15,
                };
                self.wrap(&runs_text(runs), size, true, false, 0.0, body * 1.2)
            }
            Block::Paragraph { runs, .. } => {
                let bold = !runs.is_empty() && runs.iter().all(|r| r.bold);
                let italic = !runs.is_empty() && runs.iter().all(|r| r.italic);
                let mut items = self.wrap(&runs_text(runs), body, bold, italic, 0.0, body * 0.55)?;
                items.push(Item::Space(body * 0.25));
                Ok(items)
            }
            Block::Quote { runs, .. } => self.wrap(&runs_text(runs), body, false, true, 28.0, body * 0.55),
            Block::List { ordered, items, depths } => {
                let mut out = Vec::new();
                for (i, (item, depth)) in items.iter().zip(depths.iter().chain(std::iter::repeat(&0))).enumerate() {
                    let marker = if *ordered { format!("{}. ", i + 1) } else { "• ".to_string() };
                    let indent = 20.0 + f64::from(*depth) * 18.0;
                    out.extend(self.wrap(&format!("{marker}{}", runs_text(item)), body, false, false, indent, body * 0.2)?);
                }
                out.push(Item::Space(body * 0.4));
                Ok(out)
            }
            Block::Image { image, .. } => {
                let Some(asset) = self.book.images.get(*image) else { return Ok(Vec::new()) };
                // Natural size is only known once embedded; assume a 4:3 box at text width
                // for pagination and fit the real image inside it when drawing.
                let width = self.text_width().min(420.0);
                let height = (width * 0.75).min(self.options.page.1 - 2.0 * self.options.margin);
                let _ = asset;
                Ok(vec![Item::Space(6.0), Item::Image { asset: *image, width, height }, Item::Space(10.0)])
            }
            Block::Rule => Ok(vec![Item::Space(8.0), Item::Line(Line {
                text: "— — —".into(),
                size: body,
                face: Face::Helvetica,
                rtl: false,
                indent: 0.0,
                space_before: 0.0,
                shaped: None,
                width: 60.0,
            }), Item::Space(8.0)]),
        }
    }
}

fn n(v: f64) -> String {
    format!("{v:.2}")
}

/// Typeset `book` into a PDF.
pub fn book_to_pdf(book: &EpubBook, options: &PdfOptions) -> Result<PdfOutput, EpubError> {
    let complex = match &options.complex_font {
        Some(bytes) => Some((bytes.clone(), options.complex_font_family.clone())),
        None => pdfcraft_fonts::document_arabic_font().map(|f| (f.bytes.to_vec(), f.family.to_string())),
    };
    let mut ts = Typesetter { book, options, complex, measure_cache: HashMap::new() };

    // Lay out chapter by chapter, remembering where each chapter starts for the outline.
    let mut pages: Vec<Vec<Item>> = Vec::new();
    let mut chapter_pages: Vec<(String, usize)> = Vec::new();
    let usable = options.page.1 - 2.0 * options.margin;
    if options.cover_page && book.cover.is_some() {
        pages.push(Vec::new()); // filled at draw time with the cover image
    }
    for chapter in book.chapters.iter().filter(|c| c.linear) {
        let mut items = Vec::new();
        for block in &chapter.blocks {
            items.extend(ts.block_items(block)?);
        }
        if items.is_empty() {
            continue;
        }
        chapter_pages.push((
            chapter.title.clone().unwrap_or_else(|| book.metadata.title.clone()),
            pages.len(),
        ));
        let mut current: Vec<Item> = Vec::new();
        let mut used = 0.0;
        for item in items {
            let height = match &item {
                Item::Line(l) => l.space_before + l.size * 1.45,
                Item::Image { height, .. } => *height,
                Item::Space(s) => *s,
            };
            if used + height > usable && !current.is_empty() {
                pages.push(std::mem::take(&mut current));
                used = 0.0;
            }
            used += height;
            current.push(item);
        }
        if !current.is_empty() {
            pages.push(current);
        }
    }
    if pages.is_empty() {
        return Err(EpubError::Invalid("the book has no readable content".into()));
    }

    let mut doc = Document::new_empty();
    let fonts = build_fonts(&mut doc, &ts, &pages)?;
    let mut skipped_images = Vec::new();
    let page_refs = draw_pages(&mut doc, book, options, &pages, &fonts, &mut skipped_images)?;
    finish_document(&mut doc, book, &page_refs, &chapter_pages);

    let bytes = write_full(&doc, &SaveOptions::default()).map_err(|e| EpubError::Invalid(e.to_string()))?;
    Ok(PdfOutput { bytes, pages: page_refs.len(), skipped_images })
}

struct Fonts {
    resources: Dict,
    /// (glyph text, glyph id) -> CID, for the shaped face.
    shaped_cids: HashMap<(String, u32), u16>,
    inter_metrics: Option<Metrics>,
}

fn helvetica(doc: &mut Document, base: &str) -> ObjRef {
    let mut font = Dict::new();
    font.set(b"Type".to_vec(), Object::name("Font"));
    font.set(b"Subtype".to_vec(), Object::name("Type1"));
    font.set(b"BaseFont".to_vec(), Object::name(base));
    font.set(b"Encoding".to_vec(), Object::name("WinAnsiEncoding"));
    doc.add(font)
}

fn build_fonts(doc: &mut Document, ts: &Typesetter<'_>, pages: &[Vec<Item>]) -> Result<Fonts, EpubError> {
    let mut resources = Dict::new();
    resources.set(b"F1".to_vec(), Object::Ref(helvetica(doc, "Helvetica")));
    resources.set(b"F2".to_vec(), Object::Ref(helvetica(doc, "Helvetica-Bold")));
    resources.set(b"F3".to_vec(), Object::Ref(helvetica(doc, "Helvetica-Oblique")));

    let uses = |face: Face| pages.iter().flatten().any(|i| matches!(i, Item::Line(l) if l.face == face));
    let mut inter_metrics = None;
    if uses(Face::Inter)
        && let Some(face) = pdfcraft_fonts::document_latin_fonts(false).into_iter().next()
    {
        let mut fonts = Dict::new();
        let name = pdfcraft_fonts::embedding::embed(doc, &mut fonts, face.bytes, face.family).map_err(EpubError::Invalid)?;
        if let Some(reference) = fonts.reference(name.as_bytes()) {
            resources.set(b"F4".to_vec(), Object::Ref(reference));
            if let Some(dict) = doc.dict(&Object::Ref(reference)) {
                inter_metrics = Some(Metrics::from_dict(doc, &dict));
            }
        }
    }

    let mut shaped_cids: HashMap<(String, u32), u16> = HashMap::new();
    if uses(Face::Shaped) {
        let (bytes, family) = ts.complex.as_ref().ok_or_else(|| EpubError::NoFont("complex-script text".into()))?;
        let mut mappings: Vec<(String, pdfcraft_fonts::source_shaping::ShapedGlyph)> = Vec::new();
        for item in pages.iter().flatten() {
            if let Item::Line(line) = item
                && let Some(run) = &line.shaped
            {
                for glyph in &run.glyphs {
                    let key = (glyph.text.clone(), glyph.id.to_u32());
                    if !shaped_cids.contains_key(&key) {
                        let cid = u16::try_from(shaped_cids.len() + 1)
                            .map_err(|_| EpubError::Invalid("the book uses too many distinct glyphs for one font".into()))?;
                        shaped_cids.insert(key, cid);
                        mappings.push((glyph.text.clone(), glyph.clone()));
                    }
                }
            }
        }
        let pairs: Vec<(String, _)> = mappings.iter().map(|(t, g)| (t.clone(), g.id)).collect();
        let mut fonts = Dict::new();
        let name = pdfcraft_fonts::embedding::embed_mapping(doc, &mut fonts, bytes, family, &pairs).map_err(EpubError::Invalid)?;
        if let Some(reference) = fonts.reference(name.as_bytes()) {
            resources.set(b"F5".to_vec(), Object::Ref(reference));
        }
    }
    Ok(Fonts { resources, shaped_cids, inter_metrics })
}

fn draw_pages(
    doc: &mut Document,
    book: &EpubBook,
    options: &PdfOptions,
    pages: &[Vec<Item>],
    fonts: &Fonts,
    skipped_images: &mut Vec<String>,
) -> Result<Vec<ObjRef>, EpubError> {
    let tree = doc
        .root()
        .and_then(|r| doc.get(r).as_dict().and_then(|d| d.reference(b"Pages")))
        .ok_or_else(|| EpubError::Invalid("the new document has no page tree".into()))?;
    let (page_w, page_h) = options.page;
    let mut refs = Vec::new();
    for (index, items) in pages.iter().enumerate() {
        let mut content: Vec<u8> = Vec::new();
        let mut xobjects = Dict::new();
        let mut y = page_h - options.margin;
        if index == 0 && options.cover_page && let Some(cover) = book.cover_image() {
            match pdfcraft_create::image_xobject(doc, &cover.href, &cover.bytes) {
                Ok((reference, (iw, ih))) => {
                    let scale = ((page_w - 2.0 * options.margin) / iw).min((page_h - 2.0 * options.margin) / ih).min(1.5);
                    let (w, h) = (iw * scale, ih * scale);
                    xobjects.set(b"Cover".to_vec(), Object::Ref(reference));
                    content.extend(format!("q {} 0 0 {} {} {} cm /Cover Do Q\n", n(w), n(h), n((page_w - w) / 2.0), n((page_h - h) / 2.0)).bytes());
                }
                Err(_) => skipped_images.push(cover.href.clone()),
            }
        }
        let mut image_no = 0usize;
        for item in items {
            match item {
                Item::Space(s) => y -= s,
                Item::Image { asset, width, height } => {
                    let Some(image) = book.images.get(*asset) else { continue };
                    y -= height;
                    match pdfcraft_create::image_xobject(doc, &image.href, &image.bytes) {
                        Ok((reference, (iw, ih))) => {
                            let scale = (width / iw).min(height / ih);
                            let (w, h) = (iw * scale, ih * scale);
                            image_no += 1;
                            let name = format!("Im{image_no}");
                            xobjects.set(name.as_bytes().to_vec(), Object::Ref(reference));
                            content.extend(
                                format!("q {} 0 0 {} {} {} cm /{name} Do Q\n", n(w), n(h), n((page_w - w) / 2.0), n(y + (height - h) / 2.0)).bytes(),
                            );
                        }
                        Err(_) => skipped_images.push(image.href.clone()),
                    }
                }
                Item::Line(line) => {
                    y -= line.space_before + line.size;
                    draw_line(&mut content, line, options, fonts, y);
                    y -= line.size * 0.45;
                }
            }
        }
        let mut resources = Dict::new();
        resources.set(b"Font".to_vec(), Object::Dict(fonts.resources.clone()));
        if !xobjects.is_empty() {
            resources.set(b"XObject".to_vec(), Object::Dict(xobjects));
        }
        let stream = doc.add(Object::Stream(Stream::flate(Dict::new(), &content)));
        let mut page = Dict::new();
        page.set(b"Type".to_vec(), Object::name("Page"));
        page.set(b"Parent".to_vec(), Object::Ref(tree));
        page.set(b"MediaBox".to_vec(), Object::Array(vec![0.into(), 0.into(), Object::Real(page_w), Object::Real(page_h)]));
        page.set(b"Resources".to_vec(), Object::Dict(resources));
        page.set(b"Contents".to_vec(), Object::Ref(stream));
        refs.push(doc.add(page));
    }
    let count = i64::try_from(refs.len()).map_err(|_| EpubError::Invalid("too many pages".into()))?;
    let kids: Vec<Object> = refs.iter().map(|r| Object::Ref(*r)).collect();
    doc.update_dict(tree, |d| {
        d.set(b"Count".to_vec(), Object::Int(count));
        d.set(b"Kids".to_vec(), Object::Array(kids));
    })
    .map_err(|e| EpubError::Invalid(e.to_string()))?;
    Ok(refs)
}

fn draw_line(content: &mut Vec<u8>, line: &Line, options: &PdfOptions, fonts: &Fonts, y: f64) {
    let left = options.margin + if line.rtl { 0.0 } else { line.indent };
    let right = options.page.0 - options.margin - if line.rtl { line.indent } else { 0.0 };
    let x = if line.rtl { (right - line.width).max(left) } else { left };
    match line.face {
        Face::Shaped => {
            let Some(run) = &line.shaped else { return };
            let logical: String = line.text.encode_utf16().map(|u| format!("{u:04X}")).collect();
            content.extend(format!("/Span <</ActualText <FEFF{logical}>>> BDC\nBT /F5 {} Tf\n", n(line.size)).bytes());
            for glyph in &run.glyphs {
                if let Some(cid) = fonts.shaped_cids.get(&(glyph.text.clone(), glyph.id.to_u32())) {
                    let gx = x + glyph.position[0] * line.size;
                    let gy = y + glyph.position[1] * line.size;
                    content.extend(format!("1 0 0 1 {} {} Tm <{cid:04X}> Tj\n", n(gx), n(gy)).bytes());
                }
            }
            content.extend_from_slice(b"ET\nEMC\n");
        }
        Face::Inter => {
            let shown = fonts.inter_metrics.as_ref().and_then(|m| m.encode(&line.text)).map(|codes| {
                let mut s = String::from("<");
                for b in codes {
                    s.push_str(&format!("{b:02X}"));
                }
                s.push('>');
                s
            });
            if let Some(shown) = shown {
                content.extend(format!("BT /F4 {} Tf 1 0 0 1 {} {} Tm {shown} Tj ET\n", n(line.size), n(x), n(y)).bytes());
            }
        }
        face => {
            let name = match face {
                Face::HelveticaBold => "F2",
                Face::HelveticaOblique => "F3",
                _ => "F1",
            };
            let literal = pdfcraft_fonts::literal(&pdfcraft_fonts::win_ansi(&line.text));
            content.extend(format!("BT /{name} {} Tf 1 0 0 1 {} {} Tm ", n(line.size), n(x), n(y)).bytes());
            content.extend_from_slice(&literal);
            content.extend_from_slice(b" Tj ET\n");
        }
    }
}

fn finish_document(doc: &mut Document, book: &EpubBook, page_refs: &[ObjRef], chapter_pages: &[(String, usize)]) {
    let mut info = Dict::new();
    info.set(b"Title".to_vec(), PdfString::text(&book.metadata.title));
    if !book.metadata.creators.is_empty() {
        info.set(b"Author".to_vec(), PdfString::text(&book.metadata.creators.join(", ")));
    }
    info.set(b"Producer".to_vec(), PdfString::text("Raff"));
    let info_ref = doc.add(info);
    doc.trailer_mut().set(b"Info".to_vec(), Object::Ref(info_ref));

    // Flat outline: one entry per chapter.
    let mut outline_ref = None;
    if chapter_pages.len() > 1 {
        let outlines = doc.add(Dict::new());
        let mut item_refs = Vec::new();
        for (title, page_index) in chapter_pages {
            let Some(page) = page_refs.get(*page_index) else { continue };
            let mut item = Dict::new();
            item.set(b"Title".to_vec(), PdfString::text(title));
            item.set(b"Parent".to_vec(), Object::Ref(outlines));
            item.set(
                b"Dest".to_vec(),
                Object::Array(vec![Object::Ref(*page), Object::name("XYZ"), Object::Null, Object::Null, Object::Null]),
            );
            item_refs.push(doc.add(item));
        }
        for (i, reference) in item_refs.iter().enumerate() {
            let prev = i.checked_sub(1).and_then(|p| item_refs.get(p)).copied();
            let next = item_refs.get(i + 1).copied();
            let _ = doc.update_dict(*reference, |d| {
                if let Some(prev) = prev {
                    d.set(b"Prev".to_vec(), Object::Ref(prev));
                }
                if let Some(next) = next {
                    d.set(b"Next".to_vec(), Object::Ref(next));
                }
            });
        }
        if let (Some(first), Some(last)) = (item_refs.first(), item_refs.last()) {
            let count = i64::try_from(item_refs.len()).unwrap_or(0);
            let (first, last) = (*first, *last);
            let _ = doc.update_dict(outlines, |d| {
                d.set(b"Type".to_vec(), Object::name("Outlines"));
                d.set(b"First".to_vec(), Object::Ref(first));
                d.set(b"Last".to_vec(), Object::Ref(last));
                d.set(b"Count".to_vec(), Object::Int(count));
            });
            outline_ref = Some(outlines);
        }
    }

    if let Some(root) = doc.root() {
        let language = book.metadata.language.clone();
        let rtl = book.metadata.rtl;
        let _ = doc.update_dict(root, |d| {
            if let Some(language) = &language {
                d.set(b"Lang".to_vec(), PdfString::text(language));
            }
            if rtl {
                let mut prefs = Dict::new();
                prefs.set(b"Direction".to_vec(), Object::name("R2L"));
                d.set(b"ViewerPreferences".to_vec(), Object::Dict(prefs));
            }
            if let Some(outlines) = outline_ref {
                d.set(b"Outlines".to_vec(), Object::Ref(outlines));
                d.set(b"PageMode".to_vec(), Object::name("UseOutlines"));
            }
        });
    }
}
