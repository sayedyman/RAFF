//! Writing EPUB 3: from a book, or from extracted PDF pages (`pdfcraft_export::Page`, the
//! model the engine's text extraction already produces). The `mimetype` entry is first and
//! stored, as the format requires; a nav document and an NCX are both written so older
//! readers still get a table of contents.

use std::collections::HashMap;
use std::sync::Arc;

use craft_xml::{esc, esc_attr};
use craft_zip::{Compression, Writer};

use crate::{Block, Chapter, EpubBook, EpubError, ImageAsset, Metadata, Run, TocEntry, language_is_rtl, runs_text, text_is_rtl};

/// Overrides for EPUB output. Empty fields keep the book's own metadata (for
/// [`pages_to_epub`] they are the metadata).
#[derive(Clone, Debug, Default)]
pub struct WriteOptions {
    pub title: String,
    pub creators: Vec<String>,
    pub language: Option<String>,
    pub identifier: Option<String>,
    /// `dcterms:modified` timestamp; `None` uses the current time.
    pub modified: Option<String>,
}

fn modified_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    chrono::DateTime::from_timestamp(secs, 0)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_else(|| "2000-01-01T00:00:00Z".into())
}

/// A stable identifier for a book that has none: a UUID-shaped hash of title and creators,
/// so re-exporting the same book keeps the same identity.
fn derived_identifier(metadata: &Metadata) -> String {
    let mut hash: u128 = 0xcbf2_9ce4_8422_2325_9ce4_8422_2325_9ce4;
    for byte in metadata.title.bytes().chain(metadata.creators.iter().flat_map(|c| c.bytes())) {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_01b3);
    }
    format!(
        "urn:uuid:{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        (hash >> 96) as u32,
        (hash >> 80) as u16,
        ((hash >> 64) as u16) & 0x0fff,
        0x8000 | (((hash >> 48) as u16) & 0x3fff),
        hash & 0xffff_ffff_ffff
    )
}

fn image_ext(media_type: &str, href: &str) -> &'static str {
    match media_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => match href.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "jpg",
            "gif" => "gif",
            "webp" => "webp",
            "svg" => "svg",
            _ => "png",
        },
    }
}

fn runs_xhtml(runs: &[Run]) -> String {
    let mut out = String::new();
    for run in runs {
        let mut text = esc(&run.text);
        if run.italic {
            text = format!("<em>{text}</em>");
        }
        if run.bold {
            text = format!("<strong>{text}</strong>");
        }
        if let Some(href) = &run.href
            && (href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:"))
        {
            text = format!("<a href=\"{}\">{text}</a>", esc_attr(href));
        }
        out.push_str(&text);
    }
    out
}

/// A list with real nesting: deeper items become a sub-list inside the previous item.
fn list_xhtml(ordered: bool, items: &[Vec<Run>], depths: &[u8]) -> String {
    let tag = if ordered { "ol" } else { "ul" };
    let mut out = format!("<{tag}>\n");
    let mut open = 0u8;
    let mut started = false;
    for (item, depth) in items.iter().zip(depths.iter().chain(std::iter::repeat(&0))) {
        let depth = (*depth).min(open + 1);
        if depth > open {
            // The sub-list opens inside the previous <li>, which is still open.
            out.push_str(&format!("<{tag}>\n"));
            open = depth;
        } else if started {
            out.push_str("</li>\n");
            while open > depth {
                out.push_str(&format!("</{tag}></li>\n"));
                open -= 1;
            }
        }
        out.push_str(&format!("<li>{}", runs_xhtml(item)));
        started = true;
    }
    if !items.is_empty() {
        out.push_str("</li>\n");
        while open > 0 {
            out.push_str(&format!("</{tag}></li>\n"));
            open -= 1;
        }
    }
    out.push_str(&format!("</{tag}>\n"));
    out
}

fn blocks_xhtml(blocks: &[Block], image_files: &[String]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Heading { level, runs } => {
                let level = (*level).clamp(1, 6);
                out.push_str(&format!("<h{level}>{}</h{level}>\n", runs_xhtml(runs)));
            }
            Block::Paragraph { runs, rtl } => {
                let dir = if *rtl { " dir=\"rtl\"" } else { "" };
                out.push_str(&format!("<p{dir}>{}</p>\n", runs_xhtml(runs)));
            }
            Block::Quote { runs, rtl } => {
                let dir = if *rtl { " dir=\"rtl\"" } else { "" };
                out.push_str(&format!("<blockquote{dir}><p>{}</p></blockquote>\n", runs_xhtml(runs)));
            }
            Block::List { ordered, items, depths } => {
                out.push_str(&list_xhtml(*ordered, items, depths));
            }
            Block::Image { image, alt } => {
                if let Some(file) = image_files.get(*image) {
                    out.push_str(&format!("<p><img src=\"{}\" alt=\"{}\"/></p>\n", esc_attr(file), esc_attr(alt)));
                }
            }
            Block::Rule => out.push_str("<hr/>\n"),
        }
    }
    out
}

