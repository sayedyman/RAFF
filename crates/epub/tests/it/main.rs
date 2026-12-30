//! EPUB engine integration tests. Fixtures are generated here (hand-built archives, not our
//! own writer) so parsing is checked against an independent construction.

use craft_zip::{Archive, Compression, Limits, Writer};
use pdfcraft_epub::{Block, EpubError, PdfOptions, WriteOptions, book_to_epub, book_to_pdf, pages_to_epub, parse, plain_text, to_export_pages};

/// A 1×1 transparent PNG.
const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
    0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63,
    0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60,
    0x82,
];

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = Writer::new();
    for (i, (name, data)) in entries.iter().enumerate() {
        let compression = if i == 0 { Compression::Stored } else { Compression::Deflated };
        writer.add(name, data, compression).expect("zip add");
    }
    writer.finish().expect("zip finish")
}

const CONTAINER: &str = r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

fn english_epub() -> Vec<u8> {
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="bookid" version="3.0">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="bookid">urn:isbn:9780000000001</dc:identifier>
<dc:title>The Test Book</dc:title>
<dc:creator>Jane Author</dc:creator>
<dc:language>en</dc:language>
<dc:publisher>Test Press</dc:publisher>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="cover" href="images/cover.png" media-type="image/png" properties="cover-image"/>
<item id="c1" href="chap1.xhtml" media-type="application/xhtml+xml"/>
<item id="c2" href="chap2.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/></spine>
</package>"#;
    let nav = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head>
<body><nav epub:type="toc"><ol>
<li><a href="chap1.xhtml">Chapter One</a><ol><li><a href="chap1.xhtml#s1">A Section</a></li></ol></li>
<li><a href="chap2.xhtml">Chapter Two</a></li>
</ol></nav></body></html>"#;
    let chap1 = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter One</title></head><body>
<h1>Chapter One</h1>
<p>It was a <strong>bright</strong> day &amp; the <em>wind</em> was calm&nbsp;outside.</p>
<ul><li>First thing</li><li>Second thing<ul><li>Nested thing</li></ul></li></ul>
<p><img src="images/cover.png" alt="The cover"/></p>
<blockquote><p>A quoted line.</p></blockquote>
</body></html>"#;
    let chap2 = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Chapter Two</title></head><body>
<h1>Chapter Two</h1><p>The end of the test book, with enough words to wrap onto another line when it is typeset into a PDF page at a normal size.</p>
</body></html>"#;
    zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", CONTAINER.as_bytes()),
        ("OEBPS/content.opf", opf.as_bytes()),
        ("OEBPS/nav.xhtml", nav.as_bytes()),
        ("OEBPS/images/cover.png", PNG_1X1),
        ("OEBPS/chap1.xhtml", chap1.as_bytes()),
        ("OEBPS/chap2.xhtml", chap2.as_bytes()),
    ])
}

fn arabic_epub() -> Vec<u8> {
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="bookid" version="3.0">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:identifier id="bookid">urn:uuid:12345678-1234-4234-8234-123456789abc</dc:identifier>
<dc:title>كتاب الاختبار</dc:title>
<dc:creator>سيد المؤلف</dc:creator>
<dc:language>ar</dc:language>
<meta property="dcterms:modified">2026-01-01T00:00:00Z</meta>
</metadata>
<manifest>
<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
<item id="c1" href="chap1.xhtml" media-type="application/xhtml+xml"/>
</manifest>
<spine page-progression-direction="rtl"><itemref idref="c1"/></spine>
</package>"#;
    let nav = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" lang="ar" dir="rtl"><head><title>المحتويات</title></head>
<body><nav epub:type="toc"><ol><li><a href="chap1.xhtml">الفصل الأول</a></li></ol></nav></body></html>"#;
    let chap1 = r#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml" lang="ar" dir="rtl"><head><title>الفصل الأول</title></head><body>
<h1>الفصل الأول</h1>
<p>هذا كتاب اختبار باللغة العربية، وفيه فقرة طويلة بما يكفي لتلتف على سطر آخر عند تحويلها إلى ملف بي دي إف بحجم عادي.</p>
<ol><li>العنصر الأول</li><li>العنصر الثاني</li></ol>
</body></html>"#;
    zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", CONTAINER.as_bytes()),
        ("OEBPS/content.opf", opf.as_bytes()),
        ("OEBPS/nav.xhtml", nav.as_bytes()),
        ("OEBPS/chap1.xhtml", chap1.as_bytes()),
    ])
}

