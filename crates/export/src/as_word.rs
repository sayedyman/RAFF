//! The pages as a `craft_wordmodel::Document`, the model craft-libs' word-processing writers take
//! (storytold/craft-libs#793): paragraphs with their runs and heading levels, tables, pictures,
//! and a section per page with that page's size. RTF writes it with craft-rtf's full writer, every
//! page flowing ([`flow_doc`]); Word writes it with craft-docx, pages that can't flow kept as
//! positioned text boxes ([`word_doc`]). Word is a text-only export, like Markdown: its
//! pictures are left out entirely, so a page is never kept positioned for its artwork.
//!
//! Right-to-left text (Arabic, Hebrew) is written as Word expects it: paragraphs that read
//! right to left carry `w:bidi` and right (or centred/justified) alignment, runs carry the
//! complex-script size, bold, italic, font and bidi language (`w:szCs`, `w:bCs`, `w:iCs`,
//! `w:rFonts/@w:cs`, `w:lang/@w:bidi`), a right-to-left page's section is `w:bidi`, and
//! presentation-form characters are decomposed to the standard letters. The run direction
//! itself (`w:rtl`) is left to the DOCX writer, which splits a mixed run where the bidi
//! level changes; marking a whole mixed run would stop that split.

mod pictures;
mod presentation;

use super::as_docx::{rgb8, room_for};
use super::as_html::{allowed, language_tag};
use super::clip::font_family;
use super::layout::{
    Image, Item, Page, Table, bidi_language, blocks_are_rtl, body_size, is_complex_char, is_rtl_char, items, reading_order, text_is_rtl,
};
use craft_wordmodel::para::{Anchor, Float, ShapeKind, Wrap};
use craft_wordmodel::props::{Align, Border, BorderStyle, Borders, CellProps, HeightRule, LineSpacing, RowProps, TableProps};
use craft_wordmodel::{Block, CharProps, Document, InlineObject, ParaProps, Paragraph, PartKind, Rgb, SectionProps, Style, StyleSheet, TextColor};

/// A run's formatting: its size, bold, italic and colour (none for black, the default),
/// the family of its source font, and, for complex-script text, the same size, weight,
/// slant and family in the complex-script properties Word actually reads for Arabic and
/// Hebrew (`w:szCs`, `w:bCs`, `w:iCs`, `w:rFonts/@w:cs`), with its bidi language.
/// `doc_lang_bidi` is the document's own bidi language (`/Lang`), which wins over the
/// script's usual one.
fn chr(text: &str, size: f64, bold: bool, italic: bool, color: [f64; 3], font: &str, doc_lang_bidi: Option<&str>) -> CharProps {
    let [r, g, b] = rgb8(color);
    // Half points, as Word and RTF store sizes; one that is not finite gets the 12 pt default.
    let half_points = if size.is_finite() { (size * 2.0).round().clamp(2.0, 3276.0) } else { 24.0 };
    let points = half_points as f32 / 2.0;
    let family = font_family(font).into_iter().next();
    let complex = text.chars().any(is_complex_char);
    let lang_bidi = text
        .chars()
        .any(is_rtl_char)
        .then(|| doc_lang_bidi.map(str::to_string).or_else(|| bidi_language(text).map(str::to_string)))
        .flatten();
    CharProps {
        size: Some(points),
        bold: bold.then_some(true),
        italic: italic.then_some(true),
        color: (r | g | b != 0).then_some(TextColor::Rgb(Rgb(r, g, b))),
        font_cs: if complex { family.clone() } else { None },
        font: family,
        // A run that reads right to left as a whole is complex-script text throughout.
        cs: (complex && text_is_rtl(text)).then_some(true),
        size_cs: complex.then_some(points),
        // Said outright, false included: a non-bold Arabic run in a bold heading style
        // must not inherit the style's complex-script bold.
        bold_cs: complex.then_some(bold),
        italic_cs: complex.then_some(italic),
        lang_bidi,
        ..CharProps::default()
    }
}

/// A paragraph's direction and alignment from its text and where it sits: `span` is the
/// page text's left and right edges, when known. A right-to-left paragraph is `w:bidi`
/// and right-aligned; one set in the middle of the page (a title) stays centred, and a
/// body paragraph whose lines reach both edges stays justified, in either direction.
fn para_direction(text: &str, rects: &[[f64; 4]], span: Option<(f64, f64)>, heading: bool, size: f64) -> ParaProps {
    let rtl = text_is_rtl(text);
    let align = span.and_then(|(left, right)| {
        let width = right - left;
        if !(width > 0.0 && width.is_finite()) || rects.is_empty() {
            return None;
        }
        let x0 = rects.iter().map(|r| r[0]).fold(f64::INFINITY, f64::min);
        let x1 = rects.iter().map(|r| r[2]).fold(f64::NEG_INFINITY, f64::max);
        let (gap_left, gap_right) = (x0 - left, right - x1);
        if gap_left > 0.07 * width && gap_right > 0.07 * width && (gap_left - gap_right).abs() < 0.05 * width {
            return Some(Align::Center);
        }
        if !heading && (justified(rects, width) || justified_block(rects, width, gap_left, gap_right, size)) {
            return Some(Align::Justify);
        }
        None
    });
    ParaProps {
        bidi: rtl.then_some(true),
        align: align.or_else(|| rtl.then_some(Align::Right)),
        ..ParaProps::default()
    }
}

