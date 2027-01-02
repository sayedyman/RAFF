//! Raff EPUB reader: chapter list, styled blocks, saved position, Convert menu.
//!
//! The book is parsed once by `pdfcraft-epub`; this module only draws it and
//! wires the exports. Position (chapter + scroll) and font size persist per
//! book in `library.json` through `BookMeta`.

use std::collections::HashMap;
use std::sync::Arc;

use craft::host::{PickRequest, WriteIntent};
use pdfcraft_epub::{Block, EpubBook, Run};

use crate::PdfCraftApp;

/// What the reader's Convert menu can make from the open book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpubConvert {
    Pdf,
    Word,
    Spreadsheet,
    Presentation,
    Image,
    AllImages,
    Html,
    Rtf,
    Text,
}

impl EpubConvert {
    pub const ALL: [(EpubConvert, &'static str); 9] = [
        (EpubConvert::Pdf, "Export to PDF"),
        (EpubConvert::Word, "Export to Word"),
        (EpubConvert::Spreadsheet, "Export to Spreadsheet"),
        (EpubConvert::Presentation, "Export to Presentation"),
        (EpubConvert::Image, "Export to Image"),
        (EpubConvert::AllImages, "Export embedded images"),
        (EpubConvert::Html, "Export to HTML"),
        (EpubConvert::Rtf, "Export to RTF"),
        (EpubConvert::Text, "Export to Text"),
    ];

    fn extension(self) -> &'static str {
        match self {
            EpubConvert::Pdf => "pdf",
            EpubConvert::Word => "docx",
            EpubConvert::Spreadsheet => "xlsx",
            EpubConvert::Presentation => "pptx",
            EpubConvert::Image | EpubConvert::AllImages => "png",
            EpubConvert::Html => "html",
            EpubConvert::Rtf => "rtf",
            EpubConvert::Text => "txt",
        }
    }

    /// One file saved through a save dialog, or many into a chosen folder.
    fn many(self) -> bool {
        matches!(self, EpubConvert::Image | EpubConvert::AllImages)
    }
}

/// The open EPUB and where the reader stands in it.
pub struct EpubReader {
    pub path: String,
    pub book: EpubBook,
    /// Index into the linear chapters (reading order).
    pub chapter: usize,
    pub scroll: f32,
    pending_scroll: Option<f32>,
    pub font_size: f32,
    show_toc: bool,
    textures: HashMap<usize, Option<egui::TextureHandle>>,
    saved: (usize, f32),
    /// "epub" / "cbz" / "mobi" / "txt": labels and honest limits follow it.
    pub format: String,
    panel: ReaderPanel,
    dict_input: String,
    search_input: String,
    search_hits: Vec<(usize, String)>,
    voice: String,
    rate: f32,
    engines: Option<Vec<crate::home::local::SpeechEngine>>,
}

/// Which local-reading panel stands under the reader header.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReaderPanel {
    None,
    Dictionary,
    Listen,
    Search,
}

impl EpubReader {
    fn linear(&self) -> Vec<usize> {
        let linear: Vec<usize> = self.book.chapters.iter().enumerate().filter(|(_, c)| c.linear).map(|(i, _)| i).collect();
        if linear.is_empty() { (0..self.book.chapters.len()).collect() } else { linear }
    }

    fn chapter_count(&self) -> usize {
        self.linear().len().max(1)
    }

    /// Open one local-reading panel by name (automation/screenshots).
    pub fn open_panel(&mut self, name: &str) {
        self.panel = match name {
            "dictionary" => ReaderPanel::Dictionary,
            "listen" => ReaderPanel::Listen,
            "search" => ReaderPanel::Search,
            _ => ReaderPanel::None,
        };
        if self.panel == ReaderPanel::Listen && self.engines.is_none() {
            self.engines = Some(crate::home::local::speech_engines());
        }
    }

    fn go(&mut self, chapter: usize) {
        self.chapter = chapter.min(self.chapter_count() - 1);
        self.scroll = 0.0;
        self.pending_scroll = Some(0.0);
    }
}

/// Decode encoded image bytes to RGBA, downscaled to `max_w` wide (box average
/// would be nicer; nearest keeps covers crisp enough at card size).
pub(crate) fn decode_rgba(bytes: &[u8], max_w: usize) -> Option<(usize, usize, Vec<u8>)> {
    let opts = craft_image_codecs::DecodeOptions {
        keep_orientation: false,
        limits: craft_image_codecs::Limits { max_width: 8192, max_height: 8192, max_pixels: 32 << 20, max_alloc: 128 << 20 },
    };
    let img = craft_image_codecs::decode_with(bytes, &opts).ok()?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let rgba = img.to_rgba8();
    if rgba.len() != w * h * 4 {
        return None;
    }
    if w <= max_w {
        return Some((w, h, rgba));
    }
    let nw = max_w;
    let nh = ((h * max_w) / w).max(1);
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        let sy = y * h / nh;
        for x in 0..nw {
            let sx = x * w / nw;
            let (s, d) = ((sy * w + sx) * 4, (y * nw + x) * 4);
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    Some((nw, nh, out))
}

/// A system Arabic face's bytes for EPUB-to-PDF shaping, when one is installed.
fn system_arabic_font() -> Option<Vec<u8>> {
    const CANDIDATES: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/amiri/Amiri-Regular.ttf",
        "/usr/share/fonts/TTF/Amiri-Regular.ttf",
        "/usr/share/fonts/truetype/cairo/Cairo-Regular.ttf",
        "/usr/share/fonts/noto/NotoNaskhArabic-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansArabic-Regular.ttf",
    ];
    for path in CANDIDATES {
        if let Ok(bytes) = std::fs::read(path) {
            return Some(bytes);
        }
    }
    // Any other installed Arabic face under the usual font roots.
    for root in ["/usr/share/fonts", "/usr/local/share/fonts"] {
        let mut stack = vec![std::path::PathBuf::from(root)];
        let mut seen = 0usize;
        while let Some(dir) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&dir) else { continue };
            for entry in read.flatten() {
                seen += 1;
                if seen > 20_000 {
                    break;
                }
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if name.contains("arab") && name.contains("regular") && (name.ends_with(".ttf") || name.ends_with(".otf")) {
                        if let Ok(bytes) = std::fs::read(&path) {
                            return Some(bytes);
                        }
                    }
                }
            }
        }
    }
    None
}

