#!/usr/bin/env bash
# Builds dist/Drag-y-<version>-x86_64.AppImage from target/release/drag-y.
# Meant for the CI build server: it downloads appimagetool, so it needs internet access.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
app=dist/Drag-y.AppDir
rm -rf "$app" && mkdir -p "$app/usr/bin" "$app/usr/share/applications" "$app/usr/share/icons/hicolor/256x256/apps"

install -m 755 target/release/drag-y "$app/usr/bin/drag-y"
sed 's|@BIN@|drag-y|' assets/drag-y.desktop.in > "$app/drag-y.desktop"
cp "$app/drag-y.desktop" "$app/usr/share/applications/drag-y.desktop"
cp assets/icon.png "$app/drag-y.png"
cp assets/icon.png "$app/usr/share/icons/hicolor/256x256/apps/drag-y.png"
ln -s usr/bin/drag-y "$app/AppRun"
chmod -R a+rX "$app"

tool=dist/appimagetool
if [ ! -x "$tool" ]; then
  curl -fsSL -o "$tool" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$tool"
fi
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$app" "dist/Drag-y-$version-x86_64.AppImage"
ls -la dist/*.AppImage
