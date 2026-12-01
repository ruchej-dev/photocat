#!/usr/bin/env bash
# Check the architectural boundaries of photocat.
#   bash check.sh           — the rules the compiler cannot see, a few seconds
#   bash check.sh --build   — plus cargo check
#
# Since M27.7 the layer map is a crate boundary (ADR 0055): `photocat-data` cannot name
# `photocat-ui` because the crate is not a dependency of it. What is left here is what the
# compiler cannot see: the shape of the crate graph, "egui only in the window", the archive rules,
# the one HTTP client, the module budget and the dependency-in-DECISIONS rule.
set -uo pipefail

# scripts/ → enforce-architecture/ → skills/ → .pi/ → project root
HERE=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$HERE/../../../.." && pwd)
cd -- "$ROOT" || exit 2

fail=0
ok=0
note() { printf '  %-6s %s\n' "$1" "$2"; }
err()  { printf '  ERROR %s\n' "$1"; fail=$((fail + 1)); }
pass() { ok=$((ok + 1)); }

echo "photocat: boundary check ($ROOT)"

# ---------------------------------------------------------------- 1. the crate graph
# ADR 0055: a crate depends only on the ones below it. `cargo tree -e normal` is the truth the
# compiler works with; the table says what each crate may reach.
declare -A ALLOWED=(
  [photocat-core]=""
  [photocat-data]="photocat-core"
  [photocat-engine]="photocat-core photocat-data"
  [photocat-ml]="photocat-core photocat-data"
  [photocat-player]="photocat-core"
  [photocat-ui]="photocat-core photocat-data photocat-engine photocat-ml photocat-player"
  [photocat-cli]="photocat-core photocat-data photocat-engine photocat-ml"
  [photocat]="photocat-core photocat-data photocat-engine photocat-ml photocat-player photocat-ui photocat-cli"
)

echo "1. a crate reaches only the crates below it (cargo tree -e normal)"
for crate in photocat-core photocat-data photocat-engine photocat-ml photocat-player photocat-ui photocat-cli photocat; do
  if ! tree=$(cargo tree -e normal -p "$crate" --prefix none 2>/dev/null); then
    err "cargo tree cannot read $crate"
    continue
  fi
  reached=$(printf '%s\n' "$tree" | awk '{print $1}' | grep -E '^photocat(-|$)' \
    | grep -vx "$crate" | sort -u)
  for dep in $reached; do
    if [[ " ${ALLOWED[$crate]} " == *" $dep "* ]]; then
      pass
    else
      err "$crate reaches $dep, which the crate graph of ADR 0055 forbids"
    fi
  done
done
(( fail == 0 )) && note "ok" "every crate stays above the crates it names"

