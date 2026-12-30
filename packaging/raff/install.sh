#!/bin/sh
# Install Raff for the current user only. Changes: ~/.local/bin/raff,
# ~/.local/share/applications/online.sayedportfolio.raff.desktop and icons under
# ~/.local/share/icons/hicolor/. Nothing system-wide; existing apps untouched.
# Undo: ./uninstall.sh
#
# Version check first, same as the top-level install.sh: if the installed Raff
# is already this version (or newer), this says so and installs nothing. If the
# bundled Raff is newer it asks before replacing the installed one; with no
# terminal to ask on it installs nothing and says how to confirm. A fresh
# install (nothing installed yet) proceeds without asking. `--yes` (or `-y`)
# confirms an available update up front: ./install.sh --yes
set -eu
cd "$(dirname "$0")"

ASSUME_YES=0
for arg in "$@"; do
    case "$arg" in
        --yes|-y) ASSUME_YES=1 ;;
        --help|-h)
            echo "Usage: install.sh [--yes]"
            echo "Install or update Raff from this folder. An available update is"
            echo "only installed after you confirm; --yes confirms it up front."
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
# is no terminal to ask on (never guess yes). A non-terminal stdin is never
# read; /dev/tty is asked instead.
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

if [ ! -x ./raff ]; then
    echo "error: no raff binary beside this installer ($(pwd)/raff)." >&2
    exit 1
fi

# Version gate: never replace an up-to-date install, and never install a
# newer bundled Raff without asking first. Nothing installed: fresh install.
candidate=$(clean_version "$(./raff --version 2>/dev/null || true)")
installed=""
if [ -x "$HOME/.local/bin/raff" ]; then
    installed=$(clean_version "$("$HOME/.local/bin/raff" --version 2>/dev/null || true)")
fi
if [ -e "$HOME/.local/bin/raff" ] || [ -e "$HOME/Applications/Raff.AppImage" ]; then
    # The AppImage install puts a wrapper at ~/.local/bin/raff whose --version
    # answers for the AppImage; if that wrapper is gone, ask the AppImage.
    if [ -z "$installed" ] && [ -x "$HOME/Applications/Raff.AppImage" ]; then
        if command -v fusermount >/dev/null 2>&1 || command -v fusermount3 >/dev/null 2>&1; then
            installed=$(clean_version "$("$HOME/Applications/Raff.AppImage" --version 2>/dev/null || true)")
        else
            installed=$(clean_version "$("$HOME/Applications/Raff.AppImage" --appimage-extract-and-run --version 2>/dev/null || true)")
        fi
    fi
    if [ -n "$installed" ] && [ -n "$candidate" ] && ! version_newer "$candidate" "$installed"; then
        echo "Raff $installed is already up to date (this folder has: $candidate). Nothing installed."
        exit 0
    fi
    if [ -n "$installed" ] && [ -n "$candidate" ]; then
        question="Raff $candidate is available (installed: $installed). Install it?"
    elif [ -n "$candidate" ]; then
        question="Raff is already installed (version unknown); this folder has $candidate. Install it?"
    else
        question="Raff is already installed, but this folder's version could not be read. Install it anyway?"
    fi
    confirm "$question" && answer=0 || answer=$?
    if [ "$answer" = 1 ]; then
        echo "Not installed. Run this again when you want the update."
        exit 0
    elif [ "$answer" = 2 ]; then
        if [ -n "$candidate" ] && [ -n "$installed" ]; then
            echo "Raff $candidate is available (installed: $installed), but there is no terminal here to ask on."
        else
            echo "A Raff update may be available, but there is no terminal here to ask on."
        fi
        echo "Nothing installed. To confirm the install, run:  ./install.sh --yes"
        exit 0
    fi
fi

mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"
install -m755 raff "$HOME/.local/bin/raff"
rm -f "$HOME/.local/share/applications/raff.desktop"
install -m644 online.sayedportfolio.raff.desktop "$HOME/.local/share/applications/"
for s in 32 48 64 128 256 512; do
  d="$HOME/.local/share/icons/hicolor/${s}x${s}/apps"
  mkdir -p "$d"
  install -m644 "raff-icon-${s}.png" "$d/online.sayedportfolio.raff.png"
done
echo "Raff installed. Run: raff   (make sure ~/.local/bin is on your PATH)"
