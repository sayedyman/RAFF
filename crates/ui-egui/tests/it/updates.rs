//! Raff's own update check (`platform::updates`): `help.check_updates` (Settings ▸ About ▸
//! Check for updates, and the command palette/control channel) asks GitHub for the latest
//! sayedyman/RAFF release and shows the result in Raff's update popup; at start it asks on
//! every launch when the preference allows. The upstream craft updater dialogs, its
//! stand-in release source and the once-per-day gate are gone, so these tests assert the
//! command, the popup and the preference, not a network outcome (offline is a valid
//! result: the popup says the update failed, or that Raff is up to date).

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::settings::import_json;

use crate::support::AppHarness as _;

fn harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::control::new_app();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app
    });
    h.run_steps(4);
    h
}

/// Whether Raff's update popup is on screen: its header is always "Check for updates",
/// whatever state (checking, up to date, found, failed) the check is in.
fn update_popup_open(h: &Harness<'static, PdfCraftApp>) -> bool {
    h.query_by_label("Check for updates").is_some()
}

/// Whether the settings the app would save have the check at start on; an app that saved
/// no value has the default, which is on.
fn check_at_start_saved(app: &PdfCraftApp) -> bool {
    app.settings_snapshot().layout.update_check_at_start.unwrap_or(true)
}

#[test]
fn check_for_updates_command_opens_the_update_popup() {
    let mut h = harness();
    assert!(!update_popup_open(&h), "no popup before the command");
    assert!(h.execute("help.check_updates"), "the command is registered and runs");
    h.run_steps(3);
    assert!(update_popup_open(&h), "the update popup shows the check");
}

#[test]
fn the_preference_keeps_the_check_at_start_off_and_is_saved() {
    let mut h = harness();
    assert!(check_at_start_saved(h.state()), "on by default");

    h.state_mut().apply_settings(&import_json(r#"{"update_check_at_start": false}"#).0);
    assert!(!check_at_start_saved(h.state()), "the preference turns the start check off");

    // The choice survives a restart (settings snapshot into a fresh app).
    let mut restarted = crate::control::new_app();
    restarted.apply_settings(&h.state().settings_snapshot());
    assert!(!check_at_start_saved(&restarted), "the choice is kept");

    // Checking by hand still works with the start check off.
    assert!(h.execute("help.check_updates"));
    h.run_steps(3);
    assert!(update_popup_open(&h), "the manual check still opens the popup");
}

#[test]
fn settings_from_the_old_opt_in_leave_the_check_at_start_on() {
    let mut app = crate::control::new_app();
    app.apply_settings(&import_json(r#"{"check_updates_at_start": false}"#).0);
    assert!(check_at_start_saved(&app), "a key of the removed option decides nothing");
    assert_ne!(app.settings_snapshot().layout.update_check_at_start, Some(false));
}
