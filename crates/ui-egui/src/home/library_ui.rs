//! Raff library: one folder of books shown as a cover grid on Home.
//!
//! Books stay where they are in the chosen folder (referenced, never copied). The folder,
//! per-book tags and reading status persist in `library.json` in the app config folder.
//! Covers are first-page renders made on the job queue and cached as textures for the session;
//! reading progress comes from the app's last-view records.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::host::{PickRequest, Picked};
use craft::host::queue::Priority;
use craft::ui::contract::{Bind, Props as _, Show as _, Sizing};
use craft::ui::text::TextField;
use serde::{Deserialize, Serialize};

use crate::PdfCraftApp;

/// Most books one scan keeps, so a huge folder can't stall Home.
const MAX_BOOKS: usize = 2_000;
/// Directory entries read per scan.
const MAX_ENTRIES: usize = 50_000;
/// Cover render width in pixels.
const COVER_W: f32 = 204.0;

/// Where a book stands in the reader's queue. A book has NO status until the reader
/// sets one (Sayed, 27 Dec 2026): `BookMeta::status` is an `Option`, absent = unset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    // Stored distinctly from the legacy default: earlier builds wrote "up-next" for every
    // book they touched, so that value now reads back as unset (see `read_status`), while
    // an explicitly chosen Up next round-trips as "up-next-set".
    #[serde(rename = "up-next-set")]
    UpNext,
    Reading,
    Finished,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::UpNext => "Up next",
            Status::Reading => "Reading",
            Status::Finished => "Finished",
        }
    }
}

/// The status cycle a card click walks: none -> Up next -> Reading -> Finished -> none.
fn next_status(current: Option<Status>) -> Option<Status> {
    match current {
        None => Some(Status::UpNext),
        Some(Status::UpNext) => Some(Status::Reading),
        Some(Status::Reading) => Some(Status::Finished),
        Some(Status::Finished) => None,
    }
}

/// Reads a stored status; the legacy "up-next" default (written for books never marked)
/// migrates to unset, as does anything unknown.
fn read_status<'de, D>(deserializer: D) -> Result<Option<Status>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("up-next-set") => Some(Status::UpNext),
        Some("reading") => Some(Status::Reading),
        Some("finished") => Some(Status::Finished),
        _ => None,
    })
}

/// What the reader set on a book; kept in `library.json` keyed by absolute path.
/// Absent meta = no tags and no status.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BookMeta {
    pub tags: Vec<String>,
    pub favorite: bool,
    #[serde(deserialize_with = "read_status")]
    pub status: Option<Status>,
    /// EPUB reading position: linear chapter, scroll offset, font size.
    #[serde(default)]
    pub epub_chapter: usize,
    #[serde(default)]
    pub epub_scroll: f32,
    #[serde(default)]
    pub epub_font_size: f32,
    /// When the EPUB was last opened (Unix seconds), for Continue Reading.
    #[serde(default)]
    pub epub_last_opened: i64,
}

/// The persisted library file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct LibraryFile {
    folder: Option<String>,
    books: HashMap<String, BookMeta>,
    #[serde(default)]
    cached_books: Vec<Book>,
    /// Books imported one by one (Import Books): referenced in place, like folder
    /// books, and kept apart from `folder` so importing never moves the library.
    #[serde(default)]
    imported: Vec<String>,
    #[serde(default)]
    welcomed: bool,
    #[serde(default)]
    welcomed_v2: bool,
    #[serde(default)]
    welcomed_v3: bool,
    /// Local reading statistics (this device only, never sent anywhere).
    #[serde(default)]
    stats: crate::home::local::ReadingStats,
}

/// A book found in the library folder.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Book {
    pub path: String,
    pub title: String,
    pub author: Option<String>,
    pub pages: usize,
    /// Opens in the book reader (EPUB/CBZ/MOBI/TXT), not the PDF editor.
    pub epub: bool,
    /// "PDF" / "EPUB" / "CBZ" / "MOBI" / "TXT" for the card; empty in old caches.
    #[serde(default)]
    pub format: String,
    /// File modification time (Unix seconds), for Recently added; 0 when unknown.
    pub mtime: i64,
}

impl Book {
    pub fn format_label(&self) -> &str {
        if !self.format.is_empty() {
            &self.format
        } else if self.epub {
            "EPUB"
        } else {
            "PDF"
        }
    }
}

/// One scanned book plus its rendered cover, from the scan job.
pub struct Scanned {
    book: Book,
    cover: Option<(usize, usize, Vec<u8>)>,
}

/// What the library section asked Home to do.
pub enum LibAsked {
    ChooseFolder,
    ImportBooks,
    Open(String),
    OpenEpub(String),
    SelectTool(&'static str),
    UnpinTool(&'static str),
    PinTools,
    OpenFile,
    PinFolder,
    UnpinFolder(String),
    Settings,
    SearchDevice,
    /// Open a book at a page/chapter (a full-text search result).
    OpenAt { path: String, reader: bool, page: usize },
}

/// One full-text hit inside a library book.
#[derive(Clone, Debug)]
pub struct SearchHit {
    pub path: String,
    pub title: String,
    pub reader: bool,
    /// 0-based PDF page or book-reader chapter.
    pub page: usize,
    pub snippet: String,
}

/// All Books ordering (IA: search, sort, filter).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortBy {
    #[default]
    Title,
    Author,
    RecentlyAdded,
    Pages,
}

/// Library state on the app. Interior fields the Home closure edits live here; the closure
/// holds an `Rc<RefCell<Library>>` clone because start-screen sections cannot borrow the app.
#[derive(Default)]
pub struct Library {
    pub folder: Option<String>,
    /// Individually imported book paths; importing never changes `folder`.
    pub imported: Vec<String>,
    pub books: Vec<Book>,
    pub meta: HashMap<String, BookMeta>,
    covers: HashMap<String, egui::TextureHandle>,
    pub scanning: bool,
    loaded: bool,
    scan_started: bool,
    pub search: String,
    pub filter_tag: String,
    pub filter_status: Option<Status>,
    pub editing: Option<String>,
    pub show_tools: bool,
    /// Settings as the main view (replacing library content, like Tools).
    pub show_settings: bool,
    /// Settings page shown in the settings sidebar; empty means General.
    pub settings_page: String,
    /// Recently-added-only view (Library sub-item).
    pub show_recent: bool,
    /// Which sidebar section is expanded: "library" or "tools".
    pub expanded_section: Option<&'static str>,
    /// Tools view limited to one category label, from the Tools sub-items.
    pub tools_category: Option<&'static str>,
    /// Search text on the Tools page itself (2 Jan 2027).
    pub tools_search: String,
    /// Whether Settings' Advanced group (Fill & Sign, JavaScript, AI Integrations)
    /// is expanded; it starts closed so reading settings come first.
    pub settings_advanced_open: bool,
    /// A tool whose detail panel fills the main area (no document open).
    pub tool_detail: Option<&'static str>,
    /// The main content rect from the last `show`, where Home draws the Settings page.
    pub main_rect: Option<egui::Rect>,
    pub tag_draft: String,
    pub sidebar_collapsed: bool,
    /// Favorites view (sidebar).
    pub show_favorites: bool,
    /// Explicit whole-device search results (never automatic; Sayed, 27 Dec 2026).
    pub device_results: Option<Vec<Book>>,
    pub device_searching: bool,
    pub device_rx: Option<std::sync::mpsc::Receiver<Vec<Book>>>,
    pub sort: SortBy,
    pub list_view: bool,
    pub welcomed: bool,
    pub welcomed_v2: bool,
    pub welcomed_v3: bool,
    /// Reading statistics view / search-inside-all-books view.
    pub show_stats: bool,
    pub show_search_all: bool,
    pub stats: crate::home::local::ReadingStats,
    /// Last statistics tick and the (book, page) it saw, for time + page counts.
    pub stats_tick: Option<std::time::Instant>,
    pub stats_seen: Option<(String, usize)>,
    pub stats_unsaved_seconds: u64,
    /// Full-text search across the library.
    pub search_all_query: String,
    pub search_all_results: Vec<SearchHit>,
    pub search_all_searching: bool,
    pub search_all_done_for: String,
    pub search_all_rx: Option<std::sync::mpsc::Receiver<(String, Vec<SearchHit>)>>,
    /// A search result's PDF page to jump to once its tab exists.
    pub pending_jump: Option<(String, usize)>,
}

fn config_file() -> Option<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::app::settings::resolution().dir.as_ref().map(|d| d.join("library.json"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

impl Library {
    /// Read `library.json` once; a missing or unreadable file starts an empty library.
    pub fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let Some(file) = config_file() else { return };
        // Earlier builds kept library.json under the old PdfCraft config folder; import it
        // once so the chosen books folder survives the rebrand (27 Dec 2026).
        let text = std::fs::read_to_string(&file).ok().or_else(|| {
            let parent = file.parent()?;
            ["pdfcraft", "PdfCraft", "PrintCraft"].iter().find_map(|name| {
                let legacy = parent.parent()?.join(name).join("library.json");
                std::fs::read_to_string(legacy).ok()
            })
        });
        let Some(text) = text else { return };
        if let Ok(saved) = serde_json::from_str::<LibraryFile>(&text) {
            self.folder = saved.folder;
            self.imported = saved.imported;
            self.meta = saved.books;
            self.books = saved.cached_books;
            self.welcomed = saved.welcomed;
            self.welcomed_v2 = saved.welcomed_v2;
            self.welcomed_v3 = saved.welcomed_v3;
            self.stats = saved.stats;
            self.save();
        }
    }

    pub fn save(&self) {
        let Some(file) = config_file() else { return };
        let saved = LibraryFile { folder: self.folder.clone(), books: self.meta.clone(), cached_books: self.books.clone(), imported: self.imported.clone(), welcomed: self.welcomed, welcomed_v2: self.welcomed_v2, welcomed_v3: self.welcomed_v3, stats: self.stats.clone() };
        if let Ok(text) = serde_json::to_string_pretty(&saved) {
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(e) = std::fs::write(&file, text) {
                log::warn!("the library could not be written: {e}");
            }
        }
    }

    fn meta_mut(&mut self, path: &str) -> &mut BookMeta {
        self.meta.entry(path.to_string()).or_default()
    }

    /// Every tag in use, sorted, for the filter.
    fn all_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.meta.values().flat_map(|m| m.tags.iter().cloned()).collect();
        tags.sort();
        tags.dedup();
        tags
    }

    /// (Reading, Finished, Up next) counts for the filter tabs; unset books count nowhere.
    fn counts(&self, progress: &HashMap<String, f32>) -> (usize, usize, usize) {
        let (mut r, mut f, mut u) = (0, 0, 0);
        for b in &self.books {
            match self.status_of(&b.path, progress.get(&b.path).copied()) {
                Some(Status::Reading) => r += 1,
                Some(Status::Finished) => f += 1,
                Some(Status::UpNext) => u += 1,
                None => {}
            }
        }
        (r, f, u)
    }

    /// The book's status: the reader's explicit mark, or Reading for a book with progress
    /// that was never marked. `None` = no status.
    fn sorted(&self, mut books: Vec<Book>) -> Vec<Book> {
        match self.sort {
            SortBy::Title => books.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            SortBy::Author => books.sort_by(|a, b| {
                a.author.as_deref().unwrap_or("").to_lowercase().cmp(&b.author.as_deref().unwrap_or("").to_lowercase()).then_with(|| a.title.cmp(&b.title))
            }),
            SortBy::RecentlyAdded => books.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.title.cmp(&b.title))),
            SortBy::Pages => books.sort_by(|a, b| b.pages.cmp(&a.pages).then_with(|| a.title.cmp(&b.title))),
        }
        books
    }

    fn status_of(&self, path: &str, progress: Option<f32>) -> Option<Status> {
        let set = self.meta.get(path).and_then(|m| m.status);
        if set.is_none() && progress.is_some_and(|p| p > 0.0 && p < 1.0) { Some(Status::Reading) } else { set }
    }
}

/// Whether a path is a book Raff's library holds: PDF plus every format the
/// book reader opens (EPUB, CBZ, MOBI/AZW, TXT).
pub fn is_library_book(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        let ext = e.to_string_lossy();
        ext.eq_ignore_ascii_case("pdf") || pdfcraft_epub::is_book_extension(&ext)
    })
}