/// Build the file(s) one Convert choice makes from `book`. Pure apart from the
/// system-font lookup, so tests can drive every format.
pub fn convert_files(book: &EpubBook, kind: EpubConvert, stem: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let title = if book.metadata.title.trim().is_empty() { stem } else { book.metadata.title.trim() };
    let lang = book.metadata.language.as_deref();
    let one = |bytes: Vec<u8>| Ok(vec![(format!("{stem}.{}", kind.extension()), bytes)]);
    match kind {
        EpubConvert::Pdf => {
            let opts = pdfcraft_epub::PdfOptions { complex_font: system_arabic_font(), ..Default::default() };
            let out = pdfcraft_epub::book_to_pdf(book, &opts).map_err(|e| e.to_string())?;
            one(out.bytes)
        }
        EpubConvert::Word => one(pdfcraft_export::docx_with_language(&pdfcraft_epub::to_export_pages(book), title, lang)),
        EpubConvert::Spreadsheet => one(pdfcraft_export::xlsx(&pdfcraft_epub::to_export_pages(book), title)),
        EpubConvert::Presentation => one(pdfcraft_export::pptx(&pdfcraft_epub::to_export_pages(book), title)),
        EpubConvert::Html => one(pdfcraft_export::html_with_language(&pdfcraft_epub::to_export_pages(book), title, lang).into_bytes()),
        EpubConvert::Rtf => one(pdfcraft_export::rtf_with_title(&pdfcraft_epub::to_export_pages(book), title).into_bytes()),
        EpubConvert::Text => one(pdfcraft_epub::plain_text(book).into_bytes()),
        EpubConvert::AllImages => {
            if book.images.is_empty() {
                return Err(crate::i18n::t("This book has no images to export").to_string());
            }
            Ok(book
                .images
                .iter()
                .enumerate()
                .map(|(i, img)| {
                    let ext = image_extension(&img.href, &img.media_type);
                    (format!("{stem}-image-{:03}.{ext}", i + 1), img.bytes.to_vec())
                })
                .collect())
        }
        EpubConvert::Image => {
            // Pages as images: typeset to PDF, then render each page to PNG.
            let opts = pdfcraft_epub::PdfOptions { complex_font: system_arabic_font(), ..Default::default() };
            let out = pdfcraft_epub::book_to_pdf(book, &opts).map_err(|e| e.to_string())?;
            let bytes = Arc::new(out.bytes);
            let info = pdfcraft_render::inspect(bytes.clone(), None).map_err(|e| e.to_string())?;
            let mut renderer = pdfcraft_render::PageRenderer::new(bytes, pdfcraft_render::RenderConfig::default().on_screen());
            let mut files = Vec::new();
            for (i, page) in info.pages.iter().enumerate() {
                let scale = if page.width > 0.0 { 1240.0 / page.width } else { 2.0 };
                let rendered = renderer.render(pdfcraft_render::RenderRequest { page: i, scale, preview: false, ..Default::default() });
                if rendered.width == 0 || rendered.height == 0 {
                    continue;
                }
                let img = craft_image_codecs::Image::from_u8(
                    rendered.width,
                    rendered.height,
                    craft_image_codecs::ChannelLayout::Rgba,
                    rendered.rgba.to_vec(),
                )
                .map_err(|e| e.to_string())?;
                let png = craft_image_codecs::encode(&img, craft_image_codecs::Format::Png, &craft_image_codecs::EncodeOptions::default())
                    .map_err(|e| e.to_string())?;
                files.push((format!("{stem}_page_{}.png", i + 1), png));
            }
            if files.is_empty() {
                return Err(crate::i18n::t("No pages could be drawn as images").to_string());
            }
            Ok(files)
        }
    }
}

fn image_extension(href: &str, media_type: &str) -> &'static str {
    let lower = href.to_lowercase();
    for ext in ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "tif", "tiff", "avif"] {
        if lower.ends_with(&format!(".{ext}")) {
            return if ext == "jpeg" { "jpg" } else { ext };
        }
    }
    match media_type {
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => "jpg",
    }
}

fn stem_of(path: &str, title: &str) -> String {
    let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let raw = if stem.trim().is_empty() { title } else { &stem };
    let clean: String = raw.chars().map(|c| if c.is_alphanumeric() || " -_.,()".contains(c) { c } else { '_' }).collect();
    let clean = clean.trim().trim_matches('.').to_string();
    if clean.is_empty() { "book".to_string() } else { clean }
}

