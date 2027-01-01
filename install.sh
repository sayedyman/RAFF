#!/bin/sh
# Raff installer / updater for Linux (no sudo, everything under $HOME).
#
#   curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh
#
# Downloads the latest release from github.com/sayedyman/RAFF, installs it to
# ~/Applications/Raff.AppDir (the AppImage extracted once, so updates can patch
# the program file in place), puts a `raff` command in ~/.local/bin, and adds a
# desktop entry + icon so Raff shows up in the app grid. Re-running updates in
# place; `raff --update` does the same from the installed command.
#
# Updates download ONLY the changed part: a small bsdiff patch of the program
# file (usr/bin/raff) from the installed version to the latest, verified by
# SHA-256. The patch is made on the uncompressed program, not on the AppImage:
# the AppImage is a compressed squashfs, so patching it directly made the
# "delta" 87% of the full download (79 MB of 91 MB for 0.26.4); patching the
# program file makes it ~8% (7.8 MB). An update NEVER silently falls back to
# the full download: if the release carries no delta for the installed version
# (too old, or the patch fails to verify), it stops, says so, and only
# downloads the whole AppImage when the person explicitly asks with --full
# (or answers yes to that exact question on a terminal). A fresh install has
# nothing to patch, so it downloads the full AppImage once.
#
# Version check first: if the installed Raff is already the latest release (or
# newer), this says so and downloads nothing. If a newer release is available it
# asks before downloading (on the terminal, even when piped through `curl | sh`);
# with no terminal to ask on it downloads nothing and says how to confirm.
# `--yes` (or `-y`) confirms an available update up front:
#   curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s -- --yes
set -eu

REPO="sayedyman/RAFF"
APP_DIR="$HOME/Applications"
APP_IMAGE="$APP_DIR/Raff.AppImage"
APPDIR="$APP_DIR/Raff.AppDir"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"

ASSUME_YES=0
FULL=0
for arg in "$@"; do
    case "$arg" in
        --yes|-y) ASSUME_YES=1 ;;
        --full) FULL=1 ;;
        --help|-h)
            echo "Usage: install.sh [--yes] [--full]"
            echo "Install or update Raff. An update downloads only the changed"
            echo "part (a small delta patch) after you confirm; --yes confirms"
            echo "it up front. --full explicitly downloads the whole AppImage"
            echo "instead of the delta (a fresh install always does)."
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
# With --yes the update itself is already confirmed, so this returns yes; the
# full-download question is only ever asked when --yes was NOT given, so --yes
# can never turn into a full download by itself.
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
    if [ -x "$APPDIR/usr/bin/raff" ]; then
        _out=$("$APPDIR/usr/bin/raff" --version 2>/dev/null) || _out=""
        clean_version "$_out"
    elif [ -x "$APP_IMAGE" ] && [ ! -L "$APP_IMAGE" ]; then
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
# Delta update assets (when the release carries them): a bsdiff patch of the
# program file from a specific installed version to this release (releases
# carry patches from several previous versions, so skipping versions still
# downloads one small patch), the new program file's SHA-256 to verify the
# patched result, and, only when non-program files changed, a small tarball
# of those files. Updating then downloads only the patch, never the whole
# ~91 MB AppImage.
asset_url() {
    printf '%s' "$response" \
        | grep -o "\"browser_download_url\": *\"[^\"]*/$1\"" \
        | head -n 1 \
        | sed 's/.*"\(https[^"]*\)"/\1/'
}
sha_url=$(asset_url "Raff-x86_64.AppImage.sha256") || sha_url=""
bin_sha_url=$(asset_url "Raff-binary.sha256") || bin_sha_url=""
if [ -z "$url" ]; then
    echo "error: no AppImage found in the latest release of $REPO." >&2
    echo "Check https://github.com/$REPO/releases" >&2
    exit 1
fi

# Version gate: never download over an up-to-date install, and never download
# a newer release without asking first. Nothing installed: fresh install.
installed=$(installed_version)
is_update=0
if [ -e "$APPDIR" ] || [ -e "$APP_IMAGE" ] || [ -e "$BIN_DIR/raff" ]; then
    is_update=1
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

