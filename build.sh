#!/bin/bash
set -eu
cd "$(dirname "$0")"
cargo build --locked --release --manifest-path rust/Cargo.toml --target-dir rust/target-appkit
app=build/Wisp.app
mkdir -p "$app/Contents/MacOS"
cp rust/target-appkit/release/wisp "$app/Contents/MacOS/Wisp.new"
mv -f "$app/Contents/MacOS/Wisp.new" "$app/Contents/MacOS/Wisp"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>Wisp</string>
<key>CFBundleIdentifier</key><string>local.wisp.AppKit</string>
<key>CFBundleName</key><string>Wisp</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$app"
codesign --verify --strict "$app"