/// Whether a paragraph's lines are justified: at least two lines, every line but the
/// last reaching (nearly) the full width of the page's text. The last line of a
/// justified paragraph is short, as a ragged paragraph's lines are throughout.
fn justified(rects: &[[f64; 4]], width: f64) -> bool {
    // Lines top to bottom: runs whose boxes overlap vertically share a line.
    let mut sorted: Vec<[f64; 4]> = rects.iter().copied().filter(|r| r.iter().all(|v| v.is_finite())).collect();
    sorted.sort_by(|a, b| b[3].total_cmp(&a[3]));
    let mut lines: Vec<[f64; 4]> = Vec::new();
    for r in sorted {
        match lines.last_mut() {
            Some(line) if line[3].min(r[3]) - line[1].max(r[1]) > 0.5 * (line[3] - line[1]).min(r[3] - r[1]) => {
                line[0] = line[0].min(r[0]);
                line[2] = line[2].max(r[2]);
            }
            _ => lines.push(r),
        }
    }
    lines.len() >= 2 && lines[..lines.len() - 1].iter().all(|l| l[2] - l[0] >= 0.92 * width)
}

/// A paragraph the reader grouped into one block: several rows tall, reaching both
/// edges of the page's text. A ragged paragraph's longest row rarely reaches the
/// far edge as exactly as justified rows do on every line.
fn justified_block(rects: &[[f64; 4]], width: f64, gap_left: f64, gap_right: f64, size: f64) -> bool {
    size > 0.0
        && gap_left < 0.01 * width
        && gap_right < 0.01 * width
        && rects.iter().any(|r| r[3] - r[1] > 2.4 * size)
}

/// Appends `text` to `p` as a run (`Paragraph::push_text` drops U+FFFC, the model's object mark,
/// which in the PDF's text is a character, not an object), keeping only the characters Word and
/// RTF readers accept.
fn push_text(p: &mut Paragraph, text: &str, props: CharProps) {
    // A hard line ending in the text (LF, CR or CRLF) is a line break, the model's `\n`, which the
    // writers keep inside its paragraph or cell (storytold/pdfcraft#4723).
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    // Presentation forms become the standard letters they stand for, and bidi embedding,
    // override and isolate controls (which steer reordering and are never drawn) are
    // dropped: the paragraph's own direction does that work in Word.
    let mut clean = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}') {
            continue;
        }
        match presentation::decompose(c) {
            Some(standard) => clean.extend(standard.chars().filter(|c| allowed(*c))),
            None if allowed(c) => clean.push(c),
            None => {}
        }
    }
    p.push_text(&clean, &props);
}

