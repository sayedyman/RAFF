#!/bin/sh
# Raff installer / updater for Linux (no sudo, everything under $HOME).
#
#   curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
#
# Downloads the latest release AppImage from github.com/sayedyman/RAFF, installs it
# to ~/Applications/Raff.AppImage, puts a `raff` command in ~/.local/bin, and adds a
# desktop entry + icon so Raff shows up in the app grid. Re-running updates in place;
# `raff --update` does the same from the installed command.
#
# Version check first: if the installed Raff is already the latest release (or
# newer), this says so and downloads nothing. If a newer release is available it
# asks before downloading (on the terminal, even when piped through `curl | sh`);
# with no terminal to ask on it downloads nothing and says how to confirm.
# A fresh install (nothing installed yet) proceeds without asking.
# `--yes` (or `-y`) confirms an available update up front:
#   curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s -- --yes
set -eu

REPO="sayedyman/RAFF"
APP_DIR="$HOME/Applications"
APP_IMAGE="$APP_DIR/Raff.AppImage"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"

ASSUME_YES=0
for arg in "$@"; do
    case "$arg" in
        --yes|-y) ASSUME_YES=1 ;;
        --help|-h)
            echo "Usage: install.sh [--yes]"
            echo "Install or update Raff. An available update is only downloaded"
            echo "after you confirm; --yes confirms it up front."
            exit 0
            ;;
        *)
            echo "error: unknown option: $arg (try --help)" >&2
            exit 2
            ;;
    esac
done

# "v0.25.0", "raff 0.24.11 (label)" -> "0.25.0" / "0.24.11"; empty if no version.
clean_version() {
    printf '%s' "$1" | sed 's/^[^0-9]*//; s/[^0-9.].*$//; s/\.\.*/./g; s/^\.//; s/\.$//'
}

# True when version $1 is strictly newer than version $2 (numeric, dotted).
version_newer() {
    _a=$(clean_version "$1")
    _b=$(clean_version "$2")
    [ -n "$_a" ] && [ -n "$_b" ] || return 1
    while [ -n "$_a" ] || [ -n "$_b" ]; do
        _x=${_a%%.*}
        _y=${_b%%.*}
        case "$_a" in *.*) _a=${_a#*.} ;; *) _a="" ;; esac
        case "$_b" in *.*) _b=${_b#*.} ;; *) _b="" ;; esac
        [ -n "$_x" ] || _x=0
        [ -n "$_y" ] || _y=0
        if [ "$_x" -gt "$_y" ]; then return 0; fi
        if [ "$_x" -lt "$_y" ]; then return 1; fi
    done
    return 1
}

# Ask "$1 [y/N] " on the terminal. Returns 0 for yes, 1 for no, 2 when there
# is no terminal to ask on (never guess yes). stdin is the script itself under
# `curl | sh`, so a non-terminal stdin is never read; /dev/tty is asked instead.
confirm() {
    if [ "$ASSUME_YES" = 1 ]; then
        return 0
    fi
    if [ -t 0 ]; then
        printf '%s [y/N] ' "$1"
        IFS= read -r _answer || _answer=""
    elif ( exec 3</dev/tty ) 2>/dev/null; then
        # Probe in a subshell first: a failed `exec` redirection would make
        # dash exit instead of reporting that there is no terminal.
        printf '%s [y/N] ' "$1" >/dev/tty
        IFS= read -r _answer </dev/tty || _answer=""
    else
        return 2
    fi
    case "$_answer" in
        y|Y|yes|YES|Yes) return 0 ;;
        *) return 1 ;;
    esac
}

# The installed Raff's version, or empty when nothing (readable) is installed.
installed_version() {
    if [ -x "$APP_IMAGE" ]; then
        if command -v fusermount >/dev/null 2>&1 || command -v fusermount3 >/dev/null 2>&1; then
            _out=$("$APP_IMAGE" --version 2>/dev/null) || _out=""
        else
            _out=$("$APP_IMAGE" --appimage-extract-and-run --version 2>/dev/null) || _out=""
        fi
        clean_version "$_out"
    elif [ -x "$BIN_DIR/raff" ]; then
        _out=$("$BIN_DIR/raff" --version 2>/dev/null) || _out=""
        clean_version "$_out"
    fi
}

if ! command -v curl >/dev/null 2>&1; then
    echo "error: curl is required to install Raff." >&2
    echo "On Fedora:  sudo dnf install curl" >&2
    echo "On Debian/Ubuntu:  sudo apt install curl" >&2
    exit 1
fi

echo "Checking the latest Raff release..."
# Latest-release API: its tag is the latest version; pick the first .AppImage
# asset's download URL.
api="https://api.github.com/repos/$REPO/releases/latest"
response=$(curl -fsSL "$api") || response=""
url=$(printf '%s' "$response" \
    | grep -o '"browser_download_url": *"[^"]*\.AppImage"' \
    | head -n 1 \
    | sed 's/.*"\(https[^"]*\)"/\1/') || url=""
latest=$(printf '%s' "$response" \
    | grep -o '"tag_name": *"[^"]*"' \
    | head -n 1 \
    | sed 's/.*"\([^"]*\)"$/\1/') || latest=""
