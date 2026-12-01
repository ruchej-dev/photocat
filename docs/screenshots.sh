#!/usr/bin/env bash
# The pictures of docs/SCREENSHOTS.md, taken by the window itself (M39.1).
#
#   docs/screenshots.sh              # take the pictures and refresh the generated block
#   docs/screenshots.sh --shots      # take the pictures only
#   docs/screenshots.sh --text       # the generated block of the document only
#   docs/screenshots.sh --check      # write nothing: do the pictures and the document agree?
#   docs/screenshots.sh --prepare DIR  # index the photos in DIR and run the passes over them
#
# Every picture is drawn by `photocat gui --shots DIR`: the pass walks the documented screens in
# English and in Russian, puts the window into the state a screen needs, waits until the previews
# and the background passes have settled and saves the frame as a JPEG
# (`crates/photocat-ui/src/shots.rs`). No screen grabber, no click automation, no network and no
# LLM: the same commit gives the same picture on any desktop, and the review of a picture is the
# review of the interface.
#
# The demo catalogue, named in docs/SCREENSHOTS.md:
#
#   $PHOTOCAT_DEMO_CACHE   the cache of the demo catalogue, `~/.cache/photocat-demo` by default:
#                          `photocat/photocat.db` with the albums, the tag thresholds and the five
#                          named face groups, plus its `thumbs/` and `faces/`.
#   --prepare DIR          the folder the demo rows are indexed from: stock photos, wherever the
#                          caller keeps them. The script names no archive of its own and reads
#                          nothing but the cache and that folder.
#
# The pass never touches either of them: the database is copied into `$PHOTOCAT_DEMO_CACHE/work`
# and the preview and face folders are hardlinked there (a pass adds files, it does not rewrite
# them), so the shots read and write a working folder and the demo cache stays as it was.
#
# `--prepare DIR` is the way back from an empty demo cache: it indexes DIR and runs the three passes
# over it (CLIP, OCR, faces). The albums and the names of the face groups are the owner's judgement
# and are made by hand — docs/SCREENSHOTS.md § "The demo catalogue" lists the commands and the
# names.

set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/.." && pwd)
doc=$here/SCREENSHOTS.md
shots=$here/screenshots
demo=${PHOTOCAT_DEMO_CACHE:-$HOME/.cache/photocat-demo}
bin=${PHOTOCAT_BIN:-$root/target/debug/photocat}
work=$demo/work
begin='<!-- shots:begin -->'
end='<!-- shots:end -->'

say() { printf '%s\n' "$*"; }
die() { printf '%s\n' "$*" >&2; exit 1; }

# The binary the pass runs: built from this working tree, so the pictures and the code never
# disagree about what the window looks like.
build() {
    [ -x "$bin" ] && return 0
    say "building $bin…"
    (cd "$root" && cargo build)
    [ -x "$bin" ] || die "no binary at $bin (set PHOTOCAT_BIN)"
}

have_demo() {
    [ -f "$demo/photocat/photocat.db" ] || die "no demo catalogue at $demo/photocat/photocat.db
The screenshots are taken on the demo catalogue docs/SCREENSHOTS.md describes; `--prepare` builds
it from $photos, and PHOTOCAT_DEMO_CACHE points the script somewhere else."
}

# A fresh working folder: the database as a real copy (the pass writes the language and the profile
# into it), the previews and the face crops as hardlinks of the demo cache, so a picture costs no
# disk and nothing the pass writes can reach the demo cache itself.
refresh_work() {
    have_demo
    [ -d "$work" ] && rm -rf "$work"
    mkdir -p "$work"
    cp -f "$demo/photocat/photocat.db" "$work/photocat.db"
    for d in thumbs faces; do
        [ -d "$demo/photocat/$d" ] || continue
        cp -al "$demo/photocat/$d" "$work/$d" 2>/dev/null \
            || cp -a "$demo/photocat/$d" "$work/$d"
    done
}

# The files of docs/screenshots: `<lang>/<name>.jpg`, the names of the Rust pass.
pictures() { # pictures <dir> <lang>
    ls "$1/$2" 2>/dev/null | grep '\.jpg$' || true
}

take_shots() {
    build
    refresh_work
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
    PHOTOCAT_CACHE=$work "$bin" gui --db "$work/photocat.db" --shots "$out"
    written=0
    changed=0
    same=0
    for lang in en ru; do
        mkdir -p "$shots/$lang"
        for name in $(pictures "$out" "$lang"); do
            if [ ! -f "$shots/$lang/$name" ]; then
                cp "$out/$lang/$name" "$shots/$lang/$name"
                say "new      $lang/$name"
                written=$((written + 1))
                changed=$((changed + 1))
            elif cmp -s "$out/$lang/$name" "$shots/$lang/$name"; then
                same=$((same + 1))
            else
                cp "$out/$lang/$name" "$shots/$lang/$name"
                say "changed  $lang/$name"
                written=$((written + 1))
                changed=$((changed + 1))
            fi
        done
        # A screen that was renamed or dropped leaves its picture behind: name it, delete nothing.
        for name in $(pictures "$shots" "$lang"); do
            [ -f "$out/$lang/$name" ] || say "stale    $lang/$name — the pass no longer takes it"
        done
    done
    say "pictures: $changed changed, $same unchanged, $written written"
}

