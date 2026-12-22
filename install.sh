#!/usr/bin/env bash
# Builds Drag-y and installs it for the current user (no sudo needed):
#   ~/.local/bin/drag-y                                  the app
#   ~/.local/share/applications/drag-y.desktop   app-menu entry (also "Open with" for PDF/EPUB)
#   ~/.local/share/icons/hicolor/256x256/apps/...          icon
# Add --desktop-shortcut to also put a launcher icon on your Desktop folder.
set -euo pipefail
cd "$(dirname "$0")"

PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin/drag-y"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor/256x256/apps"

command -v cargo >/dev/null || { echo "Rust is required: https://rustup.rs" >&2; exit 1; }

echo "Building (the first build takes a few minutes)..."
cargo build --release

install -Dm755 target/release/drag-y "$BIN"
install -Dm644 assets/icon.png "$ICONS/drag-y.png"
mkdir -p "$APPS"
sed "s|@BIN@|$BIN|" assets/drag-y.desktop.in > "$APPS/drag-y.desktop"
chmod 644 "$APPS/drag-y.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true

if [ "${1:-}" = "--desktop-shortcut" ]; then
  DESKTOP_DIR="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
  mkdir -p "$DESKTOP_DIR"
  cp "$APPS/drag-y.desktop" "$DESKTOP_DIR/Drag-y.desktop"
  chmod +x "$DESKTOP_DIR/Drag-y.desktop"
  echo "Desktop shortcut: $DESKTOP_DIR/Drag-y.desktop"
fi

# the app used to be called Chapter Splitter: remove its old files
rm -f "$PREFIX/bin/chapter-splitter" "$APPS/chapter-splitter.desktop" "$ICONS/chapter-splitter.png"
rm -f "$PREFIX/bin/dogear" "$APPS/dogear.desktop" "$ICONS/dogear.png"
DESK="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"; rm -f "$DESK/Dogear.desktop"
OLD_SHORTCUT="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")/Chapter Splitter.desktop"
[ -f "$OLD_SHORTCUT" ] && rm -f "$OLD_SHORTCUT"

echo
echo "Installed: $BIN"
echo "Find \"Drag-y\" in your application menu, or run: drag-y"
