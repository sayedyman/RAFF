//! Help ▸ About: Raff's own dialog — name, description, version and the baked contributor
//! credits. The framework's hosted About always adds a Models tab (upstream PdfCraft's
//! AI-model credits) and a "Part of" suite line, neither of which is Raff content, so the
//! dialog is Raff's: About and Contributors, nothing else.

use craft::ui::contract::ShowContainer as _;
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::patterns::form_dialogs::AboutTab;
use craft::ui::sections::{DialogRole, FooterButton};

use crate::PdfCraftApp;

/// Which tab the About dialog shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    About,
    Contributors,
}

/// The About dialog on the dialog host. It cannot see the app: pressing Copy version info
/// is left in `copy_requested` for [`PdfCraftApp::about_pass`], which owns the clipboard.
pub(crate) struct RaffAbout {
    id: DialogId,
    tab: Tab,
    /// The version the running app gives for itself, so the tab shows the version that
    /// Copy version info copies.
    version: String,
    /// Contributor names as credited (display name where consented, else `@login`).
    contributors: Vec<String>,
    copy_requested: bool,
}

impl RaffAbout {
    fn new(tab: AboutTab, version: Option<&str>) -> Self {
        let credits = crate::credits_data::credits();
        let contributors = credits
            .contributors
            .iter()
            .map(|c| match &c.display_name {
                Some(name) => name.to_string(),
                None => format!("@{}", c.login),
            })
            .collect();
        RaffAbout {
            id: dialog_id("about"),
            // Models/Licenses requests land on About: those tabs are not Raff's.
            tab: if tab == AboutTab::Contributors { Tab::Contributors } else { Tab::About },
            version: pdfcraft_engine::build_info::version_reported(version),
            contributors,
            copy_requested: false,
        }
    }
}

impl StackDialog for RaffAbout {
    type Result = ();

    fn id(&self) -> DialogId {
        self.id
    }

    fn key(&self) -> Option<&str> {
        Some("about")
    }

    fn show(&mut self, ui: &mut egui::Ui, _stack: &DialogStack) -> Option<DialogResult<()>> {
        let Self { tab, version, contributors, copy_requested, .. } = self;
        let shown = Dialog::new(tl!("About Raff"))
            .buttons([FooterButton::new(tl!("OK"), DialogRole::Accept)])
            .show(ui, |ui, _| {
                ui.horizontal(|ui| {
                    ui.selectable_value(tab, Tab::About, tl!("About"));
                    ui.selectable_value(tab, Tab::Contributors, tl!("Contributors"));
                });
                ui.separator();
                match tab {
                    Tab::About => {
                        ui.label(egui::RichText::new("Raff").size(24.0).strong());
                        ui.label("Raff is a personal ebook library and PDF reader/editor for Linux: one folder of books as a cover grid, with tags, favorites, reading status and progress that resumes where you left off.

Added in Raff: the library home (Continue Reading, Recently Added, Favorites), book tags and status, highlights and notes with Markdown export, and the Raff design system.

By Sayed Elghanam.
Raff is a fork of PdfCraft; the original PdfCraft contributors are credited in the Contributors tab.");
                        ui.hyperlink_to("github.com/sayedyman/RAFF", "https://github.com/sayedyman/RAFF");
                        ui.hyperlink_to("sayedportfolio.online", "https://sayedportfolio.online");
                        ui.label(version.clone());
                        ui.add_space(8.0);
                        if ui.button(tl!("Copy version info")).clicked() {
                            *copy_requested = true;
                        }
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(
                                "Rendering: hayro (bootstrap) · UI: egui · Icons: Lucide (ISC) · Fonts: Inter, JetBrains Mono, Dancing Script (OFL)",
                            )
                            .small()
                            .weak(),
                        );
                    }
                    Tab::Contributors => {
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            for name in contributors.iter() {
                                ui.label(name);
                            }
                        });
                    }
                }
            });
        shown.output.result(|| ())
    }
}

impl PdfCraftApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        crate::dialogs::host::open(self, RaffAbout::new(tab, self.build_version.as_deref()));
    }

    /// Help \u{25b8} Report a problem (and the same button in Settings \u{25b8} About): opens the
    /// report form in the browser. The form's version question has no prefill entry id
    /// exposed, so the version goes on the clipboard for pasting into it.
    pub(crate) fn report_problem(&mut self, ctx: &egui::Context) {
        ctx.copy_text(pdfcraft_engine::build_info::VERSION.to_owned());
        self.notify_tr("Version copied \u{2014} paste it into the form");
        ctx.open_url(egui::OpenUrl::new_tab(
            "https://docs.google.com/forms/d/e/1FAIpQLScZcTpN1Gii1dDHAXwW0E_31IKC4Qn8pZyLtnfm4cfGIJi7aA/viewform",
        ));
    }

    /// Copies the version info when the About window's Copy button was pressed.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let requested = self.dialogs.get_mut::<RaffAbout>().is_some_and(|d| std::mem::take(&mut d.copy_requested));
        if requested {
            self.copy_about_text();
        }
    }

    /// Puts the version, build, machine and renderer on the clipboard and says so.
    fn copy_about_text(&mut self) {
        let text = pdfcraft_engine::build_info::about_text_here(
            self.build_version.as_deref(),
            self.build_commit.as_deref(),
            self.build_date.as_deref(),
            self.renderer.as_deref(),
        );
        self.cancel_text_copies();
        if self.put_text(&text) {
            self.notify_tr("Copied the version info");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use craft::host::queue::{JobQueue, Priority, QueueOptions};
    use craft::host::{ManualJobs, Wake};
    use craft::platform::clipboard::{Clipboard, EventClipboard};

    use super::PdfCraftApp;

    #[test]
    fn report_a_problem_command_runs() {
        let mut app = PdfCraftApp::for_unit_tests();
        assert!(app.execute(&egui::Context::default(), "help.report_problem"));
    }

    #[test]
    fn about_copy_keeps_the_report_when_an_older_document_copy_finishes() {
        for finished in [false, true] {
            let recorded = Arc::new(Mutex::new(Vec::new()));
            let writes = recorded.clone();
            let mut app = PdfCraftApp::for_unit_tests();
            app.clipboard = Clipboard::new(EventClipboard::new(
                || 0,
                move |flavors| {
                    writes.lock().unwrap().push(flavors[0].data.clone());
                    Ok(0)
                },
            ));
            app.create_blank();
            app.text_copies = JobQueue::new(Arc::new(ManualJobs::new()), Wake::none(), QueueOptions::default());
            let id = app.views[0].id;
            app.text_copies.submit(id, Priority::BACKGROUND, |_| crate::state::CopyStep::Done("Older document text".into()));
            if finished {
                assert!(app.text_copies.finish(std::time::Duration::from_secs(1)));
            }
            app.copy_about_text();
            assert!(app.text_copies.finish(std::time::Duration::from_secs(1)));
            app.drain_text_copies(&egui::Context::default());
            let writes = recorded.lock().unwrap();
            assert_eq!(writes.len(), 1);
            assert!(std::str::from_utf8(&writes[0]).unwrap().starts_with("Raff "));
        }
    }
}