/// A table: its grid from the column edges, ruled where the PDF draws rules, one paragraph per
/// cell. A table that reads right to left is a right-to-left table (`w:bidiVisual`): its
/// first logical column is the page's rightmost, so the cells and grid widths reverse
/// into logical order and Word lays the first column at the right edge again.
pub(crate) fn table(t: &Table, doc_lang_bidi: Option<&str>) -> craft_wordmodel::Table {
    let rtl = {
        let text: String = t.rows.iter().flatten().map(|c| c.text.as_str()).collect();
        text_is_rtl(&text)
    };
    let mut edges = t.cols.clone();
    edges.push(t.rect[2]);
    // The column edges are where the cells' text starts, a cell inset inside the ruled
    // frame. Widen the outer columns by that inset so the table spans the frame it had,
    // not the narrower span of its text.
    if t.ruled.is_some() {
        if let Some(first) = edges.first_mut() {
            *first -= 5.4;
        }
        if let Some(last) = edges.last_mut() {
            *last += 5.4;
        }
    }
    // Whole twips, at least 20 pt wide, and within Word's range of 3 pt to 22 inches.
    let mut widths: Vec<f32> = edges.windows(2).map(|w| (((w[1] - w[0]).max(20.0) * 20.0).round().clamp(60.0, 31680.0) / 20.0) as f32).collect();
    if rtl {
        widths.reverse();
    }
    let [top, left, bottom, right] = t.ruled.unwrap_or_default();
    let (left, right) = if rtl { (right, left) } else { (left, right) };
    let inside = t.ruled.is_some();
    let rule = |drawn: bool| Some(if drawn { Border { style: BorderStyle::Single, width: 0.5, color: None, space: 0.0 } } else { Border::default() });
    let props = TableProps {
        bidi_visual: rtl,
        borders: Some(Borders {
            top: rule(top),
            left: rule(left),
            bottom: rule(bottom),
            right: rule(right),
            between: rule(inside),
            inside_v: rule(inside),
        }),
        ..TableProps::default()
    };
    let rows = t
        .rows
        .iter()
        .map(|row| {
            let mut cells = Vec::new();
            let mut column = 0usize;
            // Logical order: rightmost cell first in a right-to-left table.
            let ordered: Vec<&super::layout::Cell> = if rtl { row.iter().rev().collect() } else { row.iter().collect() };
            for c in ordered {
                let span = c.span.max(1);
                let w: f32 = widths.iter().skip(column).take(span).sum();
                let mut p = Paragraph::new();
                p.props = para_direction(&c.text, &[], None, false, c.size);
                // No paragraph spacing inside a cell: the row's height is the table's own.
                p.props.space_before = Some(0.0);
                p.props.space_after = Some(0.0);
                push_text(&mut p, &c.text, chr(&c.text, c.size, c.bold, c.italic, c.color, &c.font, doc_lang_bidi));
                cells.push(craft_wordmodel::Cell {
                    props: CellProps { width: Some(w), span: span as u32, ..CellProps::default() },
                    blocks: vec![craft_wordmodel::para_block(p)],
                    ..Default::default()
                });
                column = column.saturating_add(span);
            }
            // A short row is padded to the grid, as Word expects every row to fill it.
            for w in widths.iter().skip(column) {
                cells.push(craft_wordmodel::Cell {
                    props: CellProps { width: Some(*w), ..CellProps::default() },
                    blocks: vec![craft_wordmodel::para_block(Paragraph::new())],
                    ..Default::default()
                });
            }
            // The rows share the table's height as drawn, at least: a one-line cell in a
            // tall ruled row keeps that row tall instead of collapsing to its line.
            let row_h = if t.rows.is_empty() { 0.0 } else { ((t.rect[3] - t.rect[1]) / t.rows.len() as f64).clamp(0.0, 400.0) };
            let props = if row_h > 0.0 {
                RowProps { height: Some(row_h as f32), height_rule: HeightRule::AtLeast, ..RowProps::default() }
            } else {
                RowProps::default()
            };
            craft_wordmodel::Row { props, cells, ..Default::default() }
        })
        .collect();
    craft_wordmodel::Table { props, grid: widths, rows, ..Default::default() }
}

/// The document's margins (left, top, right, bottom, points) as its pages draw them: the
/// text's inset from each edge, page by page. The side insets are the pages' median (a
/// page of indented quotes does not move them); the top and bottom are the closest any
/// page's text comes to the edge (a title page's space above its title is paragraph
/// spacing, not margin, and a short last page does not deepen the bottom margin).
/// `None` when the insets are not margins a document would have, and the section falls
/// back to an eighth of each side, at most an inch.
pub(crate) fn doc_margins(pages: &[Page]) -> Option<[f64; 4]> {
    let mut sides: [Vec<f64>; 4] = Default::default();
    for p in pages {
        if !(p.width > 0.0 && p.height > 0.0 && p.width.is_finite() && p.height.is_finite()) {
            continue;
        }
        let mut extent: Option<[f64; 4]> = None;
        for b in &p.blocks {
            if b.rotation.abs() > 0.1 || !b.rect.iter().all(|v| v.is_finite()) || b.text.trim().is_empty() {
                continue;
            }
            extent = Some(match extent {
                Some([x0, y0, x1, y1]) => [x0.min(b.rect[0]), y0.min(b.rect[1]), x1.max(b.rect[2]), y1.max(b.rect[3])],
                None => b.rect,
            });
        }
        if let Some([x0, y0, x1, y1]) = extent {
            sides[0].push(x0);
            sides[1].push(p.height - y1);
            sides[2].push(p.width - x1);
            sides[3].push(y0);
        }
    }
    let median = |mut v: Vec<f64>| -> Option<f64> {
        if v.is_empty() {
            return None;
        }
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied()
    };
    let closest = |v: &[f64]| v.iter().copied().reduce(f64::min);
    let margins = [median(sides[0].clone())?, closest(&sides[1])?, median(sides[2].clone())?, closest(&sides[3])?];
    let page = pages.first()?;
    let plausible = margins[0] >= 12.0
        && margins[2] >= 12.0
        && margins[1] >= 12.0
        && margins[3] >= 12.0
        && margins[0] + margins[2] < page.width * 0.7
        && margins[1] + margins[3] < page.height * 0.7
        && margins.iter().all(|m| m.is_finite());
    plausible.then_some(margins.map(|m| m.clamp(12.0, 216.0)))
}

