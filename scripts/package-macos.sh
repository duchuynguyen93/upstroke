#!/bin/bash
# Builds, in dist/: Upstroke.app, Upstroke-<version>-macos.dmg and Upstroke-<version>-macos.zip.
# Adapted from duchuynguyen93/assay scripts/package-macos.sh (MIT).
#
# Universal (arm64 + x86_64) through lipo unless --native. Ad-hoc signed unless
# UPSTROKE_SIGN_IDENTITY names an identity: a Developer ID gets hardened runtime and a timestamp,
# an "Apple Development" one gets neither. Notarisation is a separate step.
#
# Input Monitoring is granted to a signature: with ad-hoc signing macOS asks again after every
# rebuild. Sign with a stable identity to keep the permission.
#
# Usage: scripts/package-macos.sh [--native] [--skip-build]
#   --native      build only the host architecture
#   --skip-build  use the binaries already in target/
set -euo pipefail
cd "$(dirname "$0")/.."

native=0
skip_build=0
for a in "$@"; do
  case "$a" in
    --native) native=1 ;;
    --skip-build) skip_build=1 ;;
    *) echo "unknown argument: $a" >&2; exit 2 ;;
  esac
done

ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=${CARGO_TARGET_DIR:-target}
export MACOSX_DEPLOYMENT_TARGET=12.0

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

inputs=()
if [ "$native" = 1 ]; then
  [ "$skip_build" = 1 ] || cargo build --release --locked -p upstroke-app
  inputs=("$target/release/upstroke")
else
  for t in aarch64-apple-darwin x86_64-apple-darwin; do
    if [ "$skip_build" = 0 ]; then
      rustup target add "$t" >/dev/null
      cargo build --release --locked --target "$t" -p upstroke-app
    fi
    inputs+=("$target/$t/release/upstroke")
  done
fi
for f in "${inputs[@]}"; do
  [ -f "$f" ] || { echo "missing binary: $f" >&2; exit 1; }
done

app=dist/Upstroke.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create "${inputs[@]}" -output "$app/Contents/MacOS/upstroke"
cp LICENSE THIRD-PARTY.md "$app/Contents/Resources/"

# Icon: 16..512 @1x/@2x from the 1024 px master.
iconset="$work/upstroke.iconset"
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s crates/app/assets/icon/upstroke-1024.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d crates/app/assets/icon/upstroke-1024.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/upstroke.icns"

cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Upstroke</string>
<key>CFBundleDisplayName</key><string>Upstroke</string>
<key>CFBundleIdentifier</key><string>com.akitostudio.upstroke</string>
<key>CFBundleExecutable</key><string>upstroke</string>
<key>CFBundleIconFile</key><string>upstroke</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$ver</string>
<key>CFBundleVersion</key><string>$ver</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSHumanReadableCopyright</key><string>MIT License</string>
</dict></plist>
P
plutil -lint "$app/Contents/Info.plist" >/dev/null

identity=${UPSTROKE_SIGN_IDENTITY:-}
case "$identity" in
  "") codesign --force --deep --sign - "$app" ;;
  "Apple Development"*) codesign --force --deep --sign "$identity" "$app" ;;
  *) codesign --force --deep --options runtime --timestamp --sign "$identity" "$app" ;;
esac
codesign --verify --deep --strict "$app"

dmg=dist/Upstroke-$ver-macos.dmg
zip=dist/Upstroke-$ver-macos.zip
rm -f "$dmg" "$zip"
# Zip first, straight from the signed bundle (ditto keeps symlinks, xattrs and the seal).
ditto -c -k --keepParent "$app" "$zip"
stage="$work/dmg"
mkdir -p "$stage"
ditto "$app" "$stage/Upstroke.app"
ln -s /Applications "$stage/Applications"
hdiutil create -volname Upstroke -srcfolder "$stage" -ov -format UDZO -fs HFS+ "$dmg" >/dev/null

echo "$app $ver"
echo "$dmg"
echo "$zip"
