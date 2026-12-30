# pdfcraft-epub — the EPUB engine

Engine only, no UI. The library/reader screens, catalog and conversion commands consume
this crate; nothing here depends on egui.

## API

```rust
let book = pdfcraft_epub::parse(&bytes)?;            // EPUB 2/3 -> EpubBook
book.metadata  // title, creators, language, identifier, publisher, description, rtl
book.chapters  // Vec<Chapter { id, href, title, linear, blocks }>
book.toc       // nested TocEntry (EPUB 3 nav, else NCX)
book.cover_image() / book.images  // encoded bytes as stored

// Blocks: Heading{level,runs} Paragraph{runs,rtl} Quote List{ordered,items,depths}
//         Image{image,alt} Rule. Run{text,bold,italic,href}, text in logical order.

let pdf = pdfcraft_epub::book_to_pdf(&book, &PdfOptions::default())?;
// PdfOptions { page, margin, body_size, complex_font: Option<Vec<u8>>,
//              complex_font_family, cover_page }
// PdfOutput { bytes, pages, skipped_images }

let epub = pdfcraft_epub::book_to_epub(&book, &WriteOptions::default())?;
let epub = pdfcraft_epub::pages_to_epub(&export_pages, &options)?; // PDF -> EPUB
let book = pdfcraft_epub::pages_to_book(&export_pages, &options);

let pages = pdfcraft_epub::to_export_pages(&book);   // -> pdfcraft_export writers
pdfcraft_export::docx_with_language(&pages, title, lang);  // Word
pdfcraft_export::pptx(&pages, title);                      // PowerPoint
pdfcraft_export::html_with_language(&pages, title, lang);  // HTML
pdfcraft_export::rtf_with_title(&pages, title);            // RTF
pdfcraft_export::markdown(&pages);
let text = pdfcraft_epub::plain_text(&book);               // Text
// Image export: book.images / book.cover_image() carry the encoded bytes.
```

## Behaviour

- Parse: container → OPF (metadata, manifest, spine, `page-progression-direction`),
  EPUB 3 nav or NCX table of contents, cover via `cover-image` property, EPUB 2
  `<meta name="cover">` or guide. XHTML chapters become structured blocks; `dir`/`lang`
  honoured, named HTML entities decoded, non-well-formed chapters fall back to text
  extraction. Encrypted content documents are refused (`EpubError::Encrypted`); font
  obfuscation alone does not refuse the book. Archive reads are budgeted
  (20 000 entries, 512 MiB expanded, per-entry caps).
- EPUB → PDF: A4 flow layout, headings/lists/quotes/images, cover page, chapter outline,
  `/Lang` and R2L viewer direction for RTL books. Arabic/complex lines are shaped with a
  real face (`PdfOptions::complex_font`, else the build's bundled Arabic face) — joined
  glyphs in visual order, `/ActualText` in logical order so copy/extract stays correct.
  Without any complex-script face the conversion refuses with `EpubError::NoFont` instead
  of drawing boxes; the UI should pass a system Arabic font's bytes. Latin uses Helvetica,
  or the bundled Inter face beyond WinAnsi.
- PDF → EPUB: takes the engine's extracted `pdfcraft_export::Page`s, headings by relative
  size, a chapter per top-level heading, images interleaved by position, RTL from the
  language or the text. Output is EPUB 3: stored `mimetype` first, container, OPF, nav
  and NCX, `page-progression-direction="rtl"` and `dir="rtl"` for RTL books.

## Limits

CSS is not applied (structure comes from XHTML elements). No scripts, MathML,
fixed-layout positioning, media overlays, or DRM. SVG/WebP images are carried in the
book and in EPUB output but cannot be drawn into the PDF yet (reported in
`PdfOutput::skipped_images`). Bold/italic Arabic uses the one supplied face. Tables
flatten to `cell | cell` paragraphs. Internal chapter links are not rewritten on EPUB
write (external links are kept).
