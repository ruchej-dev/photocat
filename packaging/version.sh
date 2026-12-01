#!/usr/bin/env bash
# The versioning tools (M38.1). `Cargo.toml` is the one source of the number (ADR 0068); this
# script is the one place that moves it, and it keeps the changelogs, `Cargo.lock` and the tag in
# step with it.
#
#   packaging/version.sh check                 the four numbers `check.sh` compares; exit 1 on a
#                                              disagreement
#   packaging/version.sh bump X.Y.Z            open a release: the version in `Cargo.toml` and
#                                              `Cargo.lock`, `## [Unreleased]` → `## [X.Y.Z] — DATE`
#                                              in both changelogs, one new empty `[Unreleased]`
#   packaging/version.sh tag [--push]          the annotated tag `vX.Y.Z`, once everything agrees
#
# Flags: `--dry-run` (print, write nothing), `--date YYYY-MM-DD` (default: today, UTC).
#
# What it will not do: a pre-release number (`X.Y.Z-rc.1`) — the changelog headings and `check.sh`
# accept `X.Y.Z` only — and a version that is not newer than the one in the manifest.
set -euo pipefail

# packaging/ → project root
HERE=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$HERE/.." && pwd)
cd -- "$ROOT"

CHANGELOGS=(CHANGELOG.md CHANGELOG.ru.md)
CRATES=(photocat photocat-cli photocat-core photocat-data photocat-engine photocat-ml
  photocat-player photocat-ui)
SEMVER='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'
DATE_RE='^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$'

DRY_RUN=0
DATE=""
PUSH=0

die() {
  printf 'version: %s\n' "$*" >&2
  exit 1
}
say() { printf '%s\n' "$*"; }

usage() {
  cat <<'EOF'
usage: packaging/version.sh COMMAND [FLAGS]

  check                 the four numbers check.sh compares; exit 1 on a disagreement
  bump [X.Y.Z|auto]     open a release: version in Cargo.toml and Cargo.lock,
                        `## [Unreleased]` -> `## [X.Y.Z] - DATE` in both changelogs;
                        `auto` takes minor when [Unreleased] has `Added`, patch otherwise
  release [X.Y.Z|auto]  bump, commit the four files and tag (the one-command release)
  tag                   the annotated tag vX.Y.Z, once everything agrees

Flags: --dry-run (print, write nothing), --date YYYY-MM-DD (default: today, UTC),
       --push (with `release`/`tag`: push the branch and the tag)
EOF
}

manifest_version() {
  sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1
}

heading_version() {
  grep -oE '^## \[[0-9]+\.[0-9]+\.[0-9]+\]' "$1" | head -1 | tr -d '#[] ' || true
}

unreleased_has_lines() {
  awk '
    /^## \[Unreleased\]/ { inside = 1; next }
    inside && /^## \[/ { exit }
    inside && /^- / { found = 1; exit }
    END { exit !found }
  ' "$1"
}

# The `### Added` / `### Fixed` headings between `[Unreleased]` and the newest release.
unreleased_sections() {
  awk '
    /^## \[Unreleased\]/ { inside = 1; next }
    inside && /^## \[/ { exit }
    inside && /^### / { sub(/^### /, ""); print }
  ' "$1"
}

# The automatic rule (M38.1): a new thing is a minor release, anything else is a patch. A major
# bump is a hand decision — `bump X.Y.Z` — because 0.x breaks nothing by agreement.
version_level() {
  local sections
  sections=$(unreleased_sections CHANGELOG.md; unreleased_sections CHANGELOG.ru.md)
  if printf '%s\n' "$sections" | grep -qxE 'Added|Добавлено'; then
    say minor
  else
    say patch
  fi
}

next_version() {
  local old=$1 level=$2 a b c
  IFS=. read -r a b c <<<"$old"
  case $level in
    major) say "$((a + 1)).0.0" ;;
    minor) say "$a.$((b + 1)).0" ;;
    *) say "$a.$b.$((c + 1))" ;;
  esac
}