latest=$(clean_version "$latest")
# Delta update assets (when the release carries them): a bsdiff patch from a
# specific installed version to this release, plus the full AppImage's
# SHA-256 to verify the patched result. Updating then downloads only the
# patch (the changed part), not the whole ~90 MB AppImage.
asset_url() {
    printf '%s' "$response" \
        | grep -o "\"browser_download_url\": *\"[^\"]*/$1\"" \
        | head -n 1 \
        | sed 's/.*"\(https[^"]*\)"/\1/'
}
sha_url=$(asset_url "Raff-x86_64.AppImage.sha256") || sha_url=""
if [ -z "$url" ]; then
    echo "error: no AppImage found in the latest release of $REPO." >&2
    echo "Check https://github.com/$REPO/releases" >&2
    exit 1
fi

# Version gate: never download over an up-to-date install, and never download
# a newer release without asking first. Nothing installed: fresh install.
installed=$(installed_version)
if [ -e "$APP_IMAGE" ] || [ -e "$BIN_DIR/raff" ]; then
    if [ -n "$installed" ] && [ -n "$latest" ] && ! version_newer "$latest" "$installed"; then
        echo "Raff $installed is already up to date (latest release: $latest). Nothing downloaded."
        exit 0
    fi
    if [ -n "$installed" ] && [ -n "$latest" ]; then
        question="Raff $latest is available (installed: $installed). Download and install it?"
    elif [ -n "$latest" ]; then
        question="Raff is already installed (version unknown); the latest release is $latest. Download and install it?"
    else
        question="Raff is already installed, but the latest version could not be read. Download and install it anyway?"
    fi
    confirm "$question" && answer=0 || answer=$?
    if [ "$answer" = 1 ]; then
        echo "Not downloaded. Run this again when you want the update."
        exit 0
    elif [ "$answer" = 2 ]; then
        if [ -n "$latest" ] && [ -n "$installed" ]; then
            echo "Raff $latest is available (installed: $installed), but there is no terminal here to ask on."
        else
            echo "A Raff update may be available, but there is no terminal here to ask on."
        fi
        echo "Nothing downloaded. To confirm the download, run:"
        echo "  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | sh -s -- --yes"
        echo "or:  raff --update --yes"
        exit 0
    fi
fi

mkdir -p "$APP_DIR" "$BIN_DIR" "$DESKTOP_DIR" "$ICON_DIR"

tmp=$(mktemp "$APP_DIR/.Raff.AppImage.tmp.XXXXXX")
trap 'rm -f "$tmp" "$tmp.patch" "$tmp.sha256"' EXIT
downloaded=""
# Delta first: patch the installed AppImage with only the changed part.
if [ -n "$installed" ] && [ -f "$APP_IMAGE" ] && command -v python3 >/dev/null 2>&1; then
    delta_url=$(asset_url "Raff-delta-$installed-to-$latest.bsdiff") || delta_url=""
    if [ -n "$delta_url" ] && [ -n "$sha_url" ]; then
        echo "Downloading delta update $installed -> $latest (changed part only): $delta_url"
        if curl -fL --progress-bar -o "$tmp.patch" "$delta_url" \
            && curl -fsSL -o "$tmp.sha256" "$sha_url" \
            && python3 - "$APP_IMAGE" "$tmp.patch" "$tmp" <<'PYEOF'
import bz2, hashlib, sys
def offtin(b):
    y = b[7] & 0x7f
    for i in range(6, -1, -1):
        y = y * 256 + b[i]
    return -y if b[7] & 0x80 else y
old = open(sys.argv[1], 'rb').read()
p = open(sys.argv[2], 'rb').read()
if p[:8] != b'BSDIFF40':
    sys.exit(1)
clen, dlen, nlen = offtin(p[8:16]), offtin(p[16:24]), offtin(p[24:32])
ctrl = bz2.decompress(p[32:32+clen])
diff = bz2.decompress(p[32+clen:32+clen+dlen])
extra = bz2.decompress(p[32+clen+dlen:])
new = bytearray(nlen)
oldpos = newpos = ctrlpos = diffpos = extrapos = 0
while newpos < nlen:
    x, y, z = [offtin(ctrl[ctrlpos+i*8:ctrlpos+i*8+8]) for i in range(3)]
    ctrlpos += 24
    for i in range(x):
        o = old[oldpos+i] if 0 <= oldpos+i < len(old) else 0
        new[newpos+i] = (diff[diffpos+i] + o) & 0xff
    newpos += x; oldpos += x; diffpos += x
    new[newpos:newpos+y] = extra[extrapos:extrapos+y]
    newpos += y; extrapos += y; oldpos += z
open(sys.argv[3], 'wb').write(new)
print("delta applied:", len(p), "bytes patch ->", nlen, "bytes AppImage")
PYEOF
        then
            want=$(cut -d' ' -f1 "$tmp.sha256")
            got=$(python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$tmp")
            if [ "$want" = "$got" ]; then
                downloaded="delta"
                echo "Delta update verified (SHA-256 matches the release)."
            else
                echo "warning: delta result did not verify; falling back to the full download." >&2
            fi
        else
            echo "warning: delta update failed; falling back to the full download." >&2
        fi
        rm -f "$tmp.patch" "$tmp.sha256"
    fi
fi
if [ -z "$downloaded" ]; then
    echo "Downloading $url"
    curl -fL --progress-bar -o "$tmp" "$url"
fi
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
    # The installer checks the installed version first and asks before
    # downloading a newer release; --yes confirms it up front.
    case "${2:-}" in
        --yes|-y)
            exec sh -c 'curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s -- --yes'
            ;;
        *)
            exec sh -c 'curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh'
            ;;
    esac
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
