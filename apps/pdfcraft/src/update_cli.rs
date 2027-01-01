//! `raff --update [--yes]`: check the installed version against the latest
//! GitHub release before downloading anything.
//!
//! Up to date (installed is the latest release or newer): say so, exit 0,
//! download nothing. A newer release: ask first — on the terminal, never
//! silently — and only then hand over to the installer, which re-checks and
//! does the download (`--yes` is passed on so the person is not asked twice).
//! With no terminal to ask on, nothing is downloaded and the message says how
//! to confirm (`raff --update --yes`). The install script applies the same
//! gate on its own, so `curl … | sh` behaves the same way. The download is
//! the small delta patch of the program file; the installer never falls
//! back to the whole AppImage unless `--full` was given explicitly
//! (`raff --update --yes --full`).

use std::io::{BufRead, IsTerminal, Write};

const RELEASES_API: &str = "https://api.github.com/repos/sayedyman/RAFF/releases/latest";
const INSTALLER: &str = "curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s -- --yes";
const INSTALLER_FULL: &str = "curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s -- --yes --full";

/// What `--update` should do once both versions are known.
#[derive(Debug, PartialEq, Eq)]
enum Decision {
    /// Installed is the latest release or newer: download nothing.
    UpToDate,
    /// A newer release exists and the person has not confirmed yet: ask.
    Ask,
    /// A newer release exists and `--yes` already confirmed it: download.
    Download,
}

fn decide(installed: &str, latest: &str, assume_yes: bool) -> Option<Decision> {
    match is_newer(latest, installed)? {
        false => Some(Decision::UpToDate),
        true if assume_yes => Some(Decision::Download),
        true => Some(Decision::Ask),
    }
}

/// Numeric dotted-version comparison ("0.24.0" > "0.23.1"); a leading `v` and
/// any suffix after the dotted number (a build label) are ignored. `None`
/// when either side carries no version at all.
fn is_newer(candidate: &str, installed: &str) -> Option<bool> {
    let (a, b) = (parse_version(candidate)?, parse_version(installed)?);
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return Some(x > y);
        }
    }
    Some(false)
}

fn parse_version(text: &str) -> Option<Vec<u64>> {
    let text = text.trim().trim_start_matches('v');
    let dotted: String = text.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let parts: Vec<u64> = dotted.split('.').filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(u64::MAX)).collect();
    (!parts.is_empty()).then_some(parts)
}

/// The latest release's tag, through `curl` (the same tool install.sh uses,
/// so no HTTP dependency is added).
fn latest_release() -> Option<String> {
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "15", "-H", "Accept: application/vnd.github+json", RELEASES_API])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    json.get("tag_name")?.as_str().map(|tag| tag.trim().trim_start_matches('v').to_string())
}

/// Ask on the terminal. `Some(true)` yes, `Some(false)` no, `None` when there
/// is no terminal to ask on — never guess yes. stdin is only read when it is
/// a terminal; otherwise `/dev/tty` is asked (unix), as in install.sh.
fn confirm(question: &str) -> Option<bool> {
    if std::io::stdin().is_terminal() {
        say(&format!("{question} [y/N] "));
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() {
            return Some(false);
        }
        return Some(is_yes(&line));
    }
    #[cfg(unix)]
    {
        let tty = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty").ok()?;
        let mut writer = &tty;
        let _ = write!(writer, "{question} [y/N] ");
        let _ = writer.flush();
        let mut line = String::new();
        if std::io::BufReader::new(&tty).read_line(&mut line).is_err() {
            return Some(false);
        }
        Some(is_yes(&line))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// Print without panicking on a closed stdout (the `--help` rule in main.rs).
fn say(text: &str) {
    let _ = write!(std::io::stdout().lock(), "{text}");
    let _ = std::io::stdout().flush();
}

fn say_line(text: &str) {
    say(&format!("{text}\n"));
}

/// Run `raff --update`; returns the process exit code.
pub(crate) fn run(assume_yes: bool, full: bool) -> i32 {
    let installed = pdfcraft_engine::build_info::version();
    let Some(latest) = latest_release() else {
        let _ = writeln!(
            std::io::stderr().lock(),
            "error: could not check the latest Raff release (offline?). Nothing downloaded."
        );
        return 1;
    };
    match decide(&installed, &latest, assume_yes) {
        Some(Decision::UpToDate) => {
            say_line(&format!("Raff {installed} is already up to date (latest release: {latest}). Nothing downloaded."));
            0
        }
        Some(Decision::Ask) => {
            match confirm(&format!("Raff {latest} is available (installed: {installed}). Download and install it?")) {
                Some(true) => download(full),
                Some(false) => {
                    say_line("Not downloaded. Run `raff --update` again when you want the update.");
                    0
                }
                None => {
                    say_line(&format!(
                        "Raff {latest} is available (installed: {installed}), but there is no terminal here to ask on."
                    ));
                    say_line("Nothing downloaded. To confirm the download, run:  raff --update --yes");
                    0
                }
            }
        }
        Some(Decision::Download) => download(full),
        None => {
            let _ = writeln!(
                std::io::stderr().lock(),
                "error: could not read the latest Raff version ({latest}). Nothing downloaded."
            );
            1
        }
    }
}

/// Hand over to the installer (already confirmed, hence `--yes`); it
/// re-checks the installed version before downloading.
fn download(full: bool) -> i32 {
    let installer = if full { INSTALLER_FULL } else { INSTALLER };
    match std::process::Command::new("sh").arg("-c").arg(installer).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::{Decision, decide, is_newer, is_yes};

    #[test]
    fn an_up_to_date_install_downloads_nothing() {
        assert_eq!(decide("0.24.11", "0.24.11", false), Some(Decision::UpToDate));
        assert_eq!(decide("0.24.11", "v0.24.11", true), Some(Decision::UpToDate), "--yes never re-downloads the same version");
        assert_eq!(decide("0.25.0", "0.24.11", false), Some(Decision::UpToDate), "installed newer than the release");
    }

    #[test]
    fn a_newer_release_asks_unless_confirmed() {
        assert_eq!(decide("0.24.11", "0.25.0", false), Some(Decision::Ask));
        assert_eq!(decide("0.24.11", "v0.25.0", true), Some(Decision::Download));
    }

    #[test]
    fn version_comparison_is_numeric_and_dotted() {
        assert_eq!(is_newer("0.24.0", "0.23.1"), Some(true));
        assert_eq!(is_newer("1.0", "0.99.9"), Some(true));
        assert_eq!(is_newer("0.24.11", "0.24.11 (label)"), Some(false));
        assert_eq!(is_newer("0.24", "0.24.0"), Some(false));
        assert_eq!(is_newer("", "0.24.11"), None);
        assert_eq!(is_newer("latest", "0.24.11"), None);
    }

    #[test]
    fn only_an_explicit_yes_confirms() {
        for yes in ["y", "Y", "yes", "YES", " yes \n"] {
            assert!(is_yes(yes), "{yes:?}");
        }
        for no in ["", "n", "no", "yeah", "\n"] {
            assert!(!is_yes(no), "{no:?}");
        }
    }
}