fn xhtml_doc(title: &str, language: &str, rtl: bool, body: &str) -> String {
    let dir = if rtl { " dir=\"rtl\"" } else { "" };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{}\" xml:lang=\"{}\"{}>\n<head><title>{}</title></head>\n<body>\n{}</body>\n</html>\n",
        esc_attr(language),
        esc_attr(language),
        dir,
        esc(title),
        body
    )
}

/// Write `book` as a valid EPUB 3 archive.
pub fn book_to_epub(book: &EpubBook, options: &WriteOptions) -> Result<Vec<u8>, EpubError> {
    let mut metadata = book.metadata.clone();
    if !options.title.is_empty() {
        metadata.title = options.title.clone();
    }
    if !options.creators.is_empty() {
        metadata.creators = options.creators.clone();
    }
    if options.language.is_some() {
        metadata.language = options.language.clone();
        metadata.rtl = language_is_rtl(metadata.language.as_deref());
    }
    if metadata.title.is_empty() {
        metadata.title = "Untitled".into();
    }
    let language = metadata.language.clone().unwrap_or_else(|| "en".into());
    let identifier = options
        .identifier
        .clone()
        .or_else(|| metadata.identifier.clone())
        .unwrap_or_else(|| derived_identifier(&metadata));
    let modified = options.modified.clone().unwrap_or_else(modified_now);

    let chapters: Vec<&Chapter> = book.chapters.iter().filter(|c| c.linear).collect();
    if chapters.is_empty() {
        return Err(EpubError::Invalid("the book has no chapters to write".into()));
    }
    let chapter_files: Vec<String> = (0..chapters.len()).map(|i| format!("chap{:04}.xhtml", i + 1)).collect();
    let image_files: Vec<String> = book
        .images
        .iter()
        .enumerate()
        .map(|(i, img)| format!("images/img{:04}.{}", i + 1, image_ext(&img.media_type, &img.href)))
        .collect();
    // Old archive href -> new chapter file, so the table of contents keeps pointing right.
    let href_map: HashMap<&str, &str> = chapters
        .iter()
        .zip(&chapter_files)
        .map(|(c, f)| (c.href.as_str(), f.as_str()))
        .collect();
    let toc = if book.toc.is_empty() {
        chapters
            .iter()
            .zip(&chapter_files)
            .map(|(c, f)| TocEntry {
                title: c.title.clone().unwrap_or_else(|| metadata.title.clone()),
                href: f.clone(),
                children: Vec::new(),
            })
            .collect::<Vec<_>>()
    } else {
        remap_toc(&book.toc, &href_map)
    };

    let mut zip = Writer::new();
    let mut add = |zip: &mut Writer, name: &str, data: &[u8], compression: Compression| {
        zip.add(name, data, compression).map_err(|e| EpubError::Invalid(e.to_string()))
    };
    // The mimetype entry must be first and stored, with no extra field.
    add(&mut zip, "mimetype", b"application/epub+zip", Compression::Stored)?;
    add(
        &mut zip,
        "META-INF/container.xml",
        b"<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n",
        Compression::Deflated,
    )?;

    let mut manifest = String::new();
    let mut spine = String::new();
    for (i, file) in chapter_files.iter().enumerate() {
        manifest.push_str(&format!("<item id=\"chap{}\" href=\"{}\" media-type=\"application/xhtml+xml\"/>\n", i + 1, file));
        spine.push_str(&format!("<itemref idref=\"chap{}\"/>\n", i + 1));
    }
    for (i, (img, file)) in book.images.iter().zip(&image_files).enumerate() {
        let cover = if book.cover == Some(i) { " properties=\"cover-image\"" } else { "" };
        manifest.push_str(&format!(
            "<item id=\"img{}\" href=\"{}\" media-type=\"{}\"{cover}/>\n",
            i + 1,
            file,
            esc_attr(&img.media_type)
        ));
    }
    let creators: String = metadata.creators.iter().map(|c| format!("<dc:creator>{}</dc:creator>\n", esc(c))).collect();
    let publisher = metadata.publisher.as_ref().map(|p| format!("<dc:publisher>{}</dc:publisher>\n", esc(p))).unwrap_or_default();
    let description = metadata
        .description
        .as_ref()
        .map(|d| format!("<dc:description>{}</dc:description>\n", esc(d)))
        .unwrap_or_default();
    let cover_meta = book.cover.map(|i| format!("<meta name=\"cover\" content=\"img{}\"/>\n", i + 1)).unwrap_or_default();
    let progression = if metadata.rtl { " page-progression-direction=\"rtl\"" } else { "" };
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" unique-identifier=\"bookid\" version=\"3.0\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"bookid\">{}</dc:identifier>\n<dc:title>{}</dc:title>\n{creators}<dc:language>{}</dc:language>\n{publisher}{description}<meta property=\"dcterms:modified\">{}</meta>\n{cover_meta}</metadata>\n<manifest>\n<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n{manifest}</manifest>\n<spine toc=\"ncx\"{progression}>\n{spine}</spine>\n</package>\n",
        esc(&identifier),
        esc(&metadata.title),
        esc(&language),
        esc(&modified),
    );
    add(&mut zip, "OEBPS/content.opf", opf.as_bytes(), Compression::Deflated)?;

    let nav_body = format!("<nav epub:type=\"toc\"><h1>{}</h1>\n{}</nav>\n", esc(&metadata.title), toc_xhtml(&toc));
    add(&mut zip, "OEBPS/nav.xhtml", xhtml_doc(&metadata.title, &language, metadata.rtl, &nav_body).as_bytes(), Compression::Deflated)?;

    let mut play_order = 0usize;
    let ncx_points = toc_ncx(&toc, &mut play_order);
    let ncx = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\">\n<head><meta name=\"dtb:uid\" content=\"{}\"/><meta name=\"dtb:depth\" content=\"2\"/><meta name=\"dtb:totalPageCount\" content=\"0\"/><meta name=\"dtb:maxPageNumber\" content=\"0\"/></head>\n<docTitle><text>{}</text></docTitle>\n<navMap>\n{ncx_points}</navMap>\n</ncx>\n",
        esc_attr(&identifier),
        esc(&metadata.title)
    );
    add(&mut zip, "OEBPS/toc.ncx", ncx.as_bytes(), Compression::Deflated)?;

    for (chapter, file) in chapters.iter().zip(&chapter_files) {
        let title = chapter.title.clone().unwrap_or_else(|| metadata.title.clone());
        let body = blocks_xhtml(&chapter.blocks, &image_files);
        let doc = xhtml_doc(&title, &language, metadata.rtl, &body);
        add(&mut zip, &format!("OEBPS/{file}"), doc.as_bytes(), Compression::Deflated)?;
    }
    for (img, file) in book.images.iter().zip(&image_files) {
        add(&mut zip, &format!("OEBPS/{file}"), &img.bytes, Compression::Stored)?;
    }
    zip.finish().map_err(|e| EpubError::Invalid(e.to_string()))
}

