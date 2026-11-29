#!/usr/bin/env bash
# Publish the Arch package to AUR: the PKGBUILD and its .SRCINFO are committed to
# `ssh://aur@aur.archlinux.org/photocat.git`.
#
# What it needs, once:
#   1. an account at https://aur.archlinux.org (no approval is involved);
#   2. an SSH key registered there: My Account → SSH Public Key;
#   3. `makepkg` and `git` — on Arch itself, or inside `archlinux:base-devel`.
#
#   packaging/arch/push-to-aur.sh 0.1.0             # write the files, commit them, push
#   packaging/arch/push-to-aur.sh 0.1.0 --dry-run   # write them and show the commit, push nothing
#
# The package itself is built from the release tarball with its checksum, so nothing here compiles:
# the AUR builds it for the person who installs it.
set -euo pipefail

VERSION=${1:?usage: push-to-aur.sh VERSION [--dry-run]}
DRY=0
[[ ${2:-} == --dry-run ]] && DRY=1

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

bash "$ROOT/packaging/arch/release-pkgbuild.sh" "$VERSION" "$WORK"
cd "$WORK"
makepkg --printsrcinfo > .SRCINFO

# `aur.archlinux.org` is not in known_hosts on a fresh machine, and its key is the one the AUR
# documentation publishes; the first connection is pinned, the rest are checked as usual.
export GIT_SSH_COMMAND=${GIT_SSH_COMMAND:-"ssh -o StrictHostKeyChecking=accept-new"}
git clone --quiet ssh://aur@aur.archlinux.org/photocat.git repo
install -m644 PKGBUILD .SRCINFO repo/
cd repo
git add --all
if git diff --cached --quiet; then
  echo "AUR already carries photocat $VERSION"
  exit 0
fi
git -c user.name="Alexander Grigoryevich Vinogradov" \
    -c user.email="ruchej.dev@gmail.com" \
    commit --quiet -m "photocat $VERSION"
git show --stat --oneline HEAD
if (( DRY )); then
  echo "dry run: nothing was pushed"
  exit 0
fi
git push --quiet origin master
echo "pushed photocat $VERSION to AUR"
