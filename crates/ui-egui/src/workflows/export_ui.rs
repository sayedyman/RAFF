//! Export a PDF ▸ Image (PNG, JPEG, TIFF) and Text (Acrobat's Export a PDF tool, first formats).
//!
//! The export runs as a job and reports progress in the notice bar; the files go through the host's
//! file service, which downloads them on the web.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::host::queue::Priority;
use craft::host::{PickRequest, WriteIntent};
use craft::pages::PageRange;
use craft::pages::ui::range::{PageRangeChoices, PageRangeOptions};
use craft::theme::variant::Tone;
use craft::ui::contract::{Bind, Show as _};
use craft::ui::display::Text;
use craft::ui::dialog::{DialogResult, dialog_id};
use craft::ui::patterns::form_dialogs::{DialogFields, FieldValue, HostedParamDialog, Param, ParamDialog, ParamKind};
use craft::ui::runtime::env::Label;
use craft::ui::value_drag::SliderScale;
use pdfcraft_engine::export::{ExportSource, Exporter, ImageFormat};

use super::job_count::JobCount;
use crate::PdfCraftApp;
use crate::notices::{self, ProgressKey, ProgressNotice};

/// The queue of exports, keyed by document, each answering with its summary line.
pub(crate) type ExportJobs = craft::host::queue::JobQueue<crate::DocId, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportKind {
    Image,
    /// Extract pages as images: like Image, but the pages are picked as in Extract pages
    /// (the selection, or a typed range such as "1, 3, 5-7", with an odd/even subset).
    PagesAsImages,
    Text,
    /// Export embedded images: the pictures inside the PDF, as files (not the pages).
    AllImages,
}

impl ExportKind {
    const ALL: [ExportKind; 4] = [ExportKind::Image, ExportKind::PagesAsImages, ExportKind::Text, ExportKind::AllImages];

