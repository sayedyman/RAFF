//! Raff has no update checker: it never contacts any server for updates. The entry points
//! remain as no-ops so callers stay simple; the Help menu no longer offers the command.

use crate::PdfCraftApp;

impl PdfCraftApp {
    /// Ignored: Raff never checks for updates at start.
    pub fn set_startup_update_check(&mut self, _on: bool) {
        self.startup_check = false;
    }

    /// No-op: Raff has no update service.
    pub fn check_for_updates(&mut self) {}

    /// Nothing to run: there is no updater.
    pub(crate) fn update_logic(&mut self, _ctx: &egui::Context) {}
}
