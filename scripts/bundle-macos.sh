#!/bin/sh
# Builds Squigs.app as a universal binary (Apple Silicon + Intel) and packages it as
# dist/Squigs-<version>-universal.dmg. Ad-hoc signed, not notarized.
# With --dev: a quick debug app for this Mac only, without a DMG.
#
# The universal build needs both Rust targets:
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ]; then
  echo "This bundle script requires macOS." >&2
  exit 1
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
min_macos=11.0
bundle=target/Squigs.app

if [ "${1:-}" = --dev ]; then
  cargo build --locked
  binary=target/debug/squigs
else
  export MACOSX_DEPLOYMENT_TARGET="$min_macos"
  for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --locked --release --target "$target"
  done
  binary=target/squigs-universal
  lipo -create \
    target/aarch64-apple-darwin/release/squigs \
    target/x86_64-apple-darwin/release/squigs \
    -output "$binary"
  # Start clean, so files dropped since an earlier build don't end up in the release.
  rm -rf "$bundle"
fi

mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/Squigs.next"
mv -f "$bundle/Contents/MacOS/Squigs.next" "$bundle/Contents/MacOS/Squigs"
cp assets/Squigs.icns "$bundle/Contents/Resources/Squigs.icns"
cp LICENSE THIRD_PARTY_LICENSES.txt assets/Caveat-LICENSE.txt assets/Inter-LICENSE.txt README.md CHEATSHEET.md IMPLEMENTATION.md PARAMETER_RANGES.md "$bundle/Contents/Resources/"
mkdir -p "$bundle/Contents/Resources/examples" "$bundle/Contents/Resources/docs/images"
cp docs/*.md "$bundle/Contents/Resources/docs/"
cp docs/images/*.png "$bundle/Contents/Resources/docs/images/"
cp examples/*.squigs "$bundle/Contents/Resources/examples/"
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
<key>LSMinimumSystemVersion</key><string>$min_macos</string>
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
codesign --verify --deep --strict "$bundle"
echo "Created $bundle ($(lipo -archs "$bundle/Contents/MacOS/Squigs"))"
[ "${1:-}" = --dev ] && exit 0

# DMG: the app plus a link to /Applications to drag it onto.
dmg="dist/Squigs-$version-universal.dmg"
stage=target/dmg
rm -rf "$stage" "$dmg"
mkdir -p dist "$stage"
cp -R "$bundle" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -volname "Squigs $version" -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg" >/dev/null
rm -rf "$stage"
echo "Created $dmg"