    /// The dialog's key: the command that opens it. Each kind has its own so a result says which it answers.
    fn key(self) -> &'static str {
        match self {
            ExportKind::Image => "export.image",
            ExportKind::PagesAsImages => "export.pages_as_images",
            ExportKind::Text => "export.text",
            ExportKind::AllImages => "export.all_images",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportDraft {
    pub dpi: f64,
    pub range: PageRange,
    pub format: ImageFormat,
    /// Export embedded images ▸ skip images with fewer pixels than this on their shorter side.
    pub min_side: u32,
    /// Extract pages as images: the pages its dialog last chose (0-based).
    pub extract_pages: Vec<usize>,
}

impl Default for ExportDraft {
    fn default() -> Self {
        Self { dpi: 150.0, range: PageRange::default(), format: ImageFormat::Png, min_side: 0, extract_pages: Vec::new() }
    }
}

const DPIS: [u32; 5] = [72, 96, 150, 300, 600];
const MIN_SIDES: [u32; 6] = [0, 16, 32, 64, 128, 256];
const DEFAULT_QUALITY: u8 = 85;

fn min_side_label(n: u32) -> String {
    if n == 0 { tl!("No limit").to_string() } else { crate::i18n::trn(crate::i18n::current(), u64::from(n), "{n} pixel", "{n} pixels") }
}

fn format_id(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg { .. } => "jpeg",
        ImageFormat::Tiff => "tiff",
    }
}

/// The odd/even filter Extract pages as images shares with Extract pages.
fn subset_of(fields: &DialogFields) -> pdfcraft_engine::print::Subset {
    use pdfcraft_engine::print::Subset;
    match fields.text("subset") {
        Some("odd") => Subset::Odd,
        Some("even") => Subset::Even,
        _ => Subset::All,
    }
}

/// The pages Extract pages as images takes: the typed range, or the selection when it is empty.
fn chosen_pages(fields: &DialogFields, selected: &[usize], count: usize) -> Result<Vec<usize>, String> {
    super::files::pages_to_extract(fields.text("extract_pages").unwrap_or_default(), selected, count, subset_of(fields))
}

/// The dialog's rows for `kind` over a document of `count` pages.
fn params(kind: ExportKind, count: usize, current: usize, selected: &[usize], fields: &DialogFields) -> Vec<Param> {
    let mut rows = Vec::new();
    if kind == ExportKind::PagesAsImages {
        // As in Extract pages: the hint is the selection as a range, which an empty field takes.
        let hint = match super::combine_ui::range_of(selected, count) {
            all if all.is_empty() && count > 1 => format!("1-{count}"),
            all if all.is_empty() => "1".to_string(),
            some => some,
        };
        let chosen = chosen_pages(fields, selected, count);
        let message = match &chosen {
            Ok(pages) if pages.len() == 1 => tl!("1 page selected.").to_string(),
            Ok(pages) => crate::i18n::fmt(tl!("{n} pages selected."), &[("n", &pages.len().to_string())]),
            Err(e) => e.clone(),
        };
        let bad = chosen.is_err();
        rows.push(Param::new("extract_pages", tl!("Pages"), ParamKind::text("")).hint(hint));
        let subsets = [("all", tl!("All Pages")), ("odd", tl!("Odd Pages Only")), ("even", tl!("Even Pages Only"))]
            .iter()
            .map(|(id, label)| (id.to_string(), Label::from(label.to_string())))
            .collect();
        rows.push(Param::new("subset", tl!("Subset"), ParamKind::choice(subsets, Some("all".into()))));
        rows.push(
            Param::custom("pages-message", "", move |ui, _, _| {
                let text = Text::new(message.clone());
                if bad { text.tone(Tone::Bad).show(ui) } else { text.show(ui) }
            })
            .full_width(),
        );
    }
    match kind {
        ExportKind::Image | ExportKind::PagesAsImages => {
            let dpis =
                DPIS.iter().map(|n| (n.to_string(), Label::from(crate::i18n::fmt(tl!("{dpi} pixels/inch"), &[("dpi", &n.to_string())])))).collect();
            rows.push(Param::new("dpi", tl!("Resolution"), ParamKind::choice(dpis, Some("150".into()))));
            let formats = ["png", "jpeg", "tiff"]
                .iter()
                .map(|id| {
                    let label = match *id {
                        "png" => ImageFormat::Png.label(),
                        "jpeg" => ImageFormat::Jpeg { quality: DEFAULT_QUALITY }.label(),
                        _ => ImageFormat::Tiff.label(),
                    };
                    (id.to_string(), Label::from(label))
                })
                .collect();
            rows.push(Param::new("format", tl!("Format"), ParamKind::choice(formats, Some("png".into()))));
            rows.push(
                Param::new("quality", tl!("Quality"), ParamKind::range(10.0, 100.0, f64::from(DEFAULT_QUALITY), SliderScale::Linear))
                    .decimals(0)
                    .visible_when("format", "jpeg"),
            );
        }
        ExportKind::AllImages => {
            let sides = MIN_SIDES.iter().map(|n| (n.to_string(), Label::from(min_side_label(*n)))).collect();
            rows.push(Param::new("min", tl!("Exclude images smaller than"), ParamKind::choice(sides, Some("0".into()))));
        }
        ExportKind::Text => {}
    }
    if kind != ExportKind::PagesAsImages {
        rows.push(PageRangeOptions::param("pages", tl!("Pages"), count, current, PageRangeChoices::Acrobat));
    }
    rows
}

/// The dialog's opening values: the last used ones.
fn fields_of(d: &ExportDraft) -> DialogFields {
    let mut fields = DialogFields::new();
    fields.set("dpi", FieldValue::Text((d.dpi as u32).to_string()));
    fields.set("format", FieldValue::Text(format_id(d.format).into()));
    if let ImageFormat::Jpeg { quality } = d.format {
        fields.set("quality", FieldValue::Number(f64::from(quality)));
    }
    fields.set("min", FieldValue::Text(d.min_side.to_string()));
    fields.set("pages", PageRangeOptions::field_value(&d.range));
    fields.set("extract_pages", FieldValue::Text(String::new()));
    fields.set("subset", FieldValue::Text("all".into()));
    fields
}

/// Opens the Export dialog for `kind` over the active document.
pub(crate) fn open(app: &mut PdfCraftApp, ctx: &egui::Context, kind: ExportKind) {
    let (count, current, selected) = match app.active_ids() {
        Some((i, id)) => (
            app.session.get(id).map_or(0, |d| d.info.pages.len()),
            app.views[i].current(),
            app.views[i].target_pages(),
        ),
        None => (0, 0, Vec::new()),
    };
    let fields = fields_of(&app.export_draft);
    let dialog = HostedParamDialog::new(ctx, kind.key(), fields, move |fields| {
        let usable = if kind == ExportKind::PagesAsImages {
            chosen_pages(fields, &selected, count).is_ok_and(|pages| !pages.is_empty())
        } else {
            PageRangeOptions::value(fields, "pages").is_some_and(|r| !r.pages(count, current, &[]).is_empty())
        };
        let (title, note) = match kind {
            ExportKind::Image | ExportKind::PagesAsImages => {
                let f = match fields.text("format") {
                    Some("jpeg") => ImageFormat::Jpeg { quality: DEFAULT_QUALITY },
                    Some("tiff") => ImageFormat::Tiff,
                    _ => ImageFormat::Png,
                };
                if kind == ExportKind::PagesAsImages {
                    (
                        tl!("Chosen pages as images"),
                        crate::i18n::fmt(
                            tl!("One {f} file per extracted page, named after the document and page."),
                            &[("f", f.label())],
                        ),
                    )
                } else {
                    (tl!("All pages as images"), crate::i18n::fmt(tl!("One {f} file per page, named after the document."), &[("f", f.label())]))
                }
            }
            ExportKind::Text => (tl!("Export to Text"), tl!("Plain text in reading order; pages are separated by form feeds.").to_string()),
            ExportKind::AllImages => (
                tl!("Pictures inside the PDF"),
                tl!("Only the pictures embedded inside the PDF are exported, each once, named after the document and page. Text pages have no embedded pictures. To save the pages themselves as images, use Chosen pages as images. JPEG images are saved unchanged; others as PNG.").to_string(),
            ),
        };
        ParamDialog::new(kind.key(), title, params(kind, count, current, &selected, fields))
            .shaped(|dialog| dialog.roomy(true))
            .values(Bind::bound(fields))
            .ok_label(if kind == ExportKind::PagesAsImages { tl!("Extract").into() } else { tl!("Export").into() })
            .ok_enabled(usable)
            .footer_note(note)
    });
    crate::dialogs::host::open(app, dialog);
}

/// The kind of Export dialog on the host, if one is open.
#[cfg(test)]
pub(crate) fn open_kind(app: &PdfCraftApp) -> Option<ExportKind> {
    ExportKind::ALL.into_iter().find(|k| app.dialogs.get_by_id::<HostedParamDialog>(dialog_id(k.key())).is_some())
}

/// Takes what the Export dialogs answered this pass: OK stores the values and starts the export.
pub(crate) fn pass(ctx: &egui::Context, app: &mut PdfCraftApp) {
    for kind in ExportKind::ALL {
        let Some(DialogResult::Ok(result)) = app.dialogs.take_by_id::<HostedParamDialog>(dialog_id(kind.key())) else { continue };
        let f = &result.fields;
        if kind == ExportKind::PagesAsImages {
            let (selected, count) = match app.active_ids() {
                Some((i, _)) => (app.views[i].target_pages(), app.views[i].page_count()),
                None => (Vec::new(), 0),
            };
            match chosen_pages(f, &selected, count) {
                Ok(pages) if !pages.is_empty() => app.export_draft.extract_pages = pages,
                _ => continue,
            }
        }
        let d = &mut app.export_draft;
        if let Some(range) = PageRangeOptions::value(f, "pages") {
            d.range = range;
        }
        if let Some(dpi) = f.text("dpi").and_then(|t| t.parse::<f64>().ok()) {
            d.dpi = dpi;
        }
        if let Some(n) = f.text("min").and_then(|t| t.parse::<u32>().ok()) {
            d.min_side = n;
        }
        match f.text("format") {
            Some("jpeg") => {
                let quality = f.number("quality").unwrap_or(f64::from(DEFAULT_QUALITY)).clamp(10.0, 100.0).round() as u8;
                d.format = ImageFormat::Jpeg { quality };
            }
            Some("tiff") => d.format = ImageFormat::Tiff,
            Some(_) => d.format = ImageFormat::Png,
            None => {}
        }
        app.start_export(ctx, kind);
    }
}

/// Write the files (`name`, bytes) produced for `pages`, reporting progress.
struct ExportTask<'a> {
    src: ExportSource,
    kind: ExportKind,
    dpi: f64,
    format: ImageFormat,
    min_side: u32,
    pages: Vec<usize>,
    stem: String,
    status: &'a JobCount,
    lang: crate::i18n::Lang,
}

