#!/bin/bash
# Build the release app as "Claude Usage.app" (universal: Apple silicon + Intel, signed ad-hoc) without starting it, and copy it to output/.
set -e
cd "$(dirname "$0")/.."
# The Command Line Tools' own default SDK always matches their linker; a newer SDK
# installed next to it can make every link fail ("unknown architecture").
sdk=/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk
if [ -z "$SDKROOT" ] && [ -d "$sdk" ]; then
  export SDKROOT="$sdk"
fi
# One app for Apple silicon and Intel Macs: build both, then join them with lipo.
rustup target add aarch64-apple-darwin x86_64-apple-darwin
echo "Building for Apple silicon and Intel (first build takes a few minutes)..."
if ! cargo build --release --target aarch64-apple-darwin --target x86_64-apple-darwin; then
  echo "Build failed - see the errors above."
  exit 1
fi
app="target/release/Claude Usage.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
lipo -create -output "$app/Contents/MacOS/claude-usage-tray" \
  target/aarch64-apple-darwin/release/claude-usage-tray \
  target/x86_64-apple-darwin/release/claude-usage-tray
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
mkdir -p output
rm -rf "output/Claude Usage.app"
cp -R "$app" output/
echo
echo "Done: output/Claude Usage.app"