/// A page's section: its size, the document's own margins where they could be measured
/// ([`doc_margins`]), else an eighth of each side, at most an inch, and right-to-left
/// (`w:bidi` in the section properties) when the page reads that way, so Word's rulers,
/// indents and column order follow the text.
fn section(page: &Page, margins: Option<[f64; 4]>) -> SectionProps {
    let twips = |pt: f64| if pt.is_finite() { (pt * 20.0).round().clamp(144.0, 31680.0) as i64 } else { 12240 };
    let (w, h) = (twips(page.width), twips(page.height));
    let (mx, my) = ((w / 8).min(1440), (h / 8).min(1440));
    let pt = |t: i64| t as f32 / 20.0;
    let [ml, mt, mr, mb] = margins.map_or([pt(mx), pt(my), pt(mx), pt(my)], |m| m.map(|v| v as f32));
    SectionProps {
        page_w: pt(w),
        page_h: pt(h),
        landscape: false,
        margin_top: mt,
        margin_bottom: mb,
        margin_left: ml,
        margin_right: mr,
        header: mt / 2.0,
        footer: mb / 2.0,
        rtl: blocks_are_rtl(&page.blocks),
        ..SectionProps::default()
    }
}

/// The document default formatting for text in `tag`. Word keeps one language per script:
/// Chinese, Japanese and Korean are its East Asian text, Arabic, Hebrew, Persian and Urdu its
/// right-to-left text, and any other language its Latin, Greek and Cyrillic text. A script the
/// tag names (`pa-Arab`, `zh-Latn`) decides over its language.
fn language(tag: &str) -> CharProps {
    let mut subtags = tag.split('-');
    let primary = subtags.next().unwrap_or_default().to_ascii_lowercase();
    // The script comes straight after the language and any three-letter extended languages; a
    // singleton before it starts an extension or private use, which names no script.
    let script = subtags
        .find(|s| s.len() != 3 || !s.bytes().all(|b| b.is_ascii_alphabetic()))
        .filter(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase);
    let tag = Some(tag.to_string());
    match (script.as_deref(), primary.as_str()) {
        (Some("arab" | "hebr" | "syrc" | "thaa"), _) => CharProps { lang_bidi: tag, ..CharProps::default() },
        (Some("hans" | "hant" | "hani" | "jpan" | "kore" | "hang" | "hira" | "kana"), _) => CharProps { lang_ea: tag, ..CharProps::default() },
        (Some("latn" | "cyrl" | "grek"), _) => CharProps { lang: tag, ..CharProps::default() },
        (_, "zh" | "ja" | "ko") => CharProps { lang_ea: tag, ..CharProps::default() },
        (_, "ar" | "he" | "fa" | "ur") => CharProps { lang_bidi: tag, ..CharProps::default() },
        _ => CharProps { lang: tag, ..CharProps::default() },
    }
}

/// The styles: the body text in `font`, in the document's language, and two heading levels.
fn styles(font: &str, lang: Option<&str>) -> StyleSheet {
    let mut s = StyleSheet { styles: Vec::new(), ..StyleSheet::default() };
    // The complex-script default font too: Arabic text whose source font is unknown
    // still gets a named face instead of Word's theme fallback.
    s.default_chr = CharProps { font: Some(font.to_string()), font_cs: Some(font.to_string()), ..language_tag(lang).map(language).unwrap_or_default() };
    // As `as_docx` set them: lines at 1.16 and 6 pt after each paragraph.
    s.default_para = ParaProps { line_spacing: Some(LineSpacing::Multiple(1.16)), ..ParaProps::default() };
    s.default_para_present = true;
    let normal = ParaProps { space_after: Some(6.0), ..ParaProps::default() };
    s.styles.push(Style { id: "Normal".into(), name: "Normal".into(), default: true, builtin: true, para: normal, ..Style::default() });
    for (lvl, before) in [(1u8, 12.0f32), (2, 10.0)] {
        s.styles.push(Style {
            id: format!("Heading{lvl}"),
            name: format!("heading {lvl}"),
            based_on: Some("Normal".into()),
            next: Some("Normal".into()),
            para: ParaProps { keep_next: Some(true), space_before: Some(before), outline_level: Some(lvl - 1), ..ParaProps::default() },
            chr: CharProps { bold: Some(true), bold_cs: Some(true), ..CharProps::default() },
            builtin: true,
            ..Style::default()
        });
    }
    s
}

/// What the document holds besides its pages.
pub(crate) struct Meta<'a> {
    pub title: &'a str,
    /// The PDF's `/Lang`.
    pub language: Option<&'a str>,
    /// The body text's font.
    pub font: &'a str,
}

