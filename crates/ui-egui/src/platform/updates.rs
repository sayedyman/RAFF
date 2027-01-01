//! Raff's own update check: on every launch (Preferences permitting) it asks
//! GitHub for the latest release of sayedyman/RAFF and, when that is newer than the
//! running build, raises a banner offering the release page. No upstream endpoint is
//! contacted; offline or any failure is silent. The fetch runs on a background thread
//! through `curl` (the same tool install.sh uses), so no HTTP dependency is added.

use crate::PdfCraftApp;

const RELEASES_API: &str = "https://api.github.com/repos/sayedyman/RAFF/releases?per_page=30";

#[derive(Clone)]
pub enum UpdatePopup {
    Checking,
    Found { version: String, url: String, notes: String, asset: String },
    Downloading,
    Failed,
    UpToDate,
}

impl PdfCraftApp {
    /// The desktop app asks for a newer release once it has started.
    pub fn set_startup_update_check(&mut self, on: bool) {
        self.startup_check = on;
    }

    /// Help ▸ Check for updates: check now, ignoring the daily gate.
    pub fn check_for_updates(&mut self) {
        self.update_manual = true;
        self.update_popup = Some(UpdatePopup::Checking);
        self.start_update_check(true);
    }

    pub(crate) fn update_logic(&mut self, ctx: &egui::Context) {
        if self.startup_check && self.update_check_at_start && !self.update_started {
            self.start_update_check(false);
        }
        if let Some(rx) = &self.update_rx {
            match rx.try_recv() {
                Ok(found) => {
                    self.update_rx = None;
                    match found {
                        Some((version, url, notes, asset)) => {
                            self.notify(format!("Raff {version} is available"));
                            self.update_popup = Some(UpdatePopup::Found { version, url, notes, asset });
                        }
                        None if self.update_manual => {
                            self.update_popup = Some(UpdatePopup::UpToDate);
                        }
                        None => {}
                    }
                    self.update_manual = false;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.update_rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(500)),
            }
        }
        if let Some(rx) = &self.update_install_rx {
            match rx.try_recv() {
                Ok(true) => {
                    // Relaunch the updated Raff: the AppImage path when running
                    // from one, otherwise the installed `raff` command (the
                    // extracted AppDir layout has no APPIMAGE variable).
                    let exe = std::env::var("APPIMAGE").ok().filter(|p| !p.is_empty())
                        .or_else(|| std::env::var_os("HOME")
                            .map(|h| std::path::PathBuf::from(h).join(".local/bin/raff"))
                            .filter(|p| p.exists())
                            .map(|p| p.display().to_string()));
                    if let Some(exe) = exe {
                        let _ = std::process::Command::new(&exe).spawn();
                    }
                    std::process::exit(0);
                }
                Ok(false) => {
                    self.update_install_rx = None;
                    self.update_popup = Some(UpdatePopup::Failed);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.update_install_rx = None;
                    self.update_popup = Some(UpdatePopup::Failed);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(500)),
            }
        }
        self.show_update_popup(ctx);
    }