/// The imported paths after adding `picked`: PDF/EPUB only, no duplicates, order kept.
/// Importing touches only this list; the library folder is never part of it.
fn add_imported(imported: &[String], picked: &[PathBuf]) -> Vec<String> {
    let mut out = imported.to_vec();
    for path in picked {
        let is_book = is_library_book(path);
        let text = path.to_string_lossy().into_owned();
        if is_book && !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// Scan `folder` recursively for PDF/EPUB books, reading metadata and rendering PDF covers.
/// Individually imported books join the same list, wherever they live; a book already in
/// the folder is not listed twice. Runs on the job queue; a book that cannot be read
/// still lists by file name.
fn scan(folder: Option<&str>, imported: &[String], cached: &[Book]) -> Vec<Scanned> {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut stack: Vec<PathBuf> = folder.map(PathBuf::from).into_iter().collect();
    let mut entries = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for entry in read.flatten() {
            entries += 1;
            if entries > MAX_ENTRIES || paths.len() >= MAX_BOOKS {
                break;
            }
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if is_library_book(&path) {
                paths.push(path);
            }
        }
    }
    for path in imported {
        let path = PathBuf::from(path);
        if path.is_file() && !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    let by_path: HashMap<&str, &Book> = cached.iter().map(|b| (b.path.as_str(), b)).collect();
    paths.iter().map(|p| {
        let key = p.to_string_lossy();
        let mtime = std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        match by_path.get(key.as_ref()) {
            // Unchanged file: reuse cached metadata and cover, no read/render (Sayed, 28 Dec 2026).
            // A cached book whose cover file is gone rescans, or it would show
            // the placeholder forever.
            Some(book) if book.mtime == mtime && mtime != 0 && (book.pages == 0 || cover_cache_file(&book.path).is_some_and(|f| f.exists())) => {
                Scanned { book: (*book).clone(), cover: load_cover_cache(&book.path) }
            }
            _ => scan_one(p),
        }
    }).collect()
}

fn cover_cache_file(path: &str) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    config_file()?.parent().map(|d| d.join("covers").join(format!("{:016x}.rgba", h.finish())))
}
fn load_cover_cache(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    let data = std::fs::read(cover_cache_file(path)?).ok()?;
    if data.len() < 8 { return None; }
    let w = u32::from_le_bytes(data[0..4].try_into().ok()?) as usize;
    let h = u32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
    let rgba = data[8..].to_vec();
    (rgba.len() == w * h * 4).then_some((w, h, rgba))
}
fn save_cover_cache(path: &str, w: usize, h: usize, rgba: &[u8]) {
    if let Some(file) = cover_cache_file(path) {
        if let Some(parent) = file.parent() { let _ = std::fs::create_dir_all(parent); }
        let mut data = Vec::with_capacity(8 + rgba.len());
        data.extend_from_slice(&(w as u32).to_le_bytes());
        data.extend_from_slice(&(h as u32).to_le_bytes());
        data.extend_from_slice(rgba);
        let _ = std::fs::write(file, data);
    }
}

fn scan_one(path: &Path) -> Scanned {
    let mtime = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    let path_str = path.to_string_lossy().into_owned();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path_str.clone());
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let format = ext.to_uppercase();
    if pdfcraft_epub::is_book_extension(&ext) {
        // Real metadata: title, author, chapter/page count, cover image.
        let parsed = std::fs::read(path).ok().and_then(|bytes| pdfcraft_epub::parse_book(&bytes, &ext, &stem).ok());
        return match parsed {
            Some(book) => {
                let title = if book.metadata.title.trim().is_empty() { stem } else { book.metadata.title.trim().to_string() };
                let author = book.metadata.creators.first().cloned().filter(|a| !a.trim().is_empty());
                let chapters = book.chapters.iter().filter(|c| c.linear).count().max(book.chapters.len().min(1));
                let cover = book.cover_image().and_then(|img| crate::home::epub_ui::decode_rgba(&img.bytes, 408));
                if let Some((w, h, rgba)) = &cover {
                    save_cover_cache(&path_str, *w, *h, rgba);
                }
                Scanned { book: Book { path: path_str, title, author, pages: chapters, epub: true, format, mtime }, cover }
            }
            None => Scanned { book: Book { path: path_str, title: stem, author: None, pages: 0, epub: true, format, mtime }, cover: None },
        };
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Scanned { book: Book { path: path_str, title: stem, author: None, pages: 0, epub: false, format: "PDF".into(), mtime }, cover: None };
    };
    let bytes = Arc::new(bytes);
    let info = pdfcraft_render::inspect(bytes.clone(), None).ok();
    let (title, author, pages, page_w) = match &info {
        Some(info) => (
            info.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or(stem),
            info.author.clone().filter(|a| !a.trim().is_empty()),
            info.pages.len(),
            info.pages.first().map(|p| p.width).unwrap_or(612.0),
        ),
        None => (stem, None, 0, 612.0),
    };
    let cover = if pages > 0 && page_w > 0.0 {
        let mut renderer =
            pdfcraft_render::PageRenderer::new(bytes, pdfcraft_render::RenderConfig::default().on_screen());
        let out = renderer.render(pdfcraft_render::RenderRequest {
            page: 0,
            scale: COVER_W / page_w,
            preview: true,
            ..Default::default()
        });
        if out.error.is_none() && out.width > 0 && out.height > 0 {
            save_cover_cache(&path_str, out.width as usize, out.height as usize, &out.rgba);
            Some((out.width as usize, out.height as usize, out.rgba.to_vec()))
        } else {
            None
        }
    } else {
        None
    };
    Scanned { book: Book { path: path_str, title, author, pages, epub: false, format: "PDF".into(), mtime }, cover }
}

impl PdfCraftApp {
    /// Load the library file and start a scan if a folder is set and none ran yet.
    pub fn library_start(&mut self) {
        let (folder, need) = {
            let mut lib = self.library.borrow_mut();
            lib.load();
            let need = (lib.folder.is_some() || !lib.imported.is_empty()) && !lib.scan_started && !lib.scanning;
            if need { lib.scan_started = true; }
            (lib.folder.clone(), need)
        };
        if need {
            self.library_scan(folder);
        }
        self.library_poll();
        let mut lib = self.library.borrow_mut();
        if let Some(rx) = &lib.device_rx {
            if let Ok(found) = rx.try_recv() {
                lib.device_results = Some(found);
                lib.device_searching = false;
                lib.device_rx = None;
            }
        }
    }

    /// Explicit whole-device search for a missing book: only on the reader's click,
    /// never automatic. Results can be opened; the library folder is unchanged.
    pub fn library_search_device(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        {
            let mut lib = self.library.borrow_mut();
            lib.device_searching = true;
            lib.device_rx = Some(rx);
        }
        std::thread::spawn(move || {
            let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
            let mut found = Vec::new();
            let mut stack = vec![home];
            let mut entries = 0usize;
            while let Some(dir) = stack.pop() {
                let Ok(read) = std::fs::read_dir(&dir) else { continue };
                for entry in read.flatten() {
                    entries += 1;
                    if entries > 200_000 || found.len() >= 500 {
                        break;
                    }
                    let path = entry.path();
                    let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
                    if path.is_dir() {
                        if !hidden {
                            stack.push(path);
                        }
                    } else if is_library_book(&path) {
                        found.push(scan_one(&path).book);
                    }
                }
            }
            found.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
            let _ = tx.send(found);
        });
    }

    fn library_scan(&mut self, folder: Option<String>) {
        let (cached, imported) = {
            let mut lib = self.library.borrow_mut();
            lib.scanning = true;
            (lib.books.clone(), lib.imported.clone())
        };
        self.library_jobs.submit((), Priority::BACKGROUND, move |_| {
            pdfcraft_engine::guard(|| scan(folder.as_deref(), &imported, &cached)).unwrap_or_default()
        });
    }

    fn library_poll(&mut self) {
        let mut latest = None;
        while let Some(done) = self.library_jobs.try_recv() {
            latest = Some(done.result);
        }
        let Some(scanned) = latest else { return };
        // Covers become textures here, on the UI thread; the context comes from a frame input
        // the caller guarantees by only polling while Home shows. Texture creation needs a
        // context, stored on the app at frame start.
        let ctx = self.library_ctx.clone();
        let mut lib = self.library.borrow_mut();
        lib.scanning = false;
        lib.books.clear();
        for item in scanned {
            if let (Some(ctx), Some((w, h, rgba))) = (&ctx, item.cover) {
                let image = egui::ColorImage::from_rgba_premultiplied([w, h], &rgba);
                let tex = ctx.load_texture(format!("raff-cover-{}", item.book.path), image, egui::TextureOptions::LINEAR);
                lib.covers.insert(item.book.path.clone(), tex);
            }
            lib.books.push(item.book);
        }
        lib.save();
    }

    /// Choose the library folder with the system picker, then scan it.
    pub fn library_choose_folder(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.pick_first(PickRequest::folder("raff-library").title(tl!("Choose your books folder").to_string()), None, |app, _, dir| {
            let folder = dir.to_string_lossy().into_owned();
            {
                let mut lib = app.library.borrow_mut();
                lib.folder = Some(folder.clone());
                lib.books.clear();
                lib.covers.clear();
                lib.save();
            }
            app.library_scan(Some(folder));
        });
        #[cfg(target_arch = "wasm32")]
        self.notify_tr("The library needs the desktop app");
    }
}

impl PdfCraftApp {
    /// Import Books: pick book files (PDF/EPUB) and add them to the library where they
    /// are. The chosen library folder is left exactly as it was (Sayed, 1 Jan 2027:
    /// importing one book used to replace the folder with that book's folder).
    pub fn library_import_books(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.pick_file(
            PickRequest::open_many("raff-import")
                .title(tl!("Import Books").to_string())
                .filter("PDF", &["pdf"])
                .filter("EPUB", &["epub"])
                .filter("CBZ", &["cbz"])
                .filter("MOBI", &["mobi", "azw", "azw3"])
                .filter("TXT", &["txt"]),
            None,
            |app, _, picked| {
                let Picked::Paths(paths) = picked else { return };
                let (folder, added) = {
                    let mut lib = app.library.borrow_mut();
                    let before = lib.imported.len();
                    lib.imported = add_imported(&lib.imported, &paths);
                    let added = lib.imported.len() - before;
                    if added > 0 {
                        lib.save();
                    }
                    (lib.folder.clone(), added)
                };
                if added > 0 {
                    app.notify_fmt("Added {n} book(s) to your library", &[("n", &added.to_string())]);
                    app.library_scan(folder);
                }
            },
        );
        #[cfg(target_arch = "wasm32")]
        self.notify_tr("The library needs the desktop app");
    }

    /// Run the search-inside-all-books now (the view's Search button, automation).
    pub fn library_search_all_now(&mut self) {
        let mut lib = self.library.borrow_mut();
        lib.load();
        if lib.search_all_query.trim().chars().count() >= 2 && !lib.search_all_searching {
            start_search_all(&mut lib);
        }
    }

    /// Rescan the library folder now (Settings > Library Folder).
    pub fn library_rescan(&mut self) {
        let folder = self.library.borrow().folder.clone();
        self.library_scan(folder);
    }

    /// Remove the library folder: books leave the library, files stay on disk.
    pub fn library_clear_folder(&mut self) {
        {
            let mut lib = self.library.borrow_mut();
            lib.folder = None;
            lib.books.clear();
            lib.covers.clear();
            lib.scan_started = false;
            lib.scanning = false;
            lib.save();
        }
        // Individually imported books stay: removing the folder is not removing them.
        if !self.library.borrow().imported.is_empty() {
            self.library.borrow_mut().scan_started = true;
            self.library_scan(None);
        }
    }
}

/// Raff Black Minimal palette (DESIGN.md, direction 2 chosen by Sayed 27 Dec 2026).
mod palette {
    use egui::Color32;
    use std::sync::atomic::{AtomicBool, Ordering};
    static LIGHT: AtomicBool = AtomicBool::new(false);
    pub fn set_light(light: bool) { LIGHT.store(light, Ordering::Relaxed); }
    fn pick(dark: (u8,u8,u8), light: (u8,u8,u8)) -> Color32 {
        let c = if LIGHT.load(Ordering::Relaxed) { light } else { dark };
        Color32::from_rgb(c.0, c.1, c.2)
    }
    pub fn bg() -> Color32 { pick((0x0D,0x0D,0x0D),(0xF4,0xF2,0xEC)) }
    pub fn surface() -> Color32 { pick((0x10,0x10,0x10),(0xEE,0xEC,0xE5)) }
    pub fn card() -> Color32 { pick((0x17,0x17,0x17),(0xFF,0xFE,0xFA)) }
    pub fn card_hover() -> Color32 { pick((0x25,0x25,0x25),(0xE9,0xE6,0xDC)) }
    pub fn chip() -> Color32 { pick((0x1E,0x1E,0x1E),(0xFF,0xFF,0xFF)) }
    pub fn border() -> Color32 { pick((0x29,0x29,0x29),(0xDE,0xDC,0xD3)) }
    pub fn text() -> Color32 { pick((0xF0,0xEE,0xE8),(0x25,0x27,0x20)) }
    pub fn muted() -> Color32 { pick((0xA0,0x9F,0x98),(0x77,0x77,0x6F)) }
    pub fn accent() -> Color32 { pick((0x87,0x96,0x6A),(0x65,0x73,0x4F)) }
    pub fn accent_text() -> Color32 { pick((0x0D,0x0D,0x0D),(0xFF,0xFF,0xFF)) }
    pub fn accent_container() -> Color32 { pick((0x1E,0x1E,0x1E),(0xE9,0xE6,0xDC)) }
    pub fn on_accent_container() -> Color32 { pick((0xF0,0xEE,0xE8),(0x25,0x27,0x20)) }
}
use palette as pal;

/// Data Home hands the layout that lives on the app, not the library.
pub struct HomeData {
    /// Recent files: (name, path, note).
    pub recent: Vec<(String, String, String)>,
    /// Pinned tool group ids.
    pub pinned_tools: Vec<&'static str>,
    /// Pinned folders with their newest files: (folder, [(name, path)]).
    pub folders: Vec<(String, Vec<(String, String)>)>,
    /// Last-opened order: (path, 0-based page), most recent first. Hero = first in library.
    pub reading_order: Vec<(String, usize)>,
    pub dark: bool,
}

fn text(s: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(s.into()).size(size).color(color)
}
fn strong(s: impl Into<String>, size: f32) -> egui::RichText {
    text(s, size, pal::text()).strong()
}
fn big_chip(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(text(label.to_string(), 14.0, pal::text())).fill(pal::card())
        .stroke(egui::Stroke::new(1.0, pal::border())).corner_radius(8.0).min_size(egui::vec2(0.0, 40.0)))
}
fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (fill, color) = if selected { (pal::accent(), pal::accent_text()) } else { (pal::chip(), pal::muted()) };
    ui.scope(|ui| {
        ui.style_mut().spacing.button_padding = egui::vec2(10.0, 6.0);
        ui.add(egui::Button::new(text(label.to_string(), 11.0, color)).fill(fill).corner_radius(8.0).min_size(egui::vec2(0.0, 28.0)))
    }).inner
}
/// Draw a catalogue SVG icon centred in `rect` (approved shapes: grid squares, list
/// lines, filter funnel — Sayed, 27 Dec 2026). Never font glyphs.
fn draw_icon(ui: &mut egui::Ui, rect: egui::Rect, icon: &'static str, ink: egui::Color32) {
    use craft::ui::contract::Show as _;
    let mut icon_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    craft::ui::display::Icon::new(craft::ui::primitives::IconSpec::svg(craft::behavior::IconId::new(icon)).color(craft::ui::style::StyleColor(ink))).show(&mut icon_ui);
}
fn progress(ui: &mut egui::Ui, frac: f32, width: f32) {
    let width = width.min(ui.available_width()).max(0.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 4.0), egui::Sense::hover());
    let rect = rect.intersect(ui.clip_rect());
    // Border, not chip: chip is white in light mode and the track vanished
    // against the white card (30 Dec 2026).
    ui.painter().rect_filled(rect, 2.0, pal::border());
    let mut fill = rect;
    fill.set_width(rect.width() * frac.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, 2.0, pal::accent());
}
fn rtl() -> bool { crate::i18n::current().rtl() }