/// The document being built: the model, its body, and the pictures it has embedded so far (for
/// the export's limits on their count and size, [`room_for`]).
struct Builder<'a> {
    doc: Document,
    body: Vec<Block>,
    media: Vec<(String, &'a Image)>,
    /// For RTF, which repeats a picture's data at every placement and doesn't turn pictures: what
    /// its pictures may still cost, and the rotations baked into them ([`pictures::Budget`]).
    rtf: Option<pictures::Budget>,
    /// The page (0-based) being built, and the pages that lost a picture to a limit or to a
    /// picture that couldn't be prepared.
    page: usize,
    omitted: Vec<usize>,
    /// Word's text-only export: pictures are left out and no media is embedded.
    text_only: bool,
    /// The document's bidi language from its `/Lang`, when it names one.
    lang_bidi: Option<String>,
    /// The current page text's left and right edges, for alignment ([`para_direction`]).
    span: Option<(f64, f64)>,
    /// The document's measured margins ([`doc_margins`]), for every section.
    margins: Option<[f64; 4]>,
    /// The foot of the last item placed on this page (points, y up), so the next item's
    /// space before is the gap the page itself leaves there. `None` at a page's top.
    prev_bottom: Option<f64>,
}

/// The left and right edges of a page's text.
fn page_span(page: &Page) -> Option<(f64, f64)> {
    let mut span: Option<(f64, f64)> = None;
    for b in &page.blocks {
        if b.rect[0].is_finite() && b.rect[2].is_finite() {
            span = Some(match span {
                Some((l, r)) => (l.min(b.rect[0]), r.max(b.rect[2])),
                None => (b.rect[0], b.rect[2]),
            });
        }
    }
    span
}

impl<'a> Builder<'a> {
    fn new(pages: &[Page], meta: &Meta, rtf: Option<pictures::Budget>) -> Self {
        let mut doc = Document::new();
        doc.styles = std::sync::Arc::new(styles(meta.font, meta.language));
        doc.core.title = meta.title.to_string();
        // A background every page shares is the document's page colour (#2992): Word has one for
        // the whole document.
        let shared = pages.first().and_then(|p| p.background).map(rgb8);
        if let Some(c) = shared.filter(|c| *c != [255; 3] && pages.iter().all(|p| p.background.map(rgb8) == Some(*c))) {
            doc.settings.page_color = Some(Rgb(c[0], c[1], c[2]));
        }
        let lang_bidi = language_tag(meta.language).map(language).and_then(|c| c.lang_bidi);
        let span = pages.first().and_then(page_span);
        let margins = doc_margins(pages);
        Builder {
            doc,
            body: Vec::new(),
            media: Vec::new(),
            rtf,
            page: 0,
            omitted: Vec::new(),
            text_only: false,
            lang_bidi,
            span,
            margins,
            prev_bottom: None,
        }
    }

    /// The media key for `im`, or `None` for an empty picture, and past the limits or for one that
    /// can't be prepared, which marks the page as having lost it.
    fn add_media(&mut self, im: &'a Image) -> Option<String> {
        if self.text_only || im.bytes.is_empty() {
            return None;
        }
        let prepared = if !room_for(&self.media, im) {
            None
        } else if let Some(budget) = &mut self.rtf {
            budget.prepare(im)
        } else {
            Some((im.bytes.to_vec(), im.ext))
        };
        let Some((bytes, ext)) = prepared else {
            if self.omitted.last() != Some(&self.page) {
                self.omitted.push(self.page);
            }
            return None;
        };
        let key = self.doc.add_media(bytes, ext);
        self.media.push((key.clone(), im));
        Some(key)
    }

    /// The space before an item whose top is at `top` (points, y up) in text of `size`:
    /// the gap the page leaves above it, less the part of a line box that sits above the
    /// text itself. At a page's top the gap is measured from the top margin, so a title's
    /// space above it survives and a page that starts at its margin gets none. Fixed
    /// style spacing (6 pt after every paragraph, 12 before every heading) is what pushed
    /// an 11-page report to 19 pages in Word: list items the page sets tight each gained
    /// a paragraph's worth of air.
    fn space_before(&self, top: f64, size: f64, sec: &SectionProps) -> f32 {
        let above = match self.prev_bottom {
            Some(bottom) => bottom,
            None => f64::from(sec.page_h - sec.margin_top),
        };
        let gap = above - top - 0.3 * size.max(0.0);
        if gap.is_finite() { gap.clamp(0.0, 42.0) as f32 } else { 0.0 }
    }

