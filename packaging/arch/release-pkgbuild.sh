#!/usr/bin/env bash
# Write the PKGBUILD of one release into a folder of its own: the tag's tarball and the sha256 of
# that tarball, which is what AUR expects and what `makepkg` verifies.
#
#   packaging/arch/release-pkgbuild.sh VERSION OUTDIR
#
# The release workflow calls this for the tag it is building; `push-to-aur.sh` calls it before it
# commits to AUR. Nothing is published here and nothing is installed.
set -euo pipefail

VERSION=${1:?usage: release-pkgbuild.sh VERSION OUTDIR}
OUTDIR=${2:?usage: release-pkgbuild.sh VERSION OUTDIR}

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
URL="https://github.com/ruchej-dev/photocat/archive/refs/tags/v$VERSION.tar.gz"

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
curl -fsSL -o "$TMP/tag.tar.gz" "$URL"
SUM=$(sha256sum "$TMP/tag.tar.gz" | cut -d' ' -f1)

mkdir -p "$OUTDIR"
sed -e "s/^pkgver=.*/pkgver=$VERSION/" \
    -e "s/^sha256sums=.*/sha256sums=('$SUM')/" \
    "$ROOT/packaging/arch/PKGBUILD" > "$OUTDIR/PKGBUILD"
echo "$OUTDIR/PKGBUILD: photocat $VERSION, sha256 $SUM"
