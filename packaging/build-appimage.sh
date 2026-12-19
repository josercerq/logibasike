#!/usr/bin/env bash
set -euo pipefail

echo "Compilando binário release..."
cargo build --release -p openlogi-desktop

rm -rf AppDir
mkdir -p AppDir/usr/bin AppDir/usr/share/applications AppDir/usr/share/icons/hicolor/256x256/apps
cp target/release/openlogi-desktop AppDir/usr/bin/logibasike

cat > AppDir/usr/share/applications/logibasike.desktop << 'DESK'
[Desktop Entry]
Type=Application
Name=LogiBasike
Comment=OpenLogi fork with Basike BA-KEY391 support
Exec=logibasike
Icon=input-keyboard
Categories=Utility;HardwareSettings;
DESK

if ! command -v linuxdeploy >/dev/null 2>&1; then
  echo "Baixe o linuxdeploy-x86_64.AppImage e rode:"
  echo "  ./linuxdeploy-x86_64.AppImage --appdir AppDir --output appimage"
  exit 0
fi

linuxdeploy --appdir AppDir --output appimage