work=$(mktemp -d "$APP_DIR/.raff-update.XXXXXX")
trap 'rm -rf "$work"' EXIT
newdir="$work/Raff.AppDir"
mode=""

# Prepare $newdir as a copy of the installed program folder: the extracted
# AppDir when there is one, otherwise the installed AppImage extracted
# locally (no download). Returns non-zero when neither is usable.
prepare_base() {
    if [ -x "$newdir/usr/bin/raff" ]; then
        return 0
    elif [ -x "$APPDIR/usr/bin/raff" ]; then
        cp -a "$APPDIR" "$newdir"
    elif [ -f "$APP_IMAGE" ] && [ ! -L "$APP_IMAGE" ]; then
        mkdir -p "$work/extract"
        (cd "$work/extract" && "$APP_IMAGE" --appimage-extract >/dev/null 2>&1) || return 1
        [ -x "$work/extract/squashfs-root/usr/bin/raff" ] || return 1
        mv "$work/extract/squashfs-root" "$newdir"
    else
        return 1
    fi
}

# Delta update: download only the patch for the installed version, apply it
# to the program file, verify the result's SHA-256. Any failure leaves the
# installed Raff untouched and is reported; it never downloads the full
# AppImage instead.
if [ "$is_update" = 1 ] && [ "$FULL" = 0 ]; then
    # The installed version could not be read by running the AppImage (no
    # FUSE, for example): extract it locally and read the program's own
    # version, so the right delta can still be picked. Nothing downloads.
    if [ -z "$installed" ] && prepare_base; then
        installed=$(clean_version "$("$newdir/usr/bin/raff" --version 2>/dev/null || true)")
        if [ -n "$installed" ] && [ -n "$latest" ] && ! version_newer "$latest" "$installed"; then
            echo "Raff $installed is already up to date (latest release: $latest). Nothing downloaded."
            exit 0
        fi
    fi
    delta_url=""
    if [ -n "$installed" ] && [ -n "$latest" ]; then
        delta_url=$(asset_url "Raff-delta-$installed-to-$latest.bsdiff") || delta_url=""
    fi
    if [ -n "$delta_url" ] && [ -n "$bin_sha_url" ] && command -v python3 >/dev/null 2>&1 \
        && prepare_base; then
        echo "Downloading delta update $installed -> $latest (changed part only): $delta_url"
        if curl -fL --progress-bar -o "$work/patch.bsdiff" "$delta_url" \
            && curl -fsSL -o "$work/binary.sha256" "$bin_sha_url" \
            && python3 - "$newdir/usr/bin/raff" "$work/patch.bsdiff" "$work/raff.new" <<'PYEOF'
import bz2, sys
def offtin(b):
    y = b[7] & 0x7f
    for i in range(6, -1, -1):
        y = y * 256 + b[i]
    return -y if b[7] & 0x80 else y
def add_bytes(old_seg, diff):
    # Byte-wise (old + diff) mod 256 for a whole segment at once: the naive
    # per-byte loop takes minutes on a 217 MB program; this SWAR form
    # (big-int addition with carries masked out) takes seconds.
    out = bytearray(len(diff))
    for off in range(0, len(diff), 1 << 20):
        chunk = diff[off:off + (1 << 20)]
        n = len(chunk)
        a = int.from_bytes(old_seg[off:off + n].ljust(n, b"\0"), "little")
        b = int.from_bytes(chunk, "little")
        lo = int.from_bytes(b"\x7f" * n, "little")
        hi = int.from_bytes(b"\x80" * n, "little")
        out[off:off + n] = (((a & lo) + (b & lo)) ^ ((a ^ b) & hi)).to_bytes(n, "little")
    return bytes(out)