/// Run one export, handing each file it makes to `sink` by name, and return the message that
/// says how it went. The status shows how many pages are done while it runs.
fn run(task: ExportTask<'_>, mut sink: impl FnMut(&str, Vec<u8>) -> Result<(), String>) -> String {
    let ExportTask { src, kind, dpi, format, min_side, pages, stem, status, lang } = task;
    // Runs on a worker thread: messages are drawn in the UI's language.
    crate::i18n::set_current(lang);
    let total = pages.len();
    let set = |done: usize| status.set(done, total);
    if kind == ExportKind::AllImages {
        set(0);
        let out = match pdfcraft_engine::export::extract_images(&src, &pages, min_side) {
            Ok(o) => o,
            Err(e) => return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]),
        };
        for (k, img) in out.images.iter().enumerate() {
            if let Err(e) = sink(&pdfcraft_engine::export::image_file_name(&stem, img, k + 1, src.pages, out.images.len()), img.data.clone()) {
                return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]);
            }
            status.set(k + 1, out.images.len().max(1));
        }
        let n = out.images.len();
        // Zero is not a success to report bare: a text document has no embedded
        // pictures, and the person most likely wanted the pages themselves.
        let mut msg = if n == 0 {
            crate::i18n::fmt(tl!("No embedded images in these pages. To save the pages themselves as images, use Chosen pages as images."), &[])
        } else if n == 1 {
            crate::i18n::fmt(tl!("Exported 1 image"), &[])
        } else {
            crate::i18n::fmt(tl!("Exported {n} images"), &[("n", &n.to_string())])
        };
        if !out.skipped.is_empty() {
            msg.push_str(&crate::i18n::fmt(
                tl!(" ({s} not exported: {first})"),
                &[("s", &out.skipped.len().to_string()), ("first", &out.skipped[0].2)],
            ));
        }
        return msg;
    }
    let mut ex = Exporter::from_source(src);
    match kind {
        // Handled above.
        ExportKind::AllImages => String::new(),
        ExportKind::Image | ExportKind::PagesAsImages => {
            set(0);
            // Pages are drawn several at once and handed over in order: the progress counts the
            // pages written so far.
            let mut done = 0;
            let result = ex.images(&pages, dpi, format, |p, img| {
                sink(&format!("{stem}_page_{}.{}", p + 1, format.extension()), img)?;
                done += 1;
                set(done);
                Ok(())
            });
            if let Err(e) = result {
                return crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]);
            }
            let mut msg = if total == 1 {
                crate::i18n::fmt(tl!("Exported 1 image"), &[])
            } else {
                crate::i18n::fmt(tl!("Exported {n} images"), &[("n", &total.to_string())])
            };
            // Pages too large for the renderer at the chosen resolution are drawn at the most it
            // allows: say so, rather than leave a smaller image unexplained.
            let lowered: Vec<f64> = pages.iter().map(|p| ex.dpi_used(*p, dpi)).filter(|used| *used < dpi.clamp(18.0, 1200.0) - 0.5).collect();
            if let Some(lowest) = lowered.iter().copied().reduce(f64::min) {
                msg.push_str(&crate::i18n::fmt(
                    tl!(" ({n} at {dpi} dpi, the largest size they can be drawn at)"),
                    &[("n", &lowered.len().to_string()), ("dpi", &format!("{}", lowest.floor()))],
                ));
            }
            msg
        }
        ExportKind::Text => {
            set(0);
            match ex.text_of(&pages).and_then(|text| sink(&format!("{stem}.txt"), text.into_bytes())) {
                Ok(()) => {
                    if total == 1 {
                        crate::i18n::fmt(tl!("Exported the text of 1 page"), &[])
                    } else {
                        crate::i18n::fmt(tl!("Exported the text of {n} pages"), &[("n", &total.to_string())])
                    }
                }
                Err(e) => crate::i18n::fmt(tl!("Export stopped: {e}"), &[("e", &e.to_string())]),
            }
        }
    }
}