impl PdfCraftApp {
    /// Open an EPUB file in the reader (library card, Open dialog, path argument).
    pub fn open_epub_path(&mut self, path: &str) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        self.open_epub_bytes(path, &bytes)
    }

    /// Open EPUB `bytes` (named by `path`, a real path or just a file name).
    pub fn open_epub_bytes(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let ext = std::path::Path::new(path)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_else(|| "epub".to_string());
        let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let book = pdfcraft_epub::parse_book(bytes, &ext, &stem).map_err(|e| e.to_string())?;
        let (chapter, scroll, font_size) = {
            let mut lib = self.library.borrow_mut();
            lib.load();
            let meta = lib.meta.entry(path.to_string()).or_default();
            meta.epub_last_opened = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let saved = (meta.epub_chapter, meta.epub_scroll, if meta.epub_font_size > 0.0 { meta.epub_font_size } else { 18.0 });
            lib.save();
            saved
        };
        let mut reader = EpubReader {
            path: path.to_string(),
            book,
            chapter: 0,
            scroll,
            pending_scroll: Some(scroll),
            font_size: font_size.clamp(13.0, 30.0),
            show_toc: true,
            textures: HashMap::new(),
            saved: (chapter, scroll),
            format: ext,
            panel: ReaderPanel::None,
            dict_input: String::new(),
            search_input: String::new(),
            search_hits: Vec::new(),
            voice: String::new(),
            rate: 1.0,
            engines: None,
        };
        reader.chapter = chapter.min(reader.chapter_count() - 1);
        reader.saved = (reader.chapter, scroll);
        self.epub_reader = Some(reader);
        self.active = None;
        self.library.borrow_mut().show_settings = false;
        self.library.borrow_mut().tool_detail = None;
        Ok(())
    }

    /// Save the reader's position into the library file.
    fn save_epub_position(&mut self, reader: &EpubReader) {
        let mut lib = self.library.borrow_mut();
        let meta = lib.meta.entry(reader.path.clone()).or_default();
        meta.epub_chapter = reader.chapter;
        meta.epub_scroll = reader.scroll;
        meta.epub_font_size = reader.font_size;
        lib.save();
    }

    /// Run one Convert choice for the open EPUB: build, then save dialog / folder.
    fn epub_convert(&mut self, kind: EpubConvert) {
        let Some(reader) = &self.epub_reader else { return };
        let stem = stem_of(&reader.path, &reader.book.metadata.title);
        let book = reader.book.clone();
        let dir = std::path::Path::new(&reader.path).parent().map(|p| p.to_path_buf());
        let files = match convert_files(&book, kind, &stem) {
            Ok(files) => files,
            Err(e) => {
                self.notify_fmt("Couldn't convert: {e}", &[("e", &e)]);
                return;
            }
        };
        if kind.many() {
            let named: Vec<(String, Arc<Vec<u8>>)> = files.into_iter().map(|(n, b)| (n, Arc::new(b))).collect();
            self.write_files(&named, crate::i18n::t("Choose a folder for the exported files"));
            return;
        }
        let Some((name, bytes)) = files.into_iter().next() else { return };
        let ext = kind.extension();
        let mut request = PickRequest::save("export.epub-book").title(crate::i18n::t("Export")).filter(ext.to_uppercase(), &[ext]).file_name(name);
        if let Some(dir) = dir.filter(|d| d.is_dir()) {
            request = request.directory(dir);
        }
        self.pick_file(request, None, move |app, _, picked| {
            let Some(path) = picked.first_path() else { return };
            match app.host.files().write(&path, &bytes, WriteIntent::SaveAs) {
                Ok(_) => app.notify_fmt("Exported to {path}", &[("path", &path.display().to_string())]),
                Err(e) => app.notify_fmt("Couldn't write {name}: {e}", &[("name", &path.display().to_string()), ("e", &e.to_string())]),
            }
        });
    }

    /// PDF Convert ▸ Export to EPUB: the active PDF's extracted pages as an EPUB 3.
    pub fn export_pdf_to_epub(&mut self, ctx: &egui::Context) {
        let Some((_, id)) = self.active_ids() else { return };
        if !self.commit_typing_in(ctx, id) || !self.may_copy(id) {
            return;
        }
        let Some(doc) = self.session.get(id) else { return };
        let stem = doc.name.trim_end_matches(".pdf").trim_end_matches(".PDF").to_string();
        let title = doc.info.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| stem.clone());
        let language = doc.initial_view().language;
        let doc_path = doc.path.as_deref().map(std::path::PathBuf::from);
        let pages = doc.export_pages();
        let opts = pdfcraft_epub::WriteOptions { title, creators: Vec::new(), language, identifier: None, modified: None };
        let bytes = match pdfcraft_epub::pages_to_epub(&pages, &opts) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.notify_fmt("Couldn't convert: {e}", &[("e", &e.to_string())]);
                return;
            }
        };
        let fallback = self.host.files().last_folder("export.office");
        let mut request = PickRequest::save("export.office").title(crate::i18n::t("Export")).filter("EPUB", &["epub"]).file_name(format!("{stem}.epub"));
        if let Some(folder) = crate::export_ui::export_start_folder(doc_path.as_deref(), &self.export_folders, fallback.as_deref()) {
            request = request.directory(folder);
        }
        self.pick_file(request, None, move |app, _, picked| {
            let Some(path) = picked.first_path() else { return };
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                app.remember_export_folder_of(id, doc_path, dir.to_path_buf());
            }
            match app.host.files().write(&path, &bytes, WriteIntent::SaveAs) {
                Ok(_) => app.notify_fmt("Exported to {path}", &[("path", &path.display().to_string())]),
                Err(e) => app.notify_fmt("Couldn't write {name}: {e}", &[("name", &path.display().to_string()), ("e", &e.to_string())]),
            }
        });
    }
}

