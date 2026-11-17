#!/bin/bash
# Build the release app as "Claude Usage.app" and start it in the menu bar. "test-app.sh stop" quits it.
set -e
if [ "$1" = "stop" ]; then
  pkill -f '/claude-usage-tray$' || true
  echo "Stopped."
  exit 0
fi
cd "$(dirname "$0")/.."
pkill -f '/claude-usage-tray$' || true
echo "Building (first build takes a few minutes)..."
cargo build --release
app="target/release/Claude Usage.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/claude-usage-tray "$app/Contents/MacOS/"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.linardcreative.ClaudeUsageTray</string>
  <key>CFBundleName</key><string>Claude usage</string>
  <key>CFBundleDisplayName</key><string>Claude usage</string>
  <key>CFBundleExecutable</key><string>claude-usage-tray</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>LSUIElement</key><true/>
</dict>
</plist>
EOF
codesign --force -s - "$app"
open "$app"
echo
echo "Started. Look for the icon in the menu bar, top right."
echo "What to check: docs/milestone.md, section M5."
echo "To stop: click the icon's menu, Quit - or run: scripts/test-app.sh stop"
