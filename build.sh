#!/bin/bash
set -eu
cd "$(dirname "$0")"
mkdir -p build
package(){
 local name="Wisp $1" exe="Wisp$1"
 local app="build/$name.app"
 mkdir -p "$app/Contents/MacOS"
 cp "$2" "$app/Contents/MacOS/$exe.new"
 mv -f "$app/Contents/MacOS/$exe.new" "$app/Contents/MacOS/$exe"
 cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>$exe</string>
<key>CFBundleIdentifier</key><string>local.wisp.$1</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
 codesign --force --sign - "$app"
 codesign --verify --strict "$app"
}
cargo build --locked --release --manifest-path rust/Cargo.toml
package Rust rust/target/release/wisp
