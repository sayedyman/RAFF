//! Raff's Linux packaging is one desktop entry in `packaging/raff/`, installed per user by
//! `packaging/raff/install.sh`. The upstream file-manager "Combine files" entries (KDE
//! service menu, Nemo, libfm, Nautilus) were removed with the upstream packaging and are
//! not part of Raff; `--combine` itself still works from the command line.

use std::path::Path;

const APP_ID: &str = "online.sayedportfolio.raff";

fn read(relative: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

#[test]
fn the_desktop_entry_is_raffs_and_opens_pdfs_and_epubs() {
    let entry = read(&format!("packaging/raff/{APP_ID}.desktop"));
    for line in ["Type=Application", "Name=Raff", "Exec=raff %F"] {
        assert!(entry.lines().any(|l| l == line), "{line} in:\n{entry}");
    }
    assert!(entry.lines().any(|l| l == format!("Icon={APP_ID}")), "{entry}");
    assert!(entry.lines().any(|l| l == format!("StartupWMClass={APP_ID}")), "dock matches the window to this entry:\n{entry}");
    let mime = entry.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("MimeType");
    for kind in ["application/pdf", "application/epub+zip"] {
        assert!(mime.split(';').any(|m| m == kind), "{kind} in {mime}");
    }
}

#[test]
fn install_and_uninstall_agree_on_the_entry_and_icons() {
    let install = read("packaging/raff/install.sh");
    let uninstall = read("packaging/raff/uninstall.sh");
    for name in [format!("{APP_ID}.desktop"), format!("{APP_ID}.png")] {
        assert!(install.contains(&name), "install.sh installs {name}");
        assert!(uninstall.contains(&name), "uninstall.sh removes {name}");
    }
    for script in [&install, &uninstall] {
        assert!(!script.contains("ai.storyteller.pdfcraft"), "no upstream app id in Raff packaging");
    }
}
