//! Raff packaging reality: a Linux AppImage plus `packaging/raff/` (desktop entry and
//! per-user install/uninstall scripts). The upstream Flatpak manifests were removed with the
//! rest of the upstream packaging, so nothing here may point at them again; instead the
//! install and uninstall scripts must agree on the one desktop entry and icon name.

const DESKTOP: &str = include_str!("../../../packaging/raff/online.sayedportfolio.raff.desktop");
const INSTALL: &str = include_str!("../../../packaging/raff/install.sh");
const UNINSTALL: &str = include_str!("../../../packaging/raff/uninstall.sh");
const BUILD_APPIMAGE: &str = include_str!("../../../packaging/raff/build-appimage.sh");

#[test]
fn raff_packaging_is_one_desktop_entry_installed_and_removed_by_name() {
    for line in ["Name=Raff", "Exec=raff %F", "Icon=online.sayedportfolio.raff", "StartupWMClass=online.sayedportfolio.raff"] {
        assert!(DESKTOP.lines().any(|l| l == line), "desktop entry declares {line}:\n{DESKTOP}");
    }
    assert!(INSTALL.contains("online.sayedportfolio.raff.desktop"), "install.sh installs the entry by its app-id name");
    assert!(UNINSTALL.contains("online.sayedportfolio.raff.desktop"), "uninstall.sh removes the same entry");
    assert!(INSTALL.contains("online.sayedportfolio.raff.png"), "install.sh installs icons under the app id");
    assert!(UNINSTALL.contains("online.sayedportfolio.raff.png"), "uninstall.sh removes the same icons");
    // No upstream packaging is resurrected: the scripts name Raff only.
    for script in [INSTALL, UNINSTALL] {
        assert!(!script.contains("ai.storyteller.pdfcraft"), "no upstream app id in Raff packaging scripts");
    }
}

#[test]
fn raff_appimage_build_bundles_the_ocr_models() {
    // Scan & OCR cannot run without the models, and they are not in git: the build
    // fetches them and installs them where the recogniser searches beside the
    // executable (usr/share/pdfcraft/models, crates/ocr Models::dirs_beside_exe).
    assert!(BUILD_APPIMAGE.contains("cargo run -q -p xtask -- models"), "build fetches the models");
    assert!(BUILD_APPIMAGE.contains("usr/share/pdfcraft/models"), "models land in the searched layout");
    for model in ["text-detection.onnx", "text-recognition.onnx", "ATTRIBUTION.txt"] {
        assert!(BUILD_APPIMAGE.contains(model), "build installs {model}");
    }
}