/// One sidebar item: Lucide icon + label, or icon only in the collapsed mini rail.
/// Icons are the catalogue SVGs the rest of the app draws (`IconSpec::svg`), never font
/// glyphs, so they cannot render as tofu.
fn side_item(ui: &mut egui::Ui, icon: &'static str, label: &str, selected: bool, collapsed: bool) -> bool {
    use craft::ui::contract::Show as _;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 40.0), egui::Sense::click());
    // Stitch: plain nav rows, no box; the active row is a lime-dark pill.
    if selected {
        ui.painter().rect_filled(rect, 8.0, pal::accent_container());
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, pal::card_hover());
    }
    let ink = if selected { pal::on_accent_container() } else { pal::muted() };
    let icon_ink = if selected { pal::accent() } else { pal::muted() };
    let icon_rect = if collapsed {
        egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0))
    } else {
        egui::Rect::from_center_size(egui::pos2(if rtl() { rect.right() - 22.0 } else { rect.left() + 22.0 }, rect.center().y), egui::vec2(20.0, 20.0))
    };
    let mut icon_ui = ui.new_child(egui::UiBuilder::new().max_rect(icon_rect).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    craft::ui::display::Icon::new(craft::ui::primitives::IconSpec::svg(craft::behavior::IconId::new(icon)).color(craft::ui::style::StyleColor(icon_ink))).show(&mut icon_ui);
    if !collapsed {
        ui.painter().text(
            egui::pos2(if rtl() { rect.right() - 42.0 } else { rect.left() + 42.0 }, rect.center().y),
            if rtl() { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER },
            label,
            egui::FontId::proportional(14.0),
            ink,
        );
    }
    let resp = if collapsed { resp.on_hover_text(label) } else { resp };
    resp.clicked()
}

/// The Raff mark (assets/raff/raff-mark.svg): two shelves of books, one leaning,
/// drawn with the painter so it needs no texture loading.
pub(crate) fn raff_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let u = size / 512.0;
    let at = |x: f32, y: f32| egui::pos2(rect.left() + x * u, rect.top() + y * u);
    let tile = egui::Rect::from_min_max(at(0.0, 0.0), at(512.0, 512.0));
    p.rect_filled(tile, 110.0 * u, egui::Color32::from_rgb(0x15, 0x1F, 0x00));
    p.rect_stroke(tile, 110.0 * u, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
    let book = egui::Color32::from_rgb(0xF8, 0xF8, 0xF6);
    let shelf = egui::Color32::from_rgb(0x5A, 0x5A, 0x5A);
    for (x, y, w, h) in [
        (150.0, 105.0, 62.0, 130.0),
        (232.0, 105.0, 62.0, 130.0),
        (130.0, 300.0, 62.0, 115.0),
        (212.0, 300.0, 62.0, 115.0),
    ] {
        p.rect_filled(egui::Rect::from_min_size(at(x, y), egui::vec2(w * u, h * u)), 0.0, book);
    }
    // The leaning book, rotated 24 degrees about its bottom centre (340, 415).
    let (sin, cos) = (24.0_f32.to_radians().sin(), 24.0_f32.to_radians().cos());
    let lean: Vec<egui::Pos2> = [(309.0, 300.0), (371.0, 300.0), (371.0, 415.0), (309.0, 415.0)]
        .iter()
        .map(|(x, y)| {
            let (dx, dy) = (x - 340.0, y - 415.0);
            at(340.0 + dx * cos - dy * sin, 415.0 + dx * sin + dy * cos)
        })
        .collect();
    p.add(egui::Shape::convex_polygon(lean, book, egui::Stroke::NONE));
    for y in [235.0, 415.0] {
        p.rect_filled(egui::Rect::from_min_size(at(95.0, y), egui::vec2(322.0 * u, 26.0 * u)), 0.0, shelf);
    }
}

/// A small section label in the expanded sidebar (MAIN).
fn section_label(ui: &mut egui::Ui, label: &str) {
    ui.label(text(label.to_string(), 11.0, pal::muted()));
}

/// An indented sub-item under an expanded sidebar section.
fn sub_item(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 32.0), egui::Sense::click());
    if selected {
        ui.painter().rect_filled(rect, 8.0, pal::accent_container());
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, pal::card_hover());
    }
    ui.painter().text(
        egui::pos2(if rtl() { rect.right() - 42.0 } else { rect.left() + 42.0 }, rect.center().y),
        if rtl() { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER },
        label,
        egui::FontId::proportional(13.0),
        if selected { pal::on_accent_container() } else { pal::muted() },
    );
    resp.clicked()
}

/// Settings sidebar: replaces the main sidebar while Settings is open (approved
/// mockup, Sayed 27 Dec 2026). Back to Library on top, then the settings sections.
fn settings_sidebar(lib: &mut Library, side: &mut egui::Ui, collapsed: bool) {
    if side_item(side, "chevron_left", tl!("Back to Library"), false, collapsed) {
        lib.show_settings = false;
        lib.tool_detail = None;
    }
    side.add_space(18.0);
    if !collapsed {
        section_label(side, tl!("SETTINGS"));
        side.add_space(6.0);
    }
    let current = if lib.settings_page.is_empty() { "general".to_string() } else { lib.settings_page.clone() };
    let items: [(&str, &str, &str); 5] = [
        ("library-folder", "folder", tl!("Library Folder")),
        ("general", "settings", tl!("General and Interface")),
        ("appearance", "palette", tl!("Appearance")),
        ("documents", "file-text", tl!("Documents and View")),
        ("comment", "message-square-text", tl!("Comments")),
    ];
    for (id, icon, label) in items {
        if side_item(side, icon, label, current == id, collapsed) {
            lib.settings_page = id.to_string();
        }
    }
    // Editor settings a reader rarely needs sit under Advanced, closed at first
    // (2 Jan 2027), so they stop weighing the same as reading settings. Opening
    // one of them (from search or a link) expands the group around it.
    let advanced: [(&str, &str, &str); 3] = [
        ("fill", "signature", tl!("Fill and Sign")),
        ("javascript", "braces", tl!("JavaScript")),
        ("integrations", "sparkles", tl!("AI Integrations")),
    ];
    let advanced_current = advanced.iter().any(|(id, ..)| current == *id);
    if advanced_current {
        lib.settings_advanced_open = true;
    }
    side.add_space(10.0);
    if side_item(side, if lib.settings_advanced_open { "chevron_down" } else { "chevron_right" }, tl!("Advanced"), advanced_current, collapsed) {
        lib.settings_advanced_open = !lib.settings_advanced_open;
    }
    if lib.settings_advanced_open {
        for (id, icon, label) in advanced {
            if side_item(side, icon, label, current == id, collapsed) {
                lib.settings_page = id.to_string();
            }
        }
    }
    let remaining = side.available_height();
    if remaining > 56.0 { side.add_space(remaining - 48.0); }
    if side_item(side, "info", tl!("About"), current == "about", collapsed) {
        lib.settings_page = "about".to_string();
    }
}

/// Draw the whole Home: sidebar + library (or Tools). `progress` maps path to read fraction.
///
/// Layout is allocated with explicit rects and explicit top-down child layouts. Never rely
/// on the inherited layout here: the pane Ui that hosts Home is left-to-right, and egui
/// child Uis (Frame, new_child) inherit it — that laid the sidebar horizontally across
/// the top and squeezed the library into a right-hand column on Fedora (27 Dec 2026).
pub fn show(lib: &mut Library, ui: &mut egui::Ui, progress_map: &HashMap<String, f32>, data: &HomeData, asked: &mut Vec<LibAsked>) {
    pal::set_light(!data.dark);
    let full = ui.available_rect_before_wrap();
    ui.painter().rect_filled(full, 0.0, pal::bg());
    // Collapsed = a mini icon rail, not gone (Sayed, 27 Dec 2026).
    let collapsed = lib.sidebar_collapsed;
    let target_w = if collapsed { 64.0 } else { 240.0_f32.min(full.width() * 0.4) };
    let sidebar_w = ui.ctx().animate_value_with_time(egui::Id::unique("raff-sidebar-w"), target_w, 0.18);
    // Arabic/RTL: whole layout mirrors, sidebar on the right (Sayed, 28 Dec 2026).
    let (sidebar_rect, main_rect) = if rtl() {
        (egui::Rect::from_min_size(egui::pos2(full.right() - sidebar_w, full.top()), egui::vec2(sidebar_w, full.height())),
         egui::Rect::from_min_max(full.min, egui::pos2(full.right() - sidebar_w, full.bottom())))
    } else {
        (egui::Rect::from_min_size(full.min, egui::vec2(sidebar_w, full.height())),
         egui::Rect::from_min_max(egui::pos2(full.left() + sidebar_w, full.top()), full.max))
    };
    ui.painter().rect_filled(sidebar_rect, 0.0, pal::surface());
    ui.painter().vline(if rtl() { sidebar_rect.left() } else { sidebar_rect.right() }, sidebar_rect.y_range(), egui::Stroke::new(1.0, pal::border()));

    // Sidebar: Library / Tools, Settings pinned to the bottom. Status and tag filters
    // live as tabs under the search bar, not here.
    let side_content = sidebar_rect.shrink2(egui::vec2(if collapsed { 10.0 } else { 16.0 }, 20.0));
    let mut side = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(side_content)
            .layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min }))
            .id_salt("raff-sidebar"),
    );
    side.set_clip_rect(side.clip_rect().intersect(sidebar_rect));
    side.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
    if lib.show_settings {
        settings_sidebar(lib, &mut side, collapsed);
    } else {
        if collapsed {
            side.vertical_centered(|ui| raff_mark(ui, 36.0));
            side.add_space(10.0);
            if side_item(&mut side, "chevron_right", tl!("Show sidebar"), false, true) {
                lib.sidebar_collapsed = false;
            }
        } else {
            side.horizontal(|ui| {
                raff_mark(ui, 36.0);
                ui.label(strong("RAFF", 26.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(text(if rtl() { "›" } else { "‹" }.to_string(), 18.0, pal::text()))
                                .fill(pal::card())
                                .stroke(egui::Stroke::new(1.0, pal::border()))
                                .corner_radius(8.0)
                                .min_size(egui::vec2(36.0, 36.0)),
                        )
                        .on_hover_text(tl!("Collapse sidebar"))
                        .clicked()
                    {
                        lib.sidebar_collapsed = true;
                    }
                });
            });
        }
        side.add_space(18.0);
        if !collapsed {
            section_label(&mut side, tl!("MAIN"));
            side.add_space(6.0);
        }
        let in_library = !lib.show_tools && !lib.show_settings && !lib.show_stats && !lib.show_search_all;
        let library_open = lib.expanded_section == Some("library") && in_library && !lib.show_favorites;
        if side_item(&mut side, "home", tl!("My Library"), in_library && !lib.show_recent && !lib.show_favorites && lib.filter_status != Some(Status::Reading), collapsed) {
            lib.show_tools = false;
            lib.show_settings = false;
            lib.show_recent = false;
            lib.show_favorites = false;
            lib.show_stats = false;
            lib.show_search_all = false;
            lib.tool_detail = None;
            // Second click closes the submenu (Sayed, 28 Dec 2026).
            lib.expanded_section = if library_open { None } else { Some("library") };
        }
        if !collapsed && lib.expanded_section == Some("library") {
            if sub_item(&mut side, tl!("All books"), in_library && !lib.show_recent && lib.filter_status.is_none() && lib.filter_tag.is_empty()) {
                lib.show_tools = false;
                lib.show_settings = false;
                lib.show_recent = false;
                lib.filter_status = None;
                lib.filter_tag.clear();
            }
            if sub_item(&mut side, tl!("Continue reading"), in_library && lib.filter_status == Some(Status::Reading)) {
                lib.show_tools = false;
                lib.show_settings = false;
                lib.show_recent = false;
                lib.show_favorites = false;
                lib.filter_status = Some(Status::Reading);
                lib.filter_tag.clear();
            }
            if sub_item(&mut side, tl!("Recently added"), in_library && lib.show_recent) {
                lib.show_tools = false;
                lib.show_settings = false;
                lib.show_recent = true;
                lib.filter_status = None;
                lib.filter_tag.clear();
            }
        }
        if side_item(&mut side, "search", tl!("Search in all books"), lib.show_search_all, collapsed) {
            lib.show_tools = false;
            lib.show_settings = false;
            lib.show_recent = false;
            lib.show_favorites = false;
            lib.show_stats = false;
            lib.show_search_all = true;
            lib.tool_detail = None;
        }
        if side_item(&mut side, "clock", tl!("Reading statistics"), lib.show_stats, collapsed) {
            lib.show_tools = false;
            lib.show_settings = false;
            lib.show_recent = false;
            lib.show_favorites = false;
            lib.show_search_all = false;
            lib.show_stats = true;
            lib.tool_detail = None;
        }
        if side_item(&mut side, "bookmark", tl!("Favorites"), in_library && lib.show_favorites, collapsed) {
            lib.show_tools = false;
            lib.show_settings = false;
            lib.show_recent = false;
            lib.show_favorites = true;
            lib.show_stats = false;
            lib.show_search_all = false;
            lib.tool_detail = None;
            lib.filter_status = None;
            lib.filter_tag.clear();
        }
        if side_item(&mut side, "layout_grid", tl!("Tools"), lib.show_tools && !lib.show_settings, collapsed) {
            lib.show_tools = true;
            lib.show_settings = false;
            lib.show_recent = false;
            lib.show_favorites = false;
            lib.show_stats = false;
            lib.show_search_all = false;
            lib.tool_detail = None;
            lib.tools_category = None;
            lib.expanded_section = if lib.expanded_section == Some("tools") && lib.show_tools { None } else { Some("tools") };
        }
        if !collapsed && lib.expanded_section == Some("tools") {
            for category in pdfcraft_engine::catalog::TOOL_CATEGORIES {
                if sub_item(&mut side, tl!(category.label), lib.show_tools && lib.tools_category == Some(category.label)) {
                    lib.show_tools = true;
                    lib.show_settings = false;
                    lib.tool_detail = None;
                    lib.tools_category = Some(category.label);
                }
            }
        }
        // Bottom: Import Books (lime) above Settings, pinned with an explicit spacer.
        let remaining = side.available_height();
        if remaining > 96.0 {
            side.add_space(remaining - 88.0);
        }
        let add_label = if collapsed { "+".to_string() } else { format!("+ {}", tl!("Import Books")) };
        let (add_rect, add) = side.allocate_exact_size(egui::vec2(side.available_width(), 44.0), egui::Sense::click());
        let add = add.on_hover_cursor(egui::CursorIcon::PointingHand);
        let add_bg = if add.is_pointer_button_down_on() {
            pal::accent().lerp_to_gamma(pal::text(), 0.35)
        } else if add.hovered() {
            pal::accent().lerp_to_gamma(pal::text(), 0.18)
        } else {
            pal::accent()
        };
        side.painter().rect_filled(add_rect, 10.0, add_bg);
        side.painter().text(add_rect.center(), egui::Align2::CENTER_CENTER, add_label,
            egui::FontId::proportional(15.0), pal::accent_text());
        let add = if collapsed { add.on_hover_text(tl!("Import Books")) } else { add };
        if add.clicked() {
            asked.push(LibAsked::ImportBooks);
        }
        side.add_space(6.0);
        if side_item(&mut side, "settings", tl!("Settings"), lib.show_settings, collapsed) {
            lib.show_settings = true;
            lib.tool_detail = None;
            asked.push(LibAsked::Settings);
        }
        if !collapsed {
            side.add_space(8.0);
            side.label(text(tl!("Raff by Sayed Elghanam").to_string(), 11.0, pal::muted()));
        }

    }
    // Main: everything right of the sidebar, top-down, scrolls vertically.
    let main_content = main_rect.shrink2(egui::vec2(24.0, 24.0));
    let mut main = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(main_content)
            .layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min }))
            .id_salt("raff-main"),
    );
    main.set_clip_rect(main.clip_rect().intersect(main_rect));
    lib.main_rect = Some(main_content);
    if lib.show_settings || lib.tool_detail.is_some() {
        // The app fills this area (Settings page / tool detail panel) after `show`.
        return;
    }
    let scroll_key = (
        lib.show_tools,
        lib.show_stats,
        lib.show_search_all,
        lib.show_favorites,
        lib.show_recent,
        lib.filter_status.map(|s| s.label()),
        lib.filter_tag.clone(),
    );
    egui::ScrollArea::vertical().id_salt(("raff-main-scroll", scroll_key)).auto_shrink([false, false]).show(&mut main, |ui| {
        // The scroll viewport is narrower than main_content by the scrollbar; forcing the
        // full main_content width pushed the last card column under/past the right edge.
        let content_w = ui.available_width();
        ui.with_layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min }), |ui| {
            ui.set_width(content_w);
            if lib.show_tools {
                tools_view(lib, ui, data, asked);
            } else if lib.show_stats {
                stats_view(lib, ui);
            } else if lib.show_search_all {
                search_all_view(lib, ui, asked);
            } else {
                library_view(lib, ui, progress_map, data, asked);
            }
            ui.add_space(32.0);
        });
    });
}