/// Choose the starting folder for an export picker (#9214):
/// 1. the folder picked for an export of `doc_path` earlier in this run (if it still exists);
/// 2. `doc_path`'s own folder (if it exists on disk);
/// 3. `fallback` (whatever unsaved/new documents fall back to).
pub(crate) fn export_start_folder(doc_path: Option<&Path>, session_folders: &HashMap<PathBuf, PathBuf>, fallback: Option<&Path>) -> Option<PathBuf> {
    export_start_folder_with(doc_path, session_folders, fallback, Path::is_dir)
}

fn export_start_folder_with(
    doc_path: Option<&Path>,
    session_folders: &HashMap<PathBuf, PathBuf>,
    fallback: Option<&Path>,
    dir_exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if let Some(doc_path) = doc_path {
        if let Some(remembered) = session_folders.get(doc_path).filter(|d| !d.as_os_str().is_empty() && dir_exists(d)) {
            return Some(remembered.clone());
        }
        if let Some(parent) = doc_path.parent().filter(|d| !d.as_os_str().is_empty() && dir_exists(d)) {
            return Some(parent.to_path_buf());
        }
    }
    fallback.filter(|d| !d.as_os_str().is_empty() && dir_exists(d)).map(Path::to_path_buf)
}

impl PdfCraftApp {
    /// Remember `dir` as the export folder for `doc_path` for the rest of this run (never saved to prefs).
    pub(crate) fn remember_export_folder(&mut self, doc_path: PathBuf, dir: PathBuf) {
        if !dir.as_os_str().is_empty() {
            self.export_folders.insert(doc_path, dir);
        }
    }

