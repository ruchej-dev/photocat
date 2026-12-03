#!/usr/bin/env bash
# Build the Debian package (Ubuntu, Debian, Linux Mint and every apt-based system) from a release
# binary. Run on a Debian-family machine or inside the `ubuntu:24.04` image the release workflow
# uses, so the package's `libc6` floor (2.39) is the one the binary was really built against.
#
#   packaging/linux/make-deb.sh BINARY VERSION OUTDIR
#
# Example: packaging/linux/make-deb.sh target/release/photocat 0.1.0 dist
set -euo pipefail

BIN=${1:?usage: make-deb.sh BINARY VERSION OUTDIR}
VERSION=${2:?usage: make-deb.sh BINARY VERSION OUTDIR}
OUTDIR=${3:?usage: make-deb.sh BINARY VERSION OUTDIR}

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
ARCH=amd64
PKG=photocat
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

install -Dm755 "$BIN" "$STAGE/usr/bin/$PKG"
install -Dm644 "$ROOT/packaging/linux/photocat.desktop" \
  "$STAGE/usr/share/applications/$PKG.desktop"
# The manual of the CLI: one roff file in the source tree, compressed as Debian policy asks.
install -d "$STAGE/usr/share/man/man1"
gzip -9n -c "$ROOT/packaging/photocat.1" > "$STAGE/usr/share/man/man1/$PKG.1.gz"
# hicolor wants 16 through 256 (M34.6 added 16 and 48 for the Windows resource, where the same
# drawings are reused; the deb gets them too, so a 16 px menu row and a 48 px launcher show the mark).
for size in 16 32 48 64 128 256; do
  install -Dm644 "$ROOT/assets/photocat-icon-$size.png" \
    "$STAGE/usr/share/icons/hicolor/${size}x${size}/apps/$PKG.png"
done

install -d "$STAGE/usr/share/doc/$PKG"
# The machine-readable copyright: our notice, then the licence text indented as the format asks.
{
  echo "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/"
  echo "Upstream-Name: $PKG"
  echo "Source: https://github.com/ruchej-dev/photocat"
  echo
  echo "Files: *"
  echo "Copyright: 2026 Alexander Grigoryevich Vinogradov"
  echo "License: Apache-2.0"
  sed -e 's/^$/./' -e 's/^/ /' "$ROOT/LICENSE"
} > "$STAGE/usr/share/doc/$PKG/copyright"
install -Dm644 "$ROOT/NOTICE" "$STAGE/usr/share/doc/$PKG/NOTICE"
gzip -9n -c "$ROOT/CHANGELOG.md" > "$STAGE/usr/share/doc/$PKG/changelog.gz"

# Dependencies come from the dynamic libraries the binary really asks for. `libasound2` became
# `libasound2t64` in the 64-bit `time_t` transition (Debian 13, Ubuntu 24.04), so both names are
# accepted; `hicolor-icon-theme` installs the icon triggers that register `photocat.png`.
install -d "$STAGE/DEBIAN"
SIZE_KB=$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Maintainer: Alexander Grigoryevich Vinogradov <ruchej.dev@gmail.com>
Installed-Size: $SIZE_KB
Depends: libc6 (>= 2.39), libasound2t64 | libasound2, hicolor-icon-theme
Recommends: ffmpeg, tesseract-ocr, tesseract-ocr-rus, tesseract-ocr-eng
Section: graphics
Priority: optional
Homepage: https://ruchej-dev.github.io/photocat/
Description: local-first catalog for a family photo archive
 Indexes a folder into a local SQLite catalog: previews, EXIF dates and places, duplicates and
 series by perceptual hash, CLIP tags and semantic search, OCR over documents and screenshots,
 faces with names, and albums as database rows. Nothing in the archive is renamed, moved or
 deleted.
 .
 ffmpeg, ffprobe and tesseract are optional: without them photos work, while video covers and
 text recognition are named as unavailable. The ML weights are downloaded by the program itself
 after an explicit consent in Settings; nothing is sent anywhere.
EOF

mkdir -p "$OUTDIR"
DEB="$OUTDIR/${PKG}_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group -Zxz --build "$STAGE" "$DEB" >/dev/null
echo "$DEB"