fn library_view(lib: &mut Library, ui: &mut egui::Ui, progress_map: &HashMap<String, f32>, data: &HomeData, asked: &mut Vec<LibAsked>) {
    // First-launch welcome POPUP only (Sayed, 28 Dec 2026): modal over the app,
    // never a card inside the home page. Shown once, then gone for good.
    if !lib.welcomed_v3 {
        let screen = ui.ctx().content_rect();
        egui::Area::new(egui::Id::new("raff-welcome-dim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ui.ctx(), |ui| {
            ui.painter().rect_filled(screen, 0.0, egui::Color32::from_black_alpha(170));
            ui.allocate_rect(screen, egui::Sense::click());
        });
        let mut dismiss = false;
        egui::Window::new("raff-welcome")
            .title_bar(false).collapsible(false).resizable(false).movable(false).order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::new().fill(pal::surface()).stroke(egui::Stroke::new(1.0, pal::border())).corner_radius(16.0).inner_margin(egui::Margin::same(28)))
            .show(ui.ctx(), |ui| {
                ui.set_width(520.0);
                ui.vertical_centered(|ui| {
                    raff_mark(ui, 64.0);
                    ui.add_space(14.0);
                    ui.label(strong(tl!("Welcome to Raff").to_string(), 26.0));
                    ui.add_space(4.0);
                    ui.label(text(tl!("Your Books. Your Space.").to_string(), 14.0, pal::accent()));
                });
                ui.add_space(16.0);
                ui.label(text(tl!("Raff is your personal ebook library and PDF/EPUB reader. Choose one folder of books and Raff reads your library from it; your files stay where they are.").to_string(), 14.0, pal::muted()));
                ui.add_space(14.0);
                for f in [
                    "A cover library with tags, favorites, reading status and progress",
                    "Continue Reading and Recently Read, resuming where you left off",
                    "Highlights and notes you can export to Markdown",
                    "Every PDF tool in one place: edit, convert, sign, organize and more",
                    "Arabic and English, light and dark, fully offline and private",
                ] {
                    ui.label(text(format!("\u{2022}  {}", tl!(f)), 14.0, pal::text()));
                    ui.add_space(4.0);
                }
                ui.add_space(12.0);
                ui.label(text(tl!("By Sayed Elghanam.").to_string(), 14.0, pal::muted()));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(text(tl!("Open GitHub").to_string(), 14.0, pal::text())).fill(pal::card()).stroke(egui::Stroke::new(1.0, pal::border())).corner_radius(10.0).min_size(egui::vec2(150.0, 44.0))).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/sayedyman/RAFF"));
                    }
                    if ui.add(egui::Button::new(text(tl!("Open Portfolio").to_string(), 14.0, pal::text())).fill(pal::card()).stroke(egui::Stroke::new(1.0, pal::border())).corner_radius(10.0).min_size(egui::vec2(160.0, 44.0))).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://sayedportfolio.online"));
                    }
                    if ui.add(egui::Button::new(text(tl!("Get started").to_string(), 14.0, pal::accent_text()).strong()).fill(pal::accent()).corner_radius(10.0).min_size(egui::vec2(170.0, 44.0))).clicked() {
                        dismiss = true;
                    }
                });
            });
        if dismiss {
            lib.welcomed = true;
            lib.welcomed_v2 = true;
            lib.welcomed_v3 = true;
            lib.save();
        }
    }
    // Top bar: search + add book, spanning the full width.
    // One Import Books in the app: the sidebar's lime button (Sayed, 27 Dec 2026).
    // The framework's search field, not a raw egui text edit: a raw field is not a
    // framework text stop, so typing in it fired the single-letter shortcuts
    // (F went full screen while searching, Sayed 29 Dec 2026). The framework
    // field holds its typing before any shortcut.
    // Prominent, as before the framework swap (Sayed, 30 Dec 2026): the old raw
    // field stood ~54px tall with larger text; the standard field shrank to a
    // ~28px strip. BodyLarge is the framework's prominent-field role, and the
    // 54px row it fills restores the height without leaving the framework field.
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 54.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            TextField::search(tl!("Search books, authors…"), Bind::bound(&mut lib.search))
                .placeholder(tl!("Search books, authors…"))
                .role(craft::theme::TypeRole::BodyLarge)
                .sizing(Sizing::Fill)
                .show(ui);
        },
    );
    ui.add_space(20.0);
    ui.label(strong(if lib.show_favorites { tl!("Favorites") } else { tl!("My Library") }.to_string(), 28.0));
    if lib.show_favorites {
        // Favorites counts favorite books only, no authors line (Sayed, 27 Dec 2026).
        let n = lib.books.iter().filter(|b| lib.meta.get(&b.path).is_some_and(|m| m.favorite)).count();
        let label = crate::i18n::trn(crate::i18n::current(), n as u64, "{n} book", "{n} books");
        ui.label(text(label, 13.0, pal::muted()));
    } else {
        let authors: std::collections::HashSet<&str> = lib.books.iter().filter_map(|b| b.author.as_deref()).collect();
        let books_label = crate::i18n::trn(crate::i18n::current(), lib.books.len() as u64, "{n} book", "{n} books");
        let authors_label = crate::i18n::trn(crate::i18n::current(), authors.len() as u64, "{n} author", "{n} authors");
        ui.label(text(format!("{books_label} · {authors_label}"), 13.0, pal::muted()));
    }
    if lib.scanning {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(text(tl!("Scanning your books…").to_string(), 13.0, pal::muted()));
        });
    }
    // Whole-device results show even with an empty library / no folder yet.
    // Folder controls live only in Settings > Library Folder (Sayed, 28 Dec 2026).
    if lib.device_searching {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(text(tl!("Searching this device for books…").to_string(), 13.0, pal::muted()));
        });
    }
    if let Some(found) = lib.device_results.clone() {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(strong(format!("{} ({})", tl!("Found on this device"), found.len()), 15.0));
            if ui.small_button(tl!("Close")).clicked() {
                lib.device_results = None;
            }
        });
        ui.add_space(6.0);
        for book in found.iter().take(20) {
            ui.horizontal(|ui| {
                ui.label(text(book.title.clone(), 13.0, pal::text()));
                ui.label(text(book.path.clone(), 11.0, pal::muted()));
                if ui.small_button(tl!("Open")).clicked() {
                    open_book(book, asked);
                }
            });
        }
    }

    if lib.books.is_empty() && !lib.scanning {
        // Empty state, centred: one folder is the library (Obsidian-style); Raff reads
        // from it and never collects PDFs from the whole device on its own.
        let avail_h = ui.available_height();
        ui.add_space((avail_h * 0.22).max(40.0));
        ui.vertical_centered(|ui| {
            raff_mark(ui, 72.0);
            ui.add_space(18.0);
            ui.label(strong(tl!("Your library folder").to_string(), 24.0));
            ui.add_space(8.0);
            ui.label(text(
                tl!("Choose the one folder that holds your books. Raff reads your library from it; your files stay where they are.").to_string(),
                14.0,
                pal::muted(),
            ));
            ui.add_space(20.0);
            let choose = ui.add(
                egui::Button::new(text(tl!("Choose library folder").to_string(), 16.0, pal::accent_text()).strong())
                    .fill(pal::accent())
                    .corner_radius(12.0)
                    .min_size(egui::vec2(260.0, 54.0)),
            );
            if choose.clicked() {
                asked.push(LibAsked::ChooseFolder);
            }
            if let Some(folder) = &lib.folder {
                ui.add_space(14.0);
                ui.label(text(format!("{}: {folder}", tl!("Current folder")), 12.0, pal::muted()));
            }
        });
        return;
    }
    // Filters as dropdowns side by side, labelled Filter; sort beside them; Grid/List as
    // bigger icon buttons at the end of the row (Sayed, 27 Dec 2026).
    ui.add_space(16.0);
    let counts = lib.counts(progress_map);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(12.0, 10.0);
        // Real buttons: generous padding, card fill, border (Sayed, 27 Dec 2026).
        ui.style_mut().spacing.button_padding = egui::vec2(16.0, 13.0);
        let v = &mut ui.style_mut().visuals;
        v.widgets.inactive.weak_bg_fill = pal::card();
        v.widgets.inactive.bg_fill = pal::card();
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, pal::border());
        v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, pal::text());
        v.widgets.hovered.weak_bg_fill = pal::card_hover();
        v.widgets.hovered.bg_fill = pal::card_hover();
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, pal::border());
        v.widgets.open.weak_bg_fill = pal::card_hover();
        v.widgets.open.bg_fill = pal::card_hover();
        ui.allocate_ui_with_layout(egui::vec2(76.0, 46.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            draw_icon(ui, icon_rect, "funnel", pal::muted());
            ui.label(text(tl!("Filter").to_string(), 14.0, pal::muted()));
        });
        let status_text = match lib.filter_status {
            None => format!("{} {}", tl!("All"), lib.books.len()),
            Some(s) => {
                let n = match s { Status::Reading => counts.0, Status::Finished => counts.1, Status::UpNext => counts.2 };
                format!("{} {n}", tl!(s.label()))
            }
        };
        egui::ComboBox::from_id_salt("filter-status").selected_text(status_text).width(180.0).show_ui(ui, |ui| {
            if ui.selectable_label(lib.filter_status.is_none(), format!("{} {}", tl!("All"), lib.books.len())).clicked() {
                lib.filter_status = None;
                lib.filter_tag.clear();
            }
            for (status, n) in [(Status::Reading, counts.0), (Status::Finished, counts.1), (Status::UpNext, counts.2)] {
                if ui.selectable_label(lib.filter_status == Some(status), format!("{} {n}", tl!(status.label()))).clicked() {
                    lib.filter_status = Some(status);
                    lib.filter_tag.clear();
                }
            }
        });
        let tag_text = if lib.filter_tag.is_empty() { tl!("All tags").to_string() } else { lib.filter_tag.clone() };
        egui::ComboBox::from_id_salt("filter-tag").selected_text(tag_text).width(180.0).show_ui(ui, |ui| {
            if ui.selectable_label(lib.filter_tag.is_empty(), tl!("All tags")).clicked() {
                lib.filter_tag.clear();
            }
            for tag in lib.all_tags() {
                let n = lib.meta.values().filter(|m| m.tags.contains(&tag)).count();
                if ui.selectable_label(lib.filter_tag == tag, format!("{tag} {n}")).clicked() {
                    lib.filter_tag = tag;
                    lib.filter_status = None;
                }
            }
        });
        ui.add_space(20.0);
        ui.allocate_ui_with_layout(egui::vec2(64.0, 46.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            draw_icon(ui, icon_rect, "rows-3", pal::muted());
            ui.label(text(tl!("Sort").to_string(), 14.0, pal::muted()));
        });
        let sort_text = match lib.sort {
            SortBy::Title => tl!("Title"),
            SortBy::Author => tl!("Author"),
            SortBy::RecentlyAdded => tl!("Recently added"),
            SortBy::Pages => tl!("Pages"),
        };
        egui::ComboBox::from_id_salt("sort-by").selected_text(sort_text).width(180.0).show_ui(ui, |ui| {
            for (sort, label) in [
                (SortBy::Title, tl!("Title")),
                (SortBy::Author, tl!("Author")),
                (SortBy::RecentlyAdded, tl!("Recently added")),
                (SortBy::Pages, tl!("Pages")),
            ] {
                if ui.selectable_label(lib.sort == sort, label).clicked() {
                    lib.sort = sort;
                }
            }
        });
        // Grid/List icon toggle pinned to the right end of the filter row (mockup).
        ui.add_space(16.0);
        for (list, icon, label) in [(false, "layout_grid", tl!("Grid")), (true, "list", tl!("List"))] {
            let selected = lib.list_view == list;
            let (rect, resp) = ui.push_id(("view-mode", label), |ui| ui.allocate_exact_size(egui::vec2(52.0, 46.0), egui::Sense::click())).inner;
            let fill = if selected { pal::accent() } else if resp.hovered() { pal::card_hover() } else { pal::card() };
            ui.painter().rect_filled(rect, 10.0, fill);
            ui.painter().rect_stroke(rect, 10.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
            draw_icon(ui, rect.shrink(13.0), icon, if selected { pal::accent_text() } else { pal::text() });
            if resp.on_hover_text(label).clicked() {
                lib.list_view = list;
            }
        }
    });

    if lib.show_settings || lib.show_tools {
        lib.editing = None;
    }
    // Tag editor POPUP for one book: all existing tags selectable, new-tag field
    // with a big Add tag button (Sayed, 27 Dec 2026). Not an inline row.
    if let Some(path) = lib.editing.clone() {
        let title = lib.books.iter().find(|b| b.path == path).map(|b| b.title.clone()).unwrap_or_default();
        let mut open = true;
        egui::Window::new(format!("{} \u{2014} {title}", tl!("Tags")))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::new().fill(pal::surface()).stroke(egui::Stroke::new(1.0, pal::border())).corner_radius(14.0).inner_margin(egui::Margin::same(20)))
            .show(ui.ctx(), |ui| {
                ui.set_width(420.0);
                ui.label(text(tl!("Choose existing tags, or create a new one.").to_string(), 13.0, pal::muted()));
                ui.add_space(12.0);
                let all = lib.all_tags();
                if all.is_empty() {
                    ui.label(text(tl!("No tags yet. Create the first one below.").to_string(), 13.0, pal::muted()));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    for tag in all {
                        let on = lib.meta.get(&path).is_some_and(|m| m.tags.contains(&tag));
                        if ui.push_id(("popup-tag", &tag), |ui| chip(ui, &tag, on)).inner.clicked() {
                            let meta = lib.meta_mut(&path);
                            if on { meta.tags.retain(|t| t != &tag); } else { meta.tags.push(tag); }
                            lib.save();
                        }
                    }
                });
                ui.add_space(16.0);
                // Framework field for the same reason as the library search above:
                // typing a tag must not fire single-letter shortcuts.
                TextField::new(tl!("New tag\u{2026}"), Bind::bound(&mut lib.tag_draft)).placeholder(tl!("New tag\u{2026}")).show(ui);
                ui.add_space(12.0);
                let (add_rect, add) = ui.allocate_exact_size(egui::vec2(420.0, 48.0), egui::Sense::click());
                ui.painter().rect_filled(add_rect, 10.0, pal::accent());
                ui.painter().text(add_rect.center(), egui::Align2::CENTER_CENTER, tl!("Add tag"), egui::FontId::proportional(15.0), pal::accent_text());
                if add.clicked() {
                    let tag = lib.tag_draft.trim().to_string();
                    if !tag.is_empty() {
                        let meta = lib.meta_mut(&path);
                        if !meta.tags.contains(&tag) { meta.tags.push(tag); }
                        lib.tag_draft.clear();
                        lib.save();
                    }
                }
            });
        if !open {
            lib.editing = None;
            lib.tag_draft.clear();
        }
    }

    let filtering = lib.show_favorites || !lib.search.is_empty() || lib.filter_status.is_some() || !lib.filter_tag.is_empty();
    if filtering {
        let search = lib.search.to_lowercase();
        let shown: Vec<Book> = lib
            .books
            .iter()
            .filter(|b| {
                let meta = lib.meta.get(&b.path);
                let tag_ok = lib.filter_tag.is_empty() || meta.is_some_and(|m| m.tags.contains(&lib.filter_tag));
                let status_ok = lib.filter_status.is_none_or(|s| lib.status_of(&b.path, progress_map.get(&b.path).copied()) == Some(s));
                let search_ok = search.is_empty()
                    || b.title.to_lowercase().contains(&search)
                    || b.author.as_deref().is_some_and(|a| a.to_lowercase().contains(&search));
                let fav_ok = !lib.show_favorites || meta.is_some_and(|m| m.favorite);
                tag_ok && status_ok && search_ok && fav_ok
            })
            .cloned()
            .collect();
        ui.add_space(24.0);
        if shown.is_empty() && !lib.scanning {
            ui.label(text(tl!("No books match. Add PDF or EPUB files to the folder, or clear the filters.").to_string(), 14.0, pal::muted()));
        }
        let shown = lib.sorted(shown);
        books_view(lib, ui, &shown, progress_map, "filtered", asked);
        return;
    }

    // Recently-added sub-view: newest files only.
    if lib.show_recent {
        let mut recent: Vec<Book> = lib.books.clone();
        recent.sort_by(|a, b| b.mtime.cmp(&a.mtime).then_with(|| a.title.cmp(&b.title)));
        recent.truncate(10);
        ui.add_space(24.0);
        ui.label(strong(tl!("Recently added").to_string(), 17.0));
        ui.add_space(10.0);
        books_view(lib, ui, &recent, progress_map, "recent-added", asked);
        return;
    }
    // Continue Reading: ONE hero, the last opened book still in the library.
    let ordered: Vec<(Book, usize)> = data
        .reading_order
        .iter()
        .filter_map(|(path, page)| lib.books.iter().find(|b| &b.path == path).map(|b| (b.clone(), *page)))
        .collect();
    if let Some((hero, page)) = ordered.first() {
        ui.add_space(24.0);
        ui.push_id(("hero", &hero.path), |ui| {
            hero_card(lib, ui, hero, *page, progress_map.get(&hero.path).copied().unwrap_or(0.0), asked);
        });
    }
    // Recently Read: last 5 opened after the hero, no duplication.
    let recent_read: Vec<&(Book, usize)> = ordered.iter().skip(1).take(5).collect();
    if !recent_read.is_empty() {
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.label(strong(tl!("Recently read").to_string(), 17.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Label::new(text(tl!("View all").to_string(), 13.0, pal::accent())).sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    lib.filter_status = Some(Status::Reading);
                }
            });
        });
        ui.add_space(10.0);
        let avail = ui.available_width();
        let cols = (((avail + 16.0) / 316.0).floor() as usize).clamp(1, 3);
        let card_w = (avail - (cols as f32 - 1.0) * 16.0) / cols as f32;
        for row in recent_read.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(16.0, 16.0);
                for (book, _) in row {
                    ui.push_id(("recent-read", &book.path), |ui| {
                        continue_card(lib, ui, book, progress_map.get(&book.path).copied().unwrap_or(0.0), card_w, asked);
                    });
                }
            });
            ui.add_space(16.0);
        }
    }
    ui.add_space(24.0);
    ui.label(strong(tl!("All Books").to_string(), 17.0));
    ui.add_space(10.0);
    if lib.books.is_empty() && !lib.scanning {
        ui.label(text(tl!("No books match. Add PDF or EPUB files to the folder, or clear the filters.").to_string(), 14.0, pal::muted()));
    }
    let all = lib.sorted(lib.books.clone());
    books_view(lib, ui, &all, progress_map, "library", asked);
}

