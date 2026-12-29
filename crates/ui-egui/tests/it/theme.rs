//! Theme preferences stay in sync across both menus, OS changes and saved settings. The mode a
//! frame resolved is read from `ui.state` (filled from the frame's resolved `RootEnv`), the saved
//! choice from the settings the app would write.

use craft::theme::ModeChoice;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::settings::import_json;
use serde_json::json;

use crate::control::{ControlClient, answer, call, new_app, ok, send};

/// An app whose first frame has not run, restored from `settings` when given, on a desktop that
/// says `system`; the control channel is attached.
fn harness_with(settings: Option<&'static str>, system: Option<egui::Theme>, run: bool) -> (Harness<'static, PdfCraftApp>, ControlClient) {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut h = Harness::builder().with_size(egui::vec2(1100.0, 800.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        {
            let mut app = new_app();
            app.set_option(&egui::Context::default(), "language", "en").unwrap();
            if let Some(json) = settings {
                app.apply_settings(&import_json(json).0);
            }
            app.attach_control(craft::automation::ControlChannel::new(rx), None);
            app
        }
    });
    os_theme(&mut h, system);
    if run {
        h.run_steps(4);
    }
    (h, tx)
}

/// The desktop reports `theme` as the windowing integration does: the raw input's field, and an
/// `Event::SystemTheme` for a scheme it knows. An integration never reports a known scheme as gone.
fn os_theme(h: &mut Harness<'static, PdfCraftApp>, theme: Option<egui::Theme>) {
    let input = h.input_mut();
    input.system_theme = theme;
    if let Some(theme) = theme {
        input.events.push(egui::Event::SystemTheme(theme));
    }
}

fn harness() -> (Harness<'static, PdfCraftApp>, ControlClient) {
    harness_with(None, Some(egui::Theme::Dark), true)
}

/// The choice the app would save now; a fresh install saves none, which is System.
fn saved_choice(h: &Harness<'static, PdfCraftApp>) -> ModeChoice {
    h.state().settings_snapshot().layout.theme.unwrap_or(ModeChoice::System)
}

/// The preference the app holds (`System`, `Light` or `Dark`) and the mode its last frame resolved
/// (`Light` or `Dark`), as `ui.state` reports them, and the choice the saved settings hold.
fn assert_theme(h: &mut Harness<'static, PdfCraftApp>, c: &ControlClient, preference: &str, mode: &str) {
    let state = ok(h, c, "ui.state", json!({}));
    assert_eq!(state["theme_preference"], preference);
    assert_eq!(state["theme"], mode);
    let choice = match preference {
        "Light" => ModeChoice::Light,
        "Dark" => ModeChoice::Dark,
        _ => ModeChoice::System,
    };
    assert_eq!(saved_choice(h), choice, "the saved choice follows the preference");
}

/// Runs a View ▸ Display theme command (Raff has no title-bar theme button, and the
/// menu bar itself only shows with a document open).
fn pick_view_theme(h: &mut Harness<'static, PdfCraftApp>, command: &str) {
    use crate::support::AppHarness as _;
    assert!(h.execute(command), "{command} runs");
    h.run_steps(3);
}