tag_exists() {
  git rev-parse --git-dir >/dev/null 2>&1 || return 1
  git rev-parse -q --verify "refs/tags/$1" >/dev/null
}

# `A` is newer than `B` (X.Y.Z only, so each part is a number).
is_newer() {
  local a b c x y z
  IFS=. read -r a b c <<<"$2"
  IFS=. read -r x y z <<<"$1"
  ((x > a || (x == a && (y > b || (y == b && z > c)))))
}

# ---------------------------------------------------------------- check

check() {
  local version version_ok=1 tag tag_ok=1 file got
  version=$(manifest_version)
  [[ -n $version ]] || die "Cargo.toml has no version in [workspace.package]"
  printf '%-19s %s\n' "Cargo.toml" "$version"
  for file in "${CHANGELOGS[@]}"; do
    got=$(heading_version "$file")
    printf '%-19s %s\n' "$file" "${got:-none}"
    [[ $got == "$version" ]] || version_ok=0
  done
  # A tag is compared when CI names one, or when HEAD itself carries one: a development commit
  # stays untagged and is not compared with anything.
  if [[ -n ${GITHUB_REF:-} && $GITHUB_REF == refs/tags/v* ]]; then
    tag=${GITHUB_REF#refs/tags/}
    printf '%-19s %s\n' "GITHUB_REF" "$tag"
    [[ ${tag#v} == "$version" ]] || tag_ok=0
  elif git rev-parse --git-dir >/dev/null 2>&1; then
    tag=$(git describe --tags --exact-match HEAD 2>/dev/null || true)
    if [[ -n $tag ]]; then
      printf '%-19s %s\n' "tag at HEAD" "$tag"
      [[ ${tag#v} == "$version" ]] || tag_ok=0
    fi
  fi
  ((version_ok)) || die "the changelog heading must be ## [$version] — run 'packaging/version.sh bump X.Y.Z'"
  ((tag_ok)) || die "the tag disagrees with Cargo.toml ($version)"
  say "ok: one version, in one place — $version"
}

# ---------------------------------------------------------------- bump

set_manifest_version() {
  local version=$1 tmp
  tmp=$(mktemp "Cargo.toml.XXXXXX")
  awk -v version="$version" '
    /^\[workspace\.package\]/ { inside = 1; print; next }
    /^\[/ { inside = 0 }
    inside && !done && /^version = "/ { sub(/"[^"]*"/, "\"" version "\""); done = 1 }
    { print }
  ' Cargo.toml >"$tmp"
  mv -- "$tmp" Cargo.toml
}

rotate_changelog() {
  local file=$1 version=$2 date=$3 tmp
  tmp=$(mktemp "$file.XXXXXX")
  awk -v version="$version" -v date="$date" '
    /^## \[Unreleased\]/ {
      print
      print ""
      print "## [" version "] — " date
      next
    }
    { print }
  ' "$file" >"$tmp"
  mv -- "$tmp" "$file"
}

bump() {
  local requested=${1:-auto} new date=${DATE:-$(date -u +%F)} old level file
  [[ $date =~ $DATE_RE ]] || die "'$date' is not YYYY-MM-DD"
  old=$(manifest_version)
  [[ -n $old ]] || die "Cargo.toml has no version in [workspace.package]"
  for file in "${CHANGELOGS[@]}"; do
    grep -q '^## \[Unreleased\]' "$file" || die "$file has no '## [Unreleased]' section"
    unreleased_has_lines "$file" || die "$file has nothing under '## [Unreleased]' to release"
  done
  if [[ -z $requested || $requested == auto ]]; then
    level=$(version_level)
    new=$(next_version "$old" "$level")
    say "auto: $level → $new"
  else
    new=$requested
    [[ $new =~ $SEMVER ]] || die "'$new' is not X.Y.Z (a pre-release waits until the headings and check.sh accept one)"
  fi
  [[ $new != "$old" ]] || die "$old is already the version"
  is_newer "$new" "$old" || die "$new is older than the current $old"
  tag_exists "v$new" && die "the tag v$new already exists"

  say "bump $old → $new ($date)"
  if ((DRY_RUN)); then
    say "  would set Cargo.toml [workspace.package] version = \"$new\""
    say "  would set Cargo.lock for ${#CRATES[@]} workspace crates"
    for file in "${CHANGELOGS[@]}"; do
      say "  would open '## [$new] — $date' in $file"
    done
    say "dry run: nothing written"
    return 0
  fi

  set_manifest_version "$new"
  say "  Cargo.toml        [workspace.package] version = \"$new\""

  if command -v cargo >/dev/null 2>&1 && cargo update --workspace --offline >/dev/null 2>&1; then
    say "  Cargo.lock        ${#CRATES[@]} workspace crates at $new"
  else
    say "  Cargo.lock        NOT updated — run 'cargo update --workspace' before committing"
  fi

  for file in "${CHANGELOGS[@]}"; do
    rotate_changelog "$file" "$new" "$date"
    say "  $file  ## [$new] — $date, a new empty [Unreleased]"
  done

  say "next: commit both changelogs, then 'packaging/version.sh tag --push' (or 'packaging/version.sh release' does both)"
}

# ---------------------------------------------------------------- release

release() {
  local requested=${1:-auto} version
  if ((DRY_RUN)); then
    bump "$requested"
    say "  would commit 'Release <version>' and tag it"
    return 0
  fi
  git rev-parse --git-dir >/dev/null 2>&1 || die "not a git repository"
  bump "$requested"
  version=$(manifest_version)
  git add -- Cargo.toml Cargo.lock "${CHANGELOGS[@]}"
  git commit -m "Release $version"
  say "committed \"Release $version\""
  tag
}

# ---------------------------------------------------------------- tag

tag() {
  local version branch
  check
  git rev-parse --git-dir >/dev/null 2>&1 || die "not a git repository"
  version=$(manifest_version)
  tag_exists "v$version" && die "the tag v$version already exists"
  git diff --quiet && git diff --cached --quiet \
    || die "the working tree is not clean — commit the release before tagging it"
  branch=$(git rev-parse --abbrev-ref HEAD)
  if ((DRY_RUN)); then
    say "  would create the annotated tag v$version"
    ((PUSH)) && say "  would push $branch and v$version to origin"
    say "dry run: nothing tagged"
    return 0
  fi
  git tag -a "v$version" -m "photocat $version"
  say "tagged v$version"
  if ((PUSH)); then
    # The tag carries the release commit with it, but the branch does not follow on its own: the
    # release of 0.2.0 left `main` local, and the usage has always promised both. Branch first, the
    # tag second, so the tag never names a commit origin does not have (M38.1).
    if [ "$branch" != "HEAD" ]; then
      git push origin "$branch"
    fi
    git push origin "v$version"
  else
    say "push it with: git push origin $branch && git push origin v$version"
  fi
}

# ---------------------------------------------------------------- main

case ${1:-} in
  -h | --help)
    usage
    exit 0
    ;;
esac
command=${1:-check}
shift || true
args=()
while (($#)); do
  case $1 in
    --dry-run) DRY_RUN=1 ;;
    --date)
      DATE=${2:-}
      shift || true
      ;;
    --push) PUSH=1 ;;
    -h | --help)
      usage
      exit 0
      ;;
    *) args+=("$1") ;;
  esac
  shift || true
done

case $command in
  check | status | version) check ;;
  bump) bump "${args[0]:-auto}" ;;
  release) release "${args[0]:-auto}" ;;
  tag) tag ;;
  *)
    usage >&2
    exit 2
    ;;
esac