fn remap_toc(toc: &[TocEntry], href_map: &HashMap<&str, &str>) -> Vec<TocEntry> {
    toc.iter()
        .filter_map(|entry| {
            let (path, fragment) = match entry.href.split_once('#') {
                Some((p, f)) => (p, Some(f)),
                None => (entry.href.as_str(), None),
            };
            // Entries already naming a generated chapter file (books built from pages) pass through.
            let mapped = href_map.get(path).map(|f| f.to_string()).or_else(|| {
                path.starts_with("chap").then(|| path.to_string())
            })?;
            let href = match fragment {
                Some(f) => format!("{mapped}#{f}"),
                None => mapped,
            };
            Some(TocEntry { title: entry.title.clone(), href, children: remap_toc(&entry.children, href_map) })
        })
        .collect()
}

fn toc_xhtml(toc: &[TocEntry]) -> String {
    let mut out = String::from("<ol>\n");
    for entry in toc {
        out.push_str(&format!("<li><a href=\"{}\">{}</a>", esc_attr(&entry.href), esc(&entry.title)));
        if !entry.children.is_empty() {
            out.push('\n');
            out.push_str(&toc_xhtml(&entry.children));
        }
        out.push_str("</li>\n");
    }
    out.push_str("</ol>\n");
    out
}

fn toc_ncx(toc: &[TocEntry], play_order: &mut usize) -> String {
    let mut out = String::new();
    for entry in toc {
        *play_order += 1;
        let order = *play_order;
        out.push_str(&format!(
            "<navPoint id=\"np{order}\" playOrder=\"{order}\"><navLabel><text>{}</text></navLabel><content src=\"{}\"/>\n",
            esc(&entry.title),
            esc_attr(&entry.href)
        ));
        out.push_str(&toc_ncx(&entry.children, play_order));
        out.push_str("</navPoint>\n");
    }
    out
}