/// Raff palette for the reader (same tokens as the library home).
struct Pal {
    dark: bool,
}
impl Pal {
    fn pick(&self, dark: (u8, u8, u8), light: (u8, u8, u8)) -> egui::Color32 {
        let c = if self.dark { dark } else { light };
        egui::Color32::from_rgb(c.0, c.1, c.2)
    }
    fn bg(&self) -> egui::Color32 { self.pick((0x0D, 0x0D, 0x0D), (0xF4, 0xF2, 0xEC)) }
    fn surface(&self) -> egui::Color32 { self.pick((0x10, 0x10, 0x10), (0xEE, 0xEC, 0xE5)) }
    fn card(&self) -> egui::Color32 { self.pick((0x17, 0x17, 0x17), (0xFF, 0xFE, 0xFA)) }
    fn chip(&self) -> egui::Color32 { self.pick((0x1E, 0x1E, 0x1E), (0xFF, 0xFF, 0xFF)) }
    fn border(&self) -> egui::Color32 { self.pick((0x29, 0x29, 0x29), (0xDE, 0xDC, 0xD3)) }
    fn text(&self) -> egui::Color32 { self.pick((0xF0, 0xEE, 0xE8), (0x25, 0x27, 0x20)) }
    fn muted(&self) -> egui::Color32 { self.pick((0xA0, 0x9F, 0x98), (0x77, 0x77, 0x6F)) }
    fn accent(&self) -> egui::Color32 { self.pick((0x87, 0x96, 0x6A), (0x65, 0x73, 0x4F)) }
    fn accent_text(&self) -> egui::Color32 { self.pick((0x0D, 0x0D, 0x0D), (0xFF, 0xFF, 0xFF)) }
}

fn rich(s: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(s.into()).size(size).color(color)
}

fn runs_job(runs: &[Run], size: f32, color: egui::Color32, pal: &Pal) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for run in runs {
        let mut format = egui::TextFormat {
            font_id: egui::FontId::proportional(size),
            color: if run.href.is_some() { pal.accent() } else { color },
            ..Default::default()
        };
        if run.italic {
            format.italics = true;
        }
        // egui has no bold face switch in TextFormat; strong colour + underline
        // for links carries the emphasis the XHTML asked for.
        if run.bold {
            format.color = pal.text();
        }
        if run.href.is_some() {
            format.underline = egui::Stroke::new(1.0, pal.accent());
        }
        job.append(&run.text, 0.0, format);
    }
    job
}