#[test]
fn parses_english_epub3() {
    let book = parse(&english_epub()).expect("parse");
    assert_eq!(book.metadata.title, "The Test Book");
    assert_eq!(book.metadata.creators, ["Jane Author"]);
    assert_eq!(book.metadata.language.as_deref(), Some("en"));
    assert!(!book.metadata.rtl);
    assert_eq!(book.chapters.len(), 2);
    assert_eq!(book.toc.len(), 2);
    assert_eq!(book.toc[0].title, "Chapter One");
    assert_eq!(book.toc[0].children[0].title, "A Section");
    assert_eq!(book.toc[0].children[0].href, "OEBPS/chap1.xhtml#s1");
    let cover = book.cover_image().expect("cover");
    assert_eq!(cover.media_type, "image/png");
    assert_eq!(&cover.bytes[..], PNG_1X1);

    let blocks = &book.chapters[0].blocks;
    assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
    let para = blocks.iter().find_map(|b| match b {
        Block::Paragraph { runs, .. } if b.text().contains("bright") => Some(runs),
        _ => None,
    }).expect("paragraph");
    assert!(para.iter().any(|r| r.bold && r.text.contains("bright")));
    assert!(para.iter().any(|r| r.italic && r.text.contains("wind")));
    let list = blocks.iter().find_map(|b| match b {
        Block::List { ordered, items, depths } => Some((*ordered, items.len(), depths.clone())),
        _ => None,
    }).expect("list");
    assert_eq!(list, (false, 3, vec![0, 0, 1]));
    assert!(blocks.iter().any(|b| matches!(b, Block::Image { alt, .. } if alt == "The cover")));
    assert!(blocks.iter().any(|b| matches!(b, Block::Quote { .. })));
}

#[test]
fn parses_arabic_rtl_epub() {
    let book = parse(&arabic_epub()).expect("parse");
    assert_eq!(book.metadata.title, "كتاب الاختبار");
    assert_eq!(book.metadata.language.as_deref(), Some("ar"));
    assert!(book.metadata.rtl);
    assert_eq!(book.toc[0].title, "الفصل الأول");
    let para = book.chapters[0].blocks.iter().find(|b| b.text().contains("باللغة العربية")).expect("arabic paragraph");
    assert!(para.is_rtl());
    assert!(plain_text(&book).contains("العنصر الأول"));
}

#[test]
fn parses_epub2_ncx() {
    let opf = r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="id" version="2.0">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
<dc:identifier id="id">urn:isbn:1</dc:identifier><dc:title>Old Book</dc:title><dc:language>en</dc:language>
<meta name="cover" content="cover"/>
</metadata>
<manifest>
<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
<item id="cover" href="cover.png" media-type="image/png"/>
<item id="c1" href="c1.html" media-type="application/xhtml+xml"/>
</manifest>
<spine toc="ncx"><itemref idref="c1"/></spine>
</package>"#;
    let ncx = r#"<?xml version="1.0"?>
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><head></head>
<docTitle><text>Old Book</text></docTitle>
<navMap><navPoint id="n1" playOrder="1"><navLabel><text>Start</text></navLabel><content src="c1.html"/></navPoint></navMap>
</ncx>"#;
    let chap = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><h1>Start</h1><p>Loose &amp; old.</p></body></html>";
    let bytes = zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", CONTAINER.as_bytes()),
        ("OEBPS/content.opf", opf.as_bytes()),
        ("OEBPS/toc.ncx", ncx.as_bytes()),
        ("OEBPS/cover.png", PNG_1X1),
        ("OEBPS/c1.html", chap.as_bytes()),
    ]);
    let book = parse(&bytes).expect("parse epub2");
    assert_eq!(book.toc[0].title, "Start");
    assert!(book.cover_image().is_some());
    assert_eq!(book.chapters[0].title.as_deref(), Some("Start"));
}