# The one line of the document that says what the pictures are: the size comes from the pass
# itself, the numbers from the files on disk.
facts() {
    source=$root/crates/photocat-ui/src/shots.rs
    size_w=$(sed -n 's/.*const SHOT_W: f32 = \([0-9]*\).*/\1/p' "$source")
    size_h=$(sed -n 's/.*const SHOT_H: f32 = \([0-9]*\).*/\1/p' "$source")
    screens=$(pictures "$shots" en | wc -l)
    langs=$(ls "$shots" 2>/dev/null | wc -l)
    bytes=0
    files=0
    for f in "$shots"/*/*.jpg; do
        [ -f "$f" ] || continue
        bytes=$((bytes + $(wc -c <"$f")))
        files=$((files + 1))
    done
    mebibytes=$(awk -v b="$bytes" 'BEGIN { printf "%.1f", b / 1048576 }')
    printf '%s screens in %s languages: %s pictures, %s×%s, %s MiB.\n' \
        "$screens" "$langs" "$files" "${size_w:-1600}" "${size_h:-966}" "$mebibytes"
}

write_text() {
    line=$(facts)
    block="$begin
$line

They are taken by \`photocat gui --shots\` itself — the window draws the screen, waits until
nothing is pending and saves the frame — so a picture is a state of the code and not a moment of a
desktop: \`bash docs/screenshots.sh\` takes them again after a change of the interface, and
\`--check\` proves that this document links every file that exists and no other.
$end"
    body=$(cat "$doc")
    case "$body" in
        *"$begin"*"$end"*)
            printf '%s\n' "$body" | awk -v b="$begin" -v e="$end" -v new="$block" '
                $0 == b { print new; inside = 1; next }
                $0 == e && inside { inside = 0; next }
                !inside { print }
            ' >"$doc.new"
            movethis=1
            ;;
        *)
            movethis=0
            ;;
    esac
    if [ "${movethis:-0}" = 1 ]; then
        mv "$doc.new" "$doc"
        say "text: the block of $doc is refreshed ($line)"
    else
        say "text: no $begin / $end block in $doc — nothing written"
        return 1
    fi
}

# The document and the files: every picture the document links exists, every file is linked, both
# languages carry the same screens, and the generated block is the one the files produce.
check() {
    fail=0
    for lang in en ru; do
        for name in $(pictures "$shots" "$lang"); do
            grep -q "screenshots/$lang/$name" "$doc" "$root/README.md" "$root/README.ru.md" \
                "$root/docs/index.md" "$root/docs/index.ru.md" 2>/dev/null \
                || { say "unlinked $lang/$name — no document shows it"; fail=1; }
        done
    done
    if [ "$(pictures "$shots" en)" != "$(pictures "$shots" ru)" ]; then
        say "the two languages do not carry the same screens:"
        diff <(pictures "$shots" en) <(pictures "$shots" ru) || true
        fail=1
    fi
    # Every link of the documents that points into docs/screenshots has a file behind it.
    missing=$(grep -rho 'screenshots/\(en\|ru\)/[A-Za-z0-9._-]*\.jpg' "$doc" \
        "$root/README.md" "$root/README.ru.md" "$root/docs/index.md" "$root/docs/index.ru.md" \
        2>/dev/null \
        | sort -u | while read -r link; do
            [ -f "$root/docs/$link" ] || printf '%s\n' "$link"
        done)
    [ -z "$missing" ] || { say "broken links in the documents:"; printf '%s\n' "$missing"; fail=1; }
    line=$(facts)
    grep -q "^$line$" "$doc" || {
        say "the generated block of $doc is stale: it should say “$line”"
        fail=1
    }
    if [ "$fail" = 0 ]; then
        screens=$(pictures "$shots" en | wc -l)
        say "check: $screens screens × 2 languages, every file linked, one block"
    fi
    return "$fail"
}

# The way back from an empty demo cache: the folder of the demo photos, the index and the three
# passes. The folder is the caller's — the script knows no archive of its own. The albums and the
# face names are the owner's judgement (docs/SCREENSHOTS.md § "The demo catalogue").
prepare() {
    photos=${1:-}
    [ -n "$photos" ] || die "prepare needs the folder of the demo photos:
    docs/screenshots.sh --prepare DIR"
    [ -d "$photos" ] || die "no such folder: $photos"
    build
    mkdir -p "$demo/photocat"
    cache=$demo/photocat
    say "indexing $photos into $cache…"
    PHOTOCAT_CACHE=$cache "$bin" index "$photos"
    PHOTOCAT_CACHE=$cache "$bin" embed
    PHOTOCAT_CACHE=$cache "$bin" ocr \
        || say "ocr: skipped (tesseract or its language packs are missing)"
    PHOTOCAT_CACHE=$cache "$bin" faces
    say "done. Now name the face groups and build the albums as docs/SCREENSHOTS.md describes,"
    say "then run this script without arguments."
}

case ${1:-} in
    "" | --all) take_shots; write_text ;;
    --shots) take_shots ;;
    --text) write_text ;;
    --check) check ;;
    --prepare) prepare "${2:-}" ;;
    -h | --help) sed -n '2,42p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' ;;
    *) die "unknown argument: $1 (try --help)" ;;
esac
