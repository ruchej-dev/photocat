#!/usr/bin/env bash
# Check the architectural boundaries of photocat.
#   bash check.sh           — grep only, a few seconds
#   bash check.sh --build   — plus cargo check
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

# ---------------------------------------------------------------- 1. layers
declare -A ALLOWED=(
  [derive]="tools"
  [db]="tools i18n"
  [tools]="i18n"
  [i18n]=""
  [index]="derive db tools i18n"
  [dupes]="db derive i18n"
  [organize]="db derive i18n"
  [recycle]="db i18n"
  [storage]="db"
  [verify]="db derive i18n"
  [embed]="derive db tools i18n"
  [eval]="db embed"
  [ocr]="derive db tools i18n"
  [faces]="derive db embed i18n"
  [player]=""
  [ui]="i18n derive db index dupes organize verify embed eval ocr faces player tools recycle storage"
  [main]="i18n derive db index dupes organize verify embed eval ocr faces player ui tools"
  [cli]="i18n derive db index dupes organize verify embed eval ocr faces player tools ui"
)

echo "1. dependencies between modules"
for f in $(find src -name '*.rs' | sort); do
  mod=$(basename "$f" .rs)
  # A folder is one layer: every file under src/cli/ belongs to `cli`, every file under src/db/ to
  # `db`, and every file under src/i18n/ to `i18n` (ADR 0055).
  case "$f" in
    src/ui/*) mod=ui ;;
    src/cli/*) mod=cli ;;
    src/db/*) mod=db ;;
    src/i18n/*) mod=i18n ;;
    src/organize/*) mod=organize ;;
    src/player/*) mod=player ;;
    src/embed/*) mod=embed ;;
    src/faces/*) mod=faces ;;
    src/verify/*) mod=verify ;;
  esac
  [[ -v ALLOWED[$mod] ]] || { err "module $f is not registered in the layer map of check.sh"; continue; }
  refs=$(grep -oE 'crate::[a-z_][a-z0-9_]*' "$f" 2>/dev/null | cut -d: -f3 | sort -u \
    | grep -vx "$mod" | grep -vxE 'flag_str|flag_num|has_flag' || true)
  for r in $refs; do
    if [[ " ${ALLOWED[$mod]} " == *" $r "* ]]; then
      pass
    else
      err "$f uses crate::$r, which the layers forbid"
    fi
  done
done
(( fail == 0 )) && note "ok" "all references stay inside the layers"

# ---------------------------------------------------------------- 2. egui
echo "2. egui only in src/ui/"
bad=$(grep -rlE '\b(egui|eframe)::|use eframe|use egui' src --include='*.rs' 2>/dev/null | grep -v '^src/ui/' || true)
if [[ -n $bad ]]; then
  err "egui found outside src/ui/: $(echo "$bad" | tr '\n' ' ')"
else
  pass
  note "ok" "the core does not know about the interface"
fi

# ---------------------------------------------------------------- 3. archive files
echo "3. no deleting or renaming files"
# The exception is src/storage.rs: it deletes only the contents of <cache>/photocat (the path is checked inside).
bad=$(grep -rnE '\b(fs::remove_file|fs::remove_dir|fs::remove_dir_all|fs::rename|remove_file|remove_dir_all)' src --include='*.rs' 2>/dev/null | grep -v '^src/storage.rs:' || true)
if [[ -n $bad ]]; then
  err "src/ deletes or renames files (ADR 0005):"
  echo "$bad" | sed 's/^/      /'
else
  pass
  note "ok" "the archive is not deleted or renamed; the cache — only storage.rs"
fi

# ---------------------------------------------------------------- 4. network
echo "4. the network only for models"
# One HTTP client, the built-in one (ADR 0047), and only in the downloader: a second client or a
# request anywhere else means some code the owner never consented to talks to the internet.
bad=$(grep -nE '^(reqwest|hyper|curl|isahc|attohttpc)\s*=' Cargo.toml 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "a second HTTP client in Cargo.toml: the weights are fetched by ureq in src/embed/download.rs (ADR 0047): $bad"
else
  pass
fi
bad=$(grep -nE '^ureq\s*=' Cargo.toml >/dev/null 2>&1 || echo "ureq is not in Cargo.toml")
if [[ $bad == "ureq is not in Cargo.toml" ]]; then
  err "the downloader needs an HTTP client (ADR 0047)"
else
  pass
fi
bad=$(grep -rnE 'Command::new\("(curl|ffmpeg|ffprobe|tesseract)"\)' src --include='*.rs' 2>/dev/null \
  | grep -v '^src/tools.rs:' || true)
if [[ -n $bad ]]; then
  err "an external program is started outside src/tools.rs (ADR 0019):"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
# The HTTP client lives in the downloader only.
bad=$(grep -rnE '\bureq::|\bureq\b' src --include='*.rs' 2>/dev/null | grep -v '^src/embed/download.rs:' || true)
if [[ -n $bad ]]; then
  err "ureq is used outside src/embed/download.rs (ADR 0047):"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
# Only GET: a weight file is read, nothing about the owner is sent.
bad=$(grep -nE '\.(post|put|delete|patch)\s*\(' src/embed/download.rs 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "the downloader can send data (ADR 0015):"
  echo "$bad" | sed 's/^/      /'
else
  pass
  note "ok" "the network is only for models, no data is sent"
fi

# ---------------------------------------------------------------- 5. dependencies
echo "5. every dependency is described in docs/DECISIONS.md"
missing=""
while read -r dep; do
  [[ -z $dep || $dep == "photocat" ]] && continue
  grep -qi "\b${dep}\b" docs/DECISIONS.md docs/ARCHITECTURE.md 2>/dev/null || missing+=" $dep"
done < <(sed -n '/^\[dependencies\]/,/^\[/p' Cargo.toml | grep -oE '^[a-z0-9_-]+' | sort -u)
if [[ -n $missing ]]; then
  printf '  WARNING not described: %s\n' "$missing"
else
  pass
  note "ok" "all dependencies are explained"
fi

# ---------------------------------------------------------------- 6. source language
# Identifiers, comments and the source text of the interface are English (AGENTS.md §6). The full
# scan lives in tests/source_language.rs; here it runs without a build, and a Cyrillic letter in a
# declaration is caught even before the test is compiled.
echo "6. the code speaks English"
bad=$(grep -rnP '\b(fn|let|struct|enum|trait|const|static|mod|type)\s+(mut\s+)?[A-Za-z0-9_]*[\x{0400}-\x{04FF}]' src --include='*.rs' 2>/dev/null || true)
if [[ -n $bad ]]; then
  err "a Cyrillic identifier in src/ (AGENTS.md §6):"
  echo "$bad" | sed 's/^/      /'
else
  pass
fi
if cargo test --quiet --test source_language >/tmp/photocat-source-language.txt 2>&1; then
  pass
  note "ok" "identifiers, comments, strings and test messages are English"
else
  err "tests/source_language.rs does not pass:"
  tail -12 /tmp/photocat-source-language.txt | sed 's/^/      /'
fi

# ---------------------------------------------------------------- 7. module budget
# ADR 0055: production code ≤ 700 lines per file, an `impl` block ≤ 800, a function ≤ 200; a module
# owns one screen or one pass. The list below holds today's offenders with the line count they had
# when they were written down. It only shrinks: an item that grew past its number fails the check,
# and so does an entry whose item is now under the budget (remove the entry instead of keeping it).
BUDGET_EXEMPT=(
  # +3 each on 2026-11-29: the M10 fix that creates the cache folder before writing the report.
  # M27.6 step 1 moved the theme, the icons, the buttons, the widgets, the text helpers, the image
  # helpers and the frame metrics out of app.rs: 18 384 → 16 397 production lines. Step 2 moved the
  # shell (top strip, left panel, ribbon, status line, selection bar) into `ui/shell/`: → 13 969.
  # Step 3 moved the grid and the cells into `ui/screens/`: → 12 762. Step 4a moved the inspector
  # and the file card into `ui/screens/`: → 12 007; the card's content was split into the preview,
  # the identity, the albums and the text, so the 656-line function is gone from the list. Step 4b
  # moved the viewer into five files: → 10 159; `viewer_modal` was split into the header, the
  # tools, the body, the playback bar and the apply pass, so the 855-line function is gone too.
  # Step 5a moved the "Integrity" screen into `ui/screens/integrity.rs` and `integrity_report.rs`:
  # → 9 453; the 305-line `integrity_panel` is split into the fields, the reminder and the result.
  # Step 5b moved the "Trash" screen into `ui/screens/trash.rs`: → 9 332. Step 5c moved
  # "Duplicates & series" into `ui/screens/dupes.rs`: → 9 145. Step 5d moved "People" into
  # `ui/screens/faces.rs` and `ui/screens/people.rs`: → 8 469; the 305-line `draw` is gone.
  # Step 5e moved "Albums" into `ui/screens/albums.rs` and `album_tree.rs`: → 7 848. Step 5f moved
  # "Calendar" into `ui/screens/calendar.rs` and `calendar_layers.rs`: → 6 852. Step 6a moved the
  # album dialogs into `ui/screens/album_dialogs.rs`: → 6 462. Step 6b moved the settings dialog,
  # its seven panes, the storage confirmations and the limited-feature dialog into
  # `ui/screens/settings/`: → 4 644, and the 236-line `settings_model` and the 202-line
  # `settings_tag_dictionary` were split into the parts they drew, so both left the list. Step 6c
  # moved the folder list with the picker into `ui/screens/folders.rs`: → 4 096; the 374-line
  # `roots_modal` is the rows, the footer and the presses applied, so it left the list too.
  # Step 6d moved the pass pumps into `ui/actions/pump.rs` and the chrome of the frame into
  # `ui/window.rs`: → 3 581; `impl eframe::App for App` fell to 771, under the 800 budget, so it
  # left the list, and only the 769-line `ui` was left of the frame. Step 6e moved the content of
  # the frame into `ui/content/` (`mod.rs`: the state, the title and the per-view bodies;
  # `press.rs`: the presses applied after the borrows): → 2 816, and `impl eframe::App` is a
  # 16-line router, so the `ui` function left the list too. Step 6f moved the helpers of
  # `impl App` — the rows and the filters, the albums, the selection, the passes, the faces and
  # `new` — into `ui/actions/` (`library`, `albums`, `selection`, `passes`, `face_actions`,
  # `init`): `app.rs` is → 1 003 and has no `impl App` at all, so that entry left the list; the
  # 282-line `reload` moved with the rows to `ui/actions/library.rs` and keeps its number. Step 6g
  # moved the vocabulary of a window (the views, the filters, the scope, the reply types and the
  # dialog payloads) into `ui/model.rs`, the month heading into `ui/screens/month_heading.rs` and
  # the `WordButton` widget implementation into `ui/buttons.rs`; `app.rs` is → 492 and under the
  # budget, so the last `app.rs` entry left the list.
  "src/ui/icon.rs|fn|paint_icon|475"
  "src/ui/actions/library.rs|fn|reload|282"
  "src/derive.rs|file|-|776"
  "src/organize/export.rs|file|-|987"
)
echo "7. the module budget: ≤ 700 lines per file, ≤ 800 per impl, ≤ 200 per fn"
declare -A budget_lines=() budget_ceiling=() budget_seen=()
while IFS=$'\t' read -r path kind name lines; do
  key="$path|$kind|$name"
  (( ${budget_lines[$key]:-0} > lines )) || budget_lines[$key]=$lines
done < <(find src -name '*.rs' | sort | while IFS= read -r f; do awk -v file="$f" -f "$HERE/budget.awk" "$f"; done)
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

# ---------------------------------------------------------------- 8. build
if [[ ${1:-} == --build ]]; then
  echo "8. cargo check"
  if cargo check --all-targets --quiet 2>&1 | tail -5; then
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