    fn show_update_popup(&mut self, ctx: &egui::Context) {
        let Some(popup) = self.update_popup.clone() else { return };
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("raff-update-dim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            ui.painter().rect_filled(screen, 0.0, egui::Color32::from_black_alpha(160));
            ui.allocate_rect(screen, egui::Sense::click());
        });
        let mut close = false;
        let mut download: Option<String> = None;
        egui::Window::new("raff-update-popup")
            .title_bar(false).collapsible(false).resizable(false).movable(false).order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(egui::Frame::new().fill(if ctx.global_style().visuals.dark_mode { egui::Color32::from_rgb(0x17,0x17,0x17) } else { egui::Color32::from_rgb(0xFF,0xFE,0xFA) }).stroke(egui::Stroke::new(1.0, if ctx.global_style().visuals.dark_mode { egui::Color32::from_rgb(0x39,0x42,0x39) } else { egui::Color32::from_rgb(0xDE,0xDC,0xD3) })).corner_radius(16.0).inner_margin(egui::Margin::same(26)))
            .show(ctx, |ui| {
                ui.set_width(540.0);
                ui.horizontal(|ui| { crate::home::library_ui::raff_mark(ui, 34.0); ui.add_space(4.0); ui.label(egui::RichText::new("RAFF").size(13.0).strong().color(egui::Color32::from_rgb(0x87,0x96,0x6A))); ui.label(egui::RichText::new(crate::i18n::t("Check for updates")).size(13.0).weak()); });
                ui.add_space(14.0);
                match &popup {
                    UpdatePopup::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(egui::RichText::new(crate::i18n::t("Checking for updates\u{2026}")).size(17.0).strong());
                        });
                    }
                    UpdatePopup::UpToDate => {
                        ui.horizontal(|ui| { ui.label(egui::RichText::new("✓").size(22.0).strong().color(egui::Color32::from_rgb(0x87,0x96,0x6A))); ui.label(egui::RichText::new(crate::i18n::t("Raff is up to date")).size(20.0).strong()); });
                        ui.add_space(8.0);
                        ui.label(crate::i18n::t("You already have the latest version."));
                        ui.add_space(18.0);
                        if ui.add(egui::Button::new(egui::RichText::new(crate::i18n::t("Got it")).size(15.0).strong()).fill(egui::Color32::from_rgb(0x87,0x96,0x6A)).corner_radius(10.0).min_size(egui::vec2(140.0, 46.0))).clicked() {
                            close = true;
                        }
                    }
                    UpdatePopup::Downloading => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(egui::RichText::new(crate::i18n::t("Downloading and installing update\u{2026}")).size(17.0).strong());
                        });
                        ui.add_space(8.0);
                        ui.label(crate::i18n::t("Raff will restart when it is done."));
                    }
                    UpdatePopup::Failed => {
                        ui.label(egui::RichText::new(crate::i18n::t("Update failed")).size(20.0).strong());
                        ui.add_space(8.0);
                        ui.label(crate::i18n::t("The update could not be downloaded or installed, and nothing was downloaded in full. Try again later, or run raff --update in a terminal."));
                        ui.add_space(18.0);
                        if ui.add(egui::Button::new(egui::RichText::new(crate::i18n::t("Got it")).size(15.0).strong()).fill(egui::Color32::from_rgb(0x87,0x96,0x6A)).corner_radius(10.0).min_size(egui::vec2(140.0, 46.0))).clicked() {
                            close = true;
                        }
                    }
                    UpdatePopup::Found { version, url: _, notes, asset } => {
                        ui.label(egui::RichText::new(format!("{} {version}", crate::i18n::t("Update available: Raff"))).size(20.0).strong());
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new(crate::i18n::t("What's new")).size(15.0).strong());
                        ui.add_space(10.0);
                        // Release notes as spaced paragraphs/bullets, not one
                        // cramped block (Sayed, 29 Dec 2026: text overlapped
                        // and was hard to read).
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            ui.set_width(500.0);
                            ui.spacing_mut().item_spacing.y = 12.0;
                            let body = if notes.trim().is_empty() { crate::i18n::t("See the release page for details.").to_string() } else { notes.clone() };
                            for raw in body.lines() {
                                let line = raw.trim();
                                if line.is_empty() { continue; }
                                if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                                    ui.horizontal_top(|ui| {
                                        ui.label(egui::RichText::new("•").size(14.5).color(egui::Color32::from_rgb(0x87,0x96,0x6A)));
                                        ui.allocate_ui(egui::vec2(468.0, 22.0), |ui| {
                                            ui.add(egui::Label::new(egui::RichText::new(item).size(14.5).line_height(Some(22.0))).wrap());
                                        });
                                    });
                                } else {
                                    ui.label(egui::RichText::new(line.trim_start_matches('#').trim()).size(14.5).line_height(Some(22.0)));
                                }
                            }
                        });
                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            if ui.add(egui::Button::new(egui::RichText::new(crate::i18n::t("Update Now")).size(15.0).strong()).fill(egui::Color32::from_rgb(0x87,0x96,0x6A)).corner_radius(10.0).min_size(egui::vec2(170.0, 48.0))).clicked() {
                                download = Some(asset.clone());
                            }
                            if ui.add(egui::Button::new(egui::RichText::new(crate::i18n::t("Later")).size(15.0)).corner_radius(10.0).min_size(egui::vec2(140.0, 48.0))).clicked() {
                                close = true;
                            }
                        });
                    }
                }
            });
        if let Some(asset) = download {
            self.update_popup = Some(UpdatePopup::Downloading);
            let (tx, rx) = std::sync::mpsc::channel();
            self.update_install_rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(install_update(&asset));
            });
            close = false;
        }
        if close {
            self.update_popup = None;
        }
    }

    fn start_update_check(&mut self, force: bool) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = force;
            self.update_started = true;
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.update_rx.is_some() {
            return;
        }
        self.update_started = true;
        let current = pdfcraft_engine::build_info::version().to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(check_latest(&current, force));
        });
    }
}

