#!/usr/bin/env bash
# Build `photocat.app` from a release binary. Run on macOS: `sips`, `iconutil`, `codesign` and
# `hdiutil` are the system's own tools, nothing is installed.
#
#   packaging/macos/make-app.sh BINARY VERSION OUTDIR
#
# Example: packaging/macos/make-app.sh target/aarch64-apple-darwin/release/photocat 0.1.0 dist
#
# The bundle is signed ad-hoc (`codesign -s -`): it is not notarized, so Gatekeeper asks on the
# first launch — see `docs/PACKAGING.md`.
set -euo pipefail

BIN=${1:?usage: make-app.sh BINARY VERSION OUTDIR}
VERSION=${2:?usage: make-app.sh BINARY VERSION OUTDIR}
OUTDIR=${3:?usage: make-app.sh BINARY VERSION OUTDIR}

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT

APP="$STAGE/photocat.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

install -m755 "$BIN" "$APP/Contents/MacOS/photocat"
sed -e "s/@VERSION@/$VERSION/g" "$ROOT/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"

# The icon: the ten slots `iconutil` expects, all resampled from the 1024 px mark.
ICONSET="$STAGE/photocat.iconset"
mkdir -p "$ICONSET"
for slot in 16 32 128 256 512; do
  sips -z "$slot" "$slot" "$ROOT/assets/photocat-1024.png" \
    --out "$ICONSET/icon_${slot}x${slot}.png" >/dev/null
  double=$((slot * 2))
  sips -z "$double" "$double" "$ROOT/assets/photocat-1024.png" \
    --out "$ICONSET/icon_${slot}x${slot}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/photocat.icns"

codesign --force --deep --sign - "$APP"

mkdir -p "$OUTDIR/stage"
rm -rf "$OUTDIR/stage/photocat.app"
cp -R "$APP" "$OUTDIR/stage/photocat.app"
ln -sfn /Applications "$OUTDIR/stage/Applications"

hdiutil create -quiet -volname photocat -srcfolder "$OUTDIR/stage" -ov -format UDZO \
  "$OUTDIR/photocat-macos-$VERSION.dmg"

# The same bundle plus the plain binary, for a terminal and for an archive of the release.
mkdir -p "$OUTDIR/tar/photocat-$VERSION"
cp -R "$APP" "$OUTDIR/tar/photocat-$VERSION/photocat.app"
install -m755 "$BIN" "$OUTDIR/tar/photocat-$VERSION/photocat"
cp "$ROOT/LICENSE" "$ROOT/NOTICE" "$ROOT/packaging/photocat.1" "$OUTDIR/tar/photocat-$VERSION/"
tar -czf "$OUTDIR/photocat-macos-$VERSION.tar.gz" -C "$OUTDIR/tar" "photocat-$VERSION"
rm -rf "$OUTDIR/tar" "$OUTDIR/stage"

echo "$OUTDIR/photocat-macos-$VERSION.dmg"
echo "$OUTDIR/photocat-macos-$VERSION.tar.gz"
