#!/bin/bash
set -eu
cd "$(dirname "$0")"
icon=${WISP_ICON:-mist-fold}
case "$icon" in
    mist-fold|ghost-flame|slipstream|glass-key) ;;
    *) echo "Unknown WISP_ICON: $icon" >&2; exit 1 ;;
esac
cargo build --locked --release --manifest-path rust/Cargo.toml --target-dir rust/target-appkit
app=build/Wisp.app
resources="$app/Contents/Resources"
setdir="build/Wisp.iconset"
mkdir -p "$app/Contents/MacOS" "$resources" "$setdir"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        suffix=""
        if [ "$scale" = 2 ]; then suffix="@2x"; fi
        sips -Z "$((size * scale))" "icons/$icon/icon.png" \
            --out "$setdir/icon_${size}x${size}${suffix}.png" >/dev/null
    done
done
iconutil -c icns "$setdir" -o "$resources/Wisp.icns"
cp "icons/$icon/menu.png" "$resources/WispTemplate.png"
cp rust/target-appkit/release/wisp "$app/Contents/MacOS/Wisp.new"
mv -f "$app/Contents/MacOS/Wisp.new" "$app/Contents/MacOS/Wisp"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>Wisp</string>
<key>CFBundleIdentifier</key><string>local.wisp.AppKit</string>
<key>CFBundleIconFile</key><string>Wisp.icns</string>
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