/// Draw the EPUB reader in place of Home.
pub fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let Some(mut reader) = app.epub_reader.take() else { return };
    let dark = match app.theme_preference {
        craft::theme::ModeChoice::Light => false,
        craft::theme::ModeChoice::Dark => true,
        _ => craft::ui::runtime::env::system_appearance(ui.ctx()).appearance.mode != Some(craft::theme::Mode::Light),
    };
    let pal = Pal { dark };
    let ui_rtl = crate::i18n::current().rtl();
    let full = ui.available_rect_before_wrap();
    ui.painter().rect_filled(full, 0.0, pal.bg());

    let mut back = false;
    let mut convert: Option<EpubConvert> = None;
    let mut dict_word: Option<String> = None;
    let mut speak_chapter = false;
    let mut stop_speaking = false;
    let is_comic = reader.format == "cbz";
    let unit = if is_comic { crate::i18n::t("Page") } else { crate::i18n::t("Chapter") };
    let linear = reader.linear();
    let count = linear.len().max(1);
    let chapter_idx = linear.get(reader.chapter).copied().unwrap_or(0);
    let chapter_title = reader
        .book
        .chapters
        .get(chapter_idx)
        .and_then(|c| c.title.clone())
        .unwrap_or_else(|| format!("{} {}", crate::i18n::t("Chapter"), reader.chapter + 1));

    // Header bar.
    let header = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), 72.0));
    ui.painter().rect_filled(header, 0.0, pal.surface());
    ui.painter().hline(header.x_range(), header.bottom(), egui::Stroke::new(1.0, pal.border()));
    let mut head = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header.shrink2(egui::vec2(20.0, 8.0)))
            .layout(if ui_rtl { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) })
            .id_salt("epub-header"),
    );
    head.spacing_mut().item_spacing.x = 10.0;
    let btn = |ui: &mut egui::Ui, label: &str| {
        ui.add(
            egui::Button::new(rich(label.to_string(), 14.0, pal.text()))
                .fill(pal.card())
                .stroke(egui::Stroke::new(1.0, pal.border()))
                .corner_radius(9.0)
                .min_size(egui::vec2(0.0, 40.0)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
    };
    let back_label = if ui_rtl { crate::i18n::t("Back to Library").to_string() } else { format!("‹ {}", crate::i18n::t("Back to Library")) };
    if btn(&mut head, &back_label).clicked() {
        back = true;
    }
    if btn(&mut head, crate::i18n::t("Contents")).clicked() {
        reader.show_toc = !reader.show_toc;
    }
    for (panel, label) in [
        (ReaderPanel::Dictionary, crate::i18n::t("Dictionary")),
        (ReaderPanel::Listen, crate::i18n::t("Listen")),
        (ReaderPanel::Search, crate::i18n::t("Search in book")),
    ] {
        if btn(&mut head, label).clicked() {
            reader.panel = if reader.panel == panel { ReaderPanel::None } else { panel };
            if reader.panel == ReaderPanel::Listen && reader.engines.is_none() {
                reader.engines = Some(crate::home::local::speech_engines());
            }
        }
    }
    let title_w = (full.width() * 0.30).clamp(160.0, 420.0);
    head.allocate_ui_with_layout(
        egui::vec2(title_w, 48.0),
        egui::Layout::top_down(if ui_rtl { egui::Align::Max } else { egui::Align::Min }),
        |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.set_max_width(title_w);
            ui.add(egui::Label::new(rich(reader.book.metadata.title.clone(), 15.0, pal.text()).strong()).truncate());
            if let Some(author) = reader.book.metadata.creators.first() {
                ui.add(egui::Label::new(rich(author.clone(), 12.0, pal.muted())).truncate());
            }
        },
    );
    // Trailing controls: font size + Convert.
    let trailing = if ui_rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    head.with_layout(trailing, |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.scope(|ui| {
            let v = &mut ui.style_mut().visuals.widgets;
            v.inactive.weak_bg_fill = pal.accent();
            v.inactive.bg_fill = pal.accent();
            v.hovered.weak_bg_fill = pal.accent();
            v.hovered.bg_fill = pal.accent();
            v.active.weak_bg_fill = pal.accent();
            v.active.bg_fill = pal.accent();
            ui.menu_button(rich(crate::i18n::t("Convert").to_string(), 14.0, pal.accent_text()).strong(), |ui| {
            for (kind, label) in EpubConvert::ALL {
                if ui.button(crate::i18n::t(label)).clicked() {
                    convert = Some(kind);
                    ui.close();
                }
            }
            });
        });
        if btn(ui, "A+").clicked() {
            reader.font_size = (reader.font_size + 1.0).min(30.0);
        }
        if btn(ui, "A-").clicked() {
            reader.font_size = (reader.font_size - 1.0).max(13.0);
        }
        ui.label(rich(format!("{} {} {} {}", unit, reader.chapter + 1, crate::i18n::t("of"), count), 13.0, pal.muted()));
    });

    // Local-reading panel under the header: dictionary, listen, search.
    let panel_h = if reader.panel == ReaderPanel::None { 0.0 } else { 76.0 };
    if panel_h > 0.0 {
        let panel_rect = egui::Rect::from_min_size(egui::pos2(full.left(), header.bottom()), egui::vec2(full.width(), panel_h));
        ui.painter().rect_filled(panel_rect, 0.0, pal.card());
        ui.painter().hline(panel_rect.x_range(), panel_rect.bottom(), egui::Stroke::new(1.0, pal.border()));
        let mut panel = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(panel_rect.shrink2(egui::vec2(24.0, 10.0)))
                .layout(if ui_rtl { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) })
                .id_salt("reader-local-panel"),
        );
        panel.spacing_mut().item_spacing.x = 12.0;
        match reader.panel {
            ReaderPanel::Dictionary => {
                panel.label(rich(crate::i18n::t("Tap a word in the chapter, or type one:").to_string(), 14.0, pal.text()));
                panel.add(egui::TextEdit::singleline(&mut reader.dict_input).desired_width(220.0).hint_text(crate::i18n::t("Word")));
                if btn(&mut panel, crate::i18n::t("Look up")).clicked() && !reader.dict_input.trim().is_empty() {
                    dict_word = Some(reader.dict_input.clone());
                }
                panel.label(rich(
                    format!("{} {}", crate::home::local::dictionary_size(), crate::i18n::t("words, offline")),
                    12.0,
                    pal.muted(),
                ));
            }
            ReaderPanel::Listen => {
                if is_comic {
                    panel.label(rich(crate::i18n::t("This comic is pictures only, so there is no text to read aloud.").to_string(), 14.0, pal.muted()));
                } else if reader.engines.as_ref().is_none_or(|e| e.is_empty()) {
                    panel.label(rich(
                        crate::i18n::t("No system voice found. Install speech-dispatcher or espeak-ng to hear books read aloud.").to_string(),
                        14.0,
                        pal.muted(),
                    ));
                } else {
                    let engines = reader.engines.clone().unwrap_or_default();
                    let engine = &engines[0];
                    panel.label(rich(format!("{}: {}", crate::i18n::t("Voice"), engine.program), 13.0, pal.muted()));
                    if !engine.voices.is_empty() {
                        egui::ComboBox::from_id_salt("reader-voice")
                            .selected_text(if reader.voice.is_empty() { crate::i18n::t("Default voice").to_string() } else { reader.voice.clone() })
                            .width(180.0)
                            .show_ui(&mut panel, |ui| {
                                ui.selectable_value(&mut reader.voice, String::new(), crate::i18n::t("Default voice"));
                                for voice in engine.voices.iter().take(80) {
                                    ui.selectable_value(&mut reader.voice, voice.clone(), voice);
                                }
                            });
                    }
                    panel.label(rich(crate::i18n::t("Speed").to_string(), 13.0, pal.muted()));
                    if btn(&mut panel, "−").clicked() {
                        reader.rate = (reader.rate - 0.25).max(0.5);
                    }
                    panel.label(rich(format!("{:.2}×", reader.rate), 13.0, pal.text()));
                    if btn(&mut panel, "+").clicked() {
                        reader.rate = (reader.rate + 0.25).min(2.0);
                    }
                    if app.speaker.as_mut().is_some_and(|sp| sp.talking()) {
                        if btn(&mut panel, crate::i18n::t("Stop")).clicked() {
                            stop_speaking = true;
                        }
                    } else if btn(&mut panel, crate::i18n::t("Listen to this chapter")).clicked() {
                        speak_chapter = true;
                    }
                }
            }
            ReaderPanel::Search => {
                panel.add(egui::TextEdit::singleline(&mut reader.search_input).desired_width(280.0).hint_text(crate::i18n::t("Search in book")));
                if btn(&mut panel, crate::i18n::t("Search")).clicked() {
                    let needle = crate::home::library_ui::fold(reader.search_input.trim());
                    reader.search_hits.clear();
                    if needle.chars().count() >= 2 {
                        for (no, &ci) in linear.iter().enumerate() {
                            let text = reader.book.chapters[ci].blocks.iter().map(|b| b.text()).collect::<Vec<_>>().join("\n");
                            if let Some(snippet) = crate::home::library_ui::snippet_around(&text, &needle) {
                                reader.search_hits.push((no, snippet));
                            }
                        }
                    }
                }
                panel.label(rich(
                    format!("{} {}", reader.search_hits.len(), crate::i18n::t("chapters with matches")),
                    13.0,
                    pal.muted(),
                ));
                for (no, _) in reader.search_hits.clone().into_iter().take(12) {
                    if btn(&mut panel, &format!("{} {}", unit, no + 1)).clicked() {
                        reader.go(no);
                    }
                }
            }
            ReaderPanel::None => {}
        }
    }

    // Body: optional contents column + reading column.
    let body = egui::Rect::from_min_max(egui::pos2(full.left(), header.bottom() + panel_h), full.max);
    let toc_w = if reader.show_toc && body.width() > 760.0 { 280.0 } else { 0.0 };
    let (toc_rect, read_rect) = if ui_rtl {
        (
            egui::Rect::from_min_size(egui::pos2(body.right() - toc_w, body.top()), egui::vec2(toc_w, body.height())),
            egui::Rect::from_min_max(body.min, egui::pos2(body.right() - toc_w, body.bottom())),
        )
    } else {
        (
            egui::Rect::from_min_size(body.min, egui::vec2(toc_w, body.height())),
            egui::Rect::from_min_max(egui::pos2(body.left() + toc_w, body.top()), body.max),
        )
    };
    if toc_w > 0.0 {
        ui.painter().rect_filled(toc_rect, 0.0, pal.surface());
        ui.painter().vline(if ui_rtl { toc_rect.left() } else { toc_rect.right() }, toc_rect.y_range(), egui::Stroke::new(1.0, pal.border()));
        let mut toc = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(toc_rect.shrink2(egui::vec2(16.0, 16.0)))
                .layout(egui::Layout::top_down(if ui_rtl { egui::Align::Max } else { egui::Align::Min }))
                .id_salt("epub-toc"),
        );
        toc.label(rich(crate::i18n::t("Contents").to_string(), 15.0, pal.text()).strong());
        toc.add_space(10.0);
        let entries = toc_entries(&reader);
        egui::ScrollArea::vertical().id_salt("epub-toc-scroll").auto_shrink([false, false]).show(&mut toc, |ui| {
            for (depth, title, target) in entries {
                let selected = target == Some(reader.chapter);
                let label = format!("{}{}", "    ".repeat(depth.min(4)), title);
                let resp = ui.add_sized(
                    [ui.available_width(), 34.0],
                    egui::Button::new(rich(label, 13.5, if selected { pal.accent_text() } else { pal.text() }))
                        .fill(if selected { pal.accent() } else { egui::Color32::TRANSPARENT })
                        .corner_radius(8.0),
                );
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    if let Some(target) = target {
                        reader.go(target);
                    }
                }
                ui.add_space(2.0);
            }
        });
    }

    // Reading column, centred measure.
    let measure = read_rect.width().min(780.0);
    let column = egui::Rect::from_min_size(
        egui::pos2(read_rect.center().x - measure / 2.0, read_rect.top()),
        egui::vec2(measure, read_rect.height() - 64.0),
    );
    let mut read = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(column.shrink2(egui::vec2(44.0, 0.0)))
            .layout(egui::Layout::top_down(egui::Align::Min))
            .id_salt("epub-read"),
    );
    let mut area = egui::ScrollArea::vertical()
        .id_salt(("epub-scroll", reader.path.clone(), reader.chapter))
        .auto_shrink([false, false]);
    if let Some(offset) = reader.pending_scroll.take() {
        area = area.vertical_scroll_offset(offset);
    }
    let size = reader.font_size;
    let blocks: Vec<Block> = reader.book.chapters.get(chapter_idx).map(|c| c.blocks.clone()).unwrap_or_default();
    let book_rtl = reader.book.metadata.rtl;
    let dict_mode = reader.panel == ReaderPanel::Dictionary;
    let mut tapped: Option<String> = None;
    let output = area.show(&mut read, |ui| {
        ui.add_space(26.0);
        ui.with_layout(egui::Layout::top_down(if book_rtl { egui::Align::Max } else { egui::Align::Min }), |ui| {
            ui.label(rich(chapter_title.clone(), 13.0, pal.accent()).strong());
        });
        ui.add_space(14.0);
        for block in &blocks {
            if dict_mode && !block.text().trim().is_empty() {
                // Tap-a-word: each word is its own target while the dictionary
                // panel is open; normal reading keeps the typeset paragraph.
                let rtl_block = block.is_rtl() || book_rtl;
                ui.with_layout(
                    egui::Layout::top_down(if rtl_block { egui::Align::Max } else { egui::Align::Min }),
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(4.0, 6.0);
                            for word in block.text().split_whitespace() {
                                let resp = ui
                                    .add(
                                        egui::Button::new(rich(word.to_string(), size, pal.text()))
                                            .fill(pal.chip())
                                            .corner_radius(6.0),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                if resp.clicked() {
                                    tapped = Some(word.to_string());
                                }
                            }
                        });
                    },
                );
            } else {
                draw_block(ui, &mut reader, block, size, &pal, book_rtl);
            }
            ui.add_space(size * 0.55);
        }
        ui.add_space(40.0);
    });
    reader.scroll = output.state.offset().y;

    // Footer: previous / next chapter.
    let footer = egui::Rect::from_min_size(egui::pos2(read_rect.left(), full.bottom() - 64.0), egui::vec2(read_rect.width(), 64.0));
    ui.painter().rect_filled(footer, 0.0, pal.surface());
    ui.painter().hline(footer.x_range(), footer.top(), egui::Stroke::new(1.0, pal.border()));
    let mut foot = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(footer.shrink2(egui::vec2(24.0, 12.0)))
            .layout(if ui_rtl { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) })
            .id_salt("epub-footer"),
    );
    foot.spacing_mut().item_spacing.x = 12.0;
    let prev_text = if is_comic { crate::i18n::t("Previous page") } else { crate::i18n::t("Previous chapter") };
    let next_text = if is_comic { crate::i18n::t("Next page") } else { crate::i18n::t("Next chapter") };
    let prev_label = if ui_rtl { prev_text.to_string() } else { format!("‹ {prev_text}") };
    let next_label = if ui_rtl { next_text.to_string() } else { format!("{next_text} ›") };
    if foot
        .add_enabled(reader.chapter > 0, egui::Button::new(rich(prev_label, 14.0, pal.text())).fill(pal.card()).stroke(egui::Stroke::new(1.0, pal.border())).corner_radius(9.0).min_size(egui::vec2(0.0, 40.0)))
        .clicked()
    {
        let target = reader.chapter - 1;
        reader.go(target);
    }
    foot.label(rich(chapter_title, 13.0, pal.muted()));
    let trailing = if ui_rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    foot.with_layout(trailing, |ui| {
        if ui
            .add_enabled(reader.chapter + 1 < count, egui::Button::new(rich(next_label, 14.0, pal.accent_text()).strong()).fill(pal.accent()).corner_radius(9.0).min_size(egui::vec2(0.0, 40.0)))
            .clicked()
        {
            let target = reader.chapter + 1;
            reader.go(target);
        }
    });

    if let Some(word) = tapped.or(dict_word) {
        app.show_dictionary(&word);
    }
    if stop_speaking {
        app.stop_speaking();
    }
    if speak_chapter {
        let text = blocks.iter().map(|b| b.text()).filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join("\n");
        let engines = reader.engines.clone().unwrap_or_default();
        if let Some(engine) = engines.first() {
            let arabic = reader.book.metadata.rtl || pdfcraft_epub::text_is_rtl(&text);
            match crate::home::local::Speaker::speak(engine, &text, arabic, Some(&reader.voice), reader.rate) {
                Ok(speaker) => app.speaker = Some(speaker),
                Err(e) => app.notify_fmt("Couldn't start reading aloud: {e}", &[("e", &e)]),
            }
        }
    }

    // Persist position when it moved enough, and always on the way out.
    if back || reader.saved.0 != reader.chapter || (reader.saved.1 - reader.scroll).abs() > 60.0 {
        app.save_epub_position(&reader);
        reader.saved = (reader.chapter, reader.scroll);
    }
    if !back {
        app.epub_reader = Some(reader);
    }
    if let Some(kind) = convert {
        app.epub_convert(kind);
    }
}

