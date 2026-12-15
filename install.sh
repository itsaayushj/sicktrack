#!/usr/bin/env bash
set -euo pipefail

REPO="itsaayushj/sicktrack"
APP_DIR="$HOME/.local/opt/sicktrack"
BIN_DIR="$HOME/.local/bin"
ICON_DIR="$HOME/.local/share/icons/hicolor/128x128/apps"
DESKTOP_DIR="$HOME/.local/share/applications"

echo "Installing SICKTRACK..."

if [[ ! -f /etc/arch-release || "$(uname -m)" != "x86_64" ]]; then
    echo "Currently only Arch Linux x86_64 is supported."
    exit 1
fi

sudo pacman -S --needed curl fuse2 libnotify libcanberra

mkdir -p "$APP_DIR" "$BIN_DIR" "$ICON_DIR" "$DESKTOP_DIR"

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

URL="https://github.com/$REPO/releases/latest/download"

curl -fL "$URL/SICKTRACK.AppImage" -o "$TMP/SICKTRACK.AppImage"
curl -fsSL "$URL/SHA256SUMS" -o "$TMP/SHA256SUMS"

(cd "$TMP" && sha256sum -c SHA256SUMS)

curl -fsSL "https://raw.githubusercontent.com/$REPO/desktop/src-tauri/icons/128x128.png" \
    -o "$ICON_DIR/sicktrack.png"

install -m 755 "$TMP/SICKTRACK.AppImage" "$APP_DIR/SICKTRACK.AppImage"
ln -sfn "$APP_DIR/SICKTRACK.AppImage" "$BIN_DIR/sicktrack"

cat > "$DESKTOP_DIR/sicktrack.desktop" <<EOF
[Desktop Entry]
Name=SICKTRACK
Comment=A really sick study tracking platform
Exec="$APP_DIR/SICKTRACK.AppImage"
Icon=sicktrack
Terminal=false
Type=Application
Categories=Education;Utility;
StartupNotify=true
EOF

echo "SICKTRACK installed successfully!"
echo "Launch it from your application menu."
