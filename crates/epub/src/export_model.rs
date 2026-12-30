//! The exports data model: a book lowered onto `pdfcraft_export::Page`, which the existing
//! Word, PowerPoint, HTML, RTF and Markdown writers consume unchanged, plus plain text.
//! Layout here is synthetic (A4, one column, reading order top to bottom); it exists so the
//! writers can tell headings from body text and keep blocks in order, not to mimic a page.

use std::sync::Arc;

use crate::{Block, EpubBook, runs_text};

const PAGE_W: f64 = 595.0;
const PAGE_H: f64 = 842.0;
const MARGIN: f64 = 56.0;

fn heading_size(level: u8) -> f64 {
    match level {
        1 => 22.0,
        2 => 18.0,
        3 => 15.0,
        _ => 13.0,
    }
}

struct Flow {
    pages: Vec<pdfcraft_export::Page>,
    y: f64,
}

impl Flow {
    fn new() -> Self {
        Self { pages: vec![Self::blank()], y: PAGE_H - MARGIN }
    }
    fn blank() -> pdfcraft_export::Page {
        pdfcraft_export::Page { width: PAGE_W, height: PAGE_H, ..Default::default() }
    }
    fn new_page(&mut self) {
        self.pages.push(Self::blank());
        self.y = PAGE_H - MARGIN;
    }
    fn room(&mut self, height: f64) {
        if self.y - height < MARGIN {
            self.new_page();
        }
    }
    fn text(&mut self, text: String, size: f64, bold: bool, italic: bool, indent: f64) {
        if text.trim().is_empty() {
            return;
        }
        // Rough line count so the synthetic rects stay in order without overlapping much.
        let chars_per_line = ((PAGE_W - 2.0 * MARGIN - indent) / (size * 0.5)).max(10.0);
        let lines = (text.chars().count() as f64 / chars_per_line).ceil().max(1.0);
        let height = lines * size * 1.35 + size * 0.6;
        self.room(height.min(PAGE_H - 2.0 * MARGIN));
        let top = self.y;
        self.y -= height;
        if let Some(page) = self.pages.last_mut() {
            page.blocks.push(pdfcraft_export::Block {
                text,
                rect: [MARGIN + indent, self.y, PAGE_W - MARGIN, top],
                size,
                bold,
                italic,
                color: [0.0, 0.0, 0.0],
                rotation: 0.0,
                space_around: [false, false],
                font: String::new(),
            });
        }
    }
}

/// The book as export pages for the Word/PowerPoint/HTML/RTF/Markdown writers. Images the
/// writers cannot embed (anything but PNG/JPEG) are left out of this model; they remain in
/// [`EpubBook::images`] and in EPUB output.
pub fn to_export_pages(book: &EpubBook) -> Vec<pdfcraft_export::Page> {
    let mut flow = Flow::new();
    for (index, chapter) in book.chapters.iter().filter(|c| c.linear).enumerate() {
        if index > 0 {
            flow.new_page();
        }
        for block in &chapter.blocks {
            match block {
                Block::Heading { level, runs } => flow.text(runs_text(runs), heading_size(*level), true, false, 0.0),
                Block::Paragraph { runs, .. } => {
                    let bold = runs.iter().all(|r| r.bold) && !runs.is_empty();
                    let italic = runs.iter().all(|r| r.italic) && !runs.is_empty();
                    flow.text(runs_text(runs), 11.0, bold, italic, 0.0);
                }
                Block::Quote { runs, .. } => flow.text(runs_text(runs), 11.0, false, true, 24.0),
                Block::List { ordered, items, depths } => {
                    for (i, (item, depth)) in items.iter().zip(depths.iter().chain(std::iter::repeat(&0))).enumerate() {
                        let marker = if *ordered { format!("{}. ", i + 1) } else { "• ".to_string() };
                        flow.text(format!("{marker}{}", runs_text(item)), 11.0, false, false, 18.0 + f64::from(*depth) * 18.0);
                    }
                }
                Block::Image { image, .. } => {
                    if let Some(asset) = book.images.get(*image) {
                        let ext = match asset.media_type.as_str() {
                            "image/png" => Some("png"),
                            "image/jpeg" => Some("jpg"),
                            _ => None,
                        };
                        if let Some(ext) = ext {
                            let height = 220.0;
                            flow.room(height);
                            let top = flow.y;
                            flow.y -= height + 12.0;
                            if let Some(page) = flow.pages.last_mut() {
                                page.images.push(pdfcraft_export::Image {
                                    ext,
                                    bytes: Arc::clone(&asset.bytes),
                                    rect: [MARGIN, top - height, PAGE_W - MARGIN, top],
                                    size: [PAGE_W - 2.0 * MARGIN, height],
                                    rotation: 0.0,
                                });
                            }
                        }
                    }
                }
                Block::Rule => flow.text("—".into(), 11.0, false, false, 0.0),
            }
        }
    }
    flow.pages
}

/// The book as plain text: title, creators, then every chapter's blocks in logical order.
pub fn plain_text(book: &EpubBook) -> String {
    let mut out = String::new();
    if !book.metadata.title.is_empty() {
        out.push_str(&book.metadata.title);
        out.push('\n');
    }
    if !book.metadata.creators.is_empty() {
        out.push_str(&book.metadata.creators.join(", "));
        out.push_str("\n\n");
    }
    for chapter in book.chapters.iter().filter(|c| c.linear) {
        for block in &chapter.blocks {
            match block {
                Block::List { ordered, items, depths } => {
                    for (i, (item, depth)) in items.iter().zip(depths.iter().chain(std::iter::repeat(&0))).enumerate() {
                        let marker = if *ordered { format!("{}. ", i + 1) } else { "- ".to_string() };
                        out.push_str(&"  ".repeat(usize::from(*depth)));
                        out.push_str(&marker);
                        out.push_str(&runs_text(item));
                        out.push('\n');
                    }
                    out.push('\n');
                }
                Block::Image { alt, .. } => {
                    if !alt.is_empty() {
                        out.push_str(&format!("[{alt}]\n\n"));
                    }
                }
                Block::Rule => out.push_str("---\n\n"),
                other => {
                    let text = other.text();
                    if !text.trim().is_empty() {
                        out.push_str(text.trim());
                        out.push_str("\n\n");
                    }
                }
            }
        }
    }
    out
}
