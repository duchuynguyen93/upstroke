#!/bin/bash
# Builds, in dist/: Upstroke-<version>-<debarch>.deb and (x86_64 only) Upstroke-<version>-x86_64.AppImage.
# Adapted from duchuynguyen93/assay scripts/package-linux.sh (MIT).
# Needs: dpkg-deb, ImageMagick (convert or magick) for the icon sizes, curl + sha256sum for appimagetool.
# Neither package changes groups or installs udev rules.
#
# Usage: scripts/package-linux.sh [--skip-build]
set -euo pipefail
cd "$(dirname "$0")/.."

skip_build=0
for a in "$@"; do
  case "$a" in
    --skip-build) skip_build=1 ;;
    *) echo "unknown argument: $a" >&2; exit 2 ;;
  esac
done

# appimagetool, pinned. SHA-256 equals the digest GitHub shows for the 1.9.1 release asset.
APPIMAGETOOL_VERSION=1.9.1
APPIMAGETOOL_SHA256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0

id=com.akitostudio.upstroke
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arch=$(uname -m)
case "$arch" in
  x86_64) debarch=amd64 ;;
  aarch64) debarch=arm64 ;;
  *) echo "unsupported architecture: $arch" >&2; exit 1 ;;
esac
target=${CARGO_TARGET_DIR:-target}
[ "$skip_build" = 1 ] || cargo build --release --locked -p upstroke-app

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p dist

# Icon sizes 32..512 from the 1024 px master.
if command -v magick >/dev/null; then im=(magick); else im=(convert); fi
icons="$work/icons"
mkdir -p "$icons"
for s in 32 48 64 128 256 512; do
  "${im[@]}" crates/app/assets/icon/upstroke-1024.png -resize "${s}x${s}" "$icons/$s.png"
done

# One filesystem tree (usr/...), shared by the deb and the AppDir.
root="$work/root"
install -Dm755 "$target/release/upstroke" "$root/usr/bin/upstroke"
install -Dm644 "packaging/$id.desktop" "$root/usr/share/applications/$id.desktop"
for s in 32 48 64 128 256 512; do
  install -Dm644 "$icons/$s.png" "$root/usr/share/icons/hicolor/${s}x${s}/apps/$id.png"
done
mkdir -p "$root/usr/share/metainfo"
sed -e "s/@VERSION@/$ver/" -e "s/@DATE@/$(date -u +%Y-%m-%d)/" \
  "packaging/$id.metainfo.xml" > "$root/usr/share/metainfo/$id.metainfo.xml"
chmod 644 "$root/usr/share/metainfo/$id.metainfo.xml"
doc="$root/usr/share/doc/upstroke"
install -Dm644 LICENSE "$doc/copyright"
install -Dm644 THIRD-PARTY.md "$doc/THIRD-PARTY.md"
# Licences of what is compiled into the program.
install -Dm644 crates/sound/packs/LICENSE "$doc/LICENSE-sound-packs"
install -Dm644 crates/app/assets/fonts/OFL-Inter.txt "$doc/OFL-Inter.txt"
install -Dm644 crates/app/assets/icons/LICENSE-LUCIDE.txt "$doc/LICENSE-LUCIDE.txt"

# 1) deb
deb="$work/deb"
cp -a "$root" "$deb"
mkdir -p "$deb/DEBIAN"
size_kb=$(du -sk "$root" | cut -f1)
cat > "$deb/DEBIAN/control" <<C
Package: upstroke
Version: $ver
Section: sound
Priority: optional
Architecture: $debarch
Maintainer: Akito Studio <noreply@users.noreply.github.com>
Installed-Size: $size_kb
Depends: libasound2t64 | libasound2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libxcb1, libfontconfig1, libfreetype6, libvulkan1
Homepage: https://github.com/duchuynguyen93/upstroke
Description: Mechanical keyboard sounds as you type
 Upstroke plays the sound of a mechanical keyboard for every key pressed, in
 any program. Reading keys needs the input group, or an X11 session.
C
dpkg-deb --root-owner-group -Zxz --build "$deb" "dist/Upstroke-${ver}-${debarch}.deb" >/dev/null

# 2) AppImage (libraries such as Vulkan, ALSA and xkbcommon come from the host, like the deb)
if [ "$arch" = x86_64 ]; then
  tool="$work/appimagetool"
  curl -fsSL -o "$tool" "https://github.com/AppImage/appimagetool/releases/download/$APPIMAGETOOL_VERSION/appimagetool-x86_64.AppImage"
  echo "$APPIMAGETOOL_SHA256  $tool" | sha256sum -c -
  chmod +x "$tool"
  appdir="$work/Upstroke.AppDir"
  cp -a "$root" "$appdir"
  cp "packaging/$id.desktop" "$appdir/$id.desktop"
  cp "$icons/512.png" "$appdir/$id.png"
  cp "$icons/512.png" "$appdir/.DirIcon"
  cat > "$appdir/AppRun" <<'R'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/upstroke" "$@"
R
  chmod 755 "$appdir/AppRun"
  # --appimage-extract-and-run: no FUSE needed (CI containers have none).
  # --no-appstream: the metadata is shipped; appimagetool would need appstreamcli to check it.
  ARCH=x86_64 "$tool" --appimage-extract-and-run --no-appstream "$appdir" "dist/Upstroke-$ver-x86_64.AppImage"
else
  echo "skipping AppImage: only built for x86_64" >&2
fi

ls -l dist/Upstroke-"$ver"-*
