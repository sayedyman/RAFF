//! Raff library: one folder of books shown as a cover grid on Home.
//!
//! Books stay where they are in the chosen folder (referenced, never copied). The folder,
//! per-book tags and reading status persist in `library.json` in the app config folder.
//! Covers are first-page renders made on the job queue and cached as textures for the session;
//! reading progress comes from the app's last-view records.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::host::PickRequest;
use craft::host::queue::Priority;
use serde::{Deserialize, Serialize};

use crate::PdfCraftApp;

/// Most books one scan keeps, so a huge folder can't stall Home.
const MAX_BOOKS: usize = 2_000;
/// Directory entries read per scan.
const MAX_ENTRIES: usize = 50_000;
/// Cover render width in pixels.
const COVER_W: f32 = 240.0;

/// Where a book stands in the reader's queue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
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
    fn next(self) -> Self {
        match self {
            Status::UpNext => Status::Reading,
            Status::Reading => Status::Finished,
            Status::Finished => Status::UpNext,
        }
    }
}

/// What the reader set on a book; kept in `library.json` keyed by absolute path.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BookMeta {
    pub tags: Vec<String>,
    pub status: Status,
}

/// The persisted library file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct LibraryFile {
    folder: Option<String>,
    books: HashMap<String, BookMeta>,
}

/// A book found in the library folder.
#[derive(Clone, Debug)]
pub struct Book {
    pub path: String,
    pub title: String,
    pub author: Option<String>,
    pub pages: usize,
    pub epub: bool,
}

/// One scanned book plus its rendered cover, from the scan job.
pub struct Scanned {
    book: Book,
    cover: Option<(usize, usize, Vec<u8>)>,
}

/// What the library section asked Home to do.
pub enum LibAsked {
    ChooseFolder,
    Open(String),
    EpubNotice,
}

/// Library state on the app. Interior fields the Home closure edits live here; the closure
/// holds an `Rc<RefCell<Library>>` clone because start-screen sections cannot borrow the app.
#[derive(Default)]
pub struct Library {
    pub folder: Option<String>,
    pub books: Vec<Book>,
    pub meta: HashMap<String, BookMeta>,
    covers: HashMap<String, egui::TextureHandle>,
    pub scanning: bool,
    loaded: bool,
    pub search: String,
    pub filter_tag: String,
    pub filter_status: Option<Status>,
    pub editing: Option<String>,
    pub tag_draft: String,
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
        let Ok(text) = std::fs::read_to_string(&file) else { return };
        if let Ok(saved) = serde_json::from_str::<LibraryFile>(&text) {
            self.folder = saved.folder;
            self.meta = saved.books;
        }
    }

    pub fn save(&self) {
        let Some(file) = config_file() else { return };
        let saved = LibraryFile { folder: self.folder.clone(), books: self.meta.clone() };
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

    fn status_of(&self, path: &str, progress: Option<f32>) -> Status {
        let set = self.meta.get(path).map(|m| m.status).unwrap_or_default();
        // A book with reading progress that was never marked is being read.
        if set == Status::UpNext && progress.is_some_and(|p| p > 0.0 && p < 1.0) { Status::Reading } else { set }
    }
}

/// Scan `folder` recursively for PDF/EPUB books, reading metadata and rendering PDF covers.
/// Runs on the job queue; a book that cannot be read still lists by file name.
fn scan(folder: &str) -> Vec<Scanned> {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut stack = vec![PathBuf::from(folder)];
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
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf") || e.eq_ignore_ascii_case("epub")) {
                paths.push(path);
            }
        }
    }
    paths.sort();
    paths.iter().map(|p| scan_one(p)).collect()
}

fn scan_one(path: &Path) -> Scanned {
    let path_str = path.to_string_lossy().into_owned();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path_str.clone());
    let epub = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("epub"));
    if epub {
        return Scanned { book: Book { path: path_str, title: stem, author: None, pages: 0, epub: true }, cover: None };
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Scanned { book: Book { path: path_str, title: stem, author: None, pages: 0, epub: false }, cover: None };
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
            Some((out.width as usize, out.height as usize, out.rgba.to_vec()))
        } else {
            None
        }
    } else {
        None
    };
    Scanned { book: Book { path: path_str, title, author, pages, epub: false }, cover }
}

impl PdfCraftApp {
    /// Load the library file and start a scan if a folder is set and none ran yet.
    pub fn library_start(&mut self) {
        let (folder, need) = {
            let mut lib = self.library.borrow_mut();
            lib.load();
            let need = lib.folder.is_some() && lib.books.is_empty() && !lib.scanning;
            (lib.folder.clone(), need)
        };
        if need {
            if let Some(folder) = folder {
                self.library_scan(folder);
            }
        }
        self.library_poll();
    }

    fn library_scan(&mut self, folder: String) {
        self.library.borrow_mut().scanning = true;
        self.library_jobs.submit((), Priority::BACKGROUND, move |_| {
            pdfcraft_engine::guard(|| scan(&folder)).unwrap_or_default()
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
            app.library_scan(folder);
        });
        #[cfg(target_arch = "wasm32")]
        self.notify_tr("The library needs the desktop app");
    }
}