/// Contents rows: (depth, title, linear chapter index). TOC when the book has
/// one, else the chapter list.
fn toc_entries(reader: &EpubReader) -> Vec<(usize, String, Option<usize>)> {
    let linear = reader.linear();
    let target_of = |href: &str| -> Option<usize> {
        let path = href.split('#').next().unwrap_or(href);
        linear.iter().position(|&ci| reader.book.chapters[ci].href == path || reader.book.chapters[ci].href.ends_with(path))
    };
    fn walk(entries: &[pdfcraft_epub::TocEntry], depth: usize, out: &mut Vec<(usize, String, String)>) {
        for entry in entries {
            out.push((depth, entry.title.clone(), entry.href.clone()));
            walk(&entry.children, depth + 1, out);
        }
    }
    if !reader.book.toc.is_empty() {
        let mut flat = Vec::new();
        walk(&reader.book.toc, 0, &mut flat);
        return flat.into_iter().map(|(d, t, h)| (d, t, target_of(&h))).collect();
    }
    linear
        .iter()
        .enumerate()
        .map(|(i, &ci)| {
            let title = reader.book.chapters[ci]
                .title
                .clone()
                .unwrap_or_else(|| format!("{} {}", crate::i18n::t("Chapter"), i + 1));
            (0, title, Some(i))
        })
        .collect()
}