#[test]
fn refuses_garbage_and_encrypted() {
    assert!(matches!(parse(b"not a zip"), Err(EpubError::NotEpub(_))));
    let encryption = r#"<?xml version="1.0"?>
<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
<enc:EncryptedData><enc:CipherData><enc:CipherReference URI="OEBPS/chap1.xhtml"/></enc:CipherData></enc:EncryptedData>
</encryption>"#;
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("mimetype", b"application/epub+zip"),
        ("META-INF/encryption.xml", encryption.as_bytes()),
        ("META-INF/container.xml", CONTAINER.as_bytes()),
    ];
    let bytes = zip(&entries);
    entries.clear();
    assert!(matches!(parse(&bytes), Err(EpubError::Encrypted)));
}

fn assert_epub_structure(bytes: &[u8]) {
    assert_eq!(craft_zip::stored_mimetype(bytes), Some(&b"application/epub+zip"[..]));
    let archive = Archive::open(bytes, Limits { max_entries: 1000, max_total_bytes: 64 << 20 }).expect("zip opens");
    let names: Vec<String> = archive.names().map(|n| n.into_owned()).collect();
    assert_eq!(names[0], "mimetype", "mimetype must be the first entry");
    for required in ["META-INF/container.xml", "OEBPS/content.opf", "OEBPS/nav.xhtml", "OEBPS/toc.ncx"] {
        assert!(names.iter().any(|n| n == required), "missing {required} in {names:?}");
    }
}

#[test]
fn writes_valid_epub3_and_reparses() {
    for fixture in [english_epub(), arabic_epub()] {
        let book = parse(&fixture).expect("parse fixture");
        let out = book_to_epub(&book, &WriteOptions::default()).expect("write epub");
        assert_epub_structure(&out);
        let again = parse(&out).expect("reparse written epub");
        assert_eq!(again.metadata.title, book.metadata.title);
        assert_eq!(again.metadata.rtl, book.metadata.rtl);
        assert_eq!(again.chapters.len(), book.chapters.len());
        assert_eq!(plain_text(&again), plain_text(&book));
        assert!(!again.toc.is_empty());
    }
    let book = parse(&english_epub()).expect("parse");
    let out = book_to_epub(&book, &WriteOptions::default()).expect("write");
    let again = parse(&out).expect("reparse");
    assert!(again.cover_image().is_some(), "cover survives the write");
}

fn export_page(blocks: Vec<pdfcraft_export::Block>) -> pdfcraft_export::Page {
    pdfcraft_export::Page { width: 595.0, height: 842.0, blocks, ..Default::default() }
}

fn export_block(text: &str, size: f64, y: f64) -> pdfcraft_export::Block {
    pdfcraft_export::Block {
        text: text.into(),
        rect: [56.0, y, 539.0, y + size],
        size,
        bold: size > 14.0,
        italic: false,
        color: [0.0, 0.0, 0.0],
        rotation: 0.0,
        space_around: [false, false],
        font: String::new(),
    }
}

#[test]
fn pdf_pages_to_arabic_epub() {
    let pages = vec![export_page(vec![
        export_block("الفصل الأول", 22.0, 760.0),
        export_block("هذا نص مستخرج من ملف بي دي إف باللغة العربية.", 11.0, 720.0),
        export_block("فقرة ثانية من النص المستخرج.", 11.0, 700.0),
    ])];
    let options = WriteOptions { title: "من بي دي إف".into(), language: Some("ar".into()), ..Default::default() };
    let out = pages_to_epub(&pages, &options).expect("pages to epub");
    assert_epub_structure(&out);
    let book = parse(&out).expect("reparse");
    assert!(book.metadata.rtl);
    assert_eq!(book.metadata.language.as_deref(), Some("ar"));
    assert!(plain_text(&book).contains("هذا نص مستخرج"));
    assert!(book.chapters[0].blocks.iter().any(|b| matches!(b, Block::Heading { level: 1, .. })));
}

/// Raw PDF bytes plus every flate stream inflated, for content assertions.
fn pdf_text(bytes: &[u8]) -> String {
    use std::io::Read as _;
    let mut out = String::from_utf8_lossy(bytes).into_owned();
    let mut offset = 0usize;
    while let Some(rel) = bytes[offset..].windows(8).position(|w| w == b"\nstream\n" || w == b"\nstream\r") {
        let data_start = offset + rel + 8;
        let Some(end) = bytes[data_start..].windows(9).position(|w| w == b"endstream") else { break };
        let mut inflated = Vec::new();
        if flate2::read::ZlibDecoder::new(&bytes[data_start..data_start + end]).read_to_end(&mut inflated).is_ok() {
            out.push_str(&String::from_utf8_lossy(&inflated));
        }
        offset = data_start + end + 9;
    }
    out
}

