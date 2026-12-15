#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
# Build a native release binary without requiring AppImage tooling.
npm run build
npx tauri build --no-bundle
bin="$PWD/src-tauri/target/release/app"
[[ -x "$bin" ]] || { echo "Release binary not found: $bin" >&2; exit 1; }
install -Dm755 "$bin" "$HOME/.local/bin/sicktrack"
install -Dm644 src-tauri/icons/icon.png "$HOME/.local/share/icons/hicolor/512x512/apps/sicktrack.png"
mkdir -p "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/sicktrack.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=SICKTRACK
Comment=Local study tracker
Exec="$HOME/.local/bin/sicktrack"
Icon=sicktrack
Terminal=false
Categories=Education;Utility;
DESKTOP
command -v update-desktop-database >/dev/null && update-desktop-database "$HOME/.local/share/applications" || true
echo 'Installed. Open SICKTRACK in rofi -show drun.'
