#!/usr/bin/env bash
set -euo pipefail

APP_NAME="Stats"
BUNDLE_DIR="dist/${APP_NAME}.app"
INSTALL_DIR="/Applications/${APP_NAME}.app"

echo "Building release binary..."
cargo build --release

echo "Creating ${BUNDLE_DIR}..."
rm -rf "${BUNDLE_DIR}"
mkdir -p "${BUNDLE_DIR}/Contents/MacOS" "${BUNDLE_DIR}/Contents/Resources"

cp "target/release/stats" "${BUNDLE_DIR}/Contents/MacOS/Stats"
chmod +x "${BUNDLE_DIR}/Contents/MacOS/Stats"

if [ -f "assets/Stats.icns" ]; then
  cp "assets/Stats.icns" "${BUNDLE_DIR}/Contents/Resources/"
fi
if [ -f "assets/MenuBarIcon.png" ]; then
  cp "assets/MenuBarIcon.png" "${BUNDLE_DIR}/Contents/Resources/"
fi
if [ -f "assets/MenuBarIcon@2x.png" ]; then
  cp "assets/MenuBarIcon@2x.png" "${BUNDLE_DIR}/Contents/Resources/"
fi

cp "packaging/Info.plist" "${BUNDLE_DIR}/Contents/Info.plist"

echo "Ad-hoc signing ${BUNDLE_DIR}..."
codesign --force --deep --sign - "${BUNDLE_DIR}"

if [ "${1:-}" = "--install" ]; then
  echo "Stopping existing Stats app if running..."
  pkill -x Stats 2>/dev/null || true
  sleep 0.5
  echo "Installing to ${INSTALL_DIR}..."
  rm -rf "${INSTALL_DIR}"
  cp -R "${BUNDLE_DIR}" "${INSTALL_DIR}"
  if [ -d "/opt/homebrew/bin" ]; then
    ln -sf "${INSTALL_DIR}/Contents/MacOS/Stats" "/opt/homebrew/bin/stats"
    echo "Linked CLI: /opt/homebrew/bin/stats"
  fi
  echo "Installed ${INSTALL_DIR}!"
fi