    /// One flowing item: a paragraph, a table, or a picture scaled to fit between the margins of
    /// `sec`.
    fn flow(&mut self, it: Item<'a>, sec: &SectionProps) {
        match it {
            Item::Para(runs, lvl) => {
                let mut p = Paragraph::new();
                let text: String = runs.iter().map(|r| r.text.as_str()).collect();
                let rects: Vec<[f64; 4]> = runs.iter().map(|r| r.block.rect).collect();
                let size = runs.iter().map(|r| r.block.size).fold(0.0, f64::max);
                p.props = para_direction(&text, &rects, self.span, matches!(lvl, 1 | 2), size);
                if matches!(lvl, 1 | 2) {
                    p.props.style = Some(format!("Heading{lvl}"));
                }
                let top = rects.iter().map(|r| r[3]).fold(f64::NEG_INFINITY, f64::max);
                let bottom = rects.iter().map(|r| r[1]).fold(f64::INFINITY, f64::min);
                p.props.space_before = Some(self.space_before(top, size, sec));
                p.props.space_after = Some(0.0);
                // Indents as drawn: a list item hangs from its text edge, its marker in
                // the indent; a block set in from the margin (a quote) keeps its inset.
                if p.props.align != Some(Align::Center) && !rects.is_empty() {
                    let rtl = text_is_rtl(&text);
                    let list = super::flow::list_item(&text);
                    if rtl {
                        let boundary = f64::from(sec.page_w - sec.margin_right);
                        let text_edge = if list && rects.len() > 1 {
                            rects[1..].iter().map(|r| r[2]).fold(f64::NEG_INFINITY, f64::max)
                        } else {
                            rects.iter().map(|r| r[2]).fold(f64::NEG_INFINITY, f64::max)
                        };
                        let indent = boundary - text_edge;
                        if indent > 6.0 && indent < 144.0 {
                            p.props.indent_right = Some(indent as f32);
                        }
                        if list {
                            let hanging = text_edge - rects[0][2];
                            if hanging < -1.0 {
                                p.props.indent_first = Some(hanging.clamp(-72.0, 0.0) as f32);
                                if p.props.indent_right.is_none() && indent > 0.0 {
                                    p.props.indent_right = Some(indent as f32);
                                }
                            }
                        }
                    } else {
                        let text_edge = if list && rects.len() > 1 {
                            rects[1..].iter().map(|r| r[0]).fold(f64::INFINITY, f64::min)
                        } else {
                            rects.iter().map(|r| r[0]).fold(f64::INFINITY, f64::min)
                        };
                        let indent = text_edge - f64::from(sec.margin_left);
                        if indent > 6.0 && indent < 144.0 {
                            p.props.indent_left = Some(indent as f32);
                        }
                        if list {
                            let hanging = rects[0][0] - text_edge;
                            if hanging < -1.0 {
                                p.props.indent_first = Some(hanging.clamp(-72.0, 0.0) as f32);
                                if p.props.indent_left.is_none() && indent > 0.0 {
                                    p.props.indent_left = Some(indent as f32);
                                }
                            }
                        }
                    }
                }
                for r in &runs {
                    let props = chr(&r.text, r.block.size, r.block.bold, r.block.italic, r.block.color, &r.block.font, self.lang_bidi.as_deref());
                    push_text(&mut p, &r.text, props);
                }
                self.body.push(Block::Para(p));
                if bottom.is_finite() {
                    self.prev_bottom = Some(bottom);
                }
            }
            Item::Table(t) => {
                // A table has no space before of its own in Word: the gap above it goes
                // on the paragraph before it.
                let gap = self.space_before(t.rect[3], 11.0, sec);
                if let Some(Block::Para(prev)) = self.body.last_mut() {
                    prev.props.space_after = Some(gap);
                }
                // Tables that touch become one table: a paragraph keeps them apart.
                if matches!(self.body.last(), Some(Block::Table(_))) {
                    let mut sep = Paragraph::new();
                    sep.props = exact_1pt();
                    self.body.push(Block::Para(sep));
                }
                self.prev_bottom = Some(t.rect[1]);
                self.body.push(Block::Table(table(&t, self.lang_bidi.as_deref())));
            }
            Item::Img(im) => {
                let Some(media) = self.add_media(im) else { return };
                let mut p = picture(media, im, sec);
                p.props.space_before = Some(self.space_before(im.rect[3], 11.0, sec));
                p.props.space_after = Some(0.0);
                self.prev_bottom = Some(im.rect[1]);
                self.body.push(Block::Para(p));
            }
            Item::PageBreak => {}
        }
    }

    /// End a page: its section ends here, and the next page's starts on a new page.
    fn end_page(&mut self, sec: SectionProps) {
        let mut p = Paragraph::new();
        p.props = exact_1pt();
        p.section = Some(Box::new(sec));
        self.body.push(Block::Para(p));
        self.prev_bottom = None;
    }

    fn finish(mut self, last: SectionProps) -> Document {
        self.doc.last_section = last;
        self.doc.body = self.body.into_iter().map(std::sync::Arc::new).collect();
        self.doc.ensure_nonempty();
        self.doc
    }
}

/// A paragraph holding the picture `media`, scaled down to fit between the margins of `sec`, side
/// to side and top to bottom.
fn picture(media: String, im: &Image, sec: &SectionProps) -> Paragraph {
    let text_w = f64::from((sec.page_w - sec.margin_left - sec.margin_right).max(1.0));
    let text_h = f64::from((sec.page_h - sec.margin_top - sec.margin_bottom).max(1.0));
    let (w, h) = ((im.rect[2] - im.rect[0]).max(1.0), (im.rect[3] - im.rect[1]).max(1.0));
    let k = (text_w / w).min(text_h / h).min(1.0);
    let pic = InlineObject::Image {
        media,
        w: (w * k) as f32,
        h: (h * k) as f32,
        alt: String::new(),
        float: Float::default(),
        crop: [0.0; 4],
        fx: Default::default(),
        ole: None,
    };
    let mut p = Paragraph::new();
    p.push_object(pic, &CharProps::default());
    p
}

