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
cp "target/$profile/squigs" "$bundle/Contents/MacOS/Squigs.next"
mv -f "$bundle/Contents/MacOS/Squigs.next" "$bundle/Contents/MacOS/Squigs"
cp assets/Squigs.icns "$bundle/Contents/Resources/Squigs.icns"
cp assets/Caveat-LICENSE.txt README.md CHEATSHEET.md IMPLEMENTATION.md PARAMETER_RANGES.md "$bundle/Contents/Resources/"
mkdir -p "$bundle/Contents/Resources/examples"
cp examples/*.squigs "$bundle/Contents/Resources/examples/"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Squigs opens .squigs sketches and legacy .exaclibre ones; both are JSON.
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Squigs</string>
<key>CFBundleDisplayName</key><string>Squigs</string>
<key>CFBundleIdentifier</key><string>com.spacekidlabs.squigs</string>
<key>CFBundleExecutable</key><string>Squigs</string>
<key>CFBundleIconFile</key><string>Squigs</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>CFBundleDocumentTypes</key><array>
  <dict>
    <key>CFBundleTypeName</key><string>Squigs sketch</string>
    <key>CFBundleTypeRole</key><string>Editor</string>
    <key>LSHandlerRank</key><string>Owner</string>
    <key>CFBundleTypeIconFile</key><string>Squigs</string>
    <key>LSItemContentTypes</key><array><string>com.spacekidlabs.squigs.sketch</string></array>
  </dict>
  <dict>
    <key>CFBundleTypeName</key><string>Squigs sketch (old format name)</string>
    <key>CFBundleTypeRole</key><string>Editor</string>
    <key>LSHandlerRank</key><string>Owner</string>
    <key>CFBundleTypeIconFile</key><string>Squigs</string>
    <key>LSItemContentTypes</key><array><string>com.spacekidlabs.squigs.legacy-sketch</string></array>
  </dict>
</array>
<key>UTExportedTypeDeclarations</key><array>
  <dict>
    <key>UTTypeIdentifier</key><string>com.spacekidlabs.squigs.sketch</string>
    <key>UTTypeDescription</key><string>Squigs sketch</string>
    <key>UTTypeConformsTo</key><array><string>public.json</string></array>
    <key>UTTypeIconFile</key><string>Squigs</string>
    <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>squigs</string></array></dict>
  </dict>
  <dict>
    <key>UTTypeIdentifier</key><string>com.spacekidlabs.squigs.legacy-sketch</string>
    <key>UTTypeDescription</key><string>Squigs sketch</string>
    <key>UTTypeConformsTo</key><array><string>public.json</string></array>
    <key>UTTypeIconFile</key><string>Squigs</string>
    <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>exaclibre</string></array></dict>
  </dict>
</array>
</dict></plist>
PLIST
codesign --force --sign - "$bundle"
echo "Created $bundle"