old = open(sys.argv[1], "rb").read()
p = open(sys.argv[2], "rb").read()
if p[:8] != b"BSDIFF40":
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
    if x:
        if oldpos >= 0:
            seg = old[oldpos:oldpos+x]
        else:
            seg = b"\0" * min(x, -oldpos) + old[:x+oldpos]
        new[newpos:newpos+x] = add_bytes(seg, diff[diffpos:diffpos+x])
    newpos += x; oldpos += x; diffpos += x
    new[newpos:newpos+y] = extra[extrapos:extrapos+y]
    newpos += y; extrapos += y; oldpos += z
open(sys.argv[3], "wb").write(new)
print("delta applied:", len(p), "bytes patch ->", nlen, "bytes program")
PYEOF
        then
            want=$(cut -d' ' -f1 "$work/binary.sha256")
            got=$(python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$work/raff.new")
            if [ "$want" = "$got" ]; then
                chmod +x "$work/raff.new"
                mv -f "$work/raff.new" "$newdir/usr/bin/raff"
                mode="delta"
                echo "Delta update verified (SHA-256 matches the release)."
                # Non-program files (models, icons) only travel when they
                # changed; then the release carries them as a small tarball.
                files_url=$(asset_url "Raff-delta-$installed-to-$latest.files.tar.gz") || files_url=""
                if [ -n "$files_url" ]; then
                    echo "Downloading changed support files: $files_url"
                    curl -fL --progress-bar -o "$work/files.tar.gz" "$files_url" \
                        && tar -xzf "$work/files.tar.gz" -C "$newdir" \
                        || { echo "error: could not apply the changed support files; installed Raff untouched." >&2; exit 1; }
                fi
            else
                echo "error: the delta result did not verify (SHA-256 mismatch)." >&2
            fi
        else
            echo "error: the delta update could not be downloaded or applied." >&2
        fi
    fi
    if [ -z "$mode" ]; then
        # No usable delta: stop honestly. The full AppImage is only ever
        # downloaded when the person explicitly asks for it (--full, or yes
        # to this exact question); --yes alone never means the full download.
        if [ -z "$delta_url" ]; then
            echo "No delta update is available from Raff ${installed:-unknown} to $latest," >&2
            echo "so updating would mean downloading the whole AppImage (~91 MB)." >&2
        else
            echo "The delta update did not work, so updating would mean" >&2
            echo "downloading the whole AppImage (~91 MB)." >&2
        fi
        if [ "$ASSUME_YES" = 0 ]; then
            confirm "Download the whole AppImage instead?" && answer=0 || answer=$?
            if [ "$answer" = 0 ]; then
                FULL=1
            elif [ "$answer" = 1 ]; then
                echo "Not downloaded. Your installed Raff is untouched."
                exit 0
            fi
        fi
        if [ "$FULL" = 0 ]; then
            echo "Nothing downloaded; your installed Raff is untouched." >&2
            echo "To download the whole AppImage explicitly, run:" >&2
            echo "  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | sh -s -- --yes --full" >&2
            echo "or:  raff --update --yes --full" >&2
            exit 1
        fi
    fi
fi

# Fresh install, or an explicitly requested full download: fetch the whole
# AppImage, verify it when the release carries its SHA-256, and extract it
# once so later updates can patch the program file. If extraction is not
# possible the AppImage itself is installed, as before.
if [ -z "$mode" ]; then
    echo "Downloading $url"
    curl -fL --progress-bar -o "$work/Raff.AppImage" "$url"
    chmod +x "$work/Raff.AppImage"
    if [ -n "$sha_url" ] && command -v python3 >/dev/null 2>&1; then
        curl -fsSL -o "$work/appimage.sha256" "$sha_url"
        want=$(cut -d' ' -f1 "$work/appimage.sha256")
        got=$(python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$work/Raff.AppImage")
        if [ "$want" != "$got" ]; then
            echo "error: the downloaded AppImage did not verify (SHA-256 mismatch). Nothing installed." >&2
            exit 1
        fi
        echo "Download verified (SHA-256 matches the release)."
    fi
    mkdir -p "$work/extract"
    if (cd "$work/extract" && "$work/Raff.AppImage" --appimage-extract >/dev/null 2>&1) \
        && [ -x "$work/extract/squashfs-root/usr/bin/raff" ]; then
        mv "$work/extract/squashfs-root" "$newdir"
        mode="full"
    else
        mode="appimage"
    fi
fi

# Swap the new program folder in whole; a running Raff keeps its old files
# (moved aside, then removed) and the new one lands complete. Raff.AppImage
# stays as a link to the extracted AppRun, so anything that recorded that
# path (the desktop entry, an older Raff relaunching itself after an
# in-app update) keeps working.
if [ "$mode" = "appimage" ]; then
    mv -f "$work/Raff.AppImage" "$APP_IMAGE"
    rm -rf "$APPDIR"
else
    rm -rf "$APPDIR.old"
    if [ -d "$APPDIR" ]; then
        mv "$APPDIR" "$APPDIR.old"
    fi
    mv "$newdir" "$APPDIR"
    rm -rf "$APPDIR.old"
    ln -sfn "$APPDIR/AppRun" "$APP_IMAGE"
fi
trap - EXIT
rm -rf "$work"

# Icon for the desktop entry (best effort: Raff still runs without it).
# Only fetched when missing, so an update downloads nothing but the delta.
if [ ! -f "$ICON_DIR/online.sayedportfolio.raff.png" ]; then
    curl -fsSL -o "$ICON_DIR/online.sayedportfolio.raff.png" \
        "https://raw.githubusercontent.com/$REPO/main/assets/raff/raff-icon-256.png" \
        || echo "warning: could not download the Raff icon; continuing." >&2
fi

# The `raff` command: --update re-runs this installer, anything else opens Raff.
# Without FUSE the AppImage cannot mount, so fall back to extract-and-run.
cat > "$BIN_DIR/raff" <<'WRAPPER'
#!/bin/sh
if [ "${1:-}" = "--uninstall" ]; then
    if [ -x "$HOME/Applications/Raff.AppDir/AppRun" ]; then
        "$HOME/Applications/Raff.AppDir/AppRun" --uninstall || true
    else
        "$HOME/Applications/Raff.AppImage" --uninstall || true
    fi
    rm -rf "$HOME/Applications/Raff.AppDir" "$HOME/Applications/Raff.AppDir.old"
    rm -f "$HOME/Applications/Raff.AppImage" "$HOME/.local/bin/raff" \
        "$HOME/.local/share/applications/online.sayedportfolio.raff.desktop" \
        "$HOME/.local/share/applications/raff.desktop"
    exit 0
fi
if [ "${1:-}" = "--update" ]; then
    # The installer checks the installed version first and asks before
    # downloading a newer release; --yes confirms it up front, and the
    # download is the small delta unless --full is given explicitly.
    shift
    opts=""
    for a in "$@"; do
        case "$a" in
            --yes|-y) opts="$opts --yes" ;;
            --full) opts="$opts --full" ;;
        esac
    done
    exec sh -c "curl -fsSL https://raw.githubusercontent.com/sayedyman/RAFF/main/install.sh | sh -s --$opts"
fi
if [ -x "$HOME/Applications/Raff.AppDir/AppRun" ]; then
    exec "$HOME/Applications/Raff.AppDir/AppRun" "$@"
elif command -v fusermount >/dev/null 2>&1 || command -v fusermount3 >/dev/null 2>&1; then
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
if [ "$mode" = "appimage" ]; then
    echo "  AppImage   $APP_IMAGE"
else
    echo "  Program    $APPDIR"
fi
echo "  Command    $BIN_DIR/raff"
echo "  Desktop    $DESKTOP_DIR/online.sayedportfolio.raff.desktop"
case ":$PATH:" in
    *":$BIN_DIR:"*) echo "Run it with:  raff" ;;
    *) echo "Note: $BIN_DIR is not on your PATH yet. Add it, or launch Raff from your app grid." ;;
esac
echo "Update later with:  raff --update   (downloads only the changed part)"