#[test]
fn english_book_to_pdf() {
    let book = parse(&english_epub()).expect("parse");
    let out = book_to_pdf(&book, &PdfOptions::default()).expect("to pdf");
    assert!(out.bytes.starts_with(b"%PDF-"));
    hayro_syntax::Pdf::new(out.bytes.clone()).expect("pdf parses");
    assert!(out.pages >= 3, "cover + two chapters, got {}", out.pages);
    assert!(out.skipped_images.is_empty());
    let text = pdf_text(&out.bytes);
    assert!(text.contains("(Chapter One)"), "heading text in the PDF");
}

/// An Arabic face for the PDF test: the build's bundled one, else a system Noto.
fn arabic_font() -> Option<Vec<u8>> {
    if let Some(face) = pdfcraft_fonts::document_arabic_font() {
        return Some(face.bytes.to_vec());
    }
    for path in [
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Bold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/opentype/noto/NotoNaskhArabic-Regular.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    None
}

#[test]
fn arabic_book_to_pdf_keeps_logical_text() {
    let book = parse(&arabic_epub()).expect("parse");
    let Some(font) = arabic_font() else {
        // No Arabic face anywhere: the engine must refuse, not draw boxes.
        let err = book_to_pdf(&book, &PdfOptions::default()).expect_err("must refuse without a font");
        assert!(matches!(err, EpubError::NoFont(_)), "{err}");
        return;
    };
    let options = PdfOptions { complex_font: Some(font), complex_font_family: "Noto Naskh Arabic".into(), ..Default::default() };
    let out = book_to_pdf(&book, &options).expect("arabic to pdf");
    assert!(out.bytes.starts_with(b"%PDF-"));
    hayro_syntax::Pdf::new(out.bytes.clone()).expect("pdf parses");
    // ActualText carries the logical-order line: FEFF + UTF-16BE of the heading.
    let heading_utf16: String = "الفصل الأول".encode_utf16().map(|u| format!("{u:04X}")).collect();
    let text = pdf_text(&out.bytes);
    assert!(text.contains(&format!("FEFF{heading_utf16}")), "logical Arabic text layer present");
    assert!(text.contains("/R2L"), "right-to-left viewer direction");
}

#[test]
fn roundtrip_epub_pdf_epub() {
    // EPUB -> PDF (typeset), then the extracted-pages model -> EPUB. Extraction itself is
    // the engine's; here to_export_pages stands in for its output shape.
    let book = parse(&arabic_epub()).expect("parse");
    if let Some(font) = arabic_font() {
        let options = PdfOptions { complex_font: Some(font), ..Default::default() };
        let pdf = book_to_pdf(&book, &options).expect("to pdf");
        hayro_syntax::Pdf::new(pdf.bytes).expect("pdf parses");
    }
    let pages = to_export_pages(&book);
    let options = WriteOptions { title: book.metadata.title.clone(), language: Some("ar".into()), ..Default::default() };
    let out = pages_to_epub(&pages, &options).expect("back to epub");
    assert_epub_structure(&out);
    let again = parse(&out).expect("reparse");
    assert!(again.metadata.rtl);
    assert!(plain_text(&again).contains("باللغة العربية"));
}

#[test]
fn export_model_feeds_existing_writers() {
    let book = parse(&arabic_epub()).expect("parse");
    let pages = to_export_pages(&book);
    let docx = pdfcraft_export::docx_with_language(&pages, &book.metadata.title, Some("ar"));
    assert!(docx.starts_with(b"PK"), "docx is a zip");
    let pptx = pdfcraft_export::pptx(&pages, &book.metadata.title);
    assert!(pptx.starts_with(b"PK"), "pptx is a zip");
    let html = pdfcraft_export::html_with_language(&pages, &book.metadata.title, Some("ar"));
    assert!(html.contains("باللغة العربية"), "html carries the text");
    let rtf = pdfcraft_export::rtf_with_title(&pages, &book.metadata.title);
    assert!(rtf.starts_with("{\\rtf"), "rtf header");
    let markdown = pdfcraft_export::markdown(&pages);
    assert!(markdown.contains("الفصل الأول"), "markdown carries the heading");
}
