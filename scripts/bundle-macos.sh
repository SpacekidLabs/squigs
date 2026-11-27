#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
  echo "This bundle script requires macOS." >&2
  exit 1
fi
profile=release
if [ "${1:-}" = --dev ]; then
  profile=debug
  cargo build --locked
else
  cargo build --locked --release
fi
bundle=target/Squigs.app
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "target/$profile/exaclibre" "$bundle/Contents/MacOS/Squigs.next"
mv -f "$bundle/Contents/MacOS/Squigs.next" "$bundle/Contents/MacOS/Squigs"
cp assets/Squigs.icns "$bundle/Contents/Resources/Squigs.icns"
cp assets/Caveat-LICENSE.txt README.md CHEATSHEET.md IMPLEMENTATION.md PARAMETER_RANGES.md "$bundle/Contents/Resources/"
mkdir -p "$bundle/Contents/Resources/examples"
cp examples/*.exaclibre "$bundle/Contents/Resources/examples/"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Squigs</string>
<key>CFBundleDisplayName</key><string>Squigs</string>
<key>CFBundleIdentifier</key><string>studio.exaclibre.app</string>
<key>CFBundleExecutable</key><string>Squigs</string>
<key>CFBundleIconFile</key><string>Squigs</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.10.0</string>
<key>CFBundleVersion</key><string>15</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>11.0</string>
</dict></plist>
PLIST
codesign --force --sign - "$bundle"
echo "Created $bundle"