/// Draw the library section. `progress` maps absolute path to read fraction (0..=1).
/// Returns what the reader asked for; Home dispatches it after the screen is shown.
pub fn show(lib: &mut Library, ui: &mut egui::Ui, progress: &HashMap<String, f32>, asked: &mut Vec<LibAsked>) {
    ui.horizontal(|ui| {
        ui.heading(tl!("Library"));
        if ui.button(tl!("Choose books folder…")).clicked() {
            asked.push(LibAsked::ChooseFolder);
        }
        if let Some(folder) = &lib.folder {
            ui.label(folder.as_str());
        }
        if lib.scanning {
            ui.spinner();
            ui.label(tl!("Scanning your books…"));
        }
    });
    if lib.folder.is_none() {
        ui.label(tl!("Choose the folder where your books live. Raff shows them here as a library; the files stay where they are."));
        return;
    }
    // Filters: search, tag, status.
    ui.horizontal_wrapped(|ui| {
        ui.label(tl!("Search"));
        ui.text_edit_singleline(&mut lib.search);
        let tags = lib.all_tags();
        egui::ComboBox::from_id_salt("raff-filter-tag")
            .selected_text(if lib.filter_tag.is_empty() { tl!("All tags").to_string() } else { lib.filter_tag.clone() })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut lib.filter_tag, String::new(), tl!("All tags"));
                for tag in &tags {
                    ui.selectable_value(&mut lib.filter_tag, tag.clone(), tag);
                }
            });
        egui::ComboBox::from_id_salt("raff-filter-status")
            .selected_text(lib.filter_status.map(|s| tl!(s.label()).to_string()).unwrap_or_else(|| tl!("All").to_string()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut lib.filter_status, None, tl!("All"));
                for status in [Status::Reading, Status::Finished, Status::UpNext] {
                    ui.selectable_value(&mut lib.filter_status, Some(status), tl!(status.label()));
                }
            });
    });
    // Tag editor for the book being edited.
    if let Some(path) = lib.editing.clone() {
        ui.horizontal(|ui| {
            ui.label(tl!("Tags (comma separated)"));
            ui.text_edit_singleline(&mut lib.tag_draft);
            if ui.button(tl!("Save tags")).clicked() {
                let tags: Vec<String> =
                    lib.tag_draft.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
                lib.meta_mut(&path).tags = tags;
                lib.editing = None;
                lib.save();
            }
            if ui.button(tl!("Cancel")).clicked() {
                lib.editing = None;
            }
        });
    }
    let search = lib.search.to_lowercase();
    let shown: Vec<Book> = lib
        .books
        .iter()
        .filter(|b| {
            let meta = lib.meta.get(&b.path);
            let tag_ok = lib.filter_tag.is_empty() || meta.is_some_and(|m| m.tags.contains(&lib.filter_tag));
            let status_ok = lib.filter_status.is_none_or(|s| lib.status_of(&b.path, progress.get(&b.path).copied()) == s);
            let search_ok = search.is_empty()
                || b.title.to_lowercase().contains(&search)
                || b.author.as_deref().is_some_and(|a| a.to_lowercase().contains(&search));
            tag_ok && status_ok && search_ok
        })
        .cloned()
        .collect();
    if shown.is_empty() && !lib.scanning {
        ui.label(tl!("No books match. Add PDF or EPUB files to the folder, or clear the filters."));
    }
    ui.horizontal_wrapped(|ui| {
        for book in &shown {
            card(lib, ui, book, progress.get(&book.path).copied(), asked);
        }
    });
}

fn card(lib: &mut Library, ui: &mut egui::Ui, book: &Book, progress: Option<f32>, asked: &mut Vec<LibAsked>) {
    ui.vertical(|ui| {
        ui.set_width(170.0);
        // Cover, or a plain placeholder naming the format.
        let cover_resp = match lib.covers.get(&book.path) {
            Some(tex) => ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), egui::vec2(150.0, 200.0))).sense(egui::Sense::click())),
            None => ui.add_sized([150.0, 200.0], egui::Button::new(if book.epub { "EPUB" } else { "PDF" })),
        };
        if cover_resp.clicked() {
            if book.epub {
                asked.push(LibAsked::EpubNotice);
            } else {
                asked.push(LibAsked::Open(book.path.clone()));
            }
        }
        ui.label(egui::RichText::new(&book.title).strong());
        if let Some(author) = &book.author {
            ui.label(author.as_str());
        }
        if book.epub {
            ui.label(tl!("EPUB — reading comes in the next phase"));
        } else if book.pages > 0 {
            ui.label(format!("{} {}", book.pages, tl!("pages")));
        }
        if let Some(frac) = progress {
            ui.add(egui::ProgressBar::new(frac.clamp(0.0, 1.0)).text(format!("{}%", (frac * 100.0).round() as u32)));
        }
        let status = lib.status_of(&book.path, progress);
        if ui.button(tl!(status.label())).clicked() {
            lib.meta_mut(&book.path).status = status.next();
            lib.save();
        }
        let tags = lib.meta.get(&book.path).map(|m| m.tags.join(", ")).unwrap_or_default();
        if !tags.is_empty() {
            ui.label(tags);
        }
        if ui.button(tl!("Edit tags")).clicked() {
            lib.tag_draft = lib.meta.get(&book.path).map(|m| m.tags.join(", ")).unwrap_or_default();
            lib.editing = Some(book.path.clone());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_cycles_through_the_queue() {
        assert_eq!(Status::UpNext.next(), Status::Reading);
        assert_eq!(Status::Reading.next(), Status::Finished);
        assert_eq!(Status::Finished.next(), Status::UpNext);
    }

    #[test]
    fn library_file_round_trips() {
        let mut file = LibraryFile { folder: Some("/books".into()), books: HashMap::new() };
        file.books.insert(
            "/books/ux.pdf".into(),
            BookMeta { tags: vec!["UX".into(), "UI".into()], status: Status::Reading },
        );
        let text = serde_json::to_string(&file).unwrap_or_default();
        let back: LibraryFile = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(back.folder.as_deref(), Some("/books"));
        assert_eq!(back.books["/books/ux.pdf"].tags.len(), 2);
    }
}