/// Grid or list, per the toggle.
fn books_view(lib: &mut Library, ui: &mut egui::Ui, books: &[Book], progress_map: &HashMap<String, f32>, section: &str, asked: &mut Vec<LibAsked>) {
    if !lib.list_view {
        book_grid(lib, ui, books, progress_map, section, asked);
        return;
    }
    for book in books {
        ui.push_id((section, &book.path), |ui| {
            let width = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 64.0), egui::Sense::click());
            let fill = if resp.hovered() { pal::card_hover() } else { pal::card() };
            ui.painter().rect_filled(rect, 10.0, fill);
            ui.painter().rect_stroke(rect, 10.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
            let mut inner = ui.new_child(
                egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(16.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            inner.spacing_mut().item_spacing.x = 12.0;
            if let Some(tex) = lib.covers.get(&book.path) {
                inner.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(36.0, 48.0))).corner_radius(4.0));
            }
            inner.vertical(|ui| {
                ui.set_width((width - 420.0).max(160.0));
                ui.add(egui::Label::new(strong(book.title.clone(), 14.0)).truncate().selectable(false));
                let author = book.author.clone().unwrap_or_default();
                ui.add(egui::Label::new(text(author, 12.0, pal::muted())).truncate());
            });
            let frac = progress_map.get(&book.path).copied().unwrap_or(0.0);
            inner.label(text(format!("{} {} · {}%", book.pages, tl!("pages"), (frac * 100.0).round() as u32), 12.0, pal::muted()));
            let fav = lib.meta.get(&book.path).is_some_and(|m| m.favorite);
            if inner.push_id("list-fav", |ui| chip(ui, if fav { tl!("Favorited") } else { tl!("Favorite") }, fav)).inner.clicked() {
                lib.meta_mut(&book.path).favorite = !fav;
                lib.save();
            }
            if resp.clicked() {
                open_book(book, asked);
            }
        });
        ui.add_space(8.0);
    }
}

/// The Continue Reading hero: last opened book, cover, progress, last page, Continue.
fn hero_card(lib: &Library, ui: &mut egui::Ui, book: &Book, page: usize, frac: f32, asked: &mut Vec<LibAsked>) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 212.0), egui::Sense::click());
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("hero-hover"), resp.hovered(), 0.12);
    let fill = pal::card().lerp_to_gamma(pal::card_hover(), hot);
    ui.painter().rect_filled(rect, 14.0, fill);
    ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
    let mut inner = ui.new_child(
        egui::UiBuilder::new().max_rect(rect.shrink(20.0)).layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    inner.set_clip_rect(inner.clip_rect().intersect(rect.shrink(6.0)));
    inner.spacing_mut().item_spacing.x = 20.0;
    match lib.covers.get(&book.path) {
        Some(tex) => {
            inner.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(117.0, 156.0))).corner_radius(8.0));
        }
        None => {
            inner.allocate_ui_with_layout(egui::vec2(117.0, 156.0), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                ui.painter().rect_filled(ui.max_rect(), 8.0, pal::chip());
                ui.label(text(book.format_label().to_string(), 16.0, pal::muted()));
            });
        }
    }
    inner.vertical(|ui| {
        ui.set_width((width - 220.0).max(200.0));
        ui.label(text(tl!("CONTINUE READING").to_string(), 11.0, pal::accent()).strong());
        ui.add_space(4.0);
        ui.allocate_ui_with_layout(egui::vec2((width - 220.0).max(200.0), 56.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            ui.add(egui::Label::new(strong(book.title.clone(), 22.0)).wrap());
        });
        if let Some(author) = &book.author {
            ui.label(text(author.clone(), 13.0, pal::muted()));
        }
        ui.add_space(12.0);
        // Progress from the page reached when the map has none yet, never a stale 0%.
        let frac = if frac > 0.0 { frac } else if book.pages > 0 { (page + 1) as f32 / book.pages as f32 } else { 0.0 };
        progress(ui, frac, (width - 240.0).clamp(160.0, 480.0));
        ui.add_space(6.0);
        ui.label(text(
            format!("{} {} {} {} · {}%", tl!("Last page"), page + 1, tl!("of"), book.pages, (frac * 100.0).round() as u32),
            13.0,
            pal::muted(),
        ));
    });
    // Continue at the hero's right side, with margin from the frame's right and
    // bottom edges (Sayed, 27 Dec 2026).
    let btn_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 24.0 - 160.0, rect.bottom() - 24.0 - 44.0),
        egui::vec2(160.0, 44.0),
    );
    let mut btn_ui = ui.new_child(egui::UiBuilder::new().max_rect(btn_rect).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
    let go = crate::home::interactive_button(&mut btn_ui, tl!("Continue"), egui::vec2(160.0,44.0), pal::accent(), pal::accent_text(), None, true);
    if go.clicked() {
        open_book(book, asked);
    }
    if resp.clicked() {
        open_book(book, asked);
    }
}

/// A wrapping book grid: vertical scroll only, a whole number of columns per row.
/// Each card is salted by section + path so the same book in two sections (or two books
/// with identical chip labels) never shares widget ids.
fn book_grid(lib: &mut Library, ui: &mut egui::Ui, books: &[Book], progress_map: &HashMap<String, f32>, section: &str, asked: &mut Vec<LibAsked>) {
    let (cols, card_w) = book_grid_layout(ui.available_width());
    // Virtualized rows: only rows intersecting the scroll viewport are drawn;
    // off-screen rows reserve their height so scrolling stays exact. Drawing
    // every card (193+ books, each with cover texture + widgets) every frame
    // was the main lag (Sayed, 28 Dec 2026).
    let clip = ui.clip_rect();
    for row in books.chunks(cols) {
        let row_top = ui.cursor().top();
        if row_top + 326.0 < clip.top() - 340.0 || row_top > clip.bottom() + 340.0 {
            ui.add_space(326.0);
            continue;
        }
        ui.with_layout(if rtl() { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 16.0);
            for book in row {
                ui.push_id((section, &book.path), |ui| {
                    card(lib, ui, book, progress_map.get(&book.path).copied(), card_w, asked);
                });
            }
        });
        ui.add_space(20.0);
    }
}

/// Columns + inner card width filling the available width exactly (no empty
/// trailing column): pick the column count nearest a 215px card, then stretch
/// cards to consume every pixel (Sayed, 27 Dec 2026).
fn book_grid_layout(avail: f32) -> (usize, f32) {
    let gap = 16.0;
    let frame_extra = 28.0;
    let cols = (((avail - 2.0 + gap) / (215.0 + gap)).floor() as usize).clamp(1, 6);
    let outer = (avail - 2.0 - (cols as f32 - 1.0) * gap) / cols as f32;
    (cols, outer - frame_extra)
}

fn open_book(book: &Book, asked: &mut Vec<LibAsked>) {
    if book.epub {
        asked.push(LibAsked::OpenEpub(book.path.clone()));
    } else {
        asked.push(LibAsked::Open(book.path.clone()));
    }
}