fn draw_block(ui: &mut egui::Ui, reader: &mut EpubReader, block: &Block, size: f32, pal: &Pal, book_rtl: bool) {
    let rtl = block.is_rtl() || (book_rtl && !block.text().trim().is_empty());
    let align = if rtl { egui::Align::Max } else { egui::Align::Min };
    match block {
        Block::Heading { level, runs } => {
            let scale = match level {
                1 => 1.65,
                2 => 1.4,
                3 => 1.22,
                _ => 1.1,
            };
            ui.add_space(size * 0.5);
            ui.with_layout(egui::Layout::top_down(align), |ui| {
                let mut job = runs_job(runs, size * scale, pal.text(), pal);
                job.halign = align;
                ui.add(egui::Label::new(job).wrap());
            });
        }
        Block::Paragraph { runs, .. } => {
            ui.with_layout(egui::Layout::top_down(align), |ui| {
                let mut job = runs_job(runs, size, pal.text(), pal);
                job.halign = align;
                ui.add(egui::Label::new(job).wrap());
            });
        }
        Block::Quote { runs, .. } => {
            let indent = 22.0;
            ui.horizontal(|ui| {
                if rtl {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        ui.add_space(4.0);
                        let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, size * 1.6), egui::Sense::hover());
                        ui.painter().rect_filled(bar, 1.5, pal.accent());
                        ui.add_space(indent - 7.0);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            let mut job = runs_job(runs, size, pal.muted(), pal);
                            job.halign = egui::Align::Max;
                            ui.add(egui::Label::new(job).wrap());
                        });
                    });
                } else {
                    ui.add_space(4.0);
                    let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, size * 1.6), egui::Sense::hover());
                    ui.painter().rect_filled(bar, 1.5, pal.accent());
                    ui.add_space(indent - 7.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        let mut job = runs_job(runs, size, pal.muted(), pal);
                        job.halign = egui::Align::Min;
                        ui.add(egui::Label::new(job).wrap());
                    });
                }
            });
        }
        Block::List { ordered, items, depths } => {
            for (i, item) in items.iter().enumerate() {
                let depth = depths.get(i).copied().unwrap_or(0) as f32;
                let marker = if *ordered {
                    if rtl {
                        // Arabic-Indic digits keep "1." from rendering as ".1".
                        let digits: String = (i + 1).to_string().chars().map(|c| char::from_u32(0x660 + c.to_digit(10).unwrap_or(0)).unwrap_or(c)).collect();
                        format!("{digits}.")
                    } else {
                        format!("{}.", i + 1)
                    }
                } else {
                    "•".to_string()
                };
                let mut runs = vec![Run::plain(format!("{marker}  "))];
                runs.extend(item.iter().cloned());
                ui.horizontal(|ui| {
                    ui.add_space(10.0 + depth * 20.0);
                    ui.with_layout(egui::Layout::top_down(align), |ui| {
                        let mut job = runs_job(&runs, size, pal.text(), pal);
                        job.halign = align;
                        ui.add(egui::Label::new(job).wrap());
                    });
                });
                ui.add_space(size * 0.25);
            }
        }
        Block::Image { image, alt } => {
            let tex = reader.textures.entry(*image).or_insert_with(|| {
                let asset = reader.book.images.get(*image)?;
                let (w, h, rgba) = decode_rgba(&asset.bytes, 1400)?;
                let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                Some(ui.ctx().load_texture(format!("epub-img-{image}"), color, egui::TextureOptions::LINEAR))
            });
            match tex {
                Some(tex) => {
                    let avail = ui.available_width();
                    let [tw, th] = tex.size();
                    let w = avail.min(tw as f32).min(640.0);
                    let h = if tw > 0 { w * th as f32 / tw as f32 } else { w };
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(w, h))).corner_radius(6.0).bg_fill(pal.chip()));
                        if !alt.trim().is_empty() {
                            ui.label(rich(alt.clone(), 12.0, pal.muted()));
                        }
                    });
                }
                None => {
                    if !alt.trim().is_empty() {
                        ui.label(rich(alt.clone(), 13.0, pal.muted()));
                    }
                }
            }
        }
        Block::Rule => {
            ui.add(egui::Separator::default().spacing(size));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_book() -> EpubBook {
        let mut book = EpubBook::default();
        book.metadata.title = "Sample".into();
        book.metadata.creators = vec!["Author".into()];
        book.metadata.language = Some("en".into());
        book.chapters.push(pdfcraft_epub::Chapter {
            id: "c1".into(),
            href: "c1.xhtml".into(),
            title: Some("One".into()),
            linear: true,
            blocks: vec![
                Block::Heading { level: 1, runs: vec![Run::plain("One")] },
                Block::Paragraph { runs: vec![Run::plain("Hello reader, this is a paragraph of the sample book.")], rtl: false },
            ],
        });
        book
    }

    #[test]
    fn every_convert_format_builds_a_file() {
        let book = sample_book();
        for (kind, _) in EpubConvert::ALL {
            if kind == EpubConvert::AllImages {
                assert!(convert_files(&book, kind, "sample").is_err(), "no images says so");
                continue;
            }
            let files = convert_files(&book, kind, "sample").unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert!(!files.is_empty() && files.iter().all(|(_, b)| !b.is_empty()), "{kind:?}");
        }
    }

    #[test]
    fn all_images_exports_the_book_images() {
        let mut book = sample_book();
        book.images.push(pdfcraft_epub::ImageAsset {
            href: "img/cover.png".into(),
            media_type: "image/png".into(),
            bytes: Arc::from(vec![1u8, 2, 3]),
        });
        let files = convert_files(&book, EpubConvert::AllImages, "sample").unwrap();
        assert_eq!(files[0].0, "sample-image-001.png");
    }
}