    /// Remember `dir` for document `id` under its path now, not the one `captured` when its picker
    /// opened: the panel can be modeless (macOS) and a rename or Save As meanwhile moved the document.
    pub(crate) fn remember_export_folder_of(&mut self, id: crate::DocId, captured: Option<PathBuf>, dir: PathBuf) {
        let path = self.session.get(id).and_then(|d| d.path.as_deref().map(PathBuf::from)).or(captured);
        if let Some(path) = path {
            self.remember_export_folder(path, dir);
        }
    }

    /// Carry a document's remembered export folder to `new` after Save As or Rename. `old` is `None`
    /// for a document that had no file yet.
    pub(crate) fn move_export_folder(&mut self, old: Option<&Path>, new: PathBuf) {
        if old == Some(new.as_path()) {
            return;
        }
        // The file saved over at `new` no longer exists as itself, so its remembered folder goes too.
        match old.and_then(|old| self.export_folders.remove(old)) {
            Some(dir) => {
                self.export_folders.insert(new, dir);
            }
            None => {
                self.export_folders.remove(&new);
            }
        }
    }

    /// Start exporting the active document with the dialog's settings.
    pub(crate) fn start_export(&mut self, ctx: &egui::Context, kind: ExportKind) {
        // What's typed in a form field is part of the document (#166).
        if !self.commit_form_typing(ctx) {
            return;
        }
        let Some((view, id)) = self.active_ids() else { return };
        if !self.may_copy(id) {
            return;
        }
        let Some(doc) = self.session.get(id) else { return };
        let src = doc.export_source();
        let stem = doc.name.trim_end_matches(".pdf").trim_end_matches(".PDF").to_string();
        #[cfg(not(target_arch = "wasm32"))]
        let doc_path = doc.path.as_deref().map(PathBuf::from);
        let current = self.views[view].current();
        let pages = if kind == ExportKind::PagesAsImages {
            self.export_draft.extract_pages.clone()
        } else {
            self.export_draft.range.pages(src.pages, current, &[])
        };
        let dpi = self.export_draft.dpi;
        let format = self.export_draft.format;
        let min_side = self.export_draft.min_side;
        let task = move |app: &mut Self, dir: PathBuf| app.submit_export(id, ExportTask_ { src, kind, dpi, format, min_side, pages, stem }, dir);
        // The web has no folder to pick: the files download.
        #[cfg(target_arch = "wasm32")]
        task(self, PathBuf::new());
        #[cfg(not(target_arch = "wasm32"))]
        {
            let fallback = self.host.files().last_folder("export.folder");
            let mut request = PickRequest::folder("export.folder").title(tl!("Choose a folder for the exported files"));
            if let Some(dir) = export_start_folder(doc_path.as_deref(), &self.export_folders, fallback.as_deref()) {
                request = request.directory(dir);
            }
            self.pick_first(request, None, move |app, _, dir| {
                app.remember_export_folder_of(id, doc_path, dir.clone());
                task(app, dir)
            });
        }
    }