fn continue_card(lib: &Library, ui: &mut egui::Ui, book: &Book, frac: f32, width: f32, asked: &mut Vec<LibAsked>) {
    // Fixed-geometry card (Sayed, 30 Dec 2026): every Recently Read card is
    // painted at the exact same offsets, so only cover/title/author/%/pages
    // differ. The old flow layout clipped tall Arabic glyphs in a 20px slot
    // and let the progress bar move depending on the author line.
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 112.0), egui::Sense::click());
    let fill = if resp.hovered() { pal::card_hover() } else { pal::card() };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 12.0, fill);
    painter.rect_stroke(rect, 12.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
    let rtl = rtl();
    let cover = egui::Rect::from_min_size(
        egui::pos2(if rtl { rect.right() - 16.0 - 56.0 } else { rect.left() + 16.0 }, rect.top() + 16.0),
        egui::vec2(56.0, 80.0),
    );
    match lib.covers.get(&book.path) {
        Some(tex) => {
            painter.image(tex.id(), cover, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        None => {
            painter.rect_filled(cover, 4.0, pal::chip());
            painter.text(cover.center(), egui::Align2::CENTER_CENTER, book.format_label(), egui::FontId::proportional(12.0), pal::muted());
        }
    }
    let text_w = (width - 104.0).max(120.0);
    let text_x = if rtl { rect.left() + 16.0 } else { rect.left() + 88.0 };
    let align = if rtl { egui::Align2::RIGHT_TOP } else { egui::Align2::LEFT_TOP };
    let anchor_x = if rtl { text_x + text_w } else { text_x };
    // One line, ellipsized to the slot; the slot is tall enough for Arabic.
    let ellipsize = |painter: &egui::Painter, s: &str, size: f32, color: egui::Color32| {
        let font = egui::FontId::proportional(size);
        if painter.layout_no_wrap(s.to_string(), font.clone(), color).size().x <= text_w {
            return s.to_string();
        }
        let mut cut: Vec<char> = s.chars().collect();
        while !cut.is_empty() {
            cut.pop();
            let candidate: String = cut.iter().collect::<String>().trim_end().to_string() + "\u{2026}";
            if painter.layout_no_wrap(candidate.clone(), font.clone(), color).size().x <= text_w {
                return candidate;
            }
        }
        "\u{2026}".to_string()
    };
    painter.text(
        egui::pos2(anchor_x, rect.top() + 16.0),
        align,
        ellipsize(&painter, &book.title, 15.0, pal::text()),
        egui::FontId::proportional(15.0),
        pal::text(),
    );
    if let Some(author) = &book.author {
        painter.text(
            egui::pos2(anchor_x, rect.top() + 42.0),
            align,
            ellipsize(&painter, author, 12.0, pal::muted()),
            egui::FontId::proportional(12.0),
            pal::muted(),
        );
    }
    // Progress bar and meta at fixed offsets in every card, author or not.
    let bar = egui::Rect::from_min_size(egui::pos2(text_x, rect.top() + 70.0), egui::vec2(text_w, 4.0));
    painter.rect_filled(bar, 2.0, pal::border());
    let mut done = bar;
    done.set_width(bar.width() * frac.clamp(0.0, 1.0));
    if rtl {
        done = egui::Rect::from_min_size(egui::pos2(bar.right() - done.width(), bar.top()), done.size());
    }
    painter.rect_filled(done, 2.0, pal::accent());
    let page = ((frac * book.pages as f32).round() as usize).clamp(1, book.pages.max(1));
    painter.text(
        egui::pos2(anchor_x, rect.top() + 80.0),
        align,
        format!("{}% \u{b7} {} {} {} {}", (frac * 100.0).round() as u32, tl!("Page"), page, tl!("of"), book.pages),
        egui::FontId::proportional(12.0),
        pal::muted(),
    );
    if resp.clicked() {
        open_book(book, asked);
    }
}

fn card(lib: &mut Library, ui: &mut egui::Ui, book: &Book, frac: Option<f32>, width: f32, asked: &mut Vec<LibAsked>) {
    // Compact card (Sayed, 27 Dec 2026): cover, full title (up to three lines), one
    // author/pages line, slim progress when started, one action row. No reserved empty
    // bands; every card the same height so the grid stays even.
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width + 28.0, 306.0), egui::Sense::click());
    // Calmer card (2 Jan 2027): cover, title and progress are the card; status and
    // tags controls appear on hover (or in the right-click menu below), instead of
    // every card carrying a management row. Pointer-in-rect, not resp.hovered(),
    // so moving onto the controls themselves keeps them standing.
    let pointer_in_card = ui.ctx().pointer_hover_pos().is_some_and(|p| rect.contains(p));
    let show_actions = pointer_in_card || lib.editing.as_deref() == Some(book.path.as_str());
    let mut menu_status: Option<Option<Status>> = None;
    let mut menu_tags = false;
    let mut menu_favorite = false;
    let status_now = lib.status_of(&book.path, frac);
    let favorite_now = lib.meta.get(&book.path).is_some_and(|m| m.favorite);
    resp.context_menu(|ui| {
        ui.label(strong(tl!("Book options").to_string(), 13.0));
        for st in [Status::Reading, Status::Finished, Status::UpNext] {
            if ui.selectable_label(status_now == Some(st), tl!(st.label())).clicked() {
                menu_status = Some(Some(st));
                ui.close();
            }
        }
        if ui.selectable_label(status_now.is_none(), tl!("No status")).clicked() {
            menu_status = Some(None);
            ui.close();
        }
        ui.separator();
        if ui.button(tl!("+ Tags")).clicked() {
            menu_tags = true;
            ui.close();
        }
        if ui.button(if favorite_now { tl!("Remove from Favorites") } else { tl!("Add to Favorites") }).clicked() {
            menu_favorite = true;
            ui.close();
        }
    });
    if let Some(status) = menu_status {
        lib.meta_mut(&book.path).status = status;
        lib.save();
    }
    if menu_tags {
        lib.tag_draft.clear();
        lib.editing = Some(book.path.clone());
    }
    if menu_favorite {
        lib.meta_mut(&book.path).favorite = !favorite_now;
        lib.save();
    }
    let hot = ui.ctx().animate_bool_with_time(resp.id.with("card-hover"), resp.hovered(), 0.12);
    let fill = pal::card().lerp_to_gamma(pal::card_hover(), hot);
    ui.painter().rect_filled(rect, 14.0, fill);
    ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(14.0))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let ui = &mut inner;
    ui.set_clip_rect(ui.clip_rect().intersect(rect.shrink(6.0)));
    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
    ui.set_width(width);
    ui.vertical_centered(|ui| match lib.covers.get(&book.path) {
        Some(tex) => {
            ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(102.0, 136.0))).corner_radius(6.0).bg_fill(pal::chip()));
        }
        None => {
            ui.allocate_ui_with_layout(egui::vec2(102.0, 136.0), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                ui.painter().rect_filled(ui.max_rect(), 8.0, pal::chip());
                ui.label(text(book.format_label().to_string(), 16.0, pal::muted()));
            });
        }
    });
    ui.add_space(8.0);
    // Title: ONE line, truncated (Sayed, 27 Dec 2026).
    ui.allocate_ui_with_layout(egui::vec2(width, 20.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        ui.add(egui::Label::new(strong(book.title.clone(), 14.0)).truncate().selectable(false));
    });
    let meta_line = if book.pages > 0 {
        format!("{} {} \u{b7} {}", book.pages, tl!("pages"), book.format_label())
    } else { book.format_label().to_string() };
    ui.allocate_ui_with_layout(egui::vec2(width, 18.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        ui.add(egui::Label::new(text(meta_line, 12.0, pal::muted())).truncate().selectable(false));
    });
    // Uniform card layout (Sayed, 28 Dec 2026): every card identical positions/sizes.
    // Progress bar + page/% always shown (0 when unstarted).
    let f = frac.unwrap_or(0.0).clamp(0.0, 1.0);
    ui.allocate_ui_with_layout(egui::vec2(width, 8.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        progress(ui, f, width);
    });
    ui.allocate_ui_with_layout(egui::vec2(width, 18.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        let page = (f * book.pages as f32).round() as usize;
        ui.label(text(format!("{} {} {} {} \u{b7} {}%", tl!("Page"), page, tl!("of"), book.pages, (f * 100.0).round() as u32), 11.0, pal::muted()));
    });
    if !show_actions {
        // At rest the row is quiet: only a status or tags the reader actually set,
        // as plain muted text, never controls. The 40px band stays reserved so
        // hovering never moves the grid.
        let status = lib.status_of(&book.path, frac);
        let tags = lib.meta.get(&book.path).map(|m| m.tags.clone()).unwrap_or_default();
        ui.allocate_ui_with_layout(egui::vec2(width, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let mut parts: Vec<String> = Vec::new();
            if let Some(s) = status {
                parts.push(tl!(s.label()).to_string());
            }
            if !tags.is_empty() {
                parts.push(tags.join(" · "));
            }
            if !parts.is_empty() {
                ui.add(egui::Label::new(text(parts.join("  ·  "), 12.0, pal::muted())).truncate().selectable(false));
            }
        });
    }
    if show_actions {
    ui.allocate_ui_with_layout(egui::vec2(width, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let status = lib.status_of(&book.path, frac);
        let status_label = status.map_or_else(|| tl!("Set status").to_string(), |s| tl!(s.label()).to_string());
        let status_w = (width * 0.58).floor();
        ui.scope(|ui| {
            ui.style_mut().spacing.button_padding = egui::vec2(12.0, 10.0);
            egui::ComboBox::from_id_salt(("card-status", &book.path))
                .selected_text(text(status_label, 13.0, pal::text()))
                .width(status_w)
                .height(40.0)
                .show_ui(ui, |ui| {
                    for st in [Status::Reading, Status::Finished, Status::UpNext] {
                        if ui.selectable_label(status == Some(st), tl!(st.label())).clicked() {
                            lib.meta_mut(&book.path).status = Some(st);
                            lib.save();
                        }
                    }
                    if ui.selectable_label(status.is_none(), tl!("No status")).clicked() {
                        lib.meta_mut(&book.path).status = None;
                        lib.save();
                    }
                });
        });
        let tags_w = width - status_w - 8.0;
        let tags_resp = ui.push_id("card-tags", |ui| {
            ui.add_sized([tags_w, 40.0], egui::Button::new(text(tl!("+ Tags").to_string(), 13.0, pal::text()))
                .fill(pal::chip()).stroke(egui::Stroke::new(1.0, pal::border())).corner_radius(8.0))
        }).inner;
        if tags_resp.clicked() {
            lib.tag_draft.clear();
            lib.editing = Some(book.path.clone());
        }
    });
    }
    // Favorite bookmark ON the card, top-right, one click toggles (Sayed, 27 Dec 2026).
    let fav = lib.meta.get(&book.path).is_some_and(|m| m.favorite);
    let mark_rect = egui::Rect::from_min_size(egui::pos2(rect.right() - 46.0, rect.top() + 10.0), egui::vec2(36.0, 36.0));
    let mark = ui.push_id("card-fav-mark", |ui| ui.interact(mark_rect, ui.id().with("fav"), egui::Sense::click())).inner;
    ui.painter().circle_filled(mark_rect.center(), 18.0, if fav { pal::accent() } else { pal::chip() });
    ui.painter().circle_stroke(mark_rect.center(), 18.0, egui::Stroke::new(1.0, pal::border()));
    {
        let c = mark_rect.center();
        let ink = if fav { pal::accent_text() } else { pal::text() };
        let pts = vec![
            egui::pos2(c.x - 5.0, c.y - 7.0), egui::pos2(c.x + 5.0, c.y - 7.0),
            egui::pos2(c.x + 5.0, c.y + 7.0), egui::pos2(c.x, c.y + 3.0),
            egui::pos2(c.x - 5.0, c.y + 7.0),
        ];
        if fav {
            ui.painter().add(egui::Shape::convex_polygon(pts, ink, egui::Stroke::NONE));
        } else {
            ui.painter().add(egui::Shape::closed_line(pts, egui::Stroke::new(1.6, ink)));
        }
    }
    if mark.on_hover_text(if fav { tl!("Remove from Favorites") } else { tl!("Add to Favorites") }).clicked() {
        lib.meta_mut(&book.path).favorite = !fav;
        lib.save();
    } else if resp.clicked() {
        open_book(book, asked);
    }
}

/// Whether a tool matches the Tools-page search `query` (already lowercased), by
/// its own name, its category, an item inside it, or a menu option's command name,
/// in English or the interface language. The note names the matched items, so the
/// card can say why it stands there; `None` note means the tool itself matched.
fn tool_search_match(query: &str, category: &str, g: &'static pdfcraft_engine::catalog::ToolGroup) -> Option<Option<String>> {
    let hit = |label: &str| label.to_lowercase().contains(query) || tl!(label).to_lowercase().contains(query);
    if hit(g.label) || hit(category) {
        return Some(None);
    }
    let mut matched: Vec<String> = Vec::new();
    for item in g.sections.iter().flat_map(|s| s.items.iter()) {
        let by_command = item.actions.iter().any(|id| {
            pdfcraft_engine::commands::command(id)
                .is_some_and(|spec| hit(spec.label) || crate::i18n::menu_label(spec.id, spec.label).to_lowercase().contains(query))
        });
        if hit(item.label) || by_command {
            matched.push(tl!(item.label).to_string());
        }
    }
    (!matched.is_empty()).then(|| Some(matched.into_iter().take(2).collect::<Vec<_>>().join(" · ")))
}

