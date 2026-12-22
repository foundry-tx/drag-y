#!/usr/bin/env bash
# Removes everything install.sh added (including files from when the app was called Chapter Splitter).
set -euo pipefail
PREFIX="${PREFIX:-$HOME/.local}"
DESKTOP_DIR="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"

rm -fv "$PREFIX/bin/drag-y" "$PREFIX/bin/dogear" "$PREFIX/share/applications/dogear.desktop" "$DESKTOP_DIR/Dogear.desktop" "$PREFIX/bin/chapter-splitter" \
       "$PREFIX/share/applications/drag-y.desktop" "$PREFIX/share/applications/chapter-splitter.desktop" \
       "$PREFIX/share/icons/hicolor/256x256/apps/drag-y.png" "$PREFIX/share/icons/hicolor/256x256/apps/chapter-splitter.png" \
       "$DESKTOP_DIR/Drag-y.desktop" "$DESKTOP_DIR/Chapter Splitter.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX/share/applications" || true
echo "Uninstalled. Your downloaded chapter files were not touched."