    /// Submits the export of `task` into `dir` (empty on the web).
    fn submit_export(&mut self, id: crate::DocId, task: ExportTask_, dir: PathBuf) {
        let ExportTask_ { src, kind, dpi, format, min_side, pages, stem } = task;
        let count = Arc::new(JobCount::default());
        let job_count = count.clone();
        let host = self.host.clone(); // PLAN: assumed `PdfCraftApp::host: Arc<Host>` (pdf-hub-w1)

        let lang = crate::i18n::current();
        let shown = dir.display().to_string();
        let pages_len = pages.len();
        let result_dir = dir.clone();
        self.export_jobs.submit(id, Priority::VISIBLE, move |_| {
            let sink = |name: &str, bytes: Vec<u8>| {
                host.files().write(&dir.join(name), &bytes, WriteIntent::SaveAs).map(|_| ()).map_err(|e| format!("{name}: {e}"))
            };
            let msg = run(ExportTask { src, kind, dpi, format, min_side, pages, stem, status: &job_count, lang }, sink);

            if shown.is_empty() { msg } else { crate::i18n::fmt(tl!("{msg} to {dir}"), &[("msg", &msg), ("dir", &shown)]) }
        });
        // The progress card stands from the moment the export starts (2 Jan 2027),
        // even for one page, and names where the result is going; before, a short
        // or single-page export showed nothing until it was done.
        let total = pages_len.max(1);
        count.set(0, total);
        self.export_dir = if result_dir.as_os_str().is_empty() { None } else { Some(result_dir) };
        self.export_status = Some(count);
        notices::set_progress(
            self,
            ProgressKey::Export,
            ProgressNotice { label: self.export_progress_label(0, total), fraction: 0.0, cancellable: false },
        );
    }

    /// The export card's line: how far, and where the files land.
    fn export_progress_label(&self, done: usize, total: usize) -> String {
        match &self.export_dir {
            Some(dir) => crate::i18n::fmt(
                tl!("Exporting… {d} of {t} to {dir}"),
                &[("d", &done.to_string()), ("t", &total.to_string()), ("dir", &dir.display().to_string())],
            ),
            None => crate::i18n::fmt(tl!("Exporting… {d} of {t}"), &[("d", &done.to_string()), ("t", &total.to_string())]),
        }
    }

    /// Show export progress, and the result once it is done: the result notice
    /// names the folder and offers to open it, so where the files went is never
    /// a guessing game (2 Jan 2027).
    pub(crate) fn poll_export(&mut self, ctx: &egui::Context) {
        // Without lanes the owner runs the job, one per pass.
        #[cfg(target_arch = "wasm32")]
        self.export_jobs.run_inline(1);
        let Some(count) = self.export_status.clone() else { return };
        if let Some(finished) = self.export_jobs.try_recv() {
            self.export_status = None;
            notices::end_progress(self, ProgressKey::Export);
            let dir = self.export_dir.take();
            match dir {
                Some(dir)
                    if !finished.result.contains(tl!("Export stopped")) && !finished.result.contains(tl!("No embedded images")) =>
                {
                    let notice = craft::ui::notices::PostedNotice::new(finished.result).action(tl!("Open folder").to_owned());
                    if let Some(id) = self.notices.post(ctx, &notice, &[]) {
                        self.result_notice = Some((id, dir));
                    }
                }
                _ => self.notify(finished.result),
            }
            return;
        }
        let Some((done, total)) = count.take_change() else { return };
        let total = total.max(1);
        let label = self.export_progress_label(done, total);
        notices::set_progress(
            self,
            ProgressKey::Export,
            ProgressNotice { label, fraction: done as f32 / total as f32, cancellable: false },
        );
    }
}

/// What the folder pick carries to the job: the export without its status and language.
struct ExportTask_ {
    src: ExportSource,
    kind: ExportKind,
    dpi: f64,
    format: ImageFormat,
    min_side: u32,
    pages: Vec<usize>,
    stem: String,
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::export_start_folder;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("pdfcraft-export-folder-{tag}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("create test folder");
            Self(dir)
        }

