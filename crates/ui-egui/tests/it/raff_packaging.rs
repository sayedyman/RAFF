//! Raff ships a Linux desktop entry only; there is no macOS bundle whose
//! `CFBundleLocalizations` could drift from the interface languages. Guard the packaging
//! that does exist: the desktop entry's identity and file types, and that the interface
//! still offers English (fallback) and Arabic.

use pdfcraft_ui_egui::i18n::LANGUAGES;

#[test]
fn raff_desktop_entry_declares_identity_file_types_and_languages_exist() {
    let entry = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/raff/online.sayedportfolio.raff.desktop"));
    for line in ["Type=Application", "Name=Raff", "Exec=raff %F", "Icon=online.sayedportfolio.raff", "StartupWMClass=online.sayedportfolio.raff"] {
        assert!(entry.lines().any(|l| l == line), "desktop entry declares {line}:\n{entry}");
    }
    let mime = entry.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("desktop entry declares MimeType");
    for kind in ["application/pdf", "application/epub+zip"] {
        assert!(mime.split(';').any(|m| m == kind), "desktop entry opens {kind}: {mime}");
    }
    let codes: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
    assert_eq!(codes.first(), Some(&"en"), "English first: the source and the fallback");
    assert!(codes.contains(&"ar"), "Arabic is offered: {codes:?}");
    // The deleted upstream bundle template stays deleted.
    let plist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/macos/Info.plist.in");
    assert!(!plist.exists(), "no macOS bundle template in Raff packaging");
}
