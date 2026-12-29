#!/bin/sh
# Raff installer / updater for Linux (no sudo, everything under $HOME).
#
#   curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
#
# Downloads the latest release AppImage from github.com/sayedyman/RAFF, installs it
# to ~/Applications/Raff.AppImage, puts a `raff` command in ~/.local/bin, and adds a
# desktop entry + icon so Raff shows up in the app grid. Re-running updates in place;
# `raff --update` does the same from the installed command.
set -eu

REPO="sayedyman/RAFF"
APP_DIR="$HOME/Applications"
APP_IMAGE="$APP_DIR/Raff.AppImage"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"

if ! command -v curl >/dev/null 2>&1; then
    echo "error: curl is required to install Raff." >&2
    echo "On Fedora:  sudo dnf install curl" >&2
    echo "On Debian/Ubuntu:  sudo apt install curl" >&2
    exit 1
fi

echo "Finding the latest Raff release..."
# Latest-release API: pick the first .AppImage asset's download URL.
api="https://api.github.com/repos/$REPO/releases/latest"
url=$(curl -fsSL "$api" \
    | grep -o '"browser_download_url": *"[^"]*\.AppImage"' \
    | head -n 1 \
    | sed 's/.*"\(https[^"]*\)"/\1/') || url=""
if [ -z "$url" ]; then
    echo "error: no AppImage found in the latest release of $REPO." >&2
    echo "Check https://github.com/$REPO/releases" >&2
    exit 1
fi

mkdir -p "$APP_DIR" "$BIN_DIR" "$DESKTOP_DIR" "$ICON_DIR"

echo "Downloading $url"
tmp=$(mktemp "$APP_DIR/.Raff.AppImage.tmp.XXXXXX")
trap 'rm -f "$tmp"' EXIT
curl -fL --progress-bar -o "$tmp" "$url"
chmod +x "$tmp"
# Atomic replace: the running copy (if any) keeps its inode, the new one lands whole.
mv -f "$tmp" "$APP_IMAGE"
trap - EXIT

# Icon for the desktop entry (best effort: Raff still runs without it).
curl -fsSL -o "$ICON_DIR/online.sayedportfolio.raff.png" \
    "https://raw.githubusercontent.com/$REPO/main/assets/raff/raff-icon-256.png" \
    || echo "warning: could not download the Raff icon; continuing." >&2

# The `raff` command: --update re-runs this installer, anything else opens Raff.
# Without FUSE the AppImage cannot mount, so fall back to extract-and-run.
cat > "$BIN_DIR/raff" <<'WRAPPER'
#!/bin/sh
if [ "${1:-}" = "--uninstall" ]; then
    "$HOME/Applications/Raff.AppImage" --uninstall || true
    rm -f "$HOME/Applications/Raff.AppImage" "$HOME/.local/bin/raff" \
        "$HOME/.local/share/applications/online.sayedportfolio.raff.desktop" \
        "$HOME/.local/share/applications/raff.desktop"
    exit 0
fi
if [ "${1:-}" = "--update" ]; then
    exec sh -c 'curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh'
fi
if command -v fusermount >/dev/null 2>&1 || command -v fusermount3 >/dev/null 2>&1; then
    exec "$HOME/Applications/Raff.AppImage" "$@"
else
    exec "$HOME/Applications/Raff.AppImage" --appimage-extract-and-run "$@"
fi
WRAPPER
chmod +x "$BIN_DIR/raff"

# Exactly one desktop entry (named after the window app id, so the dock logo
# matches); remove the stale raff.desktop duplicate from earlier versions.
rm -f "$DESKTOP_DIR/raff.desktop"
cat > "$DESKTOP_DIR/online.sayedportfolio.raff.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Raff
Comment=Your Books. Your Space. — personal library and PDF reader
Exec=$BIN_DIR/raff %F
Icon=$ICON_DIR/online.sayedportfolio.raff.png
Terminal=false
Categories=Office;Viewer;
MimeType=application/pdf;application/epub+zip;
StartupWMClass=online.sayedportfolio.raff
DESKTOP

# Refresh caches when the tools exist (GNOME/Fedora pick changes up anyway).
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DESKTOP_DIR" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" || true

echo ""
echo "Raff installed:"
echo "  AppImage   $APP_IMAGE"
echo "  Command    $BIN_DIR/raff"
echo "  Desktop    $DESKTOP_DIR/online.sayedportfolio.raff.desktop"
case ":$PATH:" in
    *":$BIN_DIR:"*) echo "Run it with:  raff" ;;
    *) echo "Note: $BIN_DIR is not on your PATH yet. Add it, or launch Raff from your app grid." ;;
esac
echo "Update later with:  raff --update"
