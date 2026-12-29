#!/bin/sh
# Install Raff for the current user only. Changes: ~/.local/bin/raff,
# ~/.local/share/applications/online.sayedportfolio.raff.desktop and icons under
# ~/.local/share/icons/hicolor/. Nothing system-wide; existing apps untouched.
# Undo: ./uninstall.sh
set -e
cd "$(dirname "$0")"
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
