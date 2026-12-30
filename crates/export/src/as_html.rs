use super::as_docx::{rgb8, room_for};
use super::layout::{Image, Item, Page, items};
#[cfg(test)]
use super::layout::{Run, Table};
use craft_html::standalone::{self as html, HtmlBlock, HtmlCell, HtmlRun, HtmlTable};

pub(crate) use craft_html::standalone::allowed;

/// The longest language tag the exports write. BCP 47 sets no maximum (35 characters is only
/// the least a protocol must hold), so this bounds only what a PDF's `/Lang` can put in a file.
const LONGEST_TAG: usize = 255;

/// `lang` when it is a well formed language tag (BCP 47, as a PDF's `/Lang` holds one): a primary
/// language of two or three letters, then subtags of one to eight letters or digits, joined by
/// hyphens, [`LONGEST_TAG`] characters at most. A singleton (one letter or digit) starts an
/// extension, or with `x` private use, and needs a subtag after it. Anything else names no
/// language.
pub(crate) fn language_tag(lang: Option<&str>) -> Option<&str> {
    let tag = lang?.trim();
    let mut subtags = tag.split('-');
    let primary = subtags.next()?;
    if tag.len() > LONGEST_TAG || !(2..=3).contains(&primary.len()) || !primary.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    // In private use every subtag is data, one character long or not.
    let (mut private, mut singleton) = (false, false);
    for s in subtags {
        if !(1..=8).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        if s.len() == 1 && !private {
            if singleton {
                return None;
            }
            private = s.eq_ignore_ascii_case("x");
            singleton = true;
        } else {
            singleton = false;
        }
    }
    (!singleton).then_some(tag)
}

/// One HTML file: headings and paragraphs, tables as real `<table>` elements, images inline, a
/// rule between pages.
pub fn html(pages: &[Page], title: &str) -> String {
    html_with_language(pages, title, None)
}

/// A simple HTML export with no CSS; page layout and colours are omitted.
pub fn html_simple(pages: &[Page], title: &str) -> String {
    html_simple_with_language(pages, title, None)
}

/// [`html`] for a document in `language` (a BCP 47 tag such as `bg-BG`, as a PDF's `/Lang` gives
/// it), which the page names (`<html lang>`) for spell checking, speech and hyphenation. A
/// language that is not a well formed tag is left out.
pub fn html_with_language(pages: &[Page], title: &str, language: Option<&str>) -> String {
    html_with_mode(pages, title, false, language)
}

/// [`html_simple`] for a document in `language`, named as [`html_with_language`] names it: a
/// language is not styling, so the simple export keeps it.
pub fn html_simple_with_language(pages: &[Page], title: &str, language: Option<&str>) -> String {
    html_with_mode(pages, title, true, language)
}