fn tools_view(lib: &mut Library, ui: &mut egui::Ui, data: &HomeData, asked: &mut Vec<LibAsked>) {
    // Header mirrors with direction: title at the reading start, actions opposite.
    let header_w = ui.available_width();
    let (header_rect, _) = ui.allocate_exact_size(egui::vec2(header_w, 56.0), egui::Sense::hover());
    let title_w = 460.0_f32.min(header_w * 0.5);
    let (title_rect, actions_rect) = if rtl() {
        (egui::Rect::from_min_size(egui::pos2(header_rect.right() - title_w, header_rect.top()), egui::vec2(title_w, 56.0)),
         egui::Rect::from_min_size(header_rect.min, egui::vec2(header_w - title_w, 56.0)))
    } else {
        (egui::Rect::from_min_size(header_rect.min, egui::vec2(title_w, 56.0)),
         egui::Rect::from_min_size(egui::pos2(header_rect.left() + title_w, header_rect.top()), egui::vec2(header_w - title_w, 56.0)))
    };
    let mut title_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect)
        .layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min })));
    title_ui.label(strong(tl!("Tools").to_string(), 28.0));
    title_ui.label(text(tl!("Every PDF tool, one place. The library stays the home.").to_string(), 13.0, pal::muted()));
    let mut actions_ui = ui.new_child(egui::UiBuilder::new().max_rect(actions_rect)
        .layout(if rtl() { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) }));
    actions_ui.spacing_mut().item_spacing.x = 10.0;
    if big_chip(&mut actions_ui, tl!("Pin a folder…")).clicked() {
        asked.push(LibAsked::PinFolder);
    }
    if big_chip(&mut actions_ui, tl!("Pin a tool…")).clicked() {
        asked.push(LibAsked::PinTools);
    }
    if actions_ui.add(egui::Button::new(text(tl!("Open file").to_string(), 14.0, pal::accent_text()).strong()).fill(pal::accent()).corner_radius(8.0).min_size(egui::vec2(140.0, 40.0))).clicked() {
        asked.push(LibAsked::OpenFile);
    }
    // Prominent search on the Tools page itself (2 Jan 2027): the catalogue is
    // large, and search used to live only inside an open book (Ctrl+K). Same
    // prominent framework field as the library search, so typing never fires
    // single-letter shortcuts.
    ui.add_space(16.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 54.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            TextField::search(tl!("Search tools…"), Bind::bound(&mut lib.tools_search))
                .placeholder(tl!("Search tools…"))
                .role(craft::theme::TypeRole::BodyLarge)
                .sizing(Sizing::Fill)
                .show(ui);
        },
    );
    let query = lib.tools_search.trim().to_lowercase();
    let searching = !query.is_empty();
    if !searching && !data.pinned_tools.is_empty() {
        ui.add_space(24.0);
        ui.label(strong(tl!("Pinned Tools").to_string(), 17.0));
        ui.add_space(10.0);
        let card_w = tool_card_width(ui);
        let cols = (((ui.available_width() - 18.0) + 16.0) / (card_w + 32.0 + 16.0)).floor().max(1.0) as usize;
        for row in data.pinned_tools.chunks(cols) {
            let row_w = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(row_w, 168.0), if rtl() { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(16.0, 16.0);
                for id in row {
                    if let Some(g) = pdfcraft_engine::catalog::group(id) {
                        ui.push_id(("pinned-tool", g.id), |ui| tool_card(ui, g, true, card_w, None, asked));
                    }
                }
            });
            ui.add_space(16.0);
        }
    }
    let mut any_tool_shown = false;
    for category in pdfcraft_engine::catalog::TOOL_CATEGORIES.iter().filter(|c| lib.tools_category.is_none_or(|picked| picked == c.label)) {
        // While searching, only matching tools stand, under their category; a
        // category with no match does not leave an empty heading behind.
        let shown: Vec<(&'static pdfcraft_engine::catalog::ToolGroup, Option<String>)> = category
            .groups
            .iter()
            .filter_map(|id| pdfcraft_engine::catalog::group(id))
            .filter_map(|g| {
                if !searching {
                    return Some((g, None));
                }
                tool_search_match(&query, category.label, g).map(|note| (g, note))
            })
            .collect();
        if shown.is_empty() {
            continue;
        }
        any_tool_shown = true;
        ui.add_space(24.0);
        ui.label(strong(tl!(category.label).to_string(), 17.0));
        ui.add_space(10.0);
        let card_w = tool_card_width(ui);
        let cols = (((ui.available_width() - 18.0) + 16.0) / (card_w + 32.0 + 16.0)).floor().max(1.0) as usize;
        for row in shown.chunks(cols) {
            let row_w = ui.available_width();
            ui.allocate_ui_with_layout(egui::vec2(row_w, 112.0), if rtl() { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(16.0, 16.0);
                for (g, note) in row {
                    ui.push_id(("tool", g.id), |ui| tool_card(ui, g, false, card_w, note.as_deref(), asked));
                }
            });
            ui.add_space(16.0);
        }
    }
    if searching && !any_tool_shown {
        ui.add_space(24.0);
        ui.label(text(tl!("No tools match your search.").to_string(), 14.0, pal::muted()));
    }
    if !searching && !data.recent.is_empty() {
        ui.add_space(24.0);
        ui.label(strong(tl!("Recent").to_string(), 17.0));
        ui.add_space(8.0);
        for (name, path, note) in &data.recent {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(text(name.clone(), 14.0, pal::text())).fill(pal::card()).corner_radius(8.0)).clicked() {
                    asked.push(LibAsked::Open(path.clone()));
                }
                ui.label(text(note.clone(), 12.0, pal::muted()));
            });
        }
    }
    for (folder, files) in if searching { &[][..] } else { &data.folders[..] } {
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.label(strong(folder.clone(), 15.0));
            if chip(ui, tl!("Unpin"), false).clicked() {
                asked.push(LibAsked::UnpinFolder(folder.clone()));
            }
        });
        for (name, path) in files.iter().take(10) {
            if ui.add(egui::Button::new(text(name.clone(), 13.0, pal::muted())).fill(pal::card()).corner_radius(8.0)).clicked() {
                asked.push(LibAsked::Open(path.clone()));
            }
        }
    }
    ui.add_space(24.0);
    ui.label(text(tl!("Privacy").to_string(), 11.0, pal::muted()));
    ui.label(text(tl!("Raff works offline. No telemetry, no account, and no cloud processing unless you add a provider.").to_string(), 13.0, pal::muted()));
}

/// Inner width for a tool card so a whole number of columns fits the available width
/// exactly: fixed 200px cards left the last column clipped at the right edge when the
/// sidebar (and the tools panel) narrowed the main area.
fn tool_card_width(ui: &egui::Ui) -> f32 {
    let avail = ui.available_width();
    let gap = 16.0;
    // Frame adds 16px inner margin each side (plus its stroke) around the inner width.
    let frame_extra = 34.0;
    let target = 200.0 + frame_extra;
    let cols = ((avail + gap) / (target + gap)).floor().max(1.0);
    ((avail - (cols - 1.0) * gap) / cols - frame_extra).clamp(140.0, 220.0)
}

fn tool_card(ui: &mut egui::Ui, g: &'static pdfcraft_engine::catalog::ToolGroup, unpinnable: bool, width: f32, note: Option<&str>, asked: &mut Vec<LibAsked>) {
    // Whole card selects the tool (Unpin chip inside keeps its click); uniform height.
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width + 32.0, if unpinnable { 168.0 } else { 112.0 }), egui::Sense::click());
    let fill = if resp.hovered() { pal::card_hover() } else { pal::card() };
    ui.painter().rect_filled(rect, 12.0, fill);
    ui.painter().rect_stroke(rect, 12.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink(16.0))
            .layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min })),
    );
    inner.set_width(width);
    use craft::ui::contract::Show as _;
    // Stitch tool card: icon in a lime-dark square, title/description beside it.
    let head = inner.allocate_ui_with_layout(egui::vec2(width, 44.0), if rtl() { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }, |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
        ui.painter().rect_filled(icon_rect, 8.0, pal::accent_container());
        let mut icon_ui = ui.new_child(egui::UiBuilder::new().max_rect(icon_rect.shrink(9.0)).layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
        craft::ui::display::Icon::new(craft::ui::primitives::IconSpec::svg(craft::behavior::IconId::new(g.icon)).color(craft::ui::style::StyleColor(pal::accent()))).show(&mut icon_ui);
        ui.with_layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min }), |ui| {
            ui.set_width(width - 52.0);
            ui.add(egui::Label::new(strong(tl!(g.label).to_string(), 15.0)).truncate());
            // While searching, the card says what matched; otherwise its first items.
            let description = note.map(str::to_string).unwrap_or_else(|| {
                g.sections.first().map(|s| s.items.iter().take(3).map(|i| tl!(i.label)).collect::<Vec<_>>().join(" · ")).unwrap_or_default()
            });
            if !description.is_empty() {
                ui.add(egui::Label::new(text(description, 12.0, pal::muted())).wrap());
            }
        });
    });
    let _ = head;
    if unpinnable {
        // Divider + Unpin pinned inside the card bottom (never overflowing).
        let div_y = rect.bottom() - 52.0;
        ui.painter().line_segment([egui::pos2(rect.left() + 16.0, div_y), egui::pos2(rect.right() - 16.0, div_y)],
            egui::Stroke::new(1.0, pal::border()));
        let chip_rect = egui::Rect::from_min_size(egui::pos2(if rtl() { rect.left() + 16.0 } else { rect.right() - 16.0 - 64.0 }, rect.bottom() - 44.0), egui::vec2(64.0, 28.0));
        let mut chip_ui = ui.new_child(egui::UiBuilder::new().max_rect(chip_rect)
            .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)));
        if chip(&mut chip_ui, tl!("Unpin"), false).clicked() {
            asked.push(LibAsked::UnpinTool(g.id));
        }
    }
    if resp.clicked() {
        asked.push(LibAsked::SelectTool(g.id));
    }
}


// ------------------------------------------------------------ local features

/// Reading statistics page: today, totals, streak, the last week, and the
/// books that took the most time. All of it is this device's own numbers.
fn stats_view(lib: &mut Library, ui: &mut egui::Ui) {
    ui.label(strong(tl!("Reading statistics").to_string(), 28.0));
    ui.add_space(4.0);
    ui.label(text(
        tl!("Kept only on this device, in your library file. Nothing is sent anywhere.").to_string(),
        13.0,
        pal::muted(),
    ));
    ui.add_space(20.0);
    let stats = &lib.stats;
    let today = stats.today();
    let cards: [(String, String); 4] = [
        (tl!("Today").to_string(), crate::home::local::human_duration(today.seconds)),
        (tl!("Pages today").to_string(), today.pages.to_string()),
        (tl!("Day streak").to_string(), stats.streak().to_string()),
        (tl!("Total reading time").to_string(), crate::home::local::human_duration(stats.total_seconds())),
    ];
    let avail = ui.available_width();
    let cols = if avail > 760.0 { 4 } else { 2 };
    let card_w = (avail - (cols as f32 - 1.0) * 16.0) / cols as f32;
    for row in cards.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(16.0, 16.0);
            for (label, value) in row {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(card_w, 104.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 14.0, pal::card());
                ui.painter().rect_stroke(rect, 14.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
                let mut inner = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink(18.0))
                        .layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min })),
                );
                inner.label(text(label.clone(), 13.0, pal::muted()));
                inner.add_space(6.0);
                inner.label(text(value.clone(), 28.0, pal::text()).strong());
            }
        });
        ui.add_space(16.0);
    }
    ui.label(text(
        format!(
            "{} {} · {} {} · {} {}",
            tl!("Total pages"),
            stats.total_pages(),
            tl!("Sessions"),
            stats.sessions,
            tl!("Books in library"),
            lib.books.len()
        ),
        13.0,
        pal::muted(),
    ));
    ui.add_space(24.0);
    ui.label(strong(tl!("Last 7 days").to_string(), 17.0));
    ui.add_space(10.0);
    let days = stats.last_days(7);
    let peak = days.iter().map(|(_, d)| d.seconds).max().unwrap_or(0).max(1);
    for (key, day) in &days {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.allocate_ui_with_layout(egui::vec2(96.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.label(text(key.clone(), 12.0, pal::muted()));
            });
            let bar_w = (ui.available_width() - 220.0).clamp(80.0, 520.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 14.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 4.0, pal::border());
            let mut fill = rect;
            fill.set_width(rect.width() * (day.seconds as f32 / peak as f32));
            if rtl() {
                fill = egui::Rect::from_min_size(egui::pos2(rect.right() - fill.width(), rect.top()), fill.size());
            }
            ui.painter().rect_filled(fill, 4.0, pal::accent());
            ui.label(text(
                format!("{} · {} {}", crate::home::local::human_duration(day.seconds), day.pages, tl!("pages")),
                12.0,
                pal::muted(),
            ));
        });
        ui.add_space(6.0);
    }
    let mut top: Vec<(&String, &u64)> = stats.book_seconds.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1));
    if !top.is_empty() {
        ui.add_space(18.0);
        ui.label(strong(tl!("Most read").to_string(), 17.0));
        ui.add_space(8.0);
        for (path, seconds) in top.into_iter().take(8) {
            let title = lib
                .books
                .iter()
                .find(|b| &b.path == path)
                .map(|b| b.title.clone())
                .unwrap_or_else(|| {
                    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone())
                });
            ui.horizontal(|ui| {
                ui.label(text(title, 14.0, pal::text()));
                ui.label(text(crate::home::local::human_duration(*seconds), 13.0, pal::accent()));
            });
            ui.add_space(4.0);
        }
    }
    if stats.total_seconds() == 0 {
        ui.add_space(12.0);
        ui.label(text(tl!("Open a book and read a little; your time and pages will show here.").to_string(), 14.0, pal::muted()));
    }
}

