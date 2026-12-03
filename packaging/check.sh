#!/usr/bin/env bash
# Check what a package carries but a compiler does not: the desktop entry, the icon set and the man
# page. Run before a release, and from the Linux packaging job — the same files every package gets.
#
#   bash packaging/check.sh
#
# `desktop-file-validate` is used when it is installed; the man page is rendered by `man` when it is
# present. A missing optional tool says so and does not fail the check.
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
FAIL=0

note() { printf 'packaging: %s\n' "$*"; }
fail() {
  printf 'packaging: %s\n' "$*" >&2
  FAIL=1
}

DESKTOP="$ROOT/packaging/linux/photocat.desktop"
if [[ ! -f "$DESKTOP" ]]; then
  fail "missing $DESKTOP"
elif command -v desktop-file-validate >/dev/null 2>&1; then
  if desktop-file-validate "$DESKTOP"; then
    note "the desktop entry is valid"
  else
    fail "the desktop entry does not validate"
  fi
else
  note "desktop-file-validate is not installed: the desktop entry is not checked"
fi

for size in 16 32 48 64 128 256; do
  file="$ROOT/assets/photocat-icon-$size.png"
  if [[ ! -f "$file" ]]; then
    fail "missing icon $file"
  fi
done

MAN="$ROOT/packaging/photocat.1"
if [[ ! -f "$MAN" ]]; then
  fail "missing $MAN"
elif command -v man >/dev/null 2>&1; then
  err=$(mktemp)
  trap 'rm -f "$err"' EXIT
  if ! MANWIDTH=100 man --warnings -l "$MAN" >/dev/null 2>"$err"; then
    fail "the man page does not render"
  fi
  if [[ -s "$err" ]]; then
    cat "$err" >&2
    fail "the man page renders with warnings"
  else
    note "the man page renders without warnings"
  fi
else
  note "man is not installed: the man page is not rendered"
fi

if ((FAIL)); then
  exit 1
fi
note "the package files are in order"