#[cfg(test)]
fn para_html(runs: &[Run<'_>], lvl: u8, simple: bool) -> Option<String> {
    let html_runs: Vec<HtmlRun<'_>> =
        runs.iter().map(|r| HtmlRun { text: &r.text, bold: r.block.bold, italic: r.block.italic, color: rgb8(r.block.color) }).collect();
    html::render_para(&html_runs, lvl, simple)
}

#[cfg(test)]
fn table_html(t: &Table, simple: bool) -> String {
    let table = HtmlTable {
        rows: t
            .rows
            .iter()
            .map(|row| row.iter().map(|c| HtmlCell { text: &c.text, bold: c.bold, italic: c.italic, color: rgb8(c.color), span: c.span }).collect())
            .collect(),
    };
    html::render_table(&table, simple)
}

fn html_with_mode(pages: &[Page], title: &str, simple: bool, language: Option<&str>) -> String {
    let mut embedded: Vec<(String, &Image)> = Vec::new();
    let mut blocks: Vec<HtmlBlock<'_>> = Vec::new();
    let items: Vec<Item<'_>> = items(pages);
    for it in &items {
        match it {
            Item::Para(runs, lvl) => {
                blocks.push(HtmlBlock::Para {
                    runs: runs
                        .iter()
                        .map(|r| HtmlRun { text: &r.text, bold: r.block.bold, italic: r.block.italic, color: rgb8(r.block.color) })
                        .collect(),
                    level: *lvl,
                });
            }
            Item::Table(t) => {
                blocks.push(HtmlBlock::Table(HtmlTable {
                    rows: t
                        .rows
                        .iter()
                        .map(|row| {
                            row.iter()
                                .map(|c| HtmlCell { text: &c.text, bold: c.bold, italic: c.italic, color: rgb8(c.color), span: c.span })
                                .collect()
                        })
                        .collect(),
                }));
            }
            // HTML embeds each placement in full, so repeated pictures also consume the budget.
            Item::Img(im) if room_for(&embedded, im) => {
                let mime = if im.ext == "jpg" { "image/jpeg" } else { "image/png" };
                blocks.push(HtmlBlock::Image { mime, bytes: &im.bytes });
                embedded.push((String::new(), im));
            }
            Item::Img(_) => {}
            Item::PageBreak => blocks.push(HtmlBlock::PageBreak),
        }
    }
    let rendered = html::render(&blocks, title, simple, language_tag(language));
    if simple {
        return rendered;
    }
    rich_page_style(rendered, pages, &items)
}

/// The rich export dressed as the page it came from: its width and margins, its body and
/// heading sizes, its line pitch, and right-to-left paragraphs marked as such. The shared
/// renderer's own dress (a 46em column at 1.45 line height, no direction) made an
/// 11-page report a long scroll in a different typeface, and Arabic paragraphs sat at
/// the left edge with their punctuation at the wrong end.
fn rich_page_style(rendered: String, pages: &[Page], items: &[Item<'_>]) -> String {
    let body = super::layout::body_size(pages);
    let size_of = |want: u8| -> f64 {
        let mut sizes: Vec<f64> = items
            .iter()
            .filter_map(|it| match it {
                Item::Para(runs, lvl) if *lvl == want => runs.iter().map(|r| r.block.size).fold(0.0, f64::max).into(),
                _ => None,
            })
            .filter(|s: &f64| s.is_finite() && *s > 0.0)
            .collect();
        sizes.sort_by(f64::total_cmp);
        sizes.get(sizes.len() / 2).copied().unwrap_or(body)
    };
    let (h1, h2) = (size_of(1), size_of(2));
    let page_w = pages.first().map_or(612.0, |p| if p.width.is_finite() && p.width > 0.0 { p.width } else { 612.0 });
    let [ml, mt, mr, _] = super::as_word::doc_margins(pages).unwrap_or([72.0, 72.0, 72.0, 72.0]);
    let css = format!(
        "body{{width:{page_w:.0}pt;max-width:96vw;margin:0 auto;padding:{mt:.0}pt {mr:.0}pt {mt:.0}pt {ml:.0}pt;box-sizing:border-box;\
         font-family:Arial,Helvetica,sans-serif;font-size:{body:.1}pt;line-height:1.34;color:#000}}\
         p{{margin:0 0 8pt}}h1{{font-size:{h1:.1}pt;line-height:1.34;margin:14pt 0 10pt}}\
         h2{{font-size:{h2:.1}pt;line-height:1.34;margin:14pt 0 8pt}}\
         img{{max-width:100%}}hr{{border:0;border-top:1px solid #ccc;margin:18pt 0}}\
         table{{border-collapse:collapse;width:100%;margin:8pt 0}}td,th{{border:1px solid #999;padding:5pt;vertical-align:top}}\
         [dir=rtl]{{text-align:right}}"
    );
    let styled = match (rendered.find("<style>"), rendered.find("</style>")) {
        (Some(a), Some(b)) if b > a => format!("{}<style>{css}</style>{}", &rendered[..a], &rendered[b + "</style>".len()..]),
        _ => rendered,
    };
    mark_rtl(styled)
}

/// `dir="rtl"` on every paragraph, heading and cell whose text reads right to left, so
/// the browser aligns it at the right edge and puts its punctuation where it belongs.
/// The text itself is already in logical order; this only names its direction.
fn mark_rtl(html: String) -> String {
    let mut out = String::with_capacity(html.len() + 256);
    let mut rest = html.as_str();
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let tag = ["<p>", "<p ", "<h1>", "<h1 ", "<h2>", "<h2 ", "<h3>", "<h3 ", "<td>", "<td ", "<th>", "<th "]
            .iter()
            .find(|t| tail.starts_with(**t));
        match tag {
            Some(tag) => {
                let close = tail.find('>').map_or(tail.len(), |i| i + 1);
                let end = tail[close..].find('<').map_or(tail.len(), |i| close + i);
                // The whole element, nested emphasis included, decides its direction.
                let name = &tag[1..tag.len() - 1].trim_end();
                let element_end = tail.find(&format!("</{name}>")).map_or(end, |i| i);
                if tail[close..element_end].chars().any(super::layout::is_rtl_char) {
                    out.push_str(&format!("<{name} dir=\"rtl\""));
                    out.push_str(&tail[1 + name.len()..close]);
                } else {
                    out.push_str(&tail[..close]);
                }
                rest = &tail[close..];
            }
            None => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{html, para_html, table_html};
    use crate::layout::{Block, Cell, Page, Run, Table};

    fn block(text: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> Block {
        Block {
            text: text.into(),
            rect: [x0, y0, x1, y1],
            size: 12.0,
            bold: false,
            italic: false,
            color: [0.0; 3],
            rotation: 0.0,
            space_around: [false; 2],
            font: String::new(),
        }
    }

    #[test]
    fn empty_or_control_only_runs_and_blocks_do_not_emit_empty_tags() {
        let page = Page {
            width: 612.0,
            height: 792.0,
            blocks: vec![
                Block { bold: true, italic: true, color: [1.0, 0.0, 0.0], ..block("\u{1}\u{FFFF}", 72.0, 700.0, 90.0, 712.0) },
                Block { color: [0.0, 0.5, 0.0], ..block("Hello", 90.5, 700.0, 140.0, 712.0) },
                Block { bold: true, ..block("\u{0}\u{2}", 72.0, 660.0, 120.0, 672.0) },
            ],
            images: Vec::new(),
            background: None,
            rules: Vec::new(),
        };
        let out = html(&[page], "Clean");
        assert!(out.contains("<p style=\"color:#008000\">Hello</p>"), "{out}");
        assert!(!out.contains("<strong></strong>"), "{out}");
        assert!(!out.contains("<em></em>"), "{out}");
        assert_eq!(out.matches("<p").count(), 1, "{out}");

        // Styled whitespace-only paragraphs are omitted, and leading whitespace runs do not set
        // the paragraph colour or emit emphasis/colour wrappers.
        let ws_block = Block { bold: true, italic: true, color: [1.0, 0.0, 0.0], ..block("   ", 72.0, 700.0, 80.0, 712.0) };
        let vis_block = Block { color: [0.0, 0.5, 0.0], ..block("Visible", 80.0, 700.0, 120.0, 712.0) };
        assert_eq!(para_html(&[Run { text: "   \t\n".into(), block: &ws_block }], 0, false), None);
        assert_eq!(
            para_html(&[Run { text: " ".into(), block: &ws_block }, Run { text: "Visible".into(), block: &vis_block }], 0, false).as_deref(),
            Some("<p style=\"color:#008000\"> Visible</p>\n")
        );
    }

    #[test]
    fn heading_level_is_clamped_and_empty_styled_cells_stay_clean() {
        let b = block("Deep Heading", 72.0, 700.0, 200.0, 712.0);
        let runs = [Run { text: "Deep Heading".into(), block: &b }];
        assert_eq!(para_html(&runs, 9, true).as_deref(), Some("<h6>Deep Heading</h6>\n"));

        let table = Table {
            rect: [0.0, 0.0, 100.0, 20.0],
            cols: vec![0.0, 50.0],
            rows: vec![vec![
                Cell { text: "\u{1}".into(), size: 11.0, bold: true, italic: true, color: [0.0; 3], span: 1, font: String::new() },
                Cell { text: "Val".into(), size: 11.0, bold: true, italic: false, color: [0.0; 3], span: 1, font: String::new() },
            ]],
            ruled: None,
        };
        assert_eq!(table_html(&table, true), "<table>\n<tr><td></td><td><strong>Val</strong></td></tr>\n</table>\n");
    }
}