/// A paragraph that takes no room: no space around it and a 1 pt line.
fn exact_1pt() -> ParaProps {
    ParaProps { space_before: Some(0.0), space_after: Some(0.0), line_spacing: Some(LineSpacing::Exactly(1.0)), ..ParaProps::default() }
}

/// The pages as one flowing document: each page a section of its own size (so a page always
/// starts a new one, blank pages included), its paragraphs, tables and pictures in reading order.
/// Headings are told from the whole document's body size.
/// Its pictures are prepared for RTF ([`pictures::Budget`]); the pages (0-based) that lost one
/// come with it, their other content kept.
pub(crate) fn flow_doc(pages: &[Page], meta: &Meta) -> (Document, Vec<usize>) {
    flow_doc_with_budget(pages, meta, pictures::Budget::default())
}

fn flow_doc_with_budget(pages: &[Page], meta: &Meta, budget: pictures::Budget) -> (Document, Vec<usize>) {
    let mut b = Builder::new(pages, meta, Some(budget));
    let mut sec = pages.first().map(|p| section(p, b.margins)).unwrap_or_default();
    for it in items(pages) {
        if matches!(it, Item::PageBreak) {
            b.end_page(sec);
            b.page += 1;
            sec = pages.get(b.page).map(|p| section(p, b.margins)).unwrap_or_default();
            b.span = pages.get(b.page).and_then(page_span);
        } else {
            b.flow(it, &sec);
        }
    }
    let omitted = std::mem::take(&mut b.omitted);
    (b.finish(sec), omitted)
}

/// Pages with rotated text, or text that actually overlaps an oversized
/// (watermark-like) text block, cannot be put in paragraph flow without changing their layout.
/// Keep those pages as editable, absolutely positioned text boxes. Every other page flows
/// as paragraphs and tables. Pictures never keep a page positioned: Word's export is
/// text-only, so artwork overlapping the text is simply not there to reflow around.
pub(crate) fn positioned(page: &Page) -> bool {
    if page.blocks.iter().any(|b| b.rotation.abs() > 0.1) {
        return true;
    }
    let body = body_size(std::slice::from_ref(page)).max(1.0);
    let overlays = page.blocks.iter().enumerate().filter(|(_, b)| b.size >= 2.0 * body).map(|(i, b)| (b.rect, Some(i)));
    // Bound the pairwise test on hostile pages (many overlays times many blocks): past the
    // budget, keep the default flowing layout.
    let mut budget: usize = 1_000_000;
    for (r, own) in overlays {
        for (i, b) in page.blocks.iter().enumerate() {
            if budget == 0 {
                return false;
            }
            budget -= 1;
            if Some(i) != own && overlaps(r, b.rect) {
                return true;
            }
        }
    }
    false
}

/// Whether two [x0, y0, x1, y1] boxes share more than a hairline (0.5 pt each way); boxes that
/// only touch, or hostile non-finite coordinates, do not count.
fn overlaps(a: [f64; 4], b: [f64; 4]) -> bool {
    let w = a[2].min(b[2]) - a[0].max(b[0]);
    let h = a[3].min(b[3]) - a[1].max(b[1]);
    w.is_finite() && h.is_finite() && w > 0.5 && h > 0.5
}

/// Bound every value written into a shape's position and size, including hostile PDF coordinates.
fn layout_number(n: f64) -> f64 {
    if n.is_finite() { n.clamp(-1584.0, 1584.0) } else { 0.0 }
}

/// The stacking order (`Float::z`, higher on top) of watermark-sized text, which is behind
/// everything, of the page's pictures, over it, and of its other text, over both.
const Z_WATERMARK: u32 = 1;
const Z_PICTURE: u32 = 1 << 20;
const Z_TEXT: u32 = 1 << 21;

