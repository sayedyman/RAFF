#!/bin/sh
# Remove the per-user Raff install. Your books and ~/.config/raff library data stay.
rm -rf "$HOME/Applications/Raff.AppDir" "$HOME/Applications/Raff.AppDir.old"
rm -f "$HOME/Applications/Raff.AppImage" "$HOME/.local/bin/raff" "$HOME/.local/share/applications/online.sayedportfolio.raff.desktop" "$HOME/.local/share/applications/raff.desktop"
for s in 32 48 64 128 256 512; do
  rm -f "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/online.sayedportfolio.raff.png" "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/raff.png"
done
echo "Raff removed."