/// Lower extracted PDF pages into a book: headings by relative size, a new chapter at each
/// top-level heading, images interleaved by position, direction from the language or the
/// text itself. This is the PDF → EPUB path; the engine supplies the pages.
pub fn pages_to_book(pages: &[pdfcraft_export::Page], options: &WriteOptions) -> EpubBook {
    let mut sizes: Vec<i64> = pages.iter().flat_map(|p| p.blocks.iter().map(|b| b.size.round() as i64)).collect();
    sizes.sort_unstable();
    let body_size = if sizes.is_empty() { 11.0 } else { sizes[sizes.len() / 2] as f64 }.max(1.0);

    let mut book = EpubBook::default();
    book.metadata.title = if options.title.is_empty() { "Untitled".into() } else { options.title.clone() };
    book.metadata.creators = options.creators.clone();
    book.metadata.language = options.language.clone();
    book.metadata.identifier = options.identifier.clone();

    let mut chapter = Chapter { id: "chap1".into(), href: "chap0001.xhtml".into(), title: None, linear: true, blocks: Vec::new() };
    let mut rtl_votes = 0usize;
    let mut ltr_votes = 0usize;
    let mut start_chapter = |book: &mut EpubBook, chapter: &mut Chapter, title: String| {
        if !chapter.blocks.is_empty() {
            let done = std::mem::replace(
                chapter,
                Chapter {
                    id: format!("chap{}", book.chapters.len() + 2),
                    href: format!("chap{:04}.xhtml", book.chapters.len() + 2),
                    title: Some(title),
                    linear: true,
                    blocks: Vec::new(),
                },
            );
            book.chapters.push(done);
        } else {
            chapter.title = Some(title);
        }
    };

    for page in pages {
        // Merge text blocks and images in reading order: top of page first (y grows upward).
        enum Item<'a> {
            Text(&'a pdfcraft_export::Block),
            Image(&'a pdfcraft_export::Image),
        }
        let mut items: Vec<(f64, Item<'_>)> = page
            .blocks
            .iter()
            .map(|b| (b.rect[3], Item::Text(b)))
            .chain(page.images.iter().map(|i| (i.rect[3], Item::Image(i))))
            .collect();
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, item) in items {
            match item {
                Item::Image(image) => {
                    let media_type = if image.ext == "jpg" { "image/jpeg" } else { "image/png" }.to_string();
                    let href = format!("images/img{:04}.{}", book.images.len() + 1, image.ext);
                    book.images.push(ImageAsset { href, media_type, bytes: Arc::clone(&image.bytes) });
                    chapter.blocks.push(Block::Image { image: book.images.len() - 1, alt: String::new() });
                }
                Item::Text(block) => {
                    let text = block.text.trim().to_string();
                    if text.is_empty() {
                        continue;
                    }
                    let rtl = text_is_rtl(&text);
                    if rtl {
                        rtl_votes += 1;
                    } else {
                        ltr_votes += 1;
                    }
                    let run = Run { text: text.clone(), bold: block.bold, italic: block.italic, href: None };
                    let ratio = block.size / body_size;
                    if ratio >= 1.55 {
                        start_chapter(&mut book, &mut chapter, text.clone());
                        chapter.blocks.push(Block::Heading { level: 1, runs: vec![run] });
                    } else if ratio >= 1.3 {
                        chapter.blocks.push(Block::Heading { level: 2, runs: vec![run] });
                    } else if ratio >= 1.12 && block.bold {
                        chapter.blocks.push(Block::Heading { level: 3, runs: vec![run] });
                    } else {
                        chapter.blocks.push(Block::Paragraph { runs: vec![run], rtl });
                    }
                }
            }
        }
    }
    if !chapter.blocks.is_empty() || book.chapters.is_empty() {
        book.chapters.push(chapter);
    }
    book.metadata.rtl = language_is_rtl(book.metadata.language.as_deref()) || rtl_votes > ltr_votes;
    if book.metadata.language.is_none() && book.metadata.rtl {
        // Direction without a named language still needs page progression; the writer adds it
        // from `rtl`. The language tag itself stays unset rather than guessed as Arabic.
    }
    book.toc = book
        .chapters
        .iter()
        .map(|c| TocEntry {
            title: c.title.clone().unwrap_or_else(|| book.metadata.title.clone()),
            href: c.href.clone(),
            children: c
                .blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Heading { level: 2, runs } => {
                        Some(TocEntry { title: runs_text(runs), href: c.href.clone(), children: Vec::new() })
                    }
                    _ => None,
                })
                .collect(),
        })
        .collect();
    book
}

/// Extracted PDF pages straight to EPUB 3 bytes.
pub fn pages_to_epub(pages: &[pdfcraft_export::Page], options: &WriteOptions) -> Result<Vec<u8>, EpubError> {
    book_to_epub(&pages_to_book(pages, options), options)
}