/// Raff is dark by default (DESIGN.md): a fresh profile starts Dark whatever the desktop
/// says, so the chrome matches the dark library; a saved choice still wins.
#[test]
fn a_fresh_install_starts_dark() {
    let (mut h, c) = harness();
    assert_theme(&mut h, &c, "Dark", "Dark");
    let (mut quiet, qc) = harness_with(None, None, true);
    assert_theme(&mut quiet, &qc, "Dark", "Dark");
    let (mut light_desktop, lc) = harness_with(None, Some(egui::Theme::Light), true);
    assert_theme(&mut light_desktop, &lc, "Dark", "Dark");
    let (mut saved, sc) = harness_with(Some(r#"{"theme":"Light"}"#), Some(egui::Theme::Dark), true);
    assert_theme(&mut saved, &sc, "Light", "Light");
}

#[test]
fn theme_commands_share_three_state_preferences() {
    let (mut h, c) = harness();
    // Fresh: Dark by default, whatever the desktop says.
    assert_theme(&mut h, &c, "Dark", "Dark");

    pick_view_theme(&mut h, "view.theme.system");
    assert_theme(&mut h, &c, "System", "Dark");
    os_theme(&mut h, Some(egui::Theme::Light));
    h.run_steps(3);
    assert_theme(&mut h, &c, "System", "Light");

    pick_view_theme(&mut h, "view.theme.light");
    assert_theme(&mut h, &c, "Light", "Light");
    // A manual choice exits system mode and survives subsequent OS changes.
    os_theme(&mut h, Some(egui::Theme::Dark));
    h.run_steps(2);
    assert_theme(&mut h, &c, "Light", "Light");

    pick_view_theme(&mut h, "view.theme.dark");
    assert_theme(&mut h, &c, "Dark", "Dark");
    os_theme(&mut h, Some(egui::Theme::Light));
    h.run_steps(2);
    assert_theme(&mut h, &c, "Dark", "Dark");
}

/// The last release wrote `Light`, `Dark` and `System` capitalised and this one writes them in
/// lower case; both read, and a value that is neither leaves the dark default.
#[test]
fn saved_preferences_restore_with_legacy_light_dark_settings() {
    for (json, preference, mode) in [
        (r#"{"theme":"light"}"#, "Light", "Light"),
        (r#"{"theme":"dark"}"#, "Dark", "Dark"),
        (r#"{"theme":"system"}"#, "System", "Light"),
        (r#"{"theme":"Dark"}"#, "Dark", "Dark"),
        (r#"{"theme":"Light"}"#, "Light", "Light"),
        (r#"{"theme":"System"}"#, "System", "Light"),
        (r#"{"theme":"Purple"}"#, "Dark", "Dark"),
    ] {
        let (mut h, c) = harness_with(Some(json), None, true);
        assert_theme(&mut h, &c, preference, mode);
    }
    // What one app saves, another reads back.
    let (mut h, c) = harness();
    ok(&mut h, &c, "ui.set", json!({"key": "theme", "value": "dark"}));
    let snapshot = h.state().settings_snapshot();
    let (mut restored, rc) = harness_with(None, None, true);
    restored.state_mut().apply_settings(&snapshot);
    restored.run_steps(2);
    assert_theme(&mut restored, &rc, "Dark", "Dark");
}

/// A theme command or option sent before the first frame takes effect on that frame.
#[test]
fn commands_and_options_apply_before_the_first_frame() {
    let (mut h, c) = harness_with(None, None, false);
    let steps = [
        ("ui.command", json!({"id": "view.theme.dark"}), "Dark", "Dark"),
        ("ui.command", json!({"id": "view.theme.system"}), "System", "Light"),
        // The palette/control toggle goes through the same preference.
        ("ui.command", json!({"id": "view.theme"}), "Dark", "Dark"),
        ("ui.command", json!({"id": "view.theme.light"}), "Light", "Light"),
        ("ui.set", json!({"key": "theme", "value": "dark"}), "Dark", "Dark"),
    ];
    let mut waiting = Vec::new();
    for (method, params, ..) in &steps {
        waiting.push(send(&c, method, params.clone()));
        waiting.push(send(&c, "ui.state", json!({})));
    }
    let refused = send(&c, "ui.set", json!({"key": "theme", "value": "purple"}));
    let after = send(&c, "ui.state", json!({}));
    h.step();
    for (pair, (.., preference, mode)) in waiting.chunks(2).zip(&steps) {
        answer(&pair[0]).unwrap();
        let state = answer(&pair[1]).unwrap();
        assert_eq!(state["theme_preference"], *preference);
        assert_eq!(state["theme"], *mode);
    }
    assert!(answer(&refused).unwrap_err().contains("light, dark, or system"));
    assert_eq!(answer(&after).unwrap()["theme_preference"], "Dark");
    // The first frame itself drew with it.
    assert_theme(&mut h, &c, "Dark", "Dark");
}

#[test]
fn restored_system_tracks_native_input_without_rewriting_saved_preference() {
    let (mut h, c) = harness_with(Some(r#"{"theme":"system"}"#), None, true);
    for (input, expected) in
        [(Some(egui::Theme::Dark), "Dark"), (Some(egui::Theme::Light), "Light"), (None, "Light"), (Some(egui::Theme::Dark), "Dark")]
    {
        os_theme(&mut h, input);
        h.run_steps(3);
        assert_theme(&mut h, &c, "System", expected);
    }
    for (manual, expected) in [("light", "Light"), ("dark", "Dark")] {
        ok(&mut h, &c, "ui.set", json!({"key": "theme", "value": manual}));
        for input in [Some(egui::Theme::Dark), Some(egui::Theme::Light), None] {
            os_theme(&mut h, input);
            h.run_steps(3);
            assert_theme(&mut h, &c, expected, expected);
        }
    }
    assert!(call(&mut h, &c, "ui.set", json!({"key": "theme", "value": "purple"})).is_err());
}

/// Settings ▸ Appearance: the Appearance Mode segmented control (System/Dark/Light)
/// stays in sync with the preference; manual choices stay fixed across OS changes,
/// System follows the OS both ways, and the Active badge tracks the resolved mode.
#[test]
fn preferences_theme_cards_and_use_system_setting_stay_in_sync() {
    // Settings draws the Arabic language name; without an Arabic face in the test
    // font stack egui panics on the missing glyph instead of drawing tofu.
    if crate::support::skip_without_glyphs("preferences_theme_cards_and_use_system_setting_stay_in_sync", "en", "العربية") {
        return;
    }
    fn pick_mode(h: &mut Harness<'static, PdfCraftApp>, choice: &str) {
        // The segmented control's buttons; the last match is the control's, not a
        // same-named label elsewhere on the page.
        let node = h.query_all_by_label(choice).last().unwrap_or_else(|| panic!("mode option {choice}"));
        node.scroll_to_me();
        h.run_steps(2);
        h.query_all_by_label(choice).last().expect("mode option").click();
        h.run_steps(3);
    }
    let (mut h, c) = harness();
    h.state_mut().open_preferences();
    h.run_steps(5);
    h.query_all_by_label("Appearance").next().expect("Appearance in Settings").click();
    h.run_steps(5);
    // A fresh install is Dark by default, and the badge says so.
    assert_theme(&mut h, &c, "Dark", "Dark");
    assert!(h.query_by_label("Dark Active").is_some(), "badge tracks the resolved mode");

    pick_mode(&mut h, "Light");
    assert_theme(&mut h, &c, "Light", "Light");
    assert!(h.query_by_label("Light Active").is_some());
    // OS changes leave a manual choice alone.
    os_theme(&mut h, Some(egui::Theme::Dark));
    h.run_steps(2);
    assert_theme(&mut h, &c, "Light", "Light");

    pick_mode(&mut h, "System");
    assert_theme(&mut h, &c, "System", "Dark");
    assert!(h.query_by_label("Dark Active").is_some());
    os_theme(&mut h, Some(egui::Theme::Light));
    h.run_steps(3);
    assert_theme(&mut h, &c, "System", "Light");
    assert!(h.query_by_label("Light Active").is_some());

    pick_mode(&mut h, "Dark");
    assert_theme(&mut h, &c, "Dark", "Dark");
}