        fn subdir(&self, name: &str) -> PathBuf {
            let dir = self.0.join(name);
            std::fs::create_dir_all(&dir).expect("create test subfolder");
            dir
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn doc_in_existing_folder_proposes_its_folder_over_fallback() {
        let root = TempDir::new("existing");
        let doc_dir = root.subdir("doc");
        let doc_path = doc_dir.join("report.pdf");
        let fallback = root.subdir("old_fallback");

        let chosen = export_start_folder(Some(&doc_path), &HashMap::new(), Some(&fallback));
        assert_eq!(chosen, Some(doc_dir));
    }

    #[test]
    fn session_pick_for_this_doc_wins_over_doc_folder_and_fallback() {
        let root = TempDir::new("same-doc");
        let doc_dir = root.subdir("doc");
        let doc_path = doc_dir.join("report.pdf");
        let picked = root.subdir("picked");
        let fallback = root.subdir("old_fallback");

        let mut session = HashMap::new();
        session.insert(doc_path.clone(), picked.clone());

        let chosen = export_start_folder(Some(&doc_path), &session, Some(&fallback));
        assert_eq!(chosen, Some(picked));
    }

    #[test]
    fn session_pick_for_another_doc_does_not_win() {
        let root = TempDir::new("other-doc");
        let dir_a = root.subdir("a");
        let dir_b = root.subdir("b");
        let picked_a = root.subdir("picked_a");
        let doc_a = dir_a.join("a.pdf");
        let doc_b = dir_b.join("b.pdf");

        let mut session = HashMap::new();
        session.insert(doc_a, picked_a.clone());

        let chosen = export_start_folder(Some(&doc_b), &session, Some(&picked_a));
        assert_eq!(chosen, Some(dir_b));
    }

    #[test]
    fn doc_without_path_uses_fallback() {
        let root = TempDir::new("unsaved");
        let dir_a = root.subdir("a");
        let picked_a = root.subdir("picked_a");
        let fallback = root.subdir("fallback");

        let mut session = HashMap::new();
        session.insert(dir_a.join("a.pdf"), picked_a);

        assert_eq!(export_start_folder(None, &session, Some(&fallback)), Some(fallback));
        assert_eq!(export_start_folder(None, &session, None), None);
    }

    #[test]
    fn doc_path_whose_folder_vanished_uses_fallback() {
        let root = TempDir::new("vanished");
        let vanished = root.0.join("gone");
        let doc_path = vanished.join("report.pdf");
        let fallback = root.subdir("fallback");

        assert_eq!(export_start_folder(Some(&doc_path), &HashMap::new(), Some(&fallback)), Some(fallback));
        assert_eq!(export_start_folder(Some(&doc_path), &HashMap::new(), None), None);
        // A last-used folder deleted since is no start either.
        assert_eq!(export_start_folder(Some(&doc_path), &HashMap::new(), Some(&root.0.join("deleted_fallback"))), None);
        assert_eq!(export_start_folder(None, &HashMap::new(), Some(&root.0.join("deleted_fallback"))), None);
    }

    #[test]
    fn vanished_session_pick_falls_back_to_existing_doc_folder() {
        let root = TempDir::new("vanished-pick");
        let doc_dir = root.subdir("doc");
        let doc_path = doc_dir.join("report.pdf");
        let vanished_pick = root.0.join("deleted_pick");

        let mut session = HashMap::new();
        session.insert(doc_path.clone(), vanished_pick);

        assert_eq!(export_start_folder(Some(&doc_path), &session, Some(Path::new("/unused"))), Some(doc_dir));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn move_export_folder_carries_entry_to_new_path() {
        let mut app = crate::PdfCraftApp::for_unit_tests();
        let old = PathBuf::from("/docs/a.pdf");
        let new = PathBuf::from("/docs/b.pdf");
        let picked = PathBuf::from("/exports");

        // No entry -> nothing inserted.
        app.move_export_folder(Some(&old), new.clone());
        assert!(app.export_folders.is_empty());

        // Remembered entry moves to the new path.
        app.remember_export_folder(old.clone(), picked.clone());
        app.move_export_folder(Some(&old), new.clone());
        assert_eq!(app.export_folders.get(&old), None);
        assert_eq!(app.export_folders.get(&new), Some(&picked));

        // Same path -> kept in place.
        app.move_export_folder(Some(&new), new.clone());
        assert_eq!(app.export_folders.get(&new), Some(&picked));

        // Saving a document with no entry over a file that had one drops the replaced file's entry.
        let other = PathBuf::from("/docs/c.pdf");
        app.move_export_folder(Some(&other), new.clone());
        assert_eq!(app.export_folders.get(&new), None);

        // So does saving or signing a document that had no file yet over it.
        app.remember_export_folder(new.clone(), picked.clone());
        app.move_export_folder(None, new.clone());
        assert_eq!(app.export_folders.get(&new), None);
    }
}
