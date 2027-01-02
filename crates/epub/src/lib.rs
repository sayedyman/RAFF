//! pdfcraft-epub — the EPUB engine (L4): parse, convert, and hand structured blocks to the
//! other exports. No UI lives here; the library/reader screens consume this API.
//!
//! - [`parse`] reads an EPUB 2 or 3 archive (container, OPF, spine, EPUB 3 nav or NCX,
//!   metadata, cover) into an [`EpubBook`] of chapters made of structured [`Block`]s.
//! - [`book_to_pdf`] typesets a book into a valid PDF (text + images). Arabic and other
//!   complex-script lines are shaped with a real face and carry `/ActualText`, so the text
//!   layer stays in logical (reading) order while the glyphs render joined and right to left.
//! - [`pages_to_epub`] / [`book_to_epub`] write a valid EPUB 3 (stored `mimetype` first,
//!   container, OPF, nav, NCX for older readers), right-to-left when the language is.
//! - [`to_export_pages`] lowers a book onto `pdfcraft_export::Page`, the model the existing
//!   Word, PowerPoint, HTML, RTF and Markdown writers already consume, so an EPUB exports
//!   through those writers without a second data model. [`plain_text`] is the text export.
//!
//! Limits, stated plainly: CSS is not applied (block structure comes from the XHTML elements,
//! `dir`/`lang` attributes are honoured); scripts, MathML, SVG-as-content, fixed-layout
//! positioning, media overlays and DRM/encryption are not supported (encrypted content is
//! refused, not silently dropped). Images keep their encoded bytes; SVG images are carried
//! in the book and in EPUB output but cannot be drawn into the PDF yet.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod export_model;
mod formats;
mod parse;
mod pdf;
mod write;
mod xhtml;

pub use export_model::{plain_text, to_export_pages};
pub use formats::{BOOK_EXTENSIONS, decode_text, is_book_extension, parse_book, parse_cbz, parse_mobi, parse_txt};
pub use parse::parse;
pub use pdf::{PdfOptions, PdfOutput, book_to_pdf};
pub use write::{WriteOptions, book_to_epub, pages_to_book, pages_to_epub};

use std::sync::Arc;

/// Why an EPUB operation failed. Messages are for logs and error surfaces, not yet localized.
#[derive(Debug, thiserror::Error)]
pub enum EpubError {
    #[error("not an EPUB archive: {0}")]
    NotEpub(String),
    #[error("the EPUB is missing {0}")]
    Missing(String),
    #[error("the EPUB is damaged: {0}")]
    Damaged(String),
    #[error("the EPUB is encrypted or DRM-protected; protected books cannot be opened")]
    Encrypted,
    #[error("{0}")]
    Invalid(String),
    #[error("no font in this build can draw {0}; supply one through PdfOptions::complex_font")]
    NoFont(String),
}

/// Book metadata from the OPF (`dc:*` plus the spine direction).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metadata {
    pub title: String,
    pub creators: Vec<String>,
    /// BCP 47 tag (`ar`, `en-GB`, …) when the OPF names one.
    pub language: Option<String>,
    pub identifier: Option<String>,
    pub publisher: Option<String>,
    pub description: Option<String>,
    /// Right-to-left page progression: the spine's `page-progression-direction="rtl"`, or a
    /// right-to-left language when the spine does not say.
    pub rtl: bool,
}

/// A run of styled text. Text is always in logical (reading) order, never visual order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// Link target as written in the chapter (relative href or absolute URL).
    pub href: Option<String>,
}

impl Run {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Self::default() }
    }
}

/// One structured block of a chapter.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading { level: u8, runs: Vec<Run> },
    Paragraph { runs: Vec<Run>, rtl: bool },
    Quote { runs: Vec<Run>, rtl: bool },
    /// Items are runs; nested lists are flattened with their depth in `depths` (same length).
    List { ordered: bool, items: Vec<Vec<Run>>, depths: Vec<u8> },
    /// Index into [`EpubBook::images`], with the alt text from the chapter.
    Image { image: usize, alt: String },
    Rule,
}

impl Block {
    /// The block's text in logical order (empty for images and rules).
    pub fn text(&self) -> String {
        match self {
            Block::Heading { runs, .. } | Block::Paragraph { runs, .. } | Block::Quote { runs, .. } => runs_text(runs),
            Block::List { items, .. } => items.iter().map(|i| runs_text(i)).collect::<Vec<_>>().join("\n"),
            Block::Image { .. } | Block::Rule => String::new(),
        }
    }

    pub fn is_rtl(&self) -> bool {
        match self {
            Block::Paragraph { rtl, .. } | Block::Quote { rtl, .. } => *rtl,
            other => text_is_rtl(&other.text()),
        }
    }
}

pub(crate) fn runs_text(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// One spine document, reduced to blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    /// Manifest id (or a generated id for books built from PDF pages).
    pub id: String,
    /// Path inside the archive, resolved against the OPF.
    pub href: String,
    /// First heading, or the nav/NCX label for this document, when either exists.
    pub title: Option<String>,
    /// Spine `linear="no"` documents (covers, notes) are kept but marked.
    pub linear: bool,
    pub blocks: Vec<Block>,
}

/// An image carried by the book, bytes as stored in the archive.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageAsset {
    /// Path inside the archive.
    pub href: String,
    pub media_type: String,
    pub bytes: Arc<[u8]>,
}

/// One table-of-contents entry (EPUB 3 nav or NCX), nested.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TocEntry {
    pub title: String,
    /// Resolved archive path, with any `#fragment` kept.
    pub href: String,
    pub children: Vec<TocEntry>,
}

/// A parsed (or built) book: everything the reader, the PDF writer, the EPUB writer and the
/// export model need, with no archive handle kept open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EpubBook {
    pub metadata: Metadata,
    pub chapters: Vec<Chapter>,
    pub toc: Vec<TocEntry>,
    /// Index into `images` of the cover image, when the book declares one.
    pub cover: Option<usize>,
    pub images: Vec<ImageAsset>,
}

impl EpubBook {
    pub fn cover_image(&self) -> Option<&ImageAsset> {
        self.cover.and_then(|i| self.images.get(i))
    }

    /// Every block of every linear chapter, in reading order.
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.chapters.iter().filter(|c| c.linear).flat_map(|c| c.blocks.iter())
    }
}

/// A character of a right-to-left script (Arabic, Hebrew and their neighbours).
pub fn is_rtl_char(c: char) -> bool {
    matches!(u32::from(c), 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Whether `text` reads right to left as a whole: more right-to-left letters than others.
pub fn text_is_rtl(text: &str) -> bool {
    let (mut rtl, mut ltr) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if is_rtl_char(c) {
            rtl += 1;
        } else {
            ltr += 1;
        }
    }
    rtl > ltr
}

/// Whether a BCP 47 language tag names a right-to-left language.
pub fn language_is_rtl(language: Option<&str>) -> bool {
    let Some(tag) = language else { return false };
    let primary = tag.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    matches!(primary.as_str(), "ar" | "he" | "iw" | "fa" | "ur" | "ps" | "sd" | "ug" | "yi" | "dv" | "ckb" | "prs" | "azb" | "mzn" | "nqo" | "syr" | "tha" | "ku")
        || tag.to_ascii_lowercase().contains("-arab")
}