fn due(_force: bool) -> bool {
    // Every launch, no daily gate (Sayed, 29 Dec 2026): releases land more
    // often than once a day and he should never have to check by hand.
    true
}

/// `Some((version, release_url))` when GitHub's latest release is newer; `None`
/// otherwise, including offline. Never reports an error to the user.
fn check_latest(current: &str, force: bool) -> Option<(String, String, String, String)> {
    if !due(force) {
        return None;
    }
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "10", "-H", "Accept: application/vnd.github+json", RELEASES_API])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    pick_update(&json, current)
}

/// From the releases list (newest first), the update to offer: the newest
/// release when it is newer than `current`, with notes combining EVERY
/// release newer than `current` — so someone who skipped versions sees what
/// each skipped release brought, not only the latest one's notes. Drafts and
/// prereleases never count.
fn pick_update(json: &serde_json::Value, current: &str) -> Option<(String, String, String, String)> {
    let releases: Vec<&serde_json::Value> = json.as_array()?.iter()
        .filter(|r| r.get("draft").and_then(|d| d.as_bool()) != Some(true)
            && r.get("prerelease").and_then(|d| d.as_bool()) != Some(true))
        .collect();
    let tag_of = |r: &serde_json::Value| r.get("tag_name").and_then(|t| t.as_str())
        .map(|t| t.trim().trim_start_matches('v').to_string());
    let latest = releases.first()?;
    let tag = tag_of(latest)?;
    if !newer(&tag, current) {
        return None;
    }
    let url = latest.get("html_url").and_then(|u| u.as_str())
        .unwrap_or("https://github.com/sayedyman/RAFF/releases").to_string();
    let asset = latest.get("assets").and_then(|a| a.as_array()).and_then(|a| {
        a.iter().find(|x| x.get("name").and_then(|n| n.as_str()) == Some("Raff-x86_64.AppImage"))
            .and_then(|x| x.get("browser_download_url")).and_then(|u| u.as_str()).map(str::to_string)
    }).unwrap_or_default();
    let mut notes = String::new();
    for r in &releases {
        let Some(t) = tag_of(r) else { continue };
        if !newer(&t, current) {
            break;
        }
        if !notes.is_empty() {
            notes.push_str("\n\n");
        }
        notes.push_str(&format!("## Raff {t}\n\n{}", r.get("body").and_then(|b| b.as_str()).unwrap_or("").trim()));
    }
    Some((tag, url, notes, asset))
}

/// Numeric dotted-version comparison ("0.24.0" > "0.23.1"); unparsable parts count as 0.
fn newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim().trim_start_matches('v')
            .split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parse(candidate), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{newer, pick_update};

    #[test]
    fn popup_notes_cover_skipped_releases() {
        let json = serde_json::json!([
            {"tag_name": "v0.26.3", "html_url": "u3", "body": "newest notes",
             "assets": [{"name": "Raff-x86_64.AppImage", "browser_download_url": "a3"}]},
            {"tag_name": "v0.26.2", "html_url": "u2", "body": "skipped notes", "assets": []},
            {"tag_name": "v0.26.1", "html_url": "u1", "body": "already have this", "assets": []},
        ]);
        let (tag, _, notes, asset) = pick_update(&json, "0.26.1").expect("update offered");
        assert_eq!(tag, "0.26.3");
        assert_eq!(asset, "a3");
        assert!(notes.contains("Raff 0.26.3") && notes.contains("newest notes"), "{notes}");
        assert!(notes.contains("Raff 0.26.2") && notes.contains("skipped notes"), "{notes}");
        assert!(!notes.contains("already have this"), "{notes}");
        assert!(pick_update(&json, "0.26.3").is_none(), "up to date offers nothing");
    }

    #[test]
    fn version_comparison() {
        assert!(newer("v0.24.0", "0.23.1"));
        assert!(newer("1.0", "0.99.9"));
        assert!(!newer("0.23.1", "0.23.1"));
        assert!(!newer("0.23.0", "0.23.1"));
    }
}

/// Install the update through install.sh (already confirmed in the popup,
/// hence --yes): it downloads only the delta patch of the program file for
/// the installed version and verifies the patched program's SHA-256. It
/// never falls back to the full download on its own: with no delta for the
/// installed version it stops and reports failure instead of downloading
/// the whole AppImage (only an explicit `raff --update --full` does that).
/// The same path `raff --update` uses, so every update route is a delta
/// update. Returns true on success; the caller relaunches and exits.
fn install_update(asset_url: &str) -> bool {
    if asset_url.is_empty() {
        return false;
    }
    std::process::Command::new("sh")
        .arg("-c")
        .arg("curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s -- --yes")
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
