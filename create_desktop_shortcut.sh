#!/usr/bin/env bash
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
APP="$HOME/.local/share/applications/sps-forge.desktop"
mkdir -p "$HOME/.local/share/applications" "$HOME/Desktop"
cat > "$APP" <<DESKTOP
[Desktop Entry]
Type=Application
Name=SPS Forge
Comment=Pure Native GPU AI Studio (Zero WebView)
Exec=$DIR/sps_forge_native
Icon=$DIR/assets/sps_forge.png
Terminal=false
Categories=Development;Utility;
DESKTOP
cp "$APP" "$HOME/Desktop/SPS Forge.desktop"
chmod +x "$APP" "$HOME/Desktop/SPS Forge.desktop"
echo "[SPS Forge] Desktop shortcut created at ~/Desktop/SPS Forge.desktop"