/// A page that can't flow: one 1 pt paragraph anchors its text boxes and pictures, placed on the
/// page. Shapes never reserve body space, so even a page-sized watermark cannot push the text
/// after it onto another page.
fn positioned_page<'a>(b: &mut Builder<'a>, page: &'a Page) {
    let mut anchor = Paragraph::new();
    anchor.props = exact_1pt();
    let body = body_size(std::slice::from_ref(page)).max(1.0);
    // The text boxes in reading order, which a screen reader follows; the file's block order isn't
    // the reading order.
    let blocks = reading_order(page, page.blocks.iter().map(|bl| (bl.rect, bl.size, bl)).collect());
    for (i, bl) in blocks.into_iter().enumerate() {
        let rotation = layout_number(-bl.rotation).rem_euclid(360.0);
        let (sin, cos) = rotation.to_radians().sin_cos();
        let (bw, bh) = (layout_number(bl.rect[2] - bl.rect[0]).max(1.0), layout_number(bl.rect[3] - bl.rect[1]).max(1.0));
        let h = if bl.rotation.abs() > 0.1 { layout_number(bl.size).max(1.0) } else { bh };
        // Recover the unrotated width from the axis-aligned box. Use the larger axis so quarter
        // turns and 45-degree watermarks do not divide by (nearly) zero.
        let w = if bl.rotation.abs() <= 0.1 {
            bw
        } else if cos.abs() >= sin.abs() {
            (bw - h * sin.abs()) / cos.abs()
        } else {
            (bh - h * cos.abs()) / sin.abs()
        };
        let w = layout_number(w).max(1.0);
        let (x, y) = (layout_number(bl.rect[0] + (bw - w) / 2.0), layout_number(page.height - bl.rect[3] + (bh - h) / 2.0));
        let mut p = Paragraph::new();
        p.props = ParaProps { space_before: Some(0.0), space_after: Some(0.0), ..para_direction(&bl.text, &[], None, false, bl.size) };
        let props = chr(&bl.text, bl.size, bl.bold, bl.italic, bl.color, &bl.font, b.lang_bidi.as_deref());
        push_text(&mut p, &bl.text, props);
        let story = b.doc.add_part(PartKind::TextBox, vec![craft_wordmodel::para_block(p)]);
        if let Some(part) = b.doc.parts.get_mut(&story) {
            // No inset, and the box grows to fit its text.
            part.body.inset = Some([0; 4]);
            part.body.auto_fit = true;
        }
        // Each layer keeps to its range, however many blocks a hostile page has.
        let order = u32::try_from(i).unwrap_or(u32::MAX).min(Z_PICTURE - Z_WATERMARK - 1);
        let watermark = bl.size >= 2.0 * body;
        let float = Float {
            wrap: if watermark { Wrap::BehindText } else { Wrap::InFrontOfText },
            h_rel: Anchor::Page,
            v_rel: Anchor::Page,
            x: x as f32,
            y: y as f32,
            rot: rotation as f32,
            z: if watermark { Z_WATERMARK } else { Z_TEXT }.saturating_add(order),
            ..Float::default()
        };
        let shape = InlineObject::Shape {
            kind: ShapeKind::TextBox,
            w: w as f32,
            h: h as f32,
            fill: None,
            stroke: None,
            stroke_width: 0.0,
            float,
            story: Some(story),
            freeform: None,
            effects: Default::default(),
            extra: Default::default(),
        };
        anchor.push_object(shape, &CharProps::default());
    }
    for (n, im) in page.images.iter().enumerate() {
        let Some(media) = b.add_media(im) else { continue };
        let (w, h) = (layout_number(im.size[0]).max(1.0), layout_number(im.size[1]).max(1.0));
        let (x, y) = (layout_number((im.rect[0] + im.rect[2] - w) / 2.0), layout_number(page.height - (im.rect[1] + im.rect[3] + h) / 2.0));
        let rotation = layout_number(-im.rotation).rem_euclid(360.0);
        let order = u32::try_from(n).unwrap_or(0).min(Z_TEXT - Z_PICTURE - 1);
        let float = Float {
            wrap: Wrap::BehindText,
            h_rel: Anchor::Page,
            v_rel: Anchor::Page,
            x: x as f32,
            y: y as f32,
            rot: rotation as f32,
            z: Z_PICTURE + order,
            ..Float::default()
        };
        let pic =
            InlineObject::Image { media, w: w as f32, h: h as f32, alt: String::new(), float, crop: [0.0; 4], fx: Default::default(), ole: None };
        anchor.push_object(pic, &CharProps::default());
    }
    b.body.push(Block::Para(anchor));
}

/// The pages as a Word document, text only: a page that can't flow ([`positioned`]) keeps
/// its layout as positioned text boxes, and the others flow as paragraphs and tables.
/// Pictures are left out, as in the Markdown export. Each page is a section of its own
/// size, and its headings are told from its own body size.
pub(crate) fn word_doc(pages: &[Page], meta: &Meta) -> Document {
    let mut b = Builder::new(pages, meta, None);
    b.text_only = true;
    let mut last = SectionProps::default();
    for (i, page) in pages.iter().enumerate() {
        b.page = i;
        b.span = page_span(page);
        let sec = section(page, b.margins);
        if positioned(page) {
            positioned_page(&mut b, page);
        } else {
            for it in items(std::slice::from_ref(page)) {
                b.flow(it, &sec);
            }
        }
        if i + 1 < pages.len() {
            b.end_page(sec);
        } else {
            last = sec;
        }
    }
    b.finish(last)
}