/// Search inside every library book at once: the query, a clear progress
/// state while the books are read, and results that open at the hit.
fn search_all_view(lib: &mut Library, ui: &mut egui::Ui, asked: &mut Vec<LibAsked>) {
    // A finished search lands here.
    if let Some(rx) = &lib.search_all_rx {
        if let Ok((query, hits)) = rx.try_recv() {
            lib.search_all_results = hits;
            lib.search_all_done_for = query;
            lib.search_all_searching = false;
            lib.search_all_rx = None;
        }
    }
    ui.label(strong(tl!("Search in all books").to_string(), 28.0));
    ui.add_space(4.0);
    ui.label(text(
        format!("{} {}", tl!("Searches the full text of every book in your library, on this device."), lib.books.len()),
        13.0,
        pal::muted(),
    ));
    ui.add_space(16.0);
    let mut run = false;
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 54.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let field_w = (ui.available_width() - 150.0).max(200.0);
        ui.allocate_ui_with_layout(egui::vec2(field_w, 54.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            TextField::search(tl!("Search inside all books…"), Bind::bound(&mut lib.search_all_query))
                .placeholder(tl!("Search inside all books…"))
                .role(craft::theme::TypeRole::BodyLarge)
                .sizing(Sizing::Fill)
                .show(ui);
        });
        if ui
            .add(
                egui::Button::new(text(tl!("Search").to_string(), 15.0, pal::accent_text()).strong())
                    .fill(pal::accent())
                    .corner_radius(10.0)
                    .min_size(egui::vec2(130.0, 48.0)),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            run = true;
        }
    });
    if run && lib.search_all_query.trim().chars().count() >= 2 && !lib.search_all_searching {
        start_search_all(lib);
    }
    ui.add_space(14.0);
    if lib.search_all_searching {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(text(tl!("Searching inside your books…").to_string(), 14.0, pal::muted()));
        });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
        return;
    }
    if lib.search_all_done_for.is_empty() {
        ui.label(text(tl!("Type a word or phrase and press Search.").to_string(), 14.0, pal::muted()));
        return;
    }
    ui.label(text(
        format!("{} {} «{}»", lib.search_all_results.len(), tl!("results for"), lib.search_all_done_for),
        14.0,
        pal::muted(),
    ));
    ui.add_space(10.0);
    if lib.search_all_results.is_empty() {
        ui.label(text(tl!("No book in your library contains that text.").to_string(), 14.0, pal::muted()));
        return;
    }
    for hit in lib.search_all_results.clone() {
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 92.0), egui::Sense::click());
        let fill = if resp.hovered() { pal::card_hover() } else { pal::card() };
        ui.painter().rect_filled(rect, 12.0, fill);
        ui.painter().rect_stroke(rect, 12.0, egui::Stroke::new(1.0, pal::border()), egui::StrokeKind::Inside);
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(18.0, 12.0)))
                .layout(egui::Layout::top_down(if rtl() { egui::Align::Max } else { egui::Align::Min })),
        );
        inner.set_clip_rect(inner.clip_rect().intersect(rect.shrink(4.0)));
        inner.with_layout(if rtl() { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) }, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.add(egui::Label::new(strong(hit.title.clone(), 15.0)).truncate());
            ui.label(text(
                format!("{} {}", if hit.reader { tl!("Chapter") } else { tl!("Page") }, hit.page + 1),
                12.0,
                pal::accent(),
            ));
        });
        inner.add_space(4.0);
        inner.add(egui::Label::new(text(hit.snippet.clone(), 13.0, pal::muted())).wrap());
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            asked.push(LibAsked::OpenAt { path: hit.path.clone(), reader: hit.reader, page: hit.page });
        }
        ui.add_space(10.0);
    }
}

fn start_search_all(lib: &mut Library) {
    let query = lib.search_all_query.trim().to_string();
    let books = lib.books.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    lib.search_all_searching = true;
    lib.search_all_rx = Some(rx);
    std::thread::spawn(move || {
        let hits = search_books(&books, &query);
        let _ = tx.send((query, hits));
    });
}

/// Text folded for searching: case, Arabic diacritics/tatweel and the hamza
/// forms a reader types interchangeably.
pub(crate) fn fold(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}' | '\u{0670}'))
        .flat_map(|c| match c {
            'أ' | 'إ' | 'آ' => vec!['ا'],
            'ى' => vec!['ي'],
            'ة' => vec!['ه'],
            other => other.to_lowercase().collect(),
        })
        .collect()
}

pub(crate) fn snippet_around(text: &str, needle_folded: &str) -> Option<String> {
    let folded = fold(text);
    let at = folded.find(needle_folded)?;
    // Map the folded byte offset back to a char window in the original; the
    // fold keeps one char per char except case expansions, close enough for
    // a snippet and never panics on a boundary.
    let char_at = folded[..at].chars().count();
    let chars: Vec<char> = text.chars().collect();
    let start = char_at.saturating_sub(70);
    let end = (char_at + needle_folded.chars().count() + 90).min(chars.len());
    let mut snippet: String = chars[start..end].iter().collect();
    snippet = snippet.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(format!("{}{}{}", if start > 0 { "…" } else { "" }, snippet, if end < chars.len() { "…" } else { "" }))
}

/// Full-text search over `books` (PDF page text; EPUB/CBZ/MOBI/TXT chapters).
/// At most 20 hits per book and 200 in all, so one huge book cannot flood it.
pub fn search_books(books: &[Book], query: &str) -> Vec<SearchHit> {
    let needle = fold(query.trim());
    if needle.chars().count() < 2 {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for book in books {
        if hits.len() >= 200 {
            break;
        }
        let mut per_book = 0;
        if book.epub {
            let ext = std::path::Path::new(&book.path)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let Ok(bytes) = std::fs::read(&book.path) else { continue };
            let Ok(parsed) = pdfcraft_epub::parse_book(&bytes, &ext, &book.title) else { continue };
            let linear: Vec<usize> = parsed.chapters.iter().enumerate().filter(|(_, c)| c.linear).map(|(i, _)| i).collect();
            for (chapter_no, &ci) in linear.iter().enumerate() {
                if per_book >= 20 {
                    break;
                }
                let text = parsed.chapters[ci].blocks.iter().map(|b| b.text()).collect::<Vec<_>>().join("\n");
                if let Some(snippet) = snippet_around(&text, &needle) {
                    hits.push(SearchHit { path: book.path.clone(), title: book.title.clone(), reader: true, page: chapter_no, snippet });
                    per_book += 1;
                }
            }
        } else {
            let Ok(bytes) = std::fs::read(&book.path) else { continue };
            let mut renderer =
                pdfcraft_render::PageRenderer::new(Arc::new(bytes), pdfcraft_render::RenderConfig::default().on_screen());
            for page in 0..renderer.page_count() {
                if per_book >= 20 {
                    break;
                }
                let Ok(text) = renderer.filtered_text(page, pdfcraft_render::text::TextFilter::default()) else { continue };
                if let Some(snippet) = snippet_around(&text.plain_text(), &needle) {
                    hits.push(SearchHit { path: book.path.clone(), title: book.title.clone(), reader: false, page, snippet });
                    per_book += 1;
                }
            }
        }
    }
    hits
}

impl PdfCraftApp {
    /// One statistics tick (called every frame): time with a book open counts,
    /// a page/chapter change counts a page, and the file is written at most
    /// every ten seconds. Also lands a pending search-result page jump.
    pub fn stats_tick(&mut self) {
        let now = std::time::Instant::now();
        let current: Option<(String, usize)> = if let Some(reader) = &self.epub_reader {
            Some((reader.path.clone(), reader.chapter))
        } else if let Some((index, id)) = self.active_ids() {
            let path = self.session.get(id).and_then(|d| d.path.clone());
            let page = self.views.get(index).map(|v| v.current()).unwrap_or(0);
            path.map(|p| (p, page))
        } else {
            None
        };
        let mut lib = self.library.borrow_mut();
        lib.load();
        if let Some((path, page)) = &lib.pending_jump.clone() {
            if let Some(index) = self.views.iter().position(|v| {
                self.session.get(v.id).and_then(|d| d.path.as_deref()).is_some_and(|p| p == path)
            }) {
                if let Some(view) = self.views.get_mut(index) {
                    view.go_to_page(*page);
                }
                lib.pending_jump = None;
            }
        }
        let Some((path, page)) = current else {
            lib.stats_tick = None;
            lib.stats_seen = None;
            return;
        };
        if lib.stats_seen.as_ref().is_some_and(|(seen_path, seen_page)| seen_path == &path && *seen_page != page) {
            lib.stats.add_page();
        }
        if lib.stats_seen.as_ref().map(|(p, _)| p) != Some(&path) {
            lib.stats.sessions += 1;
        }
        lib.stats_seen = Some((path.clone(), page));
        let elapsed = lib.stats_tick.map(|t| now.duration_since(t).as_secs()).unwrap_or(0);
        if elapsed > 0 {
            // A frame gap over a minute is the app asleep/backgrounded, not reading.
            let counted = elapsed.min(60);
            lib.stats.add_seconds(Some(&path), counted);
            lib.stats_unsaved_seconds += counted;
            lib.stats_tick = Some(now);
            if lib.stats_unsaved_seconds >= 10 {
                lib.stats_unsaved_seconds = 0;
                lib.save();
            }
        } else if lib.stats_tick.is_none() {
            lib.stats_tick = Some(now);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_page_search_matches_names_items_and_image_options() {
        let export = pdfcraft_engine::catalog::group("export").expect("export group");
        // The tool's own name, and an item inside another tool.
        assert_eq!(tool_search_match("export", "Create & Edit", export), Some(None));
        let organize = pdfcraft_engine::catalog::group("organize").expect("organize group");
        let by_item = tool_search_match("split", "Create & Edit", organize).expect("Split is inside Organize");
        assert!(by_item.is_some_and(|note| note.contains("Split")));
        // The grouped Images options are findable by their clear names.
        let by_option = tool_search_match("pictures inside", "Create & Edit", export).expect("Pictures inside the PDF is an Images option");
        assert!(by_option.is_some_and(|note| note.contains("Images")));
        assert_eq!(tool_search_match("no such tool anywhere", "Create & Edit", export), None);
    }

    #[test]
    fn status_cycles_through_none_and_the_queue() {
        assert_eq!(next_status(None), Some(Status::UpNext));
        assert_eq!(next_status(Some(Status::UpNext)), Some(Status::Reading));
        assert_eq!(next_status(Some(Status::Reading)), Some(Status::Finished));
        assert_eq!(next_status(Some(Status::Finished)), None);
    }

    #[test]
    fn legacy_up_next_default_migrates_to_unset() {
        let legacy: BookMeta = serde_json::from_str(r#"{"tags":[],"status":"up-next"}"#).unwrap_or_default();
        assert_eq!(legacy.status, None);
        let explicit: BookMeta = serde_json::from_str(r#"{"tags":[],"status":"up-next-set"}"#).unwrap_or_default();
        assert_eq!(explicit.status, Some(Status::UpNext));
        let absent: BookMeta = serde_json::from_str(r#"{"tags":[]}"#).unwrap_or_default();
        assert_eq!(absent.status, None);
    }

    /// Regression (27 Dec 2026): Home hosted in a left-to-right pane Ui laid the sidebar
    /// horizontally across the top. Render headlessly in that same hostile layout and
    /// assert the sidebar stacks vertically on the left and main content sits right of it.
    #[test]
    fn home_layout_stacks_sidebar_left_and_main_right() {
        let ctx = egui::Context::default();
        let mut lib = Library::default();
        let progress = HashMap::new();
        let data = HomeData { recent: Vec::new(), pinned_tools: Vec::new(), folders: Vec::new(), reading_order: Vec::new(), dark: true };
        let mut asked = Vec::new();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            ..Default::default()
        };
        let mut texts: Vec<(String, egui::Pos2)> = Vec::new();
        for _ in 0..2 {
            let mut out = ctx.run_ui(input.clone(), |root| {
                // Hostile parent: left-to-right, like the pane Ui that hosts Home.
                let mut ui = egui::Ui::new(
                    root.ctx().clone(),
                    egui::Id::new("hostile-parent"),
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)))
                        .layout(egui::Layout::left_to_right(egui::Align::Min)),
                );
                show(&mut lib, &mut ui, &progress, &data, &mut asked);
            });
            texts = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos)),
                    _ => None,
                })
                .collect();
            // No renderer here to upload textures: drop the frame's texture changes.
            out.textures_delta.clear();
        }
        let find = |name: &str| texts.iter().filter(|(t, _)| t == name).map(|(_, p)| *p).collect::<Vec<_>>();
        let raff = find("RAFF");
        assert_eq!(raff.len(), 1, "texts: {texts:?}");
        // Wordmark sits right of the shelf mark, still inside the sidebar at the top.
        assert!(raff[0].x < 120.0 && raff[0].y < 80.0, "RAFF top-left: {:?}", raff[0]);
        // Nav items stack vertically inside the 240px sidebar.
        let settings = find("Settings");
        assert_eq!(settings.len(), 1);
        assert!(settings[0].x < 240.0 && settings[0].y > 700.0, "Settings pinned sidebar bottom: {:?}", settings[0]);
        let tools = find("Tools");
        assert_eq!(tools.len(), 1);
        assert!(tools[0].x < 240.0 && tools[0].y > raff[0].y + 100.0, "Tools below wordmark in sidebar: {:?}", tools[0]);
        // Main "My Library" title is right of the sidebar, near the top.
        let library = find("My Library");
        assert!(library.iter().any(|p| p.x > 240.0 && p.y < 200.0), "main My Library title right of sidebar: {library:?}");
        assert!(library.iter().any(|p| p.x < 240.0), "sidebar My Library nav present: {library:?}");
    }

    #[test]
    fn importing_books_never_touches_the_library_folder() {
        // Regression (1 Jan 2027): Import Books replaced the chosen library folder
        // with the imported book's folder. Import now only grows the imported list.
        let picked = vec![
            PathBuf::from("/elsewhere/novel.pdf"),
            PathBuf::from("/elsewhere/notes.txt"),
            PathBuf::from("/elsewhere/novel.pdf"),
            PathBuf::from("/other/book.EPUB"),
        ];
        let imported = add_imported(&["/kept/old.pdf".to_string()], &picked);
        assert_eq!(imported, ["/kept/old.pdf", "/elsewhere/novel.pdf", "/elsewhere/notes.txt", "/other/book.EPUB"]);
        let file = LibraryFile { folder: Some("/books".into()), imported, ..Default::default() };
        let back: LibraryFile = serde_json::from_str(&serde_json::to_string(&file).unwrap_or_default()).unwrap_or_default();
        assert_eq!(back.folder.as_deref(), Some("/books"), "folder survives import + save/load");
        assert_eq!(back.imported.len(), 4);
    }

    #[test]
    fn library_file_round_trips() {
        let mut file = LibraryFile { folder: Some("/books".into()), books: HashMap::new(), ..Default::default() };
        file.books.insert(
            "/books/ux.pdf".into(),
            BookMeta { tags: vec!["UX".into(), "UI".into()], favorite: true, status: Some(Status::Reading), ..Default::default() },
        );
        let text = serde_json::to_string(&file).unwrap_or_default();
        let back: LibraryFile = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(back.folder.as_deref(), Some("/books"));
        assert_eq!(back.books["/books/ux.pdf"].tags.len(), 2);
        assert!(back.books["/books/ux.pdf"].favorite);
    }

    #[test]
    fn search_books_finds_text_inside_reader_formats() {
        let dir = std::env::temp_dir().join(format!("raff-search-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let txt = dir.join("notes.txt");
        std::fs::write(&txt, "Chapter 1\n\nThe brave reader opened the heavy door.\n\nChapter 2\n\nNothing about doors here.").unwrap();
        let book = Book {
            path: txt.to_string_lossy().into_owned(),
            title: "Notes".into(),
            author: None,
            pages: 2,
            epub: true,
            format: "TXT".into(),
            mtime: 0,
        };
        let hits = search_books(&[book], "BRAVE reader");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].page, 0);
        assert!(hits[0].snippet.contains("brave reader"), "{}", hits[0].snippet);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