# ---------------------------------------------------------------- 2. the heavy dependency trees
# The point of the split: a change in a screen never recompiles CLIP, and no crate of the core
# knows about the interface. The manifests are the single place a dependency is declared.
echo "2. the heavy dependencies live in their own crate"
declare -A HOME_OF=(
  [egui]=photocat-ui
  [eframe]=photocat-ui
  [ort]=photocat-ml
  [tokenizers]=photocat-ml
  [cpal]=photocat-player
  [rff-codec]=photocat-player
  [rff-codec-aac]=photocat-player
  [rff-codec-h264]=photocat-player
  [rff-codec-hevc]=photocat-player
  [rff-codec-jpeg]=photocat-player
  [rff-codec-pcm]=photocat-player
  [rff-core]=photocat-player
  [rff-format]=photocat-player
  [rff-format-mkv]=photocat-player
  [rff-format-mp4]=photocat-player
  # The two network uses of ADR 0067: the weights (M24.2) and the release check (M34.3).
  [ureq]="photocat-ml photocat-core"
)
for dep in "${!HOME_OF[@]}"; do
  # A dependency is declared either in the crate's own table or inherited from the workspace one.
  owning=$(grep -lE "^${dep}(\.workspace)?[[:space:]]*=" crates/*/Cargo.toml 2>/dev/null \
    | sed 's|crates/||; s|/Cargo.toml||' | tr '\n' ' ')
  # A dependency may name more than one home (`ureq` has two, ADR 0067): every one must own it.
  okhome=1
  for home in ${HOME_OF[$dep]}; do
    [[ $owning == *"$home"* ]] || okhome=0
  done
  if (( okhome )); then
    pass
  else
    err "$dep belongs to ${HOME_OF[$dep]}, but its manifest is: ${owning:-nowhere}"
  fi
done
(( fail == 0 )) && note "ok" "egui, ort, the decoders and the HTTP client each sit in one crate"

# ---------------------------------------------------------------- 3. archive files
echo "3. no deleting or renaming files"
# The exception is the storage module: it deletes only the contents of <cache>/photocat (the path is
# checked inside). The app trash goes through the `trash` crate, never through `fs::remove_*`.
# The second exception is `photocat-core/src/atomic.rs` (M29.5): a new file is written into
# `<name>.part` and renamed into place once it is whole, and the leftover parts of a killed run are
# removed by the next pass. It only ever renames or removes a `.part` and the file it completes —
# never an original.
# An integration test (`crates/*/tests/*.rs`) may clear the tree it made under the OS temp dir: the
# rule is about what the app does to the owner's archive, and a test is not the app.
# The dynamic half of this rule is `crates/photocat/tests/archive_untouched.rs` (M29.7): it runs the
# whole pass set over a real tree, and again with the run killed at a random point, and compares
# every path, size, mtime and sha256 — folder mtimes included — with no `.part`/`.tmp` left.
bad=$(grep -rnE '\b(fs::remove_file|fs::remove_dir|fs::remove_dir_all|fs::rename|remove_file|remove_dir_all)' crates --include='*.rs' 2>/dev/null \
  | grep -vE '^crates/photocat-data/src/storage.rs:|^crates/photocat-core/src/atomic.rs:' \
  | grep -vE '^crates/[^/]+/tests/' || true)
if [[ -n $bad ]]; then
  err "the source deletes or renames files (ADR 0005):"
  echo "$bad" | sed 's/^/      /'
else
  pass
  note "ok" "the archive is not deleted or renamed; the cache — storage.rs; the parts — atomic.rs; proved by tests/archive_untouched.rs"
fi

# ---------------------------------------------------------------- 4. network
echo "4. the network only for models and the release check"
# One HTTP client, the built-in one (ADR 0047), and only in the downloader: a second client or a
# request anywhere else means some code the owner never consented to talks to the internet.
bad=$(grep -nE '^(reqwest|hyper|curl|isahc|attohttpc)\s*=' crates/*/Cargo.toml Cargo.toml 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "a second HTTP client: the weights are fetched by ureq in crates/photocat-ml/src/embed/download.rs (ADR 0047): $bad"
else
  pass
fi
bad=$(grep -nE '^ureq\s*=' Cargo.toml >/dev/null 2>&1 || echo "ureq is not in Cargo.toml")
if [[ $bad == "ureq is not in Cargo.toml" ]]; then
  err "the downloader needs an HTTP client (ADR 0047)"
else
  pass
fi
bad=$(grep -rnE 'Command::new\("(curl|ffmpeg|ffprobe|tesseract)"\)' crates --include='*.rs' 2>/dev/null \
  | grep -v '^crates/photocat-core/src/tools.rs:' || true)
if [[ -n $bad ]]; then
  err "an external program is started outside tools.rs (ADR 0019):"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
# The HTTP client lives in exactly two files (ADR 0067): the downloader of the weights and the
# release check. A third file means some code the owner never consented to talks to the internet.
bad=$(grep -rnE '\bureq::|\bureq\b' crates --include='*.rs' 2>/dev/null \
  | grep -vE '^crates/photocat-ml/src/embed/download.rs:|^crates/photocat-core/src/update.rs:' || true)
if [[ -n $bad ]]; then
  err "ureq is used outside the downloader and the release check (ADR 0047, ADR 0067):"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
# Only GET: a weight file is read, nothing about the owner is sent.
bad=$(grep -nE '\.(post|put|delete|patch)\s*\(' crates/photocat-ml/src/embed/download.rs crates/photocat-core/src/update.rs 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "the network can send data (ADR 0015, ADR 0067):"
  echo "$bad" | sed 's/^/      /'
else
  pass
  note "ok" "the network is only for models and the release check, no data is sent"
fi
# The release check has a fixed path: a query string is a question about the owner.
bad=$(grep -nE 'releases/latest\?' crates/photocat-core/src/update.rs 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "the release check asks a question (ADR 0067): $bad"
else
  pass
fi

# ---------------------------------------------------------------- 5. dependencies
echo "5. every dependency is described in docs/DECISIONS.md"
# The external dependencies are declared once in the workspace table; a crate inherits them with
# `.workspace = true`. Scan the workspace table and every crate's own tables.
missing=""
deps=$(sed -n '/^\[workspace\.dependencies\]/,/^\[/p' Cargo.toml \
  | grep -oE '^[a-z0-9_-]+' | sort -u
  sed -n '/^\[\(target\..*\.\)\?dependencies\]/,/^\[/p' crates/*/Cargo.toml \
  | grep -oE '^[a-z0-9_-]+' | sort -u)
for dep in $deps; do
  [[ -z $dep || $dep == "photocat" ]] && continue
  grep -qi "\b${dep}\b" docs/DECISIONS.md docs/ARCHITECTURE.md 2>/dev/null || missing+=" $dep"
done
if [[ -n $missing ]]; then
  printf '  WARNING not described: %s\n' "$missing"
else
  pass
  note "ok" "all dependencies are explained"
fi

# ---------------------------------------------------------------- 6. source language
# Identifiers, comments and the source text of the interface are English (AGENTS.md §6). The full
# scan lives in crates/photocat/tests/source_language.rs; here it runs without a build, and a
# Cyrillic letter in a declaration is caught even before the test is compiled.
echo "6. the code speaks English"
bad=$(grep -rnP '\b(fn|let|struct|enum|trait|const|static|mod|type)\s+(mut\s+)?[A-Za-z0-9_]*[\x{0400}-\x{04FF}]' crates --include='*.rs' 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "a Cyrillic identifier in the source (AGENTS.md §6):"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
if cargo test --quiet --test source_language >/tmp/photocat-source-language.txt 2>&1; then
  pass
  note "ok" "identifiers, comments, strings and test messages are English"
else
  err "crates/photocat/tests/source_language.rs does not pass:"
  tail -12 /tmp/photocat-source-language.txt | sed 's/^/      /'
fi

# ---------------------------------------------------------------- 7. module budget
# ADR 0055: production code ≤ 700 lines per file, an `impl` block ≤ 800, a function ≤ 200; a module
# owns one screen or one pass. The list below holds today's offenders with the line count they had
# when they were written down. It only shrinks: an item that grew past its number fails the check,
# and so does an entry whose item is now under the budget (remove the entry instead of keeping it).
# Empty since M27.8 (2026-11-30): the last four offenders were split — `derive/` and
# `export/` by subject, `reload` into `load_index`/`apply_loaded`, and `paint_icon` into the
# `icon/` brush and its four groups. An entry here has to be agreed with the owner.
BUDGET_EXEMPT=()
echo "7. the module budget: ≤ 700 lines per file, ≤ 800 per impl, ≤ 200 per fn"
declare -A budget_lines=() budget_ceiling=() budget_seen=()
while IFS=$'\t' read -r path kind name lines; do
  key="$path|$kind|$name"
  (( ${budget_lines[$key]:-0} > lines )) || budget_lines[$key]=$lines
done < <(find crates -path '*/src/*' -name '*.rs' | sort | while IFS= read -r f; do awk -v file="$f" -f "$HERE/budget.awk" "$f"; done)
for entry in "${BUDGET_EXEMPT[@]}"; do
  budget_ceiling["${entry%|*}"]=${entry##*|}
done
over=0
budget_fail=0
for key in "${!budget_lines[@]}"; do
  lines=${budget_lines[$key]}
  kind=${key#*|}; kind=${kind%%|*}
  case $kind in
    file) budget=700 ;;
    impl) budget=800 ;;
    fn) budget=200 ;;
  esac
  (( lines > budget )) || continue
  over=$((over + 1))
  budget_seen[$key]=1
  if [[ ! -v budget_ceiling[$key] ]]; then
    budget_fail=$((budget_fail + 1))
    err "over the budget and not exempt: ${key//|/ } — $lines lines (limit $budget)"
  elif (( lines > budget_ceiling[$key] )); then
    budget_fail=$((budget_fail + 1))
    err "${key//|/ } grew: $lines lines, the exempt count is ${budget_ceiling[$key]}"
  fi
done
for key in "${!budget_ceiling[@]}"; do
  if [[ ! -v budget_seen[$key] ]]; then
    if [[ -v budget_lines[$key] ]]; then
      budget_fail=$((budget_fail + 1))
      err "${key//|/ } is under the budget now (${budget_lines[$key]} lines): remove the BUDGET_EXEMPT entry"
    else
      budget_fail=$((budget_fail + 1))
      err "BUDGET_EXEMPT names ${key//|/ }, which no longer exists: update or remove the entry"
    fi
  fi
done
if (( budget_fail == 0 )); then
  pass
  note "ok" "$over items over the budget, all written down in BUDGET_EXEMPT (the list only shrinks)"
fi

# ---------------------------------------------------------------- 8. the version
# ADR 0068: `Cargo.toml` is the one source of the release number. `--version` reads it at compile
# time, every packaging recipe fills `@VERSION@` from it, and a release tag has to agree with it.
echo "8. one version, in one place"
cargo_version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
changelog_version=$(grep -oE '^## \[[0-9]+\.[0-9]+\.[0-9]+\]' CHANGELOG.md | head -1 | tr -d '#[] ')
ru_version=$(grep -oE '^## \[[0-9]+\.[0-9]+\.[0-9]+\]' CHANGELOG.ru.md | head -1 | tr -d '#[] ')
if [[ -z $cargo_version ]]; then
  err "Cargo.toml has no version"
elif [[ $changelog_version != "$cargo_version" ]]; then
  err "Cargo.toml says $cargo_version, the newest CHANGELOG.md heading is '${changelog_version:-none}'"
elif [[ $ru_version != "$cargo_version" ]]; then
  err "Cargo.toml says $cargo_version, the newest CHANGELOG.ru.md heading is '${ru_version:-none}'"
else
  pass
  note "ok" "Cargo.toml, CHANGELOG.md and CHANGELOG.ru.md say $cargo_version"
fi
if [[ -n ${GITHUB_REF:-} && $GITHUB_REF == refs/tags/v* && ${GITHUB_REF#refs/tags/v} != "$cargo_version" ]]; then
  err "the tag ${GITHUB_REF#refs/tags/} disagrees with Cargo.toml ($cargo_version)"
else
  pass
fi
# A packaging file holds `@VERSION@`, never a number of its own (the PKGBUILD is generated from the
# tag by `release-pkgbuild.sh`, so its committed `pkgver` is the one literal that stays).
bad=$(grep -rnE '^(Version|pkgver|CFBundleShortVersionString)[:=][[:space:]]*[0-9]+\.[0-9]+' \
  packaging --include='PKGBUILD' --include='*.plist' --include='*.sh' --include='*.desktop' 2>/dev/null \
  | grep -v 'packaging/arch/PKGBUILD:' || true)
if [[ -n $bad ]]; then
  err "a packaging file holds a literal version:"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
if ! bad=$(grep -rn 'photocat --version' .github/workflows/*.yml 2>/dev/null) || [[ -z $bad ]]; then
  err "no CI job checks that the built binary prints its version"
else
  pass
  note "ok" "the release workflow prints the version of every built binary"
fi

# ---------------------------------------------------------------- 9. build
if [[ ${1:-} == --build ]]; then
  echo "9. cargo check"
  if cargo check --workspace --all-targets --quiet 2>&1 | tail -5; then
    pass
    note "ok" "the build passes"
  else
    err "cargo check does not pass"
  fi
fi

echo
if (( fail == 0 )); then
  echo "RESULT: boundaries are in order ($ok checks)"
  exit 0
fi
echo "RESULT: $fail violations — the task is not closed"
exit 1
