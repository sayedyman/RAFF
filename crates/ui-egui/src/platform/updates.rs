//! Raff's own update check: once a day on launch (Preferences permitting) it asks
//! GitHub for the latest release of sayedyman/RAFF and, when that is newer than the
//! running build, raises a banner offering the release page. No upstream endpoint is
//! contacted; offline or any failure is silent. The fetch runs on a background thread
//! through `curl` (the same tool install.sh uses), so no HTTP dependency is added.

use crate::PdfCraftApp;

const RELEASES_API: &str = "https://api.github.com/repos/sayedyman/RAFF/releases/latest";
const DAY_SECS: i64 = 24 * 60 * 60;

impl PdfCraftApp {
    /// The desktop app asks for a newer release once it has started.
    pub fn set_startup_update_check(&mut self, on: bool) {
        self.startup_check = on;
    }

    /// Help ▸ Check for updates: check now, ignoring the daily gate.
    pub fn check_for_updates(&mut self) {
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
                    if let Some((version, url)) = found {
                        self.notify(format!("Raff {version} is available"));
                        self.update_banner = Some((version, url));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.update_rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(500)),
            }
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

/// The stamp file that keeps the launch check to once a day.
fn stamp_file() -> Option<std::path::PathBuf> {
    crate::app::settings::resolution().dir.as_ref().map(|d| d.join("update-check.txt"))
}

fn due(force: bool) -> bool {
    if force {
        return true;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let last = stamp_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| t.trim().parse::<i64>().ok())
        .unwrap_or(0);
    if now - last < DAY_SECS {
        return false;
    }
    if let Some(file) = stamp_file() {
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(file, now.to_string());
    }
    true
}

/// `Some((version, release_url))` when GitHub's latest release is newer; `None`
/// otherwise, including offline. Never reports an error to the user.
fn check_latest(current: &str, force: bool) -> Option<(String, String)> {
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
    let tag = json.get("tag_name")?.as_str()?.trim().trim_start_matches('v').to_string();
    let url = json
        .get("html_url")
        .and_then(|u| u.as_str())
        .unwrap_or("https://github.com/sayedyman/RAFF/releases")
        .to_string();
    newer(&tag, current).then_some((tag, url))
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
    use super::newer;

    #[test]
    fn version_comparison() {
        assert!(newer("v0.24.0", "0.23.1"));
        assert!(newer("1.0", "0.99.9"));
        assert!(!newer("0.23.1", "0.23.1"));
        assert!(!newer("0.23.0", "0.23.1"));
    }
}
