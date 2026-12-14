# photocat architecture

## Layers

```
L3  photocat (the binary), photocat-cli, photocat-ui
L2  photocat-engine (index, dupes, organize, verify)
    photocat-ml (embed, faces, ocr, eval)      photocat-player
L1  photocat-data (db, storage, recycle)
L0  photocat-core (i18n, path, derive, tools, flags, sysinfo)
```

The crates are the layer map (ADR 0055): `photocat-data` cannot name `photocat-ui`, because the
crate is not a dependency of it — the compiler refuses the `use`. Inside a crate the same rule
holds by module, and `check.sh` keeps the rest that a compiler cannot state (the crate graph through
`cargo tree`, the heavy dependency trees, the archive rules, the one HTTP client, the language and
the budget).

| Crate | Module | Knows about | Must not know about |
|---|---|---|---|
| `photocat-core` | `i18n` | `std` only; `Lang`, the "English source → Russian" tables (one per screen area), `t(lang, …)`, `fill(lang, template, values)`, `count(lang, n, noun)` | DB, UI, decoding |
| `photocat-core` | `derive` | files, `image`, `image_hasher`, `kamadak-exif`, `sha2`, `tools` | DB, UI, parallelism |
| `photocat-core` | `tools` | `std::process`, `PATH`, `anyhow` | DB, UI, decoding |
| `photocat-core` | `flags` | `std` only; `--name value`, `--name=value`, a number, a switch | DB, UI, decoding |
| `photocat-core` | `path` | `std` only; the one spelling of a path (M36.1): `strip_verbatim` (`\\?\C:\a` → `C:\a`, `\\?\UNC\srv\share` → `\\srv\share`), `display`, `under(path, root)` — a component-wise prefix that ignores the verbatim form and the case of a Windows path | DB, UI, decoding |
| `photocat-core` | `sysinfo` | `std` only; `MachineFacts { cores, ram_total, ram_available }` and `read()`, and the `Budget { threads, mem_limit }` a pass spends with `acquire(bytes) -> Guard` (M30.2, ADR 0058); `/proc/meminfo` (with the cgroup v2 `memory.max` ceiling), `GlobalMemoryStatusEx`, `hw.memsize` + `host_statistics64` behind one `#[cfg(unix)]`/`#[cfg(windows)]` pair (ADR 0057) | DB, UI, decoding |
| `photocat-data` | `db` | `rusqlite`, `anyhow`, `tools` (the settings type), `i18n` (the language type) | decoding, egui |
| `photocat-data` | `storage` | `db` for the DB paths, `walkdir`; removes only `<cache>/photocat/` | archive, egui |
| `photocat-data` | `recycle` | `db`, `i18n`, the `trash` crate; moves to the OS trash after confirmation | previews, egui |
| `photocat-engine` | `index` / `dupes` / `organize` / `verify` | core, data + `rayon`, `walkdir` | egui |
| `photocat-ml` | `embed` | core, data + `ort`, `tokenizers`, `serde_json` | egui, SQL strings |
| `photocat-ml` | `check` | core, data; the sha256 of every downloaded weight set for the settings (M35.2) | egui, SQL strings |
| `photocat-ml` | `eval` | core, data + `image`; the labelled sample, CSV and contact sheets | egui, onnx, the network |
| `photocat-ml` | `ocr` | core, data + `rayon`; the `tesseract` process | egui, SQL strings |
| `photocat-ml` | `faces` | core, data + `ort`, `rayon`, `image`; ONNX SCRFD and ArcFace | egui, SQL strings |
| `photocat-player` | `player` | `rff-format-*`/`rff-codec-*` (MP4/MOV, Matroska, AVI and TS demux; H.264/HEVC/MJPEG/PCM/AAC decode), `cpal` (sound), `rayon` (frame conversion) | DB, egui, `tools` (the external ffplay is `main`'s business) |
| `photocat-ui` | `ui/**` | every crate below + `eframe`/`egui` | direct SQL strings, decoding on the UI thread |
| `photocat-cli` | `cli/**` | every crate below, no `egui` | direct SQL strings, decoding on the UI thread |
| `photocat` | `main.rs` | all; the dispatch `match` only | — |

Language (M21) is a layer like everything else: `i18n` is allowed only to those who talk to the
owner — L1 `db`, L0 `tools` and the L2 modules that print reports (`index`, `dupes`, `organize`,
`verify`, `embed`, `ocr`, `faces`, `recycle`), plus L3 `ui`/`cli`/`main`. The language is passed
explicitly: as a `lang` argument or as a `lang` field in a report struct; there is no global
language variable.

The archive rule is checked by `check.sh`: it forbids `fs::remove_*` and `fs::rename` in `crates/`.
The language rule is checked by `crates/photocat/tests/source_language.rs`: no Cyrillic identifier
anywhere, no Russian comment or production string in a converted module, and since M23.5 no Russian
message inside `#[cfg(test)]` — the guard parses the assertion, `panic!`, `bail!`, `anyhow!`,
`.expect("…")` and `#[ignore = "…"]` positions with a small tokenizer and leaves the arguments a
test compares alone, because those are the Russian labels the window must show. There is one
exception — `crates/photocat-data/src/storage.rs`: it removes only inside `<cache>/photocat/` after
checking the canonical path; it does not touch the archive or the models.

## Modules and crates

Before M27 the program was one crate: `src/` (now `crates/`) was 52 104 lines in 17 files, and `app.rs` alone was
28 895 — 18 381 of production and 10 514 of tests. A reader looking for the duplicates screen
scrolled the whole file, and the layer map above was a `grep` in `check.sh` rather than something
the compiler knows. M27 walked to the target of ADR 0055 in two moves — modules first (M27.2–M27.6),
crates second (M27.7) — and every step kept the behaviour and the tests identical.

**The crates (M27.7, done 2026-11-30; the M27.8 splits included, re-measured 2026-11-30 with
M31.1).** `Cargo.toml` is a virtual manifest; the code lives in `crates/`. Eight crates,
`crates/*/src` is 61 562 lines in 194 files:

| Crate | Holds | Lines | May depend on |
|---|---|---|---|
| `photocat-core` | `derive`, `tools`, `i18n`, `flags`, `sysinfo`, `update`, `version`, `open` | 5 760 | nothing of ours |
| `photocat-data` | `db`, `storage`, `recycle` | 5 826 | core |
| `photocat-engine` | `index`, `dupes`, `organize`, `verify` | 5 495 | core, data |
| `photocat-ml` | `embed`, `faces`, `ocr`, `eval` | 5 652 | core, data (`ort`, `tokenizers` live here alone) |
| `photocat-player` | `player` | 2 455 | core (the `rff-*` decoders and `cpal` live here alone) |
| `photocat-ui` | `ui/**` | 34 079 | every crate below, `egui`/`eframe` |
| `photocat-cli` | `cli/**` | 2 295 | every crate below, no `egui` |
| `photocat` | `main.rs` | 70 | all |

Two modules moved from the table ADR 0055 proposed, for the reason their imports name:
`eval` belongs to `photocat-ml` (it reads the CLIP tags and the `embed` dictionary), and
`recycle` belongs to `photocat-data` (it needs `db`, `i18n` and the `trash` crate, nothing above).
The flag reader moved to `photocat-core` (`flags`): the commands of `dupes`, `organize` and `verify`
live in their L2 module and parse their own arguments, and asking the CLI crate for `--out` would be
an upward edge. The public surface is re-exported module by module, so not one function or test body
changed; the only edits are the `use` paths, the `include_str!`/`include_bytes!` paths and
`index::Existing`/`can_skip`, which the frame test reads and which are `pub` now.

**The module tree today.**

```
crates/
  photocat/src/main.rs   the dispatch match and nothing else
  photocat-cli/src/      lib.rs declares one module per subcommand, flags re-exported from core
  photocat-core/src/     derive/ (hash.rs, exif.rs, preview.rs, video.rs, text.rs, vision.rs),
                         tools.rs, flags.rs, sysinfo.rs (the machine's cores and RAM and the
                         pass budget, ADR 0057/0058), version.rs (the one number, ADR 0068),
                         update.rs (the release check, ADR 0067), open.rs (a link to the browser),
                         i18n/ (lang.rs, table.rs, terms/ with one file per area), lib.rs
  photocat-data/src/     db/ (schema.rs with the CREATE/ALTER, SCHEMA_VERSION, init and open,
                         settings/ (mod.rs — the struct, load, save; enums.rs — the small settings
                         enums), files.rs, albums.rs, tags.rs, faces.rs, progress.rs,
                         run_mark.rs, runs.rs, human.rs, space.rs (the file's size, its page
                         layout and the compaction), tables.rs (`stats --tables`)),
                         storage.rs, recycle.rs
  photocat-engine/src/   index.rs, dupes.rs, organize/ (plan.rs, apply.rs, export/ with plan.rs,
                         names.rs, apply.rs, cache.rs, cli.rs), verify/ (compare.rs, manifest.rs)
  photocat-ml/src/       embed/ (model.rs, session.rs, download.rs, tags.rs, stats.rs, search.rs, kmeans.rs),
                         faces/ (detect.rs, align.rs, embed.rs, clusters.rs, matches.rs),
                         check.rs (one sha256 pass over every downloaded weight set, M35.2),
                         ocr.rs, eval.rs
  photocat-player/src/   player/ (demux.rs, decode.rs, audio.rs, present.rs)
  photocat-ui/src/       lib.rs declares the modules; theme.rs, text.rs, icon/ (brush.rs, shell.rs,
                         views.rs, files.rs, player.rs), buttons.rs, image.rs, widgets.rs,
                         frame.rs, model.rs and model_help.rs (the help topics, the tour steps and their
                         anchors, M41), app.rs (the struct `App`, `run` and the router) and
                         tests/ (the frame harness in `mod.rs` and one file per screen)
                         shell/    top_strip, left_panel, ribbon, status_bar, selection, catalog,
                                   chips, years, tags, faces_block, model_block
                         screens/  grid, cards, album_cards; inspector, card_tags; viewer,
                                   viewer_media, viewer_parts, viewer_frame, viewer_face_panel;
                                   dupes, faces, people, albums, album_tree, calendar,
                                   calendar_layers, trash, integrity, integrity_report;
                                   album_dialogs, settings/ (mod, general, model, tags, storage,
                                   programs), update, about (the “What's new” and “About” cards,
                                   M34.4/M34.8), help (the help card, M41), tour (the eleven
                                   steps and the overlay, M41), reports, folders, month_heading
                         actions/  mod.rs, pump.rs — the prologue of a frame and the fourteen pumps
                                   of the background passes — and the rest of `impl App`:
                                   library.rs, albums.rs, selection.rs, passes.rs,
                                   face_actions.rs, update.rs, init.rs
                         window.rs  the chrome of the frame
                         content/   mod.rs (the taken rows, the title and the per-view bodies) and
                                   press.rs (the presses applied after the borrows)
                         shots.rs   the screenshot pass of the documentation (`gui --shots`, M39.1):
                                   one setup per screen, the settle rule and the JPEG of a frame
  photocat/tests/        source_language.rs — the English rule over `crates/*/src`;
                         update.rs — the release check against fixtures, no network (M34.7)
```

**The module budget.** Production code holds at most **700 lines per file**, an **`impl` block 800**,
a **function 200**; a module owns one screen or one pass, never two unrelated things. `check.sh`
measures every file under `crates/*/src` with `scripts/budget.awk` (comments and string literals are
stripped before the braces are counted; the `#[cfg(test)] mod tests` block and every file under a
`tests/` folder, `ui/tests/` included, are test code and count nothing) and keeps today's offenders
in `BUDGET_EXEMPT` with the line count they had when they were written down. The list only shrinks:
an item that grows past its number fails the check, and so does an entry that is now under the budget
— the `PENDING` mechanism `crates/photocat/tests/source_language.rs` uses. The rule is part of
`AGENTS.md` §3. M27.8 split the last four offenders: `paint_icon` became `icon/` (a `Brush` with
the primitives and four geometry groups), `library::reload` became `load_index` + `apply_loaded`,
`derive.rs` became `derive/` by subject and `organize/export.rs` became `export/` by step. Since
then `BUDGET_EXEMPT` is empty; an entry may be added only with the owner's agreement.

**How it got there.** The measurements below are the record of each step of M27, from the 28 895-line
`app.rs` of 2026-11-27 to the empty `BUDGET_EXEMPT` of M27.8.

**Where M27.1 starts (measured 2026-11-28).** Production lines are those before the test module; an
item is measured from its first line to its closing brace.

| File (before M27) | Its crate home today | Production | Tests | Biggest item |
|---|---|---|---|---|
| `app.rs` | `crates/photocat-ui/src/app.rs` | 18 381 | 10 514 | `impl App` 9 061; `impl eframe::App for App` 2 935 with `ui()` 2 933; `viewer_modal` 855; `file_card_content` 656 |
| `db.rs` | `crates/photocat-data/src/db/` | 3 243 | 1 510 | `init` 271 |
| `i18n.rs` | `crates/photocat-core/src/i18n/` | 2 352 | 242 | the table itself |
| `embed.rs` | `crates/photocat-ml/src/embed/` | 1 928 | 458 | `impl Model` 257 |
| `main.rs` | `crates/photocat/src/main.rs` | 1 847 | 332 | `main()` 1 177; `albums_cli` 294 |
| `player.rs` | `crates/photocat-player/src/player/` | 1 594 | 214 | `present_loop` 173 |
| `organize.rs` | `crates/photocat-engine/src/organize/` | 1 484 | 521 | `cli` 141 |
| `faces.rs` | `crates/photocat-ml/src/faces/` | 1 249 | 364 | `run` 175 |
| `verify.rs` | `crates/photocat-engine/src/verify/` | 1 104 | 324 | `verify_report` 109 |
| `derive.rs` | `crates/photocat-core/src/derive/` | 776 | 167 | `exif_meta` 49 |
| the other seven | `crates/photocat-ml/src/eval.rs`, `crates/photocat-core/src/tools.rs`, `crates/photocat-engine/src/dupes.rs`, `crates/photocat-ml/src/ocr.rs`, `crates/photocat-engine/src/index.rs`, `crates/photocat-data/src/storage.rs`, `crates/photocat-data/src/recycle.rs` | ≤ 572 each | | the biggest is `eval.rs` at 572 |

Twenty-five items are over the budget on this date and are written into `BUDGET_EXEMPT`: ten files,
two `impl` blocks and thirteen functions. All but `derive.rs` (776 lines, now
`crates/photocat-core/src/derive/`) belong to a move that M27.2–M27.6 already plans; `derive.rs`
needed a split of its own. The list is empty since M27.8.

**After M27.2 (2026-11-28).** `crates/photocat/src/main.rs` is **85 lines**: the flag parser's home, the dispatch
`match` and nothing else. The subcommands live in `crates/photocat-cli/src/` — one file per command, `report.rs` for
the shared progress line, spinner and short version — and the biggest of them is `albums.rs` at 376
lines with every function under 200. `check.sh` walks every crate's `src/` recursively and treats the whole
folder as the `cli` layer, so the files under it are held to the same rule. `BUDGET_EXEMPT` is down
to 22 items: the nine files still to move, two `impl` blocks and eleven functions.

**After M27.3 (2026-11-28).** `crates/photocat-data/src/db/` is a folder of eight subject files. `schema.rs` is the only
place the DDL, `SCHEMA_VERSION`, `open` and `init` live; `settings/` (split by the budget in
M33.1: `mod.rs` at 500 lines and `enums.rs` at 260), `files.rs`, `albums.rs`,
`tags.rs`, `faces.rs`, `progress.rs`, `run_mark.rs` (the mark of a running index, M29.6) and
`human.rs` hold the queries of their table; `mod.rs` holds the module list and the re-exports only. `init` was 271 lines and is now `create_tables` (183) plus
`migrate` (85), so the function left `BUDGET_EXEMPT`; the biggest file of the folder at that
moment was `settings.rs` at 659 lines (split in M33.1 into `settings/{mod,enums}.rs`).
The `sqlite3 .schema` dump of a fresh DB and of a copy of the real 2 230-file DB is identical before
and after, and the real DB keeps its sha256, mtime, size and `user_version = 10` when `db::open`
runs. `BUDGET_EXEMPT` is down to 20 items: the eight files still to move, two `impl` blocks and ten
functions.

**After M27.4 (2026-11-28).** The 2 352-line `i18n.rs` is now `crates/photocat-core/src/i18n/`, a folder: `lang.rs` keeps the mechanism (`Lang`,
`t`, `fill`, `count`, the month, weekday and plural words), `table.rs` the ordered list of the ten
area tables, and `terms/` one file per screen area — `shell`, `grid`, `inspector`, `dupes`, `faces`,
`albums`, `calendar`, `settings`, `reports`, `dialogs`. `pairs()` flattens the areas once, so `t()`
still does one lookup; the 1 966 lines of the table are byte-identical after the move (1 201
pairs), and the headless frame tests of the viewer, the card and the settings dialog pass unchanged.
The biggest file is `terms/reports.rs` at 603 lines. `check.sh` treats every file under `crates/photocat-core/src/i18n/`
as the `i18n` layer; `BUDGET_EXEMPT` is down to 19 items: the seven files still to move, two `impl`
blocks and ten functions.

**After M27.5, partly (2026-11-28).** `organize.rs` is now `crates/photocat-engine/src/organize/` — `plan.rs` (312 lines),
`apply.rs` (53), `export.rs` (987), `mod.rs` (167) — `verify.rs` is now `crates/photocat-engine/src/verify/` — `compare.rs`
(451), `manifest.rs` (550), `mod.rs` (130) — and `player.rs` is now `crates/photocat-player/src/player/` — `demux.rs` (131),
`decode.rs` (409), `audio.rs` (386), `present.rs` (293), `mod.rs` (418) — `embed.rs` is now `crates/photocat-ml/src/embed/` — `model.rs` (697), `download.rs` (333), `tags.rs` (676), `search.rs` (72), `kmeans.rs`
(187), `mod.rs` (23) — and `faces.rs` is now `crates/photocat-ml/src/faces/` — `detect.rs` (134), `align.rs` (87),
`embed.rs` (168), `clusters.rs` (479), `matches.rs` (296), `mod.rs` (145). The public surface did
not change: `organize::cli`, `organize::export_cli`, `verify::cli`, `verify::manifest_cli`,
`player::Player`, `player::cli` and every `embed::` and `faces::` name are re-exports, and no call
site was rewritten. The dry-run plan of the real 2 230-file DB, the reports of a three-file
comparison, `play --decode-only` on `VID_20230107_203018.mp4` (369 frames, 47.3 fps before / 47.6
after, RGBA 2.1 / 2.0 ms per frame), a `--retag` of the real 2 233-file DB (31 262 tag rows
byte-identical), the `search` and `clusters` reports and a face `--recluster` of the same DB (2 498
faces, 637 groups, the same partition and the same match scores; only the numeric cluster IDs are
assigned afresh) stay the same. `check.sh` maps the folders to their layers; `BUDGET_EXEMPT` is
down to 15 items: the two files still to move (`app.rs`, `derive.rs`), two `impl` blocks, ten
functions and `organize/export.rs` (987). M27.5 is closed; `app.rs` is next (M27.6).

**After M27.6, step 1 (2026-11-29).** The single `app.rs` moved into the UI crate (`crates/photocat-ui/src/app.rs`), and the first of the six
moves took out everything a screen composes from: `theme.rs` (300 lines) holds the palette, the
radii, the scroll profile and `apply_theme`; `text.rs` (67) the mono numbers, the caps headings and
the width measuring; `icon.rs` (694) the drawn `Icon` enum, `paint_icon` (475), the play overlay and
the round tile targets; `buttons.rs` (179) `WordButton` and the icon buttons; `image.rs` (116) the
texture cache lookup and the fitted/filling preview; `widgets.rs` (608) the chips, rows, blocks and
dialog frame; `frame.rs` (211) the layout metrics, `PickClick` and `Cells`. `app.rs` is **16 397**
production lines, from 18 384, and 26 950 in total, from 28 644. The plan named five files; the move
adds `buttons.rs` and `image.rs`, because the icons, the buttons and the preview code did not fit
one 700-line file without a new budget exemption. `check.sh` maps `crates/photocat-ui/src/` to the `ui` layer and
the egui rule now names the folder instead of `app.rs`; `BUDGET_EXEMPT` stays at 15 — `paint_icon`
moved with its 475 lines to `icon.rs`, and the `app.rs` ceiling fell to 16 397. The window is
identical: the frame tests pass without edits, `cargo test` 367 + 3, clippy clean, `check.sh` 129 /
0, `rust-analyzer diagnostics` 0 errors. Step 1 of six; the shell is next.

**After M27.6, step 2 (2026-11-29).** The shell of the window is `crates/photocat-ui/src/shell/`: `top_strip.rs`
(490 lines) holds the mark and the search well, the "Tiles" pill, the pass rows and the verify
banner; `catalog.rs` (435) the catalog pill, its menu, the scope and the storage actions;
`left_panel.rs` (280) the map of the application; `ribbon.rs` (277) the measured title/controls row
and, turned from two inline blocks of `App::ui` into functions, the ribbon and the selection bar;
`chips.rs` (258) `Chips`, `FilterClear` and the drawn chips; `tags.rs` (230) the tag cloud and its
threshold; `faces_block.rs` (200) the group list of the People screen; `selection.rs` (123) the
floating bar; `model_block.rs` (111), `years.rs` (106) and `status_bar.rs` (104) the smaller blocks.
`app.rs` is **13 969** production lines, from 16 397, and 24 522 in total, from 26 950; the tree
grew by 200 lines, the module headers and the two new entry points. Visibility did the work no call
site had to do: the moved methods and free helpers are `pub(crate)`, `App` and its fields are
`pub(super)`, and `app.rs` re-imports what it still calls. The window is identical — the frame tests
pass without edits and the 192 `#[test]` functions are untouched. `cargo test` 367 + 3, clippy
clean, `check.sh` 152 / 0, `rust-analyzer diagnostics` 0 errors. Step 2 of six; the grid and the
cards were next.

**After M27.6, step 3 (2026-11-29).** The grid and the cells are `crates/photocat-ui/src/screens/`: `grid.rs` (282
lines) holds `draw_files` and the three cell views — `draw_tiles`, `draw_flow` and `draw_list` —
with `frame_aspect`, `row_fit`, the three list metrics and `caption_date`; `cards.rs` (556) the file
tile `draw_cell` with `caption_name`, and the face tile `FaceCells`, `FaceTile` and `draw_face_cell`;
`album_cards.rs` (432) the album card and its list row with the cover mosaic (`cover_cells`,
`paint_cover_mosaic`, `cover_badge`), `album_card_size`, `album_row_height`, `album_covers`,
`draw_album_cards`, `album_cards_of`, `album_sort_label` and `album_date`. Three files, not the
plan's two: the three subjects came to ~1 250 lines, so `cards` split by subject and every file
stayed under the 700-line budget — the same reason step 1 added `buttons.rs` and `image.rs`.
`app.rs` is **12 762** production lines, from 13 969, and 23 315 in total, from 24 522; the tree
grew by 69 lines, the module headers and the imports. `caption_name` is re-exported from `app.rs`,
so `ui/shell/catalog.rs` did not change; the moved helpers are `pub(crate)` and `app.rs` re-imports
what it still calls, so no call site or test body changed. The window is identical — the frame tests
pass without edits and the 192 `#[test]` functions are untouched. `cargo test` 367 + 3, clippy
clean, `check.sh` 158 / 0, `rust-analyzer diagnostics` 0 errors. Step 3 of six; the inspector and
the viewer are next.

**After M27.6, step 4a (2026-11-29).** The inspector is `crates/photocat-ui/src/screens/inspector.rs` (551 lines):
`details_panel` (45) with the 44 px band and the "×", `file_card` (5), `file_card_content` (33) as
the one entry, `card_preview` (85: the 4:3 well, the fitted snapshot and the corner badge),
`card_identity` (162: the name and the size, the path, the actions, the shooting parameters and the
checksum), `card_albums` (68) and `card_text` (72) with the OCR block and `highlight_job` (40). The
tag blocks are `crates/photocat-ui/src/screens/card_tags.rs` (278): `card_ai_tags` (155) with the confidence, the
chips and the hidden ones, and `card_own_tags` (103) with the framed field. The 656-line
`file_card_content` is five functions now, each under the 200-line budget, so its `BUDGET_EXEMPT`
entry is gone and the list falls 15 → 14; `date_source` and `LOCATION_HINT` are `pub(super)` and
`details_panel`, `open_viewer`, `album_pick_open`, `refresh_albums` and `start_ocr` are
`pub(crate)`, so no call site or test body changed. `app.rs` is **12 007** production lines, from
12 762, and 22 560 in total, from 23 315. The window is identical — the frame tests pass without
edits and the 192 `#[test]` functions are untouched. `cargo test` 367 + 3, clippy clean, `check.sh`
163 / 0, `rust-analyzer diagnostics` 0 errors. Step 4a of step 4; the viewer is next.

**After M27.6, step 4b (2026-11-29).** The viewer is five files in `crates/photocat-ui/src/screens/`: `viewer.rs`
(606) holds the list for paging (`viewer_ids`), `open_viewer`, `viewer_step`, `viewer_goto`,
`face_focus_for`, `set_series`, `viewer_series`, the orchestrator `viewer_modal` (158),
`viewer_advance` (37) and `viewer_apply` (115), with the four per-frame records `ViewerActions`,
`ViewerView`, `ViewerMedia` and `ViewerCtx`; `viewer_media.rs` (397) the photo queue
(`request_photo`, `pump_photo`, `request_around`, `prefetch_photo`, `trim_photo_cache`,
`poll_photo`), the player (`start_video_playback`, `stop_video`, `poll_video`) and `viewer_load`
(101: the frame, the stale frame, the thumbnail, the player frame and the faces);
`viewer_parts.rs` (533) the chrome and the bars — `viewer_header` (45), `viewer_tools` (106),
`viewer_body` (110), `viewer_playback_bar` (152) and `viewer_video_error_card` (91);
`viewer_frame.rs` (367) the drawing — `draw_viewer_image` (109), `one_to_one_zoom`,
`rotated_size`, `paint_frame`, `rotate_rect`, `paint_face_chips` (75), `draw_series_strip` (86)
and `clamp_pan`; `viewer_face_panel.rs` (180) the face panel (160). The 855-line `viewer_modal` is
gone: the header, the tools, the body and the playback bar are functions, each under the 200-line
budget, and its `BUDGET_EXEMPT` entry is gone too — the list falls 14 → 13. `app.rs` is **10 159**
production lines, from 12 007, and 20 712 in total, from 22 560. `Viewer`, `ViewerTextures`,
`ViewerFrame`, `FaceFocus`, `StripItem` and `VideoError` are `pub(crate)` and the moved methods
`pub(crate)`, so no call site or test body changed; `Viewer` gained `Clone`, so the apply pass
writes the viewer back without a move. The window is identical — the frame tests pass without
edits and the 192 `#[test]` functions are untouched. `cargo test` 367 + 3, clippy clean, `check.sh`
175 / 0, `rust-analyzer diagnostics` 0 errors. Step 4 of six is closed; the screens (step 5) are
next.

**After M27.6, step 6i (2026-11-30).** The test module left `ui/app/` for `ui/tests/`, one file per
screen: `mod.rs` (1 820 lines) is the harness — `window_frame`, `window_layout`, `dialog_parts`,
`strict_overlap`, the shape collectors, the event builders and the builders of rows, albums,
settings and calendars — and next to it `shell.rs` (1 262), `grid.rs` (1 035), `albums.rs` (954),
`faces.rs` (753), `inspector.rs` (669), `viewer.rs` (594), `calendar.rs` (592), `settings.rs` (550),
`integrity.rs` (474), `folders.rs` (467), `library.rs` (428), `layout.rs` (357), `dialogs.rs` (311),
`dupes.rs` (282), `icons.rs` (261), `theme.rs` (216) and `trash.rs` (101). `app.rs` lost the test
module and is **456** lines; every test path became `ui::tests::<screen>::*`, all 192 `#[test]`
functions and 9 `#[ignore]` measurements are unchanged, and the only edits inside a test body were
three `super::faces` names, now `super::face_pass` because the harness imports `crate::faces` as
`face_pass` — `mod faces` is the screen's test file. The `include_str!` paths stayed valid: the
folder is at the same depth as `ui/app/` was. `budget.awk` and
`tests/source_language.rs` now treat a file under a `tests/` folder like `tests.rs`: test code from
the first line, outside the production budget and free to compare Russian data. The window is
identical: `cargo test` 367 + 3, clippy clean, `check.sh` 261 / 0, `rust-analyzer diagnostics` 0
errors. M27.6 is closed.

## Indexing flow

```
walkdir → Vec<PathBuf> → photos, videos ──► phase 1: photos (rayon, jobs threads)
                                            phase 2: videos (rayon, jobs threads)
   per file: metadata → [photo: one read → head → budget → sha256 + decode → dHash + preview 320 + exif]
                            [video: sha256, ffmpeg cover] → date
        → db::FileRow ──mpsc──► writer thread: one transaction per batch
   between the phases: the writer commits what it holds and answers (`Msg::Flush`)
```

- **The medium is measured, and the readers follow it (M32.3, ADR 0062).** Before the pool is built,
  `core::media::probe` reads up to 16 MiB of the folder (eight files at most, two seconds at most,
  reading only) and answers bytes a second; the class it gives (`Fast` ≥ 500 MB/s, `Medium` 100–500,
  `Slow` < 100) decides the readers: all of the budget's threads, a quarter (at least two), or two.
  The reading is stored per folder in `settings["media:<root>"]` for a week, so a slow share is not
  paid for on every run; it is printed by the report line, the `runs` row's `media` and `doctor`.
  Nothing is asked from the operating system, so one code path serves every platform.
- **The preview, the dHash and the sharpness come from a scaled decode (M32.5, ADR 0061).** On
  Linux a JPEG is decoded at the DCT scale that still covers the preview (`derive::fast_frame_bytes`,
  one `dct_factor` shared with the viewer), and the frame it gives is what the preview, the dHash and
  the sharpness are computed from; the row still reports the original's pixels. Other formats and
  other systems keep the full decode. The hashes differ by algorithm and by system, so
  `settings.hash_algo` names what wrote the catalogue and a mismatch re-reads every file once, with
  one line in the report. Measured on the corpus: photos **45.3–46.6 s → 5.3–5.5 s**, `index`
  **52.6 → 12.7 s**; the duplicate scan gives 99 groups / 231 files against 101 / 234.
- **A slow run says why (M40.1).** The report line names the phases; `index --diag` names the
  cause. `index::diag` keeps what only a per-file clock can tell: the readers against the budget and
  who chose them, the medium streamed and scattered (`media::probe_random` reads a 64 KiB chunk from
  the middle of up to twelve files, ≤ 4 MiB and ≤ 2 s, reads only), the seconds inside `ffprobe`,
  inside the cover `ffmpeg` and inside reading the cover back, the files per container (`ffprobe`'s
  `format_name`, one class per file) with their cost, the ten slowest files and the failures with
  their text — which used to go to stderr and be lost. It is opt-in and costs one clock read a file;
  the block goes into the run row's `detail`, so the Reports screen and its text/CSV copy carry it.
  `index --readers N` (or `PHOTOCAT_READERS`) overrides the number the medium gives, and the block
  says it was forced: that is the A/B a machine one does not sit at needs. Bounds: ten slowest,
  twenty failures; no per-file log, no telemetry.
- **Photos first, videos second (M32.2).** The walk is split into two phases by `derive::kind_of`,
  and the second one starts only after the writer has committed the first: `run` sends `Msg::Flush`
  and waits for the writer's answer after the commit, so the catalogue holds every photo before the
  first video row is written — the grid is complete while 17.4 GiB of video is still ahead. Each
  phase has its own counters (`Progress::start_phase`), so the progress line reads “Photos 1/2 ·
  1 972/1 972” and the CLI prints the phase before its line; the report and the `runs` row carry
  both phases with their own seconds and bytes. Measured on the corpus: at the moment the first
  video row appears the catalogue holds **all 1 972 photos and 0 videos** (46.5 s and 47.9 s into
  runs of 52.8 s and 54.2 s), photos 45.3–46.6 s against videos 7.3 s of the run. A `Stop` before
  the second phase leaves the first one complete, because its rows are already committed.

- **A photo is read once (M32.1).** `index::read_photo` opens the file a single time: the first
  64 KiB answer the frame's pixel size (`derive::dimensions_from_head`), so the budget of M30.2 is
  asked for `photo_reserve(size, dims)` before the frame is held; the rest of the file goes into
  one buffer, and `derive::{sha256_bytes, load_oriented_bytes, exif_meta_bytes}` take the hash, the
  frame and the EXIF facts from it — three readers over one read instead of three reads of the
  same file. A file larger than one worker's share (`mem_limit / threads`) keeps the streaming
  path of M30.2, and the report says how many did ("N read twice"). Measured on the corpus with a
  warm page cache: **no change** in time (52.7 → 52.6 s median of five interleaved runs) and peak
  RSS 1.36 → 1.27 GiB — the second read was already free, and decoding is 85 % of a run.

- **The writer commits in batches (M29.1).** `index::Batch { rows: 500, every: 1 s }` — whichever
  comes first, and once more when the pool drops its sender. Between batches the write lock is
  free: after a commit the writer keeps it free for `HAND_OVER` (250 ms), because otherwise the
  next queued row takes it back within microseconds and a second connection — SQLite's busy
  handler retries at most every 100 ms — waits out the whole batch. Measured on the corpus
  (2 230 files, 21.2 GiB): a decision written from a second connection during the run waits **at
  most 1.04 s** at 1 batch a second (0.11 s at 10, 0.02 s at 100) and never fails; the run itself
  costs nothing visible — 57.1 s with one transaction for the whole run, 56.6 s with one-second
  batches, 58.3 s at 100 batches a second (+2.1 %). A crash now costs the batch being written, not
  the run: after `SIGKILL` the file passes `PRAGMA integrity_check`, keeps every committed row and
  skips them on the next run (`crates/photocat/tests/index_batches.rs`). `busy_timeout` is 5 s for
  the same reason — a writer that arrives at the start of a batch waits the interval plus the
  commit, and must not be refused in that window.
- **A file the app creates is either there or not there (M29.5).** `photocat_core::atomic` is the
  one place that finishes a write: the bytes go into `<name>.<pid>-<n>.part` beside the target and
  the part is renamed into place, one atomic step inside one folder. The part carries a name of its
  own because two identical photos are one `sha256` and therefore one preview path: two threads
  writing it at once must not fight over one part file (they did, and the loser's rename failed). A preview
  (`derive::analyze_image`, `derive::save_thumb`), a video cover (`derive::extract_frame`, ffmpeg
  writes the part and the frame is renamed after the process ends), a face crop
  (`faces::clusters`) and a showcase/export copy (`atomic::copy`) all go through it, so a killed
  run leaves whole files and at most one `.part`. The next pass sweeps the leftovers
  (`atomic::sweep_parts`: the thumbs folder at the start of an index run, the faces folder at the
  start of a face pass, the target at the start of an export), and a `.part` is never read as a
  preview. Since schema 15 the preview path is derived from the hash and the current profile
  (M33.5) and is not a column; `index::preview_ok` checks that the derived file exists and is not
  empty, so a preview whose bytes were lost with the power is rebuilt instead of leaving a hole no
  pass would fill. The cache paths are not fsynced: an
  `fsync` per preview cost **8–14 %** of an indexing run on the corpus (62.8 / 65.7 s without,
  71.2 / 71.6 s with) and a re-created preview is cheap; a copy of an original is flushed, because
  it is not derived data. The rename and the part removal are the only such operations outside
  `photocat-data/src/storage.rs`, and the guard of `check.sh` names that exception
  (`crates/photocat/tests/crash_writes.rs` freezes a run with `SIGSTOP` mid-copy, kills it and
  asserts the target holds no half file and the source tree is byte-identical).
- **A run that dies with the process leaves a mark (M29.6).** `index::run` writes
  `settings.index_run` — one JSON value, `{ started, root, count }`, so the schema and the file's
  `user_version` stay as they are (`photocat-data/src/db/run_mark.rs`) — before the first file is
  read. The writer moves `count` with each batch inside the same transaction as the rows, so the
  mark never counts fewer files than the file holds; a resumed run that writes few rows still
  moves it on the batch timer, in a transaction of its own. A run that ends clears the mark — the
  end of the work and "Stop" are the same line after the writer joined — so a mark on disk means
  exactly one thing: the process died. `App::reload` reads it, and the top strip draws one line
  ("the last pass was interrupted after N files" — the count through `i18n::count`, so the plural
  forms follow the language) with the folder, the start time, "Index again" (the same pass over the
  same root through the ordinary `index_roots`) and a "×" that removes the value. No pass starts by
  itself: the line is a fact and a button, never an automatic retry. `crates/photocat/tests/index_batches.rs`
  kills a real run with `SIGKILL` and finds the mark with the folder and a count at least the rows
  that landed; the next run that finishes leaves none. A second window on the same DB while a run
  goes there sees the mark of that run, since only the run itself knows it is alive.
- **The archive is only read (M29.7), and a test says so.** `crates/photocat/tests/archive_untouched.rs`
  is the dynamic half of the rule `check.sh` states statically (§3: no `remove_file`, no `rename`
  outside the cache). It snapshots a real tree — every path, size, mtime and sha256, folder mtimes
  included, so a `.part` created and swept beside an original is caught by the mtime alone — then
  runs the pass set (`index`, `embed --retag`, `ocr`, `faces`, `dupes`, the dry run of `organize`)
  and compares the tree after each one, with no `.part`/`.tmp` allowed. The weights are 217.5 MiB of
  CLIP and 182.4 MiB of faces, so the two ML passes are stubbed: their planning forms need no
  weights, and a full run that finds none must refuse by naming the `models` folder. The second test
  kills an index run with `SIGKILL` at a random point (M29.1's scenario) and asserts the same, then
  finishes the job and asserts no part is left anywhere — not beside an original, not in the cache.
  Proved by breaking the app on purpose: a `.part` written beside every original fails the file-set
  comparison, and the same part created and removed inside the pass fails on the folder's mtime.
- One decode per file: dimensions, dHash, sharpness and the preview come from a single
  `DynamicImage` (`derive::analyze_image`).
- **A repeated pass does not read unchanged files.** The key is path + size + mtime. If the row is
  in the DB, sha256 is not empty, the kind matches and the preview is in place, the file is
  skipped. A video without a cover or a duration is processed again: that is an old index. On the
  corpus of 2230 files an old DB is caught up by 259 files (258 videos + 1 broken JPEG) in 10.2 s;
  a repeat takes 0.024 s. `Stats.skipped` and the line "unchanged N" show this in the GUI and the
  CLI. Clearing the cache ("Settings → Storage → Clear the previews") removes the files and
  leaves derived paths with nothing behind them (`storage::clear_thumbs`), so the rule reads "no
  preview" and the next pass rebuilds it instead of skipping the file forever (M25.4, M33.5).
- `Progress` is atomics + a `Mutex<String>`; the GUI and the console read it without blocking the
  workers.
- An error in one file does not sink the run: the `errors` counter grows and the file is skipped.
  If the file was indexed but without a preview or metadata (broken JPEG, no `ffmpeg`), it stays in
  the DB while the error counter still grows — otherwise the blind spot would be invisible.

## The passes of a catalog (M26.9)

Indexing is not one of them: the grid, the duplicates and the calendar need the path, size, date,
sharpness and preview of every file. The three expensive analyses are: **Faces** (SCRFD + ArcFace,
the crops and the groups), **Tags** (CLIP vectors, the tag dictionary and the semantic search) and
**Text** (`tesseract` over documents and screenshots). Each catalog runs all three by default; the
folder list gives every root three boxes.

- **The decision is one helper.** `db::Settings::pass_allows(path, Pass)` is the only place that
  answers. It first refuses everything under a root switched off for display (M26.1), then finds
  the **most specific** root that holds the path and asks its exception list; a file outside every
  root allows the pass. `Pass` is `Faces | Tags | Text`, and `Pass::key` is its data key.
- **The choice is data, not a schema change.** `settings.root_passes` holds the exceptions only,
  as JSON `{"<root>": ["faces", "text"]}` where the list is the *disabled* passes. A missing key
  or an empty value means every pass on every root; `load_settings` drops the keys of roots that
  are no longer in `roots`, and `save_settings` writes only current roots. The GUI and the CLI read
  the same row.
- **Every pass uses it**: `embed` and `embed --retag` (and `--refresh`, which therefore clears only
  the vectors of allowed roots), `ocr` (including the heuristic and every explicit file) and
  `faces` (the scan and `--recluster`, which leaves the faces of a forbidden root in their groups
  instead of rebuilding them). A switched-off catalog is skipped by every pass through the same
  helper, so switching it back on lets the passes catch up.
- **The skip is reported.** Each pass counts the files it left alone and names the reason: “N
  skipped — their folders have faces/tags/text off” in the GUI facts and in the CLI report. The
  plan of `ocr --dry-run` and `faces --dry-run` carries the number too (`Plan::pass_skipped`).
- **Off is never a deletion.** Vectors, tags, text, faces and clusters stay as they are and stay
  visible; the pass simply stops updating them. A separate per-catalog action, “Forget the faces,
  tags and text of this catalog”, removes the derived rows after a confirmation
  (`db::forget_catalog_derived`: `tags`, `embeddings`, `ocr`, `faces`, `face_scans` and the empty
  clusters). The file rows, the owner's `user_tags`, the previews and the archive are untouched,
  and no automatic deletion happens anywhere.

## DB schema

```sql
files(id, path UNIQUE, size, mtime, sha256 BLOB(32), kind, width, height,
      taken_at, taken_src, lat, lon, camera, dhash, sharpness, duration_s,
      decision, trashed_at, indexed_at)
                                       -- kind/taken_src are one-byte codes, camera a `cameras` id
                                       -- and the preview path is derived (M33.5, schema 15)
cameras(id, name UNIQUE)               -- the camera of a row as a dictionary id (M33.5)
tags(file_id, tag_id, source_id, score) -- PK(source_id,file_id,tag_id), WITHOUT ROWID (M33.4):
                                       -- whatever goes out is a number; no secondary index
tag_names(id, tag UNIQUE)              -- the labels: a word is one integer forever (M33.4)
tag_sources(id, source UNIQUE)         -- source='clip:<model_id>': one weight per dictionary tag
tag_defs(model, tag_id, label, prompts, enabled, position, min_pct)
                                       -- the model's tag dictionary: label and prompts (M15.4)
tag_hidden(file_id, tag, hidden_at)    -- the owner removed a tag from a photo
user_tags(file_id, tag, created_at)    -- the owner's own tags, by hand
embeddings(file_id, model, dim, dtype, vec, PRIMARY KEY(file_id, model))
                                       -- dtype f16 since schema 13 (M33.2); f32 in a schema 12 row
settings(key, value)                   -- model, path, limit, thresholds (dupes, tags, faces),
                                       -- threads, OCR languages, program paths, roots, roots_off,
                                       -- root_passes (the disabled passes of a catalog, M26.9),
                                       -- tile_size, verify_*: the check reminder (M10),
                                       -- index_run: the mark of a run in progress (M29.6)
ocr(file_id, lang, text, chars, created_at)           -- text from a photo; PRIMARY KEY(file_id)
ocr_fts(text)                          -- FTS5, content='ocr', content_rowid='file_id'
faces(id, file_id, x, y, w, h, score, quality, thumb,
      embedding, dtype, cluster_id, manual, match_score, created_at)
face_clusters(id, label, created_at)
face_matches(face_id, cluster_id, score, created_at) -- a proposal waiting in the quarantine
                                                     -- (M26.17, schema 10); PRIMARY KEY(face_id)
face_scans(file_id, faces, created_at)               -- the photo has already been scanned
albums(id, parent_id, position, name, name_key, note, created_at, updated_at)
album_files(album_id, file_id, position, added_at, PRIMARY KEY(album_id, file_id))
runs(id, kind, root, media, threads, total, done, skipped, errors, bytes, seconds,
     phases, outcome, started_at, finished_at, detail, lang)
                                       -- one row per pass (M31.1, schema 12): what ran, over what,
                                       -- how much, where the time went and how it ended; the
                                       -- last 200 are kept, the “Reports” window reads them
```

- `kind`: `image` | `video` | `other`.
- `runs.outcome`: `done` | `stopped` | `interrupted` | `failed`. The row is inserted as
  `interrupted` before the pass does its work and replaced by the truth in one transaction when it
  ends, so a process that dies leaves a row that says what happened instead of nothing; `failed`
  is a pass that returned an error (`Run::drop`). `phases` is one JSON object of
  `{step: seconds}`; the index writes the walk, the pool and the last commit, the other passes
  their whole time. Every pass prunes the table to the last 200 rows.
- `taken_src`: `exif` | `filename` | `mtime` — the source of the date, so that an exact date is
  never confused with a guess.
- `dhash`: `u64` stored as `i64` (SQLite INTEGER). For videos it comes from the cover frame;
  `NULL` only when no frame could be extracted.
- `sharpness`: the variance of the Laplacian over the grey frame or preview (≤512 px), `NULL` for
  old rows before re-indexing and for files without a frame. It is a comparative measure: between
  files of one corpus, not absolute.
- `duration_s`: video duration in seconds from `ffprobe`; `NULL` for photos and for videos where
  `ffprobe` failed. The resolution is stored with the frame rotation applied.
- `decision`: `keep` | `drop` | `NULL` — the owner's decision for a duplicate group. It survives a
  restart and re-indexing and is reset only when the file's `sha256` changes.
- `trashed_at`: the time the file was put into the app trash; ordinary views read
  `WHERE trashed_at IS NULL`. This is not a physical delete: the file on disk is intact and
  `Restore` clears the field. `Empty the trash` moves the file to the OS trash and only then deletes
  the row (`recycle.rs`).
- `settings.roots` / `settings.roots_off`: the archive folders and the ones switched off (M26.1),
  both one newline-separated string; no schema change. Switching a folder off is a **view filter,
  not a deletion**: `App::reload` drops the rows of a switched-off root before they reach `items`,
  so the grid, the calendar, the albums, the duplicates, the faces, the trash, the semantic search
  and the counters see one visible set. The rows, the previews and the files on disk stay, and
  switching the folder back on needs no pass. Indexing and the face, tag and text passes skip a
  switched-off root; `stats` names the switched-off folders with their own counts. The **catalog
  scope** (M26.7) is not a setting at all: it lives in memory like the other view filters, and
  `App::reload` drops the rows of the other roots by the same rule, so the grid, the calendar, the
  duplicates, the faces, the trash, the open album's photos and the counters see one set; the facts
  of every catalog are read once per `reload`, before the scope filter.
- `user_tags`: the owner's own tags. They are not mixed with CLIP: the filter checks both sources
  and the card shows them in a separate block. A change of `sha256` does not wipe own tags — that is
  a human decision.
- the preview path is **derived** (M33.5): `<profile>/<2 chars>/<sha256[..24]>.jpg` under
  `~/.cache/photocat/thumbs/`, where `<profile>` is `<side>-q<quality>` from `settings` (M33.1).
  Identical files share one preview and a changed profile is a new folder. The preview is built
  **with the EXIF orientation applied** (`load_oriented`),
  so `width`/`height` in the row are the dimensions the owner sees, not the raw pixel order. The cached
  file is rewritten when its own dimensions do not match the expected ones — that is the only way an
  old sideways preview is cured without re-hashing the whole archive; the file is overwritten in the
  cache, never deleted (see ADR 0045).
- `faces.embedding`: the ArcFace vector, 512 f32 (2 KiB), of an aligned face; `thumb` is the 112 px
  crop in the cache, key `<sha256[..24]>-<face number>`. `manual=1` means the owner split the face
  off with the crossed-head button of the tile; such groups are not rebuilt. Replacing `files.sha256` via a trigger
  wipes the faces and the pass mark.
- `faces.cluster_id`: the group; `face_clusters.label` is the name given by hand. A non-empty label
  also pins the group during a rebuild.
- `faces.match_score`: a legacy column of schema 9. Until M26.17 the matching step put a face into a
  named group by itself and kept the cosine here for the "auto" mark. Nothing writes it now: the
  step only proposes (see `face_matches`), and the upgrade to schema 10 pins the faces an older
  version placed (`manual=1`) and clears the column, so nothing moves on the upgrade. The column
  stays for old DBs and is read by no code.
- `face_matches`: the quarantine (M26.17, schema 10). One row per proposed face: the face stays in
  its own group, `cluster_id` names the **named** group it resembles, `score` is the cosine of the
  closest member. A proposal is not a membership: the matching step never reads this table, the
  tiles list it, and a confirmation or a refusal deletes the row. The table is cleared by
  `replace_face_matches` on every step (the step is deterministic), by the owner's answers, when a
  face or a file goes away and when a group loses its last face; a proposal to a group that is gone
  does not survive `delete_empty_face_clusters`.
- `ocr.text`: text from a photo produced by `tesseract`. One row per file; since schema 15 the row
  carries no copy of the hash (M33.5) and `invalidate_ocr_after_sha_change` wipes the text from
  `files.sha256` if the file was replaced. `ocr_fts` is FTS5 (`tokenize='unicode61'`), kept in sync by triggers on `ocr`.
- `albums` / `album_files`: the album tree and the order of files in it (M19). `parent_id = 0` is the
  root (not `NULL`: `NULL` is not compared in `UNIQUE`). A name is unique **among siblings**
  case-insensitively (`parent_id, name_key`), so "2023/Dacha" and "2024/Dacha" are different
  albums. `position` is dense 0..n−1 for files and for subalbums; `db` renumbers it after an
  insert, a move and a delete. This is data, not a view: the grid sort does not change the order.
  An album stores only `files.id`; one snapshot can be in several albums but only once in one
  (`PRIMARY KEY(album_id, file_id)`). No cover is stored: the previews of the first non-trashed files
  by `position` serve as the card cover — a mosaic of up to four, `db::ALBUM_COVERS`
  (`albums_tree().covers`, M22.21). `updated_at` (unix seconds) is touched by
  every change of the row **and** of its contents (`add_to_album`, `remove_from_album`,
  `move_in_album`): it is the date an album card shows and the key of the "By update" order
  (M22.20). The card orders (`db::AlbumSort`, `db::album_order`) are a look — `position` stays the
  order of the export.
- `PRAGMA foreign_keys` is not enabled, so there are no cascades: `delete_album` recursively clears
  the subtree (`album_files` → `albums`) in one transaction, and deleting `files` rows (index
  reset, "remove the folder") clears `album_files` and compacts `position`. The files on disk do not
  change: an album is rows.
- `embeddings.vec`: f16 little-endian since schema 13 (M33.2), `dim` numbers from the model (512 —
  1 KiB, 768 — 1.5 KiB per photo); `dtype` names the form of the row it stands on, so a schema 12
  database is still read as f32 until the migration rewrites it once (`db::vectors`,
  `db::SCHEMA_VERSION` 13). The conversion is ours (`db::f32_to_f16`) because `f16` is unstable on
  stable Rust. `dim` is a property of `ModelEntry`, not a constant. Since schema 15 the row keeps
  no copy of the file's hash (M33.5): if `files.sha256` changes, the trigger
  `invalidate_clip_after_sha_change` deletes the vectors and CLIP tags of that file; other tags are
  untouched.
- **A tag row is four numbers (M33.4, schema 14).** `tags` holds `(file_id, tag_id, source_id,
  score)` and nothing else: the labels live in `tag_names`, the sources (`clip:<model_id>@v<n>`) in
  `tag_sources`, and an id is written on first sight and never reused or deleted — so `tags` and the
  dictionaries cannot drift apart, and `db::tag_defs.tag_id` (the owner's stable slug) keeps its
  meaning through a rename of its label. The table is `WITHOUT ROWID` with the primary key
  `(source_id, file_id, tag_id)`, which serves both hot reads: the tags of one model in file order
  (`db::load_tags`) and the tags of one file. **It carries no secondary index**: on a `WITHOUT ROWID`
  table an index repeats the primary key columns, so `idx_tag(tag_id, score)` would be a second copy
  of every row — 19 B a row, 598 KB on the corpus — and it was used only to scan a table that is
  690 KB anyway. No SQL filters by a tag: the window loads the tags and filters in memory. The
  migration from the text table is one transaction (`tag_ids`), so an interrupted upgrade leaves the
  old table as it was.
- **The file does not shrink by itself (M26.8, M33.6).** Rows that leave the database — a catalog
  removed from the index, the index reset, tags and faces wiped after a file changed, deleted album
  rows — leave their pages in SQLite's freelist; the file keeps its size. `Settings → Storage` shows
  the facts (`db::db_space`: the file's bytes, `freelist_count × page_size`, the page size and the
  auto-vacuum mode) and offers `db::vacuum`. Two things are done by it: a file whose layout is
  older than M33.6's (4 KiB pages, `auto_vacuum = none`) is rebuilt once with
  `page_size = 8192` and `auto_vacuum = INCREMENTAL` — an offer that disappears with the press —
  and the free pages are given back, either by that rebuild or, on a current layout, by
  `PRAGMA incremental_vacuum` alone (`Compaction.rebuilt` says which). The button is live while at
  least 1 MiB **and** 5 % of the file is free (`DbSpace::worth_compacting`) or the layout is stale
  (`worth_rebuilding`), so a second press is a no-op. The pass runs off the UI thread with a
  "Compact" progress row that has no "Stop" — `VACUUM` cannot be interrupted — and `App::reload`
  waits for it, so the window reads nothing while the file is rebuilt. The archive, the previews,
  the faces and the models are untouched; a rebuild needs free disk space of about the file's size
  and takes seconds for tens of megabytes, a trim takes milliseconds.
- **A new file is laid out for the rows it holds (M33.6).** `schema::init` sets
  `PRAGMA page_size = 8192` and `PRAGMA auto_vacuum = INCREMENTAL` before the first table exists —
  a file row is 218 B and a vector 1 024 B, so a 4 KiB page pays more b-tree bookkeeping per row.
  An existing file keeps the page size it was built with; SQLite ignores a new one on a non-empty
  database, and only the compaction changes it (ADR 0066). `stats --tables` prints `dbstat` per
  b-tree — `db::tables`, the hidden flag — so the split is read without `sqlite3`.
- `tags.score`: the cosine "photo ↔ prompt". One weight is stored per enabled dictionary tag; only
  the first tag is considered confident, if it is ≥ 0.22 (`settings.tag_show`) and leads the second
  by 0.01 (`settings.tag_margin`, `embed::confident_tag`). This is about the card, OCR and `{tag}` in
  the showcase.
- `tag_defs`: the tag dictionary **per model** (`model` = `embeddings.model`), the row key is
  `(model, tag_id)`. `label` is the Russian caption and also the key in `tags.tag`; it is unique
  within the model (`UNIQUE(model, label)`), otherwise two `tags` rows would share one key.
  `prompts` is one template per line; a label may have 2–3 common templates, and its weight is the
  **best** of them (not the average: a description may match only one wording, the average blurs
  it). `enabled=0` means the tag is neither computed nor shown in the filter. `position` is the
  order in the filter and the editor, `min_pct` is the minimum display percentile on top of the
  slider. The default (`embed::DEFAULT_TAGS`, 14 common labels, 2–3 templates per label) is seeded
  only if the model has no rows; a rerun does not overwrite the owner's edits. The set version
  (`settings.tag_defs_version`) is bumped together with the default, and `settings.tag_defs_sig` is
  the fingerprint of the seeded dictionary: a new default replaces the old one only when the
  fingerprint matches (nobody edited it), otherwise the dictionary stays; an import is marked with
  version 0 and is not subject to auto-update. Photo vectors do not depend on the dictionary, so
  editing a label or prompts is `embed --retag`: one pass of the text tower over the stored
  `embeddings` (2229 files in 1.0–1.2 s), without CLIP over the photos.
- The **filter** threshold by tag is a separate setting, `settings.tag_show_pct`, a percentile 0–100
  (ADR 0032). It is computed per tag: 100% is the strongest snapshot of that tag, 0% is all of them,
  70% is the top 30%. At 100% a selected tag always has at least one snapshot, and a lower maximum
  of another tag does not zero it. The distributions (`embed::tag_distributions`) are built when the
  tags are loaded, not per frame. Below 100 files the percentile is noisy, so the raw `tag_show` is
  used. In the card a confident tag is highlighted; when there is no gap it says "tag: not sure",
  shows the top-3 with weights and percentiles, and puts the rest of the weights under "all tags
  (N)", without inventing an answer. The model input is an ensemble of two frames: a centre crop
  224×224 and the whole frame with margins (letterbox, the margins are the average colour of the
  frame); the vectors are averaged and normalised again. The preview is decoded once for both
  frames, and one vector stays in the DB. `embed --refresh` resets the vectors of the active model:
  without it the sha256 key treats the old computation as current. The crop moves "document" out of
  the leaders but does not guarantee the right top-1 — the inflated base of common prompts remains
  (see § Measurements, `8.jpg`); the percentile threshold and the explicit "not sure" are
  M15.2–M15.3, the common prompts are M15.5 (`plan/M15-tags.md`).

A schema change happens only through `CREATE TABLE IF NOT EXISTS` / `ALTER TABLE` in `db::init`, and
the data is preserved. The schema has a `PRAGMA user_version` (`db::SCHEMA_VERSION`): while the
version matches, `open` performs no write at all. That matters not for beauty — otherwise every
`open` (opening a file, `stats`, a search) would try to take a write lock and wait for a long run:
before this fix, reads during OCR hung for 5 s and failed with "database is locked".

A step that rewrites data, not only the DDL, is one transaction: an upgrade either lands whole or
leaves the database exactly as it was, and a process killed in the middle rolls it back. Such a step
reads and writes in batches, so a file of hundreds of megabytes never stands in memory — schema 13
(the f16 vectors, M33.2) goes rowid by rowid a thousand rows at a time and takes 30–37 ms for the
corpus's 4 731 vectors.

## Video

`derive::analyze_video`: `ffprobe -of json` gives the duration, width and height; a rotation from
`side_data_list`/`tags.rotate` of 90/270 swaps width and height. The cover frame comes from the
external `ffmpeg` (ADR 0010): `-ss 10%` before `-i` (a fast seek), one frame, `scale=320:320` with
`force_original_aspect_ratio=decrease`; if the seek yields no frame, the command is repeated from
zero. `dhash` and `sharpness` are computed from the saved frame; the preview lies in the same cache
under `sha256[..24]` as the photos. An `ffmpeg`/`ffprobe` error is soft: the row lands in the DB
without a preview and the `errors` counter grows. The console window is suppressed on Windows
(`CREATE_NO_WINDOW`), on Unix it is a plain `Command`.

**A path has one spelling (M36.1).** `std::fs::canonicalize` on Windows answers with a verbatim
path (`\\?\C:\Users\…`), 0.1.0 stored it, and the prefix then leaked into the file card, the viewer
and every report — worse, a row spelled that way could not be compared with the folder the owner
picked in the folder list (`C:\Users\…`), so the folder switch and the per-catalog passes matched
no row at all. Now `core::path` owns the shapes: `index` stores the stripped form, schema 11 rewrites
the rows of an older DB once on the way in, `db::under_root` and the album export's target check
compare through `path::under`, and a fresh walk, a stored row and a typed folder are one string.

**Video playback.** Since M14 a video plays in the built-in player (`crates/photocat-player/src/player/`, ADR 0030): the
frame is drawn in the app window, the sound goes through `cpal`. External programs are no longer
needed for viewing. A file the player cannot handle (a codec out of scope, a broken container) is
refused honestly: nothing is started, the viewer shows the reason and offers `ffplay` / the system
player behind explicit buttons (M26.12) — the app never opens a second window by itself.

Three threads, each responsible for one thing:

```
photocat-video    its own demuxer + frame decode → queue (3 frames ahead)
photocat-audio    its own demuxer + audio decode → ring (~2 s) → cpal
photocat-player   clock and presentation: frame → RGBA (1280 px) → Shared.frame
```

- **Why three and not one.** The first version decoded frames and sound in one thread: while a
  frame was being decoded the audio ring drained, the sound choked, and the clock, counted from
  played samples, slowed down — and the video "barely moved" together with the sound. Now the audio
  is fed by its own thread and does not depend on the video decode.
- **The clock.** The master is the sound, but only while it actually plays: the ring holds at least
  20 ms of data. If the audio is starved (or there is no device), the wall clock takes over and the
  video continues. So a "sagging" sound no longer stops the picture.
- **Lag.** Without sound frames are not dropped: the clock follows the decoder, the video plays
  slower but smoothly. With sound a lag of up to 0.5 s is allowed; if the decoder falls more than
  1.2 s behind, presentation asks the video thread to jump to the current position (at most once in
  1.5 s). Two such catch-ups in 4 s mean the decoder cannot keep up: the sound is turned off and
  the video plays as well as it can — this is visible in the status.
- **Frame size.** The frame is downscaled to 1280 px in width (`Options::max_width`): the screen
  does not show 2520 pixels in a row, and every extra thousand costs megabytes per frame. The
  YUV→RGBA conversion is 8.8 fixed-point integer arithmetic by the matrix from the container,
  honouring the full/limited range and the rotation (`rotation` from MP4); rows are computed in
  parallel (rayon).
- **Seek.** By the sample index (`SampleIndex::sync_at_or_before`): the decoders restart from zero,
  the cursors go to a keyframe, the queue and the ring are cleared. Measured: a jump to 10 s gives
  the first frame in 0.11 s. A container without an index (AVI) seeks by walking the packets and
  dropping them, which for a file of the 2000s is the cost of reading it (M37.5).
- **Time where the container has none.** An AVI puts no timestamp on any packet and its `time_base`
  is one frame; `video_loop` counts the packets and uses the counter as the clock. Without it every
  frame landed at zero and a 10 s file was drawn in a second (M37.5).
- **The sound's format.** The demuxers of the `rff` family drop the audio format of an AVI's 8-bit
  PCM and of a QuickTime `ulaw`/`alaw`, so `audio_codec.rs` reads that one field from the container
  header when the codec comes back unknown, and `has_audio()` follows whether a decoder exists
  (M37.5).
- **The sound buffer.** 20 ms is asked for (`BufferSize::Fixed(rate / 50)`), with the device's own
  default as the fallback: a PipeWire device left to `Default` chose a buffer of ten seconds, the
  first callback took the whole ring and the sound arrived in bursts (M37.5).
- **The window's rate follows the file (M37.4).** The presentation publishes the distance between
  its last two frames (`Shared.frame_us`) and the viewer asks for a repaint at that distance, taking
  one frame per repaint. The conversion used to be gated to one frame in 25 ms and the window
  repainted in 33, so a 50/60 fps phone clip was drawn at 30; now a 15 fps file asks for a repaint
  every 67 ms and a 60 fps one every 16.
- **Where the time goes (M37.4).** `play` prints the decoder's cost and the conversion's cost per
  frame next to the presented rate: 1.6 + 0.7 ms of 33 ms on the AVI, 17.8 + 1.2 ms of 42 ms on the
  1080p file. If the presented rate is far below what those two numbers allow, the presentation or
  the renderer is the limit — and `doctor` names the renderer the window last opened with (backend,
  device type, device), which is how a remote session falling back to a software rasterizer shows
  itself.
- **Stop.** `Player::stop` does not wait for the threads (`join` hung the window: the owner could
  not close the program). The threads see the flag and exit on their own; verified — exiting after
  five frames takes 0.42 s.
- **Memory.** A queue of 3 frames (YUV), an audio ring of ~2 s, one frame for presentation. Lag is
  dropped, not accumulated.
- **Containers.** Every extension the indexer accepts (`derive::VID_EXT`) has a demuxer: MP4/MOV,
  Matroska/WebM, AVI (`rff-format-avi`) and MPEG-TS (`rff-format-ts`), and `.3gp`/`.3g2` are the mp4
  demuxer by an alias — before M37.1 a 2009 camera's `.AVI` was an “unknown video format” though the
  index had accepted it.
- **Codecs.** H.264 (the whole corpus), HEVC Main 8/10 bit, MJPEG in `.MOV`/`.AVI` (the Panasonic
  Lumix and the phones of 2008–2012; `rff-codec-jpeg`, the packet's PTS becomes the frame's when the
  still-picture decoder has none), PCM sound (`rff-codec-pcm`, `sowt` and G.711) and AAC-LC.
- **Frame formats.** Planar 4:2:0 8/10-bit, 4:2:2 and 4:4:4 8-bit, and packed `Rgb24` — the layouts
  such cameras wrote, converted in 8.8 integer arithmetic (M37.2). A JPEG is full range and BT.601
  by definition, whatever the container says or does not say, otherwise the same frame came out at
  half ffmpeg's brightness. Codecs out of scope (VP9, Opus) and formats we cannot draw (12-bit,
  NV12) are refused **by name** — the presentation stops with “the frame format … is not supported”
  and the viewer offers `ffplay`/the system player behind a press (M26.12, M37.3).
- **Build.** The decoder in a plain debug profile gives 2.2 fps instead of 41.9 — `cargo run`
  turned video into a slideshow. In `Cargo.toml` the dev profile is tuned: dependencies
  `opt-level = 3`, our own code `opt-level = 1`; after that `cargo run` shows 1080p at 29.2 fps.
  Release is still the fastest and remains what we measure with.
- **Checking without a screen:** `photocat play FILE [--frames N] [--seek S] [--no-audio]
  [--decode-only] [--max-width W] [--dump frame.ppm]`.

**Full-screen viewing.** A snapshot and a video have different paths, and the code says so
explicitly. A video has no "full frame" (nobody decodes it), so the 320 px cover frame is shown with
a big ▶ button in the centre; the previous snapshot frame stays on screen only for
`kind == "image"` — before, it stayed on top of the video and paging looked like "it shows nothing".
The player frame is drawn only while `video_id` matches the open file. Paging (←/→, the panel icon
buttons, the slideshow) first calls `viewer_step`: it stops the player and only then changes
`Viewer::idx`; the slideshow does not wait for the next video's decode, because there is nothing to
wait for. Space on a video is play/pause (also by clicking the frame), on a snapshot it is the
slideshow. When a video has finished, `poll_video` sets `video_ended`, and the viewer opens the next
file itself; on the last file the cover frame stays so that viewing does not start over.

**Own tags and faces together.** `user_tags` are added by hand in the card and take part in the
filter. In "Faces" groups can be ticked and "Photos where everyone is together" can be requested: a
photo enters the selection only if it has at least one face from each ticked group. The ticked faces
can be assigned to one group in a batch (`db::group_faces`, `manual=1`).

## The face flow (M6, matching — M26.11)

1. **The pass** (`faces::run`) walks the photos whose catalog allows the faces pass, detects, aligns
   and embeds the faces, writes them (`db::save_faces_for_file`, a photo is replaced as a whole) and
   then rebuilds the groups: `db::load_faces`, the "cosine ≥ `face_threshold`" components
   (`faces::components`), one new group per component. Groups with a name and faces with
   `manual=1` are pinned: they are not re-clustered and not merged.
2. **The matching step** (`faces::match_named(db_path, &settings)`, M26.11, proposals since
   M26.17) is what makes a name work across catalogs: detection already runs everywhere the pass is
   allowed, but a *new* face of a person named in another folder stayed in an unnamed group, because
   a pinned group takes no part in the components graph. The step reads the named groups' members
   once and the free faces once (a free face is `manual=0` and not in a named group; a catalog with
   faces off and a switched-off folder are skipped through `Settings::pass_allows`), and for every
   free face finds the closest similarity to **each** named group. The face is **proposed** for the
   best group only when that similarity is at least `settings.face_match` (0.50) **and** leads the
   second named group by `settings.face_match_margin` (0.03) — a relative is offered rather than
   guessed; the rest are counted as "the lead was too small" or "no named person is close enough".
   Nothing moves: `db::replace_face_matches` rewrites the proposal table in one transaction, and the
   face stays in its own group. Neither a named group nor a `manual=1` face is ever a candidate,
   nothing on disk is read or written, and a proposal never becomes a reference vector — so a step
   cannot cascade through its own guesses.
3. **When it runs.** At the end of `faces::recluster` — the tail of the pass, of "Rebuild groups"
   and of `faces --recluster` — right after a name is saved (`faces::label`, so both the People
   screen's "Save the name" and `faces label` report it), and from "Look for the named people"
   (the step alone, no rebuild). One pass is `free faces × named members` cosine products: 73–80 ms
   on the corpus with `rayon` over the free faces, and never per frame. `faces --dry-run` runs the
   same code with writes turned off and says "would propose N faces to M named people"; the People
   page runs the dry run in a background thread after a threshold changes (82 ms at 0.40 on the
   corpus) and prints the count under the sliders.
4. **The answer.** The quarantine (`App::face_quarantine`, `faces --quarantine`) lists the proposals
   grouped by person with the cosine on each tile. A tick (`faces confirm`, "Confirm all")
   calls `db::confirm_face_matches`: the face joins the named group it resembles with `manual=1`,
   so a rebuild keeps the decision and the face becomes a reference vector from then on. The crossed
   head (`faces reject`) calls `db::reject_face_matches`: the face stays where it is and is pinned
   `manual=1`, so the next step does not offer it again. Both delete the proposal; both touch rows
   only. A confirmation is undoable by the crossed-head split on the tile of the group, a refusal by
   "Name the picked people" with the person's name (which is a new decision of the owner).
5. **Cost and numbers.** The step is bounded by one read of the named members and one of the free
   faces; on the corpus 1587 free faces against 908 named members cost 73–80 ms. The measured
   distribution of the best similarity is in the Measurements table — in short, on the owner's
   archive the closest free face is 0.448 from a named person, so the default 0.50 proposes nothing
   and 0.40 proposes 23 faces to 5 named people.

## Album export (M20)

`organize::plan_album` turns the album tree into a plan: `--out/<album>/<subalbum>/…`, file names by
template (`{n}_{orig}` by default, `{n}` is the position in its own album, 2 digits up to 99, 3 up
to 999, then by the number of digits). Subalbum directories have **no numbers**: the file system
does not know `position`, on disk they go alphabetically, and the order stays in the app and is
visible through the file numbers. Planning only reads the DB and creates nothing.

`organize::apply_export` is the only place where the app writes into a user directory outside
`organize --apply`: copies, not links and not hardlinks (the inode differs); `export` has no
`--mode`. A copy goes through `photocat_core::atomic::copy` — `<name>.part`, a flush, a rename — and
the pass sweeps the `.part` files a killed run left in the target before it reads that folder's
listing (M29.5). Files in the app trash do not enter the plan. Nothing in the target is
overwritten or deleted: a name taken by other content gets `-2`; a file with the same `sha256` is
skipped (the run is idempotent); the same snapshot under an old number is "target order is stale"
(reordering does not rename what has already been exported). The name sanitiser is the shared
`organize::tidy`/`component`; directory names are additionally cleaned by `tidy_sep` (a forbidden
character becomes `_`), an empty name becomes `album-<id>`, and Windows device names get `_`.

Existing target files are compared by size, then by `sha256` (this is reading, not writing). The
cache `<cache>/photocat/exports/<album>-<directory hash>.txt` stores the `sha256`, size, mtime and
relative path of the previous export: if the size and mtime match, the file is not read again. The
cache lives in the app cache, not in `--out`: the target stays a clean directory without service
files. CLI codes: 0 — plan/success, 1 — there were copy errors, 2 — arguments, a missing `--out` or
an `--out` inside `settings.roots`.

## Integrity: comparison and manifest (M8, GUI — M9)

`verify::verify`, `verify::manifest` and `verify::check_manifest` are shared by the CLI and the
"Integrity" screen: the GUI rewrites neither the traversal, nor the comparison, nor the report text.
The report is assembled by `verify_report`, `check_report` and `manifest_report`; the CLI prints
them with `print!`, the screen shows the same text in a scroll area and copies it to the clipboard
with "Copy the report".

All three passes only read. The only write is the manifest file by an explicit field and button; an
existing file is not overwritten without a second press ("Overwrite the manifest"). A cancelled or
failed pass does not write an incomplete manifest: otherwise a later check would declare unread
files "extra". Progress is `db::Progress` (the files that need a sha256, not all of them), "Stop" is
the same `cancel` flag as in indexing: the started file is finished, `cancelled`/`unchecked` land in
the report and are not counted as a match. There is one background thread: a new pass is not
started while the previous one runs.

## Reminder to check (M10)

The check deadline is data, not a timer: `settings.verify_root`, `verify_manifest`,
`verify_interval_days` (30 by default, 0 — off), `verify_last_at` (RFC3339 UTC), `verify_last_ok`,
`verify_last_report`. One function `db::verify_due(&settings, now)` is used by the banner, the
"Integrity" screen and the tests; `now` is passed explicitly, so "exactly due", "overdue", "too
early" and "the clock went back" are tested without waiting. A date in the future does not panic and
does not make it "due": the deadline simply has not come. An empty or broken date means "due".

On start the GUI shows the banner "Time to check the archive" with "Check" and "Remind later";
"Remind later" lives only in memory until a restart. There is no automatic pass: "Check" opens the
"Integrity" screen and starts the same background check against the manifest as the button on that
screen (`verify::check_manifest`), with progress and "Stop". The interval is edited on the
"Integrity" screen and written to `settings` on change.

A finished manifest or check writes the date, "ok" and the full report to `settings` and to
`<cache>/photocat/verify-last.txt`; nothing goes into the archive directory. Writing a manifest also
sets the reference point: the archive has just been read in full. A cancel or an error (a broken
manifest, a missing file) does not touch the previous successful report and date — otherwise the
reminder would lose the last good state. The CLI path `verify --manifest` for cron/systemd is
unchanged; the app sets no system timers.

## Duplicates: the block index (M11)

`dupes::find_groups` first merges exact copies by `sha256`, then looks for snapshot pairs by dHash.
Up to 20 000 hashes (`INDEX_MIN`) the old pairwise pass runs: on 2230 files it takes 0.017–0.025 s.
Above the threshold an index of eight buckets by dHash bytes is built: if the distance is ≤ 7, at
least one byte matches entirely, so the candidates are the union of the eight buckets, and only they
are checked with the full Hamming distance over `u64`. For a radius of 8–64 the pairwise pass
remains (the index gives no guarantee, and such thresholds glue almost everything together).
`find_groups_with(..., index_from)` is the only path selection; a test compares both on the same
random sets.

A bare BK-tree was rejected for this task after measuring: at radius 6 on 64-bit hashes almost all
points lie at a distance of ~32, and the triangle inequality does not cut off the bulk — 20k in
2.58 s, 50k in 17.2 s (ADR 0038). An empty dHash does not enter the search; union-find, the frame
advice and `plan_csv` are unchanged, and there are no new dependencies.

## Model catalogue (M12)

A model is a data record, not a constant: `ModelEntry` holds the `id`, the directory, the name, the
licence, `dim`, the input frame side, the token maximum, the normalisation, the number of frames and
the ONNX output names. `DIM` is gone from the code: the dimension comes from the model and is
checked against the ONNX metadata at load time and against the actual output on the first run; a
mismatch is an error with both numbers, not a silent comparison of vectors of different lengths.

The catalogue holds four models:

| id | architecture | vector | text | frames | size | licence |
|---|---|---|---|---|---|---|
| `clip-vit-b32-multilingual` | CLIP ViT-B/32 + DistilBERT+Dense | 512 | Russian/English | 2 (crop+frame) | 217.5 MiB | MIT + Apache-2.0 |
| `clip-vit-b32-en` | CLIP ViT-B/32 | 512 | English | 2 (crop+frame) | 148.6 MiB | MIT |
| `siglip-base-224-en` | SigLIP base patch16-224 | 768 | English | 1 (whole frame squared) | 203.5 MiB | Apache-2.0 |
| `siglip2-base-224-multi` | SigLIP 2 base patch16-224 | 768 | 100+ languages (Gemma tokenizer) | 1 (whole frame squared) | 393.3 MiB | Apache-2.0 |

`TextKind` describes how to read the text tower: `Projected` — hidden states + dense 768→dim,
`Direct` — CLIP `text_embeds`, `Pooler` — SigLIP `pooler_output`; the pooler reads the **last**
token, so the padding rules are part of the model record. SigLIP 1 is padded on the right with
`</s>`; SigLIP 2's tokenizer pads to 64 on the right with `<pad>` itself, so `pad_left` strips that
tail and pads on the left — the EOS stays last. Without it every text collapses into one vector
(cosine between "a dog" and "a cat" 0.976) and the image tags stop differing at all. SigLIP has
its own mean/std 0.5 normalisation and a bicubic resize; the frame is neither cropped nor padded but
stretched to 224×224, as in its processor. Vectors and tags of different models live side by side:
`embeddings` keyed by `(file_id, model)`, `tags` by `(source_id, file_id, tag_id)` with the source
naming the model (schema 14). Search, tags and clusters read only the active model; switching does
not wipe the other vectors.

**The tag weight is calibrated, not compared raw.** The cosine scale is a property of the model:
CLIP's median best tag is 0.263, SigLIP 2's is 0.086, SigLIP 1's is 0.059 — so one `tag_show` of
0.22 would mean "every shot is confident" for CLIP and "no shot ever is" for SigLIP (that was the
M12 tail). `ModelEntry::score_calib` holds an affine map `cos * scale + shift` into the CLIP scale,
and `Model::tag_scores` stores the mapped value in `tags`. The coefficients are chosen so that both
medians (the best tag and its lead over the second) land where CLIP's are: SigLIP 2 `(1.42, 0.14)`,
SigLIP 1 `(0.55, 0.23)`, CLIP `(1.0, 0.0)` — identity. Values are in **cosine**, so the percentiles
(`tag_show_pct`) are unaffected by the map, and `embed --retag` recomputes the rows from the stored
vectors in 2–4 s. `score_version` is part of `tags.source` (`clip:<id>@v2`), so rows scored under an
older calibration are never mixed into the new distribution; ADR 0041.

**SigLIP 2 is opt-in, not the default.** It does not fit the 250 MiB limit (393.3 MiB, of which
270 MiB is the 256k-token Gemma text tower), it is 2.7× slower than CLIP on the same CPU, and on
the owner's archive it is **worse** than CLIP on the document category (see § Measurements).

**The 8-bit files are not the reason.** The open tail of M15.6 was whether the int8 quantisation,
not the model, costs the document recall; the fp16 towers (vision 186.0 MiB + text 564.9 MiB) were
measured on the same 2231 files and made it **no better**: the confident share stays at 55.2–55.8 %,
the fp16 text tower catches fewer documents (64.8 % against 69.0 %), and the fully fp16 model only
trades recall for precision (49.0 % caught, 3.6 % false against 69.0 % / 10.0 %). Full fp16 would
cost 748.9 MiB and a slower load for nothing, so it is not a catalogue entry; the decision and the
numbers are in ADR 0043 and `plan/STATUS.md` § M15.6 tail.

## Labelled check of the tags (M15.7)

Tags are hints, so the only honest way to tell whether a change helped is a sample labelled by a
human and scored by code. `crates/photocat-ml/src/eval.rs` (L2: `db`, `embed`, the `image` crate) does the mechanical
half:

```bash
photocat eval --db D --folder DIR --out OUT [--sample 120]   # the sample, labels.csv, sheets
photocat eval --db D --labels OUT/labels.csv                 # the numbers
```

The default output is `<cache>/photocat/eval/`: `labels.csv` carries archive paths, so it stays out
of the repository, like the cluster report of M3.

**The sample is reproducible and blind.** Files of the folder that have a preview and tags are
sorted by `sha256` (content, not name or date) and every k-th is taken, so the same folder always
gives the same sample and the choice does not depend on what the model likes. `labels.csv` has only
`n,path,label`; the model's top-3 go to a separate `guesses.csv`, so a label can be filled in
without seeing the prediction. Contact sheets (`sheet-NN.png`, 16 tiles of 320 px with the number
burned in) make labelling possible without opening 120 files one by one; the tiles come from the
previews in the cache, the archive is only read. Re-running the export keeps labels already filled.

**Labels are tag ids, not free text:** one of the dictionary ids (`furniture`, `children`, …),
`other` — no dictionary label fits (an adult portrait, a household detail, a document form), or
`skip` — the shot cannot be judged. Two ids joined by `|` mean both are equally acceptable
(`children|city`); that is honest for a boundary shot and is counted as one more column in the
report. Labels are never tuned to one folder and never derived from the predictions.

**The metrics** (all over the shots with a dictionary label, `N`):

- **top-1 / top-3** — the label appears in the first one / in the first three weights of the file.
- **coverage** — the share of the sample a dictionary label fits at all; it bounds everything else.
- **confident tag accuracy** — of the shots where the model was confident (weight ≥ `tag_show`,
  lead ≥ `tag_margin` — the same rule the card uses for "not sure"), the share where the first tag
  is right.
- **confidently wrong** — the `other` shots that still got a confident tag. This is the number that
  hurts the owner: the card highlights a wrong label instead of saying "not sure".
- **a tag at the percentile filter** — how many labelled shots of a tag the filter keeps at 70 % and
  100 %; the 100 % threshold keeps the single strongest shot of the whole index by construction, so
  it is a sanity check, not a quality measure.

**Limits.** The labels are one reviewer's reading of a 320 px preview; a coarse dictionary cannot
name every shot (a third of the sample is `other`); 120 shots give about ±10 percentage points at
95 % confidence. The numbers are comparable between models and between runs of the same protocol,
not with a different labelled set.

## Measurements

| Date | Corpus | Operation | Result |
|---|---|---|---|
| 2026-11-22 | 2230 files, 21.2 GiB (`Фотографии с телефона`) | `index --jobs 16`, release | 64.9 s, 0 errors, DB 1.2 MB, previews 29 MB |
| 2026-11-22 | a copy of the corpus DB, 2230 files | `index --jobs 16`, old index | 1971 unchanged, 259 processed (258 videos + 1 broken JPEG), 10.2 s; video covers 258/258 |
| 2026-11-22 | the same DB | repeated `index --jobs 16` | 0.021 s, 2229 unchanged, 1 broken JPEG read again |
| 2026-11-22 | JPEG 108 MP, 36 MB (12032×9024) | old path: full decode + thumbnail 1920 | 1.33 s |
| 2026-11-22 | the same JPEG | new path: TurboJPEG DCT 1/4 → 3008 px | 0.54 s; the 320 px preview is shown immediately |
| 2026-11-22 | 2230 files, 21.2 GiB | `index --jobs 16`, release, with sharpness | 60.2 s, 0 errors, DB 1.3 MB — sharpness is invisible in the cost (machine load noise is larger) |
| 2026-11-22 | 1972 photos | `dupes --max-dist 6 --csv --plan` | 103 groups, 238 files, 214.1 MiB; `sharpness` filled for all 238 rows |
| 2026-11-22 | 122 files (hardlinks to the corpus) | `index --jobs 16`, release | 1.5 s (~80 photos/s) |
| 2026-11-22 | 1972 photos | `dupes --max-dist 6` | 0.03 s, 103 groups, 238 files, 214.1 MiB |
| 2026-11-23 | a copy of the corpus DB, 2230 files | `dupes --max-dist 6`, release | 0.017–0.025 s, the same 103 groups, 238 files, 214.1 MiB |
| 2026-11-24 | a copy of the corpus DB, 2230 files | `dupes --max-dist 6`, release, English report (M21.6) | 0.023 s, the same 103 groups, 238 files, 214.1 MiB — translating strings did not touch the logic |
| 2026-11-24 | the same DB | `stats` in both languages (M21.6) | 2230 files, 21.2 GiB, 258 videos, 3:19:46; the numbers match, only labels and units change (`ГиБ`/`GiB`) |
| 2026-11-23 | synthetic 20k hashes, pairs differing by 1 bit | `find_groups` release test, `max_dist 6` | 0.082 s, 10 000 groups, test peak RSS 27.1 MB |
| 2026-11-23 | synthetic 50k hashes, pairs differing by 1 bit | `find_groups` release test, `max_dist 6` | 0.446 s, 25 000 groups, test peak RSS 48.2 MB |
| 2026-11-23 | synthetic 20k / 50k hashes | the rejected BK-tree, release test | 2.58 s / 17.2 s (a non-working variant, ADR 0038) |
| 2026-11-22 | 1971 photos with previews (corpus 2230) | `embed --jobs 8 --batch 8`, release | 66.9 s (34 ms/photo), 0 errors, vectors 3.85 MiB, 13 797 tags, model 217.5 MiB |
| 2026-11-22 | the same corpus | repeated `embed` | 0.025 s: 1971 skipped by sha256 |
| 2026-11-22 | 20 120 vectors (1971 real + synthetic) | `search "кошка" --repeat 4` | 48–51 ms per query, including reading 40 MiB from SQLite |
| 2026-11-22 | 1971 photos, 30 clusters | `clusters --k 30` | 1.6 s, a report of 30 clusters × 12 examples |
| 2026-11-22 | 122 files | `index --jobs 8`, **debug** | 48 s — a debug build is unusable for images |
| 2026-11-22 | 2230 files, 21.2 GiB, incl. 258 videos (17.4 GiB) | `index --jobs 16`, release, with ffmpeg | 84.7 s (+20 s over the base), 1 error (the known broken JPEG), DB 1.3 MB, previews 33 MB (+4 MB for covers) |
| 2026-11-22 | 258 videos | `ffprobe` + a 320 px cover frame | 258/258 with a preview, dHash and duration; 3:19:46 in total; 0 ffmpeg failures |
| 2026-11-22 | 3 videos (original + transcode + an unrelated one) | `dupes --max-dist 6` | the transcode glued to the original: 1 group, Δ2, 1.4 MiB of "extra" |
| 2026-11-22 | corpus 2230 files, photos + 258 videos | `embed --jobs 8 --batch 8` | 2229/2229 in 77.3 s (34.7 ms/file), 0 errors, vectors 4.35 MiB, 15 603 tags, DB 12 MB |
| 2026-11-22 | the same DB, 2229 vectors | `search "торт"` (the model already loaded) | 11 ms, videos and photos with cake first |
| 2026-11-22 | 2229 files, k=30 | `clusters --k 30` | 1.0 s |
| 2026-11-22 | network, 155 MB | `models download --id clip-vit-b32-en --yes` | 18.8 s, 148.6 MiB, the sha256 of all 3 files matched |
| 2026-11-22 | limit 100 MiB | `models download` | both models rejected by size, an error with the numbers |
| 2026-11-22 | limit 160 MiB, a non-existent model requested | `models download --id nonexistent --yes` | `clip-vit-b32-en` (148.6 MiB) picked and verified |
| 2026-11-22 | 1972 corpus snapshots | `ocr --dry-run` | 435 candidates: no EXIF camera or a confident "document"/"screenshot" tag; 1 ms |
| 2026-11-22 | 435 candidates (tesseract 5.5.4, rus+eng) | `ocr --jobs 8`, release | 106.2 s (0.24 s/file), 434/435 (1 known broken JPEG), 66 444 characters in 146 files |
| 2026-11-22 | 435 candidates | `ocr --jobs 4`, release | 169.8 s — 1.6× slower, the same text (66 444 characters) |
| 2026-11-22 | 434 recognized texts | repeated `ocr`, release | 0.0 s, 434 skipped by sha256 |
| 2026-11-22 | 434 texts, 66 444 characters | `search --text` ("сбербанк", "счет-фактура", "2023") | 2–3 ms per query |
| 2026-11-22 | DB of 2230 files | before / after OCR | 12.4 → 12.7 MB (+276 KiB: text and FTS5) |
| 2026-11-22 | 10 documents | quality by eye | a Sberbank receipt, an invoice and a book page read in full; a price list with glare — partially |
| 2026-11-22 | 1972 corpus snapshots | `faces --jobs 4` (SCRFD+ArcFace, threshold 0.45) | 630.2 s, 1972/1972 scanned (1 error — a broken JPEG), 2498 faces in 856 snapshots, 617 groups, DB 11.1 → 22 MB, face crops 11 MB |
| 2026-11-22 | 2498 faces | `faces --recluster --threshold 0.45` | 1.2 s, 617 groups; the largest 362, 252 and 225 faces |
| 2026-11-22 | 2498 faces | threshold 0.40 / 0.50 / 0.60 | 534 / 710 / 1006 groups — the threshold changes the glue; labels and manual splits stay pinned |
| 2026-11-22 | network 182.4 MiB | `faces download --yes` | 31.3 s, the sha256 of both files matched |
| 2026-11-22 | 2230 files, 21.2 GiB | `organize --out /tmp/show-day` (dry run) | 0.017 s, 2230 files with a date, 0 without, 573 day directories |
| 2026-11-22 | the same corpus | `organize --by month` (dry run) | 0.019 s, 76 month directories |
| 2026-11-22 | the same corpus | `organize --by event` (dry run) | 0.021 s, 576 directories: 573 days + 3 places, 7 snapshots with GPS |
| 2026-11-22 | the same corpus, template `{date}_{time}_{camera}_{tag}_{orig}` | `organize --name …` (dry run) | 0.037 s; tags (13 797 rows) are read only under `{tag}`; an empty camera/tag leaves no `__` |
| 2026-11-22 | the same corpus | `organize --apply` (hardlink) | 2230 links in 0.065 s, 0 errors, 583 directories; the inode matches the original, link count 2, 0 bytes used |
| 2026-11-22 | DB copy, 135 snapshots marked extra by the duplicate plan | `organize --exclude-dup` (dry run) | 0.015 s: 2095 included, 135 excluded |
| 2026-11-22 | corpus 2230 files, 21.2 GiB, two reflink copies | `verify --jobs 8`, release | 19.9 s; 2230/2230 matched, sha256 read 2 × 21.2 GiB, 0 errors |
| 2026-11-22 | the same corpus with 1 changed, 1 appended, 1 deleted and 1 extra file | `verify --jobs 8`, release | 16.1 s; 2227 matched, size 1, content 1, only in A 1, only in B 1; code 1 |
| 2026-11-22 | corpus 2230 files, 21.2 GiB | `manifest --out corpus.sha256 --jobs 8`, release | 10.1 s; 2230 lines, file 193 KiB, 0 errors |
| 2026-11-22 | the same manifest, 2230 lines | `verify --manifest corpus.sha256 --jobs 8` | 11.4 s; 2230/2230 matched; `sha256sum -c` reads the manifest without errors |
| 2026-11-22 | the corpus manifest against a copy with 1 changed, 1 appended, 1 deleted and 1 extra file | `verify --manifest` | 8.9 s; 2227 matched, 2 changed, 1 missing from the directory, 1 missing from the manifest; code 1 |
| 2026-11-23 | 2230 files, 21.2 GiB | `manifest --out /tmp/...sha256`, release | 8.9 s; 2230 lines, 196 789 B, 0 errors |
| 2026-11-23 | the same corpus and manifest | `verify --manifest`, release | 10.0 s; 2230/2230 matched; code 0 |
| 2026-11-23 | a copy of the real DB (2230 files), deadline overdue by a day | `gui --db /tmp/...` under `timeout 6` | the banner "Time to check the archive", no auto-start; code 124, no crashes |
| 2026-11-23 | network, SigLIP base 224 | `models download --id siglip-base-224-en --yes` | 36.7 s, 3 files, 203.5 MiB, the sha256 of all matched |
| 2026-11-23 | corpus 2227 files (2 in the trash) | `embed --refresh --jobs 8 --batch 8`, release, SigLIP | 418.2 s (0.188 s/file, one 224 frame), 2227/2227, 0 errors; vectors 6.8 MiB, DB 25.4 → 40.1 MB together with the CLIP vectors |
| 2026-11-23 | 2227 SigLIP vectors | `embed --retag` | 2.4 s, 14 tags per model, the tags of both models in the DB (31 206 + 31 178) |
| 2026-11-23 | 2227 SigLIP vectors | `search` (the model loaded), 3 queries | 35–40 ms per query; the relevant top frames; "red/blue" on control squares — the right order |
| 2026-11-23 | 2227 SigLIP vectors | `clusters --k 30` | 1.5 s, a report of 30 clusters × 12 examples |
| 2026-11-23 | 640×480 Baseline, 300 frames | `play --decode-only` | 331.5 fps, RGBA conversion 0.5 ms/frame |
| 2026-11-23 | 1280×720 Baseline, 153 frames | `play --decode-only` | 71.6 fps, conversion 1.0 ms/frame |
| 2026-11-23 | 1920×1080 Baseline, 300 frames | `play --decode-only` | 49.9 fps, conversion 2.6 ms/frame |
| 2026-11-23 | 2520×1080 High, 300 frames | `play --decode-only` | 27.7 fps, conversion 2.9 ms/frame |
| 2026-11-23 | HEVC Main 1920×1080, 140 frames | `play --decode-only` | 25.3 fps, conversion 2.9 ms/frame |
| 2026-11-23 | 1920×1080, 30 fps, 900 frames | `play` (built-in player, with sound) | 29.8 fps — real time, the sound plays, position 29.95 s in 30.2 s |
| 2026-11-23 | 1280×720, 9 fps source, 150 frames | `play` (built-in player) | 9.2 fps — exactly real time |
| 2026-11-23 | 2520×1080 High, 30 fps, 200 frames | `play` (built-in player, with sound) | 22.9 fps: decode 27.7 fps, the lag is capped at 0.5 s, the sound stays |
| 2026-11-23 | the same file before the fix (single decode thread) | `play` | 6.7–11 fps, the sound and the picture "barely moved" |
| 2026-11-23 | 1920×1080, seek to 10 s | `play --seek 10 --frames 60` | first frame 0.11 s, position 11.96 s, 60 frames in 2.23 s |
| 2026-11-23 | exit after 5 frames | `play --frames 5` | 0.42 s — `stop` no longer waits for the threads |
| 2026-11-23 | 1920×1080, 100 frames | `play --decode-only`, **plain debug** | 2.2 fps — `cargo run` without the profile fix gives a slideshow |
| 2026-11-23 | the same file, 300 frames | `play --decode-only`, dev profile (`opt-level` 1 / 3) | 39.0 fps; presentation with sound — 29.2 fps |
| 2026-11-23 | a 2520×1080 frame against `ffmpeg` | `play --dump` + PPM | orientation and colour matched: mean \|Δ\| per channel 0.63, max 3 |
| 2026-11-23 | `8.jpg`, CLIP ViT-B/32 multilingual, 224 px | centre crop vs the whole frame (letterbox), one frame | centre: document 0.267 / furniture 0.254; whole frame: furniture 0.254 / document 0.252. Preliminary diagnostics; the rerun below refined the conclusion — the crop is necessary but not sufficient |
| 2026-11-23 | `8.jpg` 433×800, CLIP ViT-B/32 multilingual | centre / whole frame / ensemble, full frame | centre: screenshot 0.278 / document 0.275 / interior 0.271 / furniture 0.257; whole: interior 0.274 / furniture 0.262 / screenshot 0.261 / document 0.257; ensemble: interior 0.278 / screenshot 0.275 / document 0.272 / furniture 0.265. The crop pushes "document" down, but "furniture" does not become first — M15.3 and M15.5 are needed |
| 2026-11-23 | corpus 2229 files, two frames per snapshot | `embed --refresh --jobs 8 --batch 8` | 176.6 s (79 ms/file, 2.3× over 77.3 s), 0 errors; "furniture" ≥0.22: 717→1029; top-1 "document" 266→248; confident tag 1284→1285; for 1263 of the 1284 old confident ones the top-1 is the same (98.4%); vectors 4.35 MiB, the DB did not grow |
| 2026-11-23 | a copy of the real DB, 2230 files, 25.4 MB | opening `albums list` (schema migration 4 → 5) | data intact: 2230 files; DB 25 403 392 → 25 411 584 B (+8 KiB for two tables) |
| 2026-11-23 | the same DB, a 3-level tree: "Дача 2024 → Май → Неделя 1", 3 more nodes | `albums add --id 2` with 500 paths | 25 ms, 500 added, positions 0..499; DB 25 411 584 → 25 440 256 B (+28 KiB) |
| 2026-11-23 | the same 500 rows | repeated `albums add` | 19 ms, 0 added, "already had 500"; the order and the DB did not change |
| 2026-11-23 | a copy of the real DB, a 3-level tree, 500 files (2.4 GiB), `/tmp` | `export --album 1 --out /tmp/m20-500a` (dry run) | 14 ms; 4 directories, 500 files, 2.4 GiB, 0 collisions, 0 long paths |
| 2026-11-23 | the same 500 files, an empty target | `export --apply` | 2045 ms, 500 copies, 2.4 GiB, 0 errors; the inode differs, sha256 matched; nesting `Дача_2024/Май/Неделя_1` |
| 2026-11-23 | the same target after the first export | repeated `export --apply` | 20 ms: 0 exported, 500 skipped, 500 files in the target; the cache in `exports/` — 500 lines |
| 2026-11-23 | a copy of the real DB, 2230 files (21.2 GiB) in one album | `export --album 5 --out ~/pctest-m20-all` (dry run) | 21 ms; 1 directory, 2230 files, 21.2 GiB |
| 2026-11-23 | the same 2230 files, an empty target | `export --apply` | 111 ms, 2230 copies, 21.2 GiB, 0 errors; the FS gave `copy_file_range` (reflink/extent copy), on a FS without it the time will be closer to writing the volume |
| 2026-11-23 | the same target | repeated `export --apply` | 45 ms: 0 exported, 2230 skipped, 2230 files in the target; 5 checked copies — sha256 matched, the inode is different |
| 2026-11-23 | a copy of the real DB, 2229 vectors, CLIP ViT-B/32 multilingual | `tags --add "Шкаф" --prompt …` + `embed --retag` | 1.0–1.2 s to recompute the weights of all 2229 files (the model already on disk), the photos were not read; 15 tags in the DB, "Шкаф" 0.187–0.292, top-1 for 218 snapshots |
| 2026-11-23 | the same 15 tags, "Шкаф" | percentile 70% (`tag_show_pct`) | threshold 0.2454, 669 snapshots pass — the same as the other tags at the same percentile |
| 2026-11-23 | the phone corpus, 2229 files; 145 with recognized text, 1655 photos with a camera and no text | prompts v1 (1 per label) → v2 (2–3 common templates, the best weight), `embed --retag` on DB copies | confident 1285 (57.6%) → 1242 (55.7%); top-1 the same for 1855 (83.2%); "document" in top-3 804 → 534, "furniture" 392 → 407, "interior" 849 → 905; a false "document/screenshot" on photos with a camera 270/1655 (16.3%) → 225/1655 (13.6%), on snapshots with text 123/145 (84.8%) — no losses |
| 2026-11-23 | "день рожденья", 110 files (a second independent directory), CLIP ViT-B/32 multilingual | the same: v1 → v2 | confident 66 (60.0%) → 69 (62.7%); top-1 the same for 95 (86.4%); "document" in top-3 38 → 21, "screenshot" 39 → 38; `8.jpg` of the phone corpus: document 0.274 / furniture 0.273 — "not sure" (gap 0.001) |
| 2026-11-24 | the phone corpus (2229 files) + "день рожденья" (111), one `/tmp` DB, 2341 rows | `index --jobs 16`, release | 68.8 s + 4.1 s, 1 error (the known broken JPEG), 23.3 GiB |
| 2026-11-24 | the same DB, 374 OCR candidates | `ocr --jobs 8` | 373 recognized, 142 with text, 68 218 characters, 83.1 s, 1 error |
| 2026-11-24 | the same DB, 2340 `(file, model)` pairs | `embed --jobs 8`, CLIP ViT-B/32 multilingual | 147 s (0.063 s/file, two frames), 32760 tags, vectors 4.6 MiB |
| 2026-11-24 | the same DB | `embed --jobs 8`, SigLIP 2 base 224 multilingual | 398.8 s (0.170 s/file, one frame), 0 errors, vectors 6.9 MiB — 2.7× CLIP |
| 2026-11-24 | the same DB | `embed --jobs 8`, SigLIP base 224 English | 404.5 s (0.173 s/file), 0 errors, vectors 6.9 MiB |
| 2026-11-24 | the same DB, 4 models' vectors and tags | DB size | 62.8 MB (vectors 18.4 MiB, tags 131 040 rows) |
| 2026-11-24 | the same DB, stored vectors | `embed --retag` | 3.5 s (SigLIP 2) and 2.1 s (SigLIP 1) for 2340 files — the photos are not read |
| 2026-11-24 | the corpus + "день рожденья", 2340 files, `tag_show` 0.22 / `tag_margin` 0.01 | median best tag / median lead / confident / documents with text caught / false "document" on photos without text | CLIP: 0.263 / 0.0118 / 55.6% / 85.9% / 3.3%; SigLIP 2 calibrated: 0.263 / 0.0118 / 55.3% / 69.0% / 9.7%; SigLIP 1 calibrated: 0.262 / 0.0119 / 55.6% / 53.5% / 1.0% |
| 2026-11-24 | the same files, both directories separately | the same metrics split by folder | the picture repeats in each folder: CLIP 55.4%/61.3% confident, SigLIP 2 54.8%/64.0% — the calibration does not depend on one folder |
| 2026-11-24 | 142 shots with recognized text, all three models | agreement of the confident label | CLIP and SigLIP 2 are both confident on 815 files and agree on 629 (77.2%) |
| 2026-11-24 | weights of SigLIP 2 (`onnx-community/siglip2-base-patch16-224-ONNX`) | download over HTTPS with sha256 | 412 354 647 B = 393.3 MiB in 83 s (vision 90.2 MiB, text 270.3 MiB, tokenizer 32.8 MiB) |
| 2026-11-24 | 120 shots of `Фотографии с телефона` (of 1969 eligible), labelled blind by the reviewer | `eval --labels`, CLIP ViT-B/32 multilingual, two frames | dictionary fits 68.3 % of the shots; top-1 70/82 = 85.4 %, top-3 80/82 = 97.6 %; confident tag right in 55/69 = 79.7 %; confidently wrong on “other” 14 of 38 (with a second acceptable label on 14 shots) |
| 2026-11-24 | 120 shots of `фото с Wats app от Лизы` (of 289 eligible), the same protocol | `eval --labels` | dictionary fits 71.7 %; top-1 71/86 = 82.6 %, top-3 84/86 = 97.7 %; confident tag right in 49/62 = 79.0 %; confidently wrong on “other” 13 of 34 (a second label allowed on 22 shots) |
| 2026-11-24 | 13 labelled “furniture” shots of the phone corpus (of 120) | percentile filter of the tag, whole index 2229 files | 70 %: found 13/13, threshold 0.235, the filter shows 676 of 2229 shots; 100 %: found 0/13, threshold 0.306 — by construction it keeps the single strongest shot of the tag |
| 2026-11-24 | phone corpus 2231 files | `embed --refresh --jobs 8 --batch 8`, release, CLIP multilingual | 126.1 s (56.5 ms/file, two frames), 0 errors, DB 30 MB together with OCR and faces |
| 2026-11-24 | `фото с Wats app от Лизы`, 289 files, 49.1 MiB | `index --jobs 16` + `embed --refresh` | indexing 1.8 s, embedding 16.7 s (57.8 ms/file), DB 2.3 MB, previews in the cache |
| 2026-11-24 | phone corpus, 2231 files with tags, 145 with recognized text, `/tmp` bench DB (M15.6 tail) | `embed --refresh`, SigLIP 2 int8 vision + int8 text, release | 510.0 s; 55.2 % confident tags, 69.0 % (100/145) of the documents with text caught, false “document” on images without text 10.0 % (183/1828); model 393.3 MiB |
| 2026-11-24 | the same DB and the same image vectors | temporary int8 vision + fp16 text, `embed --retag` | 8.3 s including the model load; 55.8 % confident, 64.8 % (94/145) documents caught, false “document” 12.7 % (232/1828); model 661.6 MiB |
| 2026-11-24 | the same files, image vectors recomputed | temporary fp16 vision + fp16 text, `embed --refresh` | 528.7 s; 55.4 % confident, 49.0 % (71/145) documents caught, false “document” 3.6 % (65/1828); model 748.9 MiB |
| 2026-11-24 | each of the three variants, the same DB | process-level `search "документ"` | 2.8–4.6 s int8, 4.2–5.1 s int8+fp16 text, 3.9–4.0 s fp16 — dominated by the sha256 of the weight files and the ONNX session load; the query itself is milliseconds |
| 2026-11-24 | a copy of the real DB, 2232 files, 1240×840 headless frames (M22.2b) | 160 frames of continuous scrolling over the grid: 80 wheel notches and a 80-frame trackpad gesture with the coast (release, `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored grid_scroll_measurement`) | p50 6.4–6.7 ms (149–157 fps), p95 6.6–6.9 ms (145–152 fps), p99 6.7–7.4 ms over six runs — layout, culling and preview decoding stay far below the 16.7 ms of 60 fps; a wheel notch is 280 px (a third of the window), a short trackpad flick coasts 274 px in 81 frames |
| 2026-11-25 | the real DB, 2232 files, 1240×840 headless frames (M22.4) | one wheel notch over the grouped grid, then 24 frames (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored sticky_heading_measurement`) | the group heading "октябрь 2026" is drawn at y 132 on the first screen and at y 132 after the notch — pinned at the top edge of the grid area (the owner's settings keep "Flat", so the bench switches to "By months" itself) |
| 2026-11-25 | the same DB, the code with the pinned heading | the 160-frame scrolling measurement of 2026-11-24, six runs (`… --ignored grid_scroll_measurement`) | p50 6.9–7.0 ms (142–148 fps), p95 8.9–9.6 ms, p99 11.2–13.7 ms; the same DB on the code before the change (a stash of `crates/photocat-ui/src/app.rs`) gave p50 6.77 ms, p95 9.75 ms, p99 12.24 ms — one rect and one text row per frame stay below the noise |
| 2026-11-25 | the real DB, 2232 files, 1240×840 headless frames (M22.5) | 16 frames in the calendar's year layer, then 16 in the month layer (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored calendar_measurement`) | year layer p50 5.56 ms (180 fps), p95 5.65 ms, p99 5.65 ms; month layer p50 5.85–5.90 ms (169–171 fps), p95 6.26–7.39 ms — twelve covers, 31 day cells and the preview budget stay inside a 60 fps frame; the whole year layer fits a 1240×840 window (December's card at y 442) |
| 2026-11-25 | a copy of the real DB, 2232 files, 1240×840 headless frames (M22.6) | an album with eight sub-album cards over real previews, 16 frames of the Albums view (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored albums_measurement`) | p50 6.94–7.51 ms (133–144 fps), p95 7.18–7.99 ms over four runs — eight covers and the snapshot grid stay inside a 60 fps frame; the cards end above the grid and three snapshot tiles are drawn under them, so the card area never eats the album's files |
| 2026-11-25 | the real DB, 2232 files, 1240×840 headless frames (M22.7) | the full screen on the day with most snapshots (2019-12-17: 16 in the series strip), one face on the frame, 16 frames with the inspector off and 16 with it on (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored viewer_measurement`) | over four runs without the inspector p50 6.91–8.65 ms (116–145 fps), p95 7.73–10.45 ms; with the inspector p50 6.89–7.89 ms (127–145 fps), p95 9.47–11.46 ms — the header, the tools row, the frame, the face chips, sixteen 64×48 strip thumbnails and (with the inspector) the whole file card stay inside a 60 fps frame; the first version computed the series on every frame and cost p50 9.66 ms, so the series is computed on a file change now |
| 2026-11-25 | the real DB, 2232 files, 1240×840 headless frames (M22.8) | the settings dialog on its seven sections, 16 frames each after three warm-up frames (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored settings_measurement`) | p50 6.89–8.01 ms (125–145 fps), p95 ≤ 8.13 ms — the tag dictionary is the heaviest pane; the section list's caps line stands at y 168 and all seven rows fit the 620 px dialog. The grid pass of M22.2b repeats after the icons over four runs: p50 6.73–6.84 ms (146–149 fps), p95 ≤ 7.18 ms over 160 frames against the 6.4–6.7 ms of the code before them (one run on a busy machine: p95 8.50 ms) |
| 2026-11-25 | the real DB, 2232 files, 52 duplicate groups, 2498 faces, 1240×840 headless frames (M22.9) | 40 frames of each screen without a mock-up (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored screens_without_a_mock_up_measurement`) | duplicates p50 5.61–5.71 ms (175–178 fps), p95 ≤ 7.21 ms; faces p50 8.07–8.49 ms (118–124 fps), p95 ≤ 10.63 ms — the heaviest of the four, every face tile decodes its crop within the 8-per-frame budget; trash p50 5.08–5.13 ms (195–197 fps), p95 ≤ 6.96 ms; integrity p50 4.77 ms (210 fps), p95 ≤ 7.29 ms — the four screens stay far below the 16.7 ms of a 60 fps frame |
| 2026-11-25 | a copy of the real DB, 2232 files, an album with 500 files, 1240×840 headless frames (M22.10) | each dialog of the window, 16 frames after four warm-up frames (`PHOTOCAT_BENCH_DB=<a copy of the DB> cargo test --release -- --ignored dialogs_measurement`) | folder list p50 0.03 ms, p95 0.04 ms (the counted roots are cached: they cost 0.84 ms per frame before); picker p50 0.08 ms; storage 0.02 ms; album delete 0.02 ms; export with a 500-line plan p50 0.18 ms, p95 0.32 ms; trash 0.02 ms; settings p50 0.06 ms, p95 0.08 ms — a dialog costs a fraction of the 16.7 ms of a 60 fps frame, and the plan text is laid out once and comes from the galley cache afterwards |
| 2026-11-25 | both palettes of `ui/theme.rs::Theme` (M22.11) | `cargo test both_themes_pass_the_contrast_ratio` — the WCAG 2.1 ratio of every pair the screens paint; `every_screen_paints_only_the_tokens_of_its_theme` renders the grid, the four calendar layers, the albums and the full screen in both palettes | the light accent `#d97706` read 2.91:1 on the panel and 2.86:1 on the selection fill, now `#b45309` 4.58:1 and 4.51:1 (5.02:1 on the card, white on it 5.02:1); the dark danger word `#ef4444` was 4.34:1 on the card, now `#f45c5c` 5.07:1, the light one `#dc2626` 4.41:1 on the panel, now `#ba1a1a` 5.90:1; `text_med` 6.15–8.32:1, `text_dim` 3.63–4.88:1 on every ground, `accent_soft` composited for dark (amber 15 % over the card) 4.59:1 under the accent; the active navigation row moved from the `field` tone to the `card` one (accent 4.07:1 → 5.02:1 in light); on the real DB of 2232 files the four screens without a mock-up cost the same in the light palette as in the dark one — p50 duplicates 5.93 vs 5.72 ms, faces 8.46 vs 8.41, trash 5.25 vs 5.23, integrity 4.88 vs 4.90 (40 frames each, `--ignored screens_without_a_mock_up_measurement`), and no word, fill or line fell off either palette on real previews, tags and faces; `cargo test` 278 passed, `clippy` clean, `check.sh` 55 checks |
| 2026-11-25 | the real DB, 2232 files, headless frames at 1240×840 and 1691×1021 (M22.12) | the whole window with a selected file; every painted rectangle (`cargo test --release the_file_card_fits_the_right_panel`, plus a temporary helper for the two sizes) | the farthest right edge is 1240.0 in a 1240 px window and 1691.0 in a 1691 px one — nothing is painted outside the window; on the code before the fix the panel's frame reached 1253.5 at 1240 (13.5 px outside), because the own-tag row (a fixed 150 px field plus the word button) was wider than the 263 px card and egui widened the 280 px panel to fit it |

| 2026-11-24 | the old one-crate `src/` (now `crates/`) — 17 modules, 205 Russian message strings in ten of them (M23.5) | `cargo test --test source_language` after the conversion | 0 Russian messages left in test code; both probes fail the new check — an `assert!(…, "…")` message and an `expect("…")` text — while the compared data (`assert_eq!(t(Lang::Ru, "Settings"), "Настройки")`) passes; `cargo test` 236 + 3 passed, `clippy` clean |
| 2026-11-24 | 2230 files, 21.2 GiB (`Фотографии с телефона`), a `/tmp` bench DB | `index --jobs 16`, release, after the English conversion (M23.6) | 67.7 s, 1 error (the known broken JPEG), DB 1.4 MB, 2229 previews 28.1 MiB (24.4 photos + 3.8 video covers) |
| 2026-11-24 | the same corpus and DB | repeated `index --jobs 16` | 0.029 s, 2229 unchanged, the broken JPEG read again |
| 2026-11-24 | the same DB, 2230 files | `stats` under `lang=en` and `lang=ru` | the same numbers in both: 2230 files, 21.2 GiB, 258 videos, 3:19:46 in total, 1 without a dHash, 0 without a date; only the labels and the units differ (`КиБ`/`KiB`) |
| 2026-11-24 | the same DB | `dupes --max-dist 6` | 0.023–0.026 s, 101 groups, 234 files, 210.3 MiB — 2 groups fewer than the 103 of 2026-11-22, and the cause is the dHash (M22.2, ADR 0045), not the translation: an index of the same corpus by the code from before M22.2 (`51d6d78`) gives exactly 103 / 238 / 214.1 MiB, while the two lost pairs are portrait shots of one field taken 4 s apart, whose oriented hash differs by 14 and 7 bits against 5 and 3 on the sideways frame |
| 2026-11-24 | the same DB | `organize --by day/month/event` (dry run) | 0.021–0.023 s; 2230 files with a date, 0 without; 573 / 76 / 576 folders |
| 2026-11-24 | the same DB, 2229 files | `embed --jobs 8 --batch 8`, CLIP ViT-B/32 multilingual, two frames | 160.6 s (72 ms/file), 2229/2229, 0 errors, vectors 4.4 MiB (f32, 2048 B each), 31 206 tags (14 per file); the machine carried an unrelated build (load 9–14), the same operation on a quiet machine took 126.1 s on 2026-11-24 |
| 2026-11-24 | the same DB | repeated `embed` | 0.022 s, 2229 skipped by sha256 |
| 2026-11-24 | the same DB, 2229 vectors | `search` "cake" / "sea" / "document", the model already loaded | 10–11 ms per query, the expected frames first |
| 2026-11-24 | the same DB | `clusters --k 30` | 0.9 s, a report of 30 clusters × 12 examples |
| 2026-11-24 | the same DB, 1972 photos | `ocr --dry-run` | 357 candidates: 203 photos without a camera plus 154 whose confident tag is `document`/`screenshot`; the same DB under the pre-M23.6 code reported 203, because the dictionary was looked up by the empty `settings.model_id` and the tag branch of the heuristic was silently dead |
| 2026-11-24 | 357 candidates (tesseract 5.5.4, rus+eng) | `ocr --jobs 8`, release | 70.3 s (0.20 s/file), 356/357 (1 known broken JPEG), 66 584 characters in 138 files, 1 error |
| 2026-11-24 | the same DB, 356 recognized texts | repeated `ocr` and `search --text` ("сбербанк", "счет-фактура", "2023") | 0.09 s, 356 skipped by sha256; 1 ms per text query, the expected files first |
| 2026-11-24 | the same DB with CLIP and OCR | DB size | 16.0 MB (vectors 4.4 MiB, 31 206 tags, OCR 176 KiB + FTS5): +3.3 MB over the 12.7 MB of 2026-11-22, and the cause is `idx_tag_source` (M12) plus b-tree slack, not the text |
| 2026-11-24 | a copy of the bench DB | `gui` under `timeout 6`, `dupes`, `ocr --dry-run`, `models list` under `lang=en` and `lang=ru` | the window opens on the new DB and lives to the timeout (code 124, no output); every report prints the same numbers and the same order in both languages, only the labels and the units differ |
| 2026-11-24 | network, `clip-vit-b32-en`, a temp DB and models folder | `models download --id clip-vit-b32-en --yes` with the in-process client (`ureq` + `rustls`, ADR 0047) | 22.7 s for 148.6 MiB in 3 files, the sha256 of all three matched; the same download through `curl` on 2026-11-22 took 18.8 s, so the difference is the network; the release binary grew 85.1 → 87.6 MB |
| 2026-11-24 | a clean install: `XDG_CACHE_HOME=$(mktemp -d)`, no DB, no models, no settings (M24.1/M24.2 smoke) | `gui` under `timeout 6`, then `stats`, `models list`, `doctor`, `ocr --dry-run`, `settings` on the same cache | the window opens and lives to the timeout (code 124, no output) and writes `<cache>/photocat/photocat.db` (176 KiB with the seeded 14-tag dictionary) plus `thumbs/`; `lang=ru` is detected from the locale and stored; `stats` says 0 files, `models list` says "not downloaded" for all four and "over the limit" for SigLIP 2, `ocr --dry-run` finds 0 of 0 candidates, `doctor` lists the programs, no pass starts by itself. The smoke found a defect: the GUI read the default English and stored no language, while the CLI detected the locale — fixed by `app::first_lang` |
| 2026-11-26 | the real DB, 2232 files, 1240×840 headless frames (M22.15) | the 160-frame scrolling measurement of 2026-11-24 again, six runs (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored grid_scroll_measurement`) | p50 6.55–6.64 ms (151–153 fps), p95 6.72–7.19 ms, p99 6.90–12.48 ms — the per-picture clip rect and the larger source area of the cover crop cost nothing measurable against the 6.4–6.7 ms of the fitted tile |
| 2026-11-26 | the real DB, 2232 files, 1240×840 headless frames (M22.16) | the whole window with a selected file in both languages; every painted rectangle and word (`cargo test the_file_card_keeps_the_mock_ups_band_and_air`, plus a temporary dump of the panel's geometry) | the right panel now owns its 280 px (the default side-panel frame used to leave 8 px on each side, so the 1 px line stood 9 px inside and the card had 263 px): the header band is 279×44 px at y 31–75, the "×" 22×22 px at x 1206–1228, the file card 255 px wide at x 973–1228 — 12 px of air on both sides — and every word and rectangle of the panel stays inside the window in English and in Russian; the two card actions no longer wrap in Russian (a 20 px row) |
| 2026-11-26 | the real DB, 2232 files, 1240×840 headless frames (M22.21) | the Albums screen with eight sub-album cards, every card carrying a mosaic of four real previews (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored albums_measurement --nocapture`) | p50 7.38 ms (135 fps), p95 9.87 ms, p99 9.87 ms over 16 frames; the one-preview card of the same run before M22.21 was p50 7.41 ms / p95 12.40 ms, so three extra previews per card cost nothing measurable; the first sub-album card sits at y 686 and the snapshot grid keeps its place under it |
| 2026-11-26 | the real DB, 2232 files, 2498 faces in 617 groups, 1240×840 headless frames (M22.26) | 40 frames of each screen without a mock-up, the group list in the right panel with the best face of every group as its row icon (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored screens_without_a_mock_up_measurement`) | faces p50 10.27 ms (97 fps), p95 12.16 ms in the dark palette and p50 9.61 ms, p95 11.08 ms in the light one — up from the 8.07–8.49 ms of M22.9: that is the price of the 617-row list with a face icon on every row, still inside the 16.7 ms of a 60 fps frame; duplicates, trash and integrity stay at 5.1–6.1 ms, and no word, fill or line fell off either palette on the real previews and crops |
| 2026-11-26 | the real DB, 2232 files, 10 years (2016–2026), 1240×840 headless frames (M25.10) | 16 frames of the calendar's years layer and 16 of the months layer after four warm-up frames (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored calendar_measurement --nocapture`) | years layer p50 4.63 ms (216 fps), p95 4.91 ms; months layer p50 4.69 ms (213 fps), p95 5.17 ms — faster than M22.5's 5.56 / 5.85 ms because the pinned threshold had computed every tag's threshold twice per frame and now computes them once (`tag_counts`); the 10 year cards of the new layer put the oldest at y 436 and every card fits a 1240×840 window. The same pass measured the grid scroll again: p50 5.72 ms (175 fps), p95 6.14 ms — against M22.2b's 6.4–6.7 ms, so the panel rework of M25.1–M25.6 costs the grid nothing |
| 2026-11-26 | the real DB, 2232 files, 1240×840 headless frames (M25.11) | 16 frames of the calendar's weeks layer (the weeks touching May) and 16 of the days layer (Monday–Sunday) after four warm-up frames (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored calendar_measurement --nocapture`) | weeks layer p50 4.44 ms (225 fps), p95 4.58 ms; days layer p50 4.61 ms (217 fps), p95 4.74 ms — the four layers now cost the same 4.4–4.6 ms, well inside the 16.7 ms of a 60 fps frame |
| 2026-11-26 | the real DB, 2232 files, 1240×840 headless frames (M25.12) | the four calendar layers with the period's photos under the tiles, 16 frames each after four warm-up frames (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored calendar_measurement --nocapture`) | years p50 4.62 ms (216 fps), p95 5.46; months p50 4.83 ms (207 fps), p95 5.16; weeks p50 4.66 ms (214 fps), p95 5.06; days p50 13.66 ms (73 fps), p95 14.82 — the day layer is the heaviest because its period can hold a whole busy day of tiles, and it still stays inside the 16.7 ms of a 60 fps frame; the year layer, the acceptance's case, costs 4.62 ms with all of the year's files below it |
| 2026-11-26 | the real DB copied to `/tmp` (`roots` = `Фотографии с телефона` + `Pictures/wallpapers`), 2234 files, 21.2 GiB | `settings.roots_off = /home/alx/Pictures/wallpapers`, then `stats` under `lang=ru` and `index` on the switched-off root | the switched-off folder is named with its own count — 4 files, 4.8 MiB — the shown set is 2230 files, 21.2 GiB, the total stays 2234; `index` writes no row and says the folder is switched off, exit code 0; the rows, the tags and the previews of those 4 files are in the DB untouched and the folder comes back by the same switch with no pass |
| 2026-11-27 | this machine (Arch Linux, `ffmpeg` 9.0.2, `tesseract` 5.5.4 in `/usr/bin`) | `tools::find_all` with empty fields, release (`cargo test --release -- --ignored find_tools_measurement --nocapture`) | 106.7 ms for three programs, 3 of 3 start, all three found in `PATH` on the first candidate; the search of the standard places is not reached and costs nothing |
| 2026-11-27 | a copy of the real DB, 2232 files, 2498 faces in 617 groups, 1240×840 headless frames (M26.5) | the People screen in both palettes, 40 frames each (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored screens_without_a_mock_up_measurement`), then the settings dialog on its seven sections, 16 frames each (`… --ignored settings_measurement`) | faces p50 10.16 ms (98 fps), p95 12.83 ms in the dark palette and p50 10.11 ms, p95 12.09 ms in the light one — the same as the 10.27 / 9.61 ms of M22.26, so the model block (a state line, the licence at 10 px, no download row while the weights are in place) costs nothing measurable on top of the 617-row list; the dialog is seven sections now at p50 5.68–7.79 ms (128–176 fps), p95 ≤ 8.03 ms, the tag dictionary still the heaviest, the caps line at y 168 and all seven rows inside the 620 px frame |
| 2026-11-27 | 1240×840 headless frames, `pixels_per_point` 1.0 / 1.5 / 2.0 (M26.4) | the band of the top strip and its children, after a pass row appears and goes away (`cargo test the_top_strip_is_top_h_at_every_scale_and_never_ratchets`) | the strip is 32.0 px at all three scales, the search well 28 px and the "Tiles" pill 26 px; before the fix the strip was 42 px at rest, and one progress row took it to 100 px for good — the well and the pill filled the available height, so every pass row a run added was kept. With the one row pinned, a pass row only adds height while it runs |

| 2026-11-27 | the real DB, 2232 files, 1240×840 headless frames (M26.6) | the grid's scroll frames, 160 of them (`PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored grid_scroll_measurement`) | p50 5.51 ms (182 fps), p95 5.64, p99 5.70 — against the 5.72 ms of M25.10, so the ribbon's rows are not paid for: the row is measured before it is drawn, and each measuring pass (`ribbon_title_width`, `ribbon_controls_width` twice) lays a dozen widgets out on an invisible ui that paints nothing |
| 2026-11-27 | the real DB, 2232 files, 1240×840 headless frames (M26.7) | the grid's scroll frames, 160 of them, with the catalog pill in place of the path field and its two buttons (`… --ignored grid_scroll_measurement`), and the left panel's budget (`… --ignored panel_years_measurement --nocapture`) | p50 5.73 ms (175 fps), p95 6.16, p99 7.27 — inside the 5.51–5.72 ms of M26.6/M25.10, so the pill costs the grid nothing: it lays out two text lines and reads facts collected on `reload`, not on every frame. The pinned part now ends at 627 px (the threshold at y 588, the "Tags" heading at 652.5) — 33 px less than M25.6's 621 / 685.5, because one 40 px pill took the room of a field and two buttons; at the owner's 1021 px window the years land at 908 px instead of 941 |
| 2026-11-27 | a copy of the real DB in `/tmp`, 2234 files, 31 206 tags, 2498 faces, 435 OCR rows (M26.8) | `db::db_space` then `db::vacuum`, release (`PHOTOCAT_BENCH_DB=<copy> cargo test --release -- --ignored a_real_database_gives_its_free_pages_back --nocapture`) | 29.4 MiB → 25.9 MiB (30 793 728 → 27 140 096 B): 3.0 MiB of free pages (774 of 7518) given back in 0.086 s; `freelist_count` 0 afterwards, the rows intact — 2234 files, 31 206 tags, 2498 faces, 435 OCR rows, 2 albums, `PRAGMA integrity_check` ok; a second call reports the same numbers twice and touches nothing |
| 2026-11-27 | a copy of the real DB, 2234 files, 2498 faces in 621 groups, 5 of them named (Лиза 72, Настя 252, Ника 218, Федя 4, Ярослав 362) (M26.11) | `faces::match_named` on the copy, release, three passes in a row (`PHOTOCAT_BENCH_DB=<copy> cargo test --release -- --ignored a_real_archive_matches_a_named_person_quickly --nocapture`) | 1587 free faces against 908 named members: the closest free face sits 0.448 from a named person (p99 0.423, p95 0.345; 24 above 0.40, 74 above 0.35, 175 above 0.30), so the default `face_match` 0.50 matches **nothing** on this archive — the step is inert until the owner lowers the slider (at 0.30 the first pass matches 167 faces to 4 people, 8 left for a small lead, in 73 ms; the second pass matches 342 more, because the matched faces join the reference set of their group). Cost of one pass: 555 ms single-threaded → **73–80 ms** with `rayon` over the free faces (7×); the step runs only at the end of a rebuild, after a name and in `faces --recluster`, never per frame |
| 2026-11-27 | a clean install: `XDG_CACHE_HOME=$(mktemp -d)`, no DB, no models, no settings, locale `ru_RU.UTF-8` (M24.3) | the first command (`stats`), then `gui` under `timeout 6`, then `stats`, `models list`, `doctor`, `settings`, `ocr --dry-run`, `faces --dry-run`, `dupes` and `organize` (dry run) on the same cache | the DB appears in **13 ms** at `<cache>/photocat/photocat.db` — 176 KiB (180 224 B) with the seeded 14-tag dictionary — and `lang=ru` is stored; the window lives to the timeout (code 124, no output) and creates `thumbs/` next to the DB (before the pass it did not, though the acceptance criterion names it); "модель не скачана", "теги ещё не посчитаны…", "Добавьте каталог кнопкой «+»…" and the amber warning mark are drawn, no pass starts by itself; `stats` 0 files, `models list` three "не скачана" + SigLIP 2 "сверх лимита", `ocr --dry-run` 0 of 0, `faces --dry-run` names the missing face model |
| 2026-11-27 | 120 files copied from `день рожденья` + `январь 2018` (104 JPG, 14 MP4, 1 GIF, 1 TIFF; 2.1 GiB) in a clean cache with no model (M24.3) | `index`, `stats`, `dupes`, `organize` (dry run), `embed` and `search` with no model | **4.7 s**, 120/120, 0 errors, 119 previews 1.9 MiB, DB 220 KiB; `stats` 14 videos / 1.8 GiB + 106 images / 306.6 MiB, none without a date; `dupes` 2 groups / 4 files / 2.9 MiB; 56 day folders over 2017–2026; `embed` and `search` refuse with the models path and the `models download` command — no broken pass |
| 2026-11-27 | the same 120 files, a temp models folder, real network, then a dead proxy (`HTTPS_PROXY=http://127.0.0.1:9`) in a fresh cache (M24.3) | `models download --id clip-vit-b32-multilingual --yes`, then `embed` and `search "cake"` / `search "торт"`; with the proxy: `models download --id clip-vit-b32-en --yes` | online: **35.5 s** for **217.5 MiB** in 4 files, every sha256 matched (~6.1 MiB/s), `embed` 120/120 in **10.7 s**, `search` 30 results in 9 ms and `торт` 5 in 10 ms; offline: 36 s of three attempts per address over the compatible models, then one message naming each URL and attempt plus "SigLIP 2 … bigger than the limit", no partial file left in the models folder, `stats` and `models list` keep working |
| 2026-11-27 | this machine with `PATH` pointing at an empty folder — no `ffmpeg`, `ffprobe`, `tesseract` — a fresh cache (M24.3) | `doctor`, `index` of 5 photos + 2 videos, `ocr --dry-run`, `ocr`, `models download --id clip-vit-b32-en --yes`, the GUI | `doctor` names every program "не работает … No such file or directory" and what is lost; the index takes **0.2 s**, 7/7 rows, 2 errors ("видео без превью … running ffprobe …"), the videos without dHash and duration, the photos intact; `ocr --dry-run` names tesseract as not found and `ocr` refuses with the message; **148.6 MiB** of the English CLIP model downloaded with no program at all (the in-process client, ADR 0047); the window opens with the warning mark, the grid, "Без превью · 2" and the People block's disabled download with its consent line; `photocat stats \| head -2` used to panic with "failed printing to stdout: Broken pipe (os error 32)" and exits 0 now |
| 2026-11-27 | a copy of the real DB, 2234 files, 2498 faces in 621 groups, 6 named people (Лиза 72, Настя 252, Ника 163, Федя 59, Саша 70, Ярослав 362) (M26.16/M26.17) | `faces --dry-run` at `face_match` 0.50 and 0.40, then `faces --recluster` and `faces --quarantine` on the copy, release | at 0.50 nothing is proposed (the closest free face is 0.448); at 0.40 the plan proposes **23 faces to 5 named people**, 1 left for a small lead and 1493 farther, in **82 ms** of wall clock; `faces --recluster` rewrites the same 23 proposals in **0.545 s** (621 groups, 9 pinned) and moves no face; `faces --quarantine` lists them with the person and the cosine, `faces confirm --id N` joins one and pins it, and the next dry run offers 22 |
| 2026-11-27 | 1240×840 headless frames, a People page with one named group (M26.16) | the position of the open group's first row on the page (`cargo test the_people_page_keeps_its_thresholds_behind_one_switch`) | the settings block is three lines and one row of actions: with the thresholds closed the group's name field stands at **y 255.5** (the group heading at 223), with them open at 379.5 — the three sliders cost 124 px **only** while "Tuning" is pressed, and the switch itself carries `0.45 / 0.50 / 0.03`; the plan line under the sliders is a background dry run and never a per-frame computation |
| 2026-11-30 | the repository after M27.8 (8 crates, 181 files under `crates/*/src`) | `cargo clean` then `cargo build --release`; `touch crates/photocat-ui/src/screens/grid.rs` then `cargo build --release`; `cargo test` cold and warm; `cargo test --test source_language`; `bash .pi/skills/enforce-architecture/scripts/check.sh`; `budget.awk` over every file | **52 104 lines in 17 files → 56 181 lines in 181 files** (an average file 3 065 → 310 lines; production 39 878, test code and comments/strings excluded), the biggest production file `crates/photocat-ml/src/embed/model.rs` at **697** lines, from the 28 895-line `app.rs`; `cargo build --release` **3 min 47 s** from scratch (226 s) and **8.8 s** incremental; `cargo test` **6 min 07 s** cold (367 s) and **7.4 s** warm, **370 passed, 18 ignored**; `cargo test --test source_language` 3 checks; `check.sh` **47 checks, 0 violations**, `BUDGET_EXEMPT` empty |
| 2026-11-30 | a copy of the corpus DB, 2 237 files, 2 498 faces, 637 groups | the writes of the window under 1240×840 frames (`tests/faces.rs`, M29.3) | the name save: the press **0.05 ms**, 10 frames while the thread ran, the worst **9.5 ms** — the answer frame, which reads the labels and the proposals; the full `reload` it replaced cost **198 ms** in one frame, most of it decoding the thumbnails again; an own tag **0.36 ms**, a decision on a duplicate **0.23 ms** |
| 2026-11-30 | a copy of the corpus DB, 2 235 files (`PHOTOCAT_BENCH_DB=<copy>`, release, `tests/busy.rs`, M29.4) | the headless frame of three screens (grid, People, Integrity with the settings dialog) at 1240×840 and 700×600 in both languages, with an index pass running | the worst frame is **4.37 / 4.30 ms** (English, 1240×840 / 700×600) and **4.35 / 4.18 ms** (Russian) — 4.18–4.41 ms across three runs; the guard costs the frame the four reasons it builds, **1.6 µs** for all four together; the reason is a string per blocked button, at most four a frame |
| 2026-11-30 | a headless frame at 1240×840 (`tests/shell.rs`, M29.2) | a failure in the status bar: a short one, then a 780-character one, with a pass running and after its report | the message is cut at the room the counters leave (260 px stay for them), and the 16 px “×” and the counters stay inside the window; a pass does not hide the message and the end of a pass does not erase it |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh cache and DB on the home disk for every run, release build (M29.5) | `index --jobs 16` before the change (HEAD `b197726`) and after it, two runs each, so the price of the `.part` + rename is measured and not guessed | **62.8 / 65.7 s** before, **59.6 / 60.8 s** after — the rename costs nothing measurable. An `fsync` per preview was measured too and rejected: **71.2 / 71.6 s** (+8–14 %), so only the copy of an original is flushed. A killed run leaves no half file: `SIGKILL` 12 s into a corpus index left 382 previews on disk and **1 `.part`**, every preview a decodable JPEG; the next run swept the part, kept 360 rows as "unchanged" and finished with **0 parts, 0 zero-length, 0 undecodable** previews. On btrfs a copy is a reflink: 200 album files, 1 425 MB, exported in **0.01 s** with the same tree and no part left |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh cache and DB on the home disk for every run, release build (M29.6) | `index --jobs 16` with the mark of the run written and moved, four runs; then `SIGKILL` 12 s into a run and the same pass again on the same cache | **67.7 / 63.0 / 61.8 / 62.9 s** against the **59.6–65.7 s** of the M29.5 runs — the mark (one `settings` upsert per batch, one per second when a resumed run writes no rows) costs nothing measurable. After the kill: **384 rows** in the file and `settings.index_run` = `{"count":384,"root":"…/Фотографии с телефона","started":"2026-11-30T13:48:41Z"}` — the count and the rows agree; the next run says **1 846 indexed + 384 unchanged** in 62.0 s and leaves no mark |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh cache and DB for every run, release build (M29.7) | the guard `crates/photocat/tests/archive_untouched.rs` (`--ignored`, `PHOTOCAT_BENCH_CORPUS`): snapshot every path, size, mtime and sha256, `SIGKILL` the index run at a random point, then the same pass again | **2 231 entries hashed in 18.7 s** (the folder plus 2 230 files, 21.2 GiB); the run killed at **737 rows** 38.3 s in; the archive identical and no `.part` beside an original; the next run **1 493 indexed + 737 unchanged + 1 error** (the known broken JPEG) in **38.8 s**, after which no `.part` and no `.tmp` is left anywhere under the tree or the cache. The two ordinary tests cost **9.2 s** of the suite |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh cache and DB for every run, release build (M29.1) | `photocat index` with one transaction for the whole run (the code before M29.1) and with `PHOTOCAT_INDEX_BATCH_HZ` 1, 10 and 100; in parallel a second connection repeats `UPDATE files SET decision='keep'` every 50 ms | the run **57.1 s** in one transaction, **56.6 s** at 1 batch a second, **55.7 s** at 10, **58.3 s** at 100 (+2.1 %); the competing write waits **1.04 / 0.11 / 0.02 s** at most with **0** refusals in 841 / 1 457 / 1 719 writes (before M29.1 every write in that window failed after `busy_timeout`); `SIGKILL` mid-run leaves `integrity_check` = `ok`, the committed rows in place and the next run reporting them as "unchanged" |
| 2026-11-30 | this machine (Arch Linux, 16 cores of an AMD CPU, 15.4 GiB RAM), release build (M30.1) | `MachineFacts::read()` a thousand times (`cargo test --release -- --ignored machine_facts_measurement --nocapture`) | **22.4 µs per read** (16 cores, 16 484 749 312 B total, 12 825 079 808 B available at that moment) — one `/proc/meminfo` read here, so reading at start and again on every opening of the Resources page costs a frame nothing; `doctor` prints the same numbers and the 80 % budget they resolve to (12 of 16 threads, 9.6 GiB of the 12.0 GiB available) |
| 2026-11-30 | this machine, release build (M30.2) | `MachineFacts::read()` a thousand times, now with the cgroup v2 `memory.max`/`memory.current` pair | **29.5 µs per read** (from 22.4 µs in M30.1): three more small reads, still nothing for a start and a page opening |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh DB in `/tmp`, release build (M30.2) | `index --jobs 8` in a systemd user scope with `MemorySwapMax=0`, peak RSS polled from `VmHWM` every 50 ms, three runs | **70.2 / 68.4 / 67.9 / 67.7 s** across four runs, **1 089 696 KiB** peak RSS (1.04 GiB) on the timed run that carried the poll, **0 B** of swap — the budget allowed 9.7 GiB and the pass never came near it (8 workers × 84–168 MB); CPU 498–505 s of user time over 68 s of wall clock = **7.3–7.4 cores** of 16, i.e. 46 % of the machine and well under the 80 % rule |
| 2026-11-30 | the same corpus and DB with CLIP multilingual, `--jobs 8 --batch 8` (M30.2) | `embed --refresh`, peak RSS from `VmHWM` | **93.5 s** for 2 229 files, **421 164 KiB** peak RSS (the 217.5 MiB model and the 8-preview batches), no swap |
| 2026-11-30 | the same corpus and DB, `--jobs 4` (M30.2) | `ocr`, peak RSS from `VmHWM` | **85.2 s**, 356 of 357 files, **400 368 KiB** peak RSS, no swap |
| 2026-11-30 | the quick corpus, 120 photos of the real archive (hard links), `--jobs 2` (M30.2) | `faces` on a fresh DB, peak RSS from `VmHWM` | **32.6 s**, 120/120 photos, 112 faces, 67 groups, **629 364 KiB** peak RSS (the 182.4 MiB face model plus two full frames), no swap. The full-corpus `faces` run is M30.5's row: a first attempt drove the machine into a freeze under `MemorySwapMax=0` after ~3 minutes and was not repeated |
| 2026-11-30 | Docker `archlinux:base-devel`, `--cpus 2 --memory 4g --memory-swap 4g`, the corpus mounted read-only (M30.2) | `doctor` and `index --jobs 8`, peak RSS from `VmHWM`, cgroup `memory.peak` and `memory.swap.peak` | the machine is seen as **2 cores · 4.0 GiB available** (cgroup v2), so the budget is **1 thread · 3.2 GiB**; the index takes **284.1 s** and peaks at **633 192 KiB** of RSS (618 MiB) with **0 B** of swap; 259 errors because the image has no `ffmpeg` (258 videos) and the corpus has one broken JPEG; the cgroup's `memory.peak` reaches the 4 GiB cap on page cache alone |
| 2026-11-30 | a systemd user scope with `MemoryMax=768M`, `taskset -c 0-7`, a fresh DB (M30.2) | `doctor` | **8 cores · 765.2 MiB available**, and the budget resolves to **3 threads · 612.2 MiB** instead of the 6 threads the cores alone would give: the memory lowers the thread count by itself, as the plan asks |
| 2026-11-30 | the owner's three files in `~/video`: `P1300517.AVI` (MJPG 640×480 30 fps, `pcm_u8`, 300 frames), `Лиза поёт бяки -буки.MOV` (MJPEG 160×120 15 fps, `yuvj422p`, `pcm_mulaw`, 588 frames), `2 156.MOV` (H.264 High L4.1 1920×1080 24 fps 17.1 Mbit/s, AAC, 2 887 frames) | `photocat play FILE --decode-only [--dump frame.ppm]` on the built-in player before and after M37.1/M37.2, release | AVI: `unknown video format` → **300/300** frames converted, 777–863 fps across three runs, 0.3 ms a frame; MJPEG MOV: **0/588** converted (a black window) → **588/588**, 3.9–7.0 kfps, 0.1 ms a frame; the AVI's first frame against ffmpeg's decode of the same frame: mean R/G/B **22.4 / 18.4 / 10.0** against **22.3 / 16.6 / 9.9**, at most **4 of 255** per pixel (before the JPEG full-range fix: 10.5 / 5.7 / 1.6, half the brightness). `2 156.MOV` unchanged by both changes |
| 2026-11-30 | `2 156.MOV` of the same folder (H.264 High 1080p 24 fps) | `photocat play` with the clock and without sound, on Linux and on the Windows `photocat.exe` of the 2026-11-27 Release under Wine | Linux: **52.2 fps** decode and **23.9 fps** presented; the Windows executable: **42.0 fps** decode and **23.9 fps** presented — both hold the 24 fps source; `ffmpeg` decodes the same file in **3.0 s** of wall time (40×, 12 threads). The stutter reported on the owner's Windows machine is therefore decode/presentation headroom, not the containers: M37.4 collects that machine's own numbers |
| 2026-11-30 | the owner's three files in `~/video` (AVI 8-bit PCM 8 kHz, MOV G.711 µ-law 8 kHz, MP4 AAC 1080p) | `photocat play FILE --frames N` with the clock and the sound, release, before and after M37.5 | AVI: `0.0 s` duration and every frame at PTS 0 — 129 frames in 11 s of wall time and a `last PTS` of 0.00 s — now **10.0 s** and **29.1 fps** for a 30 fps source with `last PTS 7.97 s`; MOV: `sound yes` with no decoder and `the sound is off` on every run — now a real G.711 decoder and no warning; the sound device with `BufferSize::Default` swallowed the whole ring in the first callback (`played` 480 001 samples for a 10 s file at 0.5 s of playback, ring 0), with 20 ms asked for `played` grows **24 000 samples per 0.5 s** (48 kHz, real time) and the ring keeps 4 s; `2 156.MOV` unchanged at 23.8 fps |
| 2026-11-30 | the owner's three files in `~/video`, release | `photocat play FILE --frames 240..300` after M37.4, the window's own renderer from `doctor` | per frame: AVI decode **1.6 ms** + RGBA **0.7 ms** at one frame every 33 ms (30.1 fps presented); MJPEG MOV **0.8 + 0.4 ms** every 67 ms (15.0 fps); H.264 1080p **17.8 + 1.2 ms** every 42 ms (23.8 fps, 45 % of one core). The renderer of this machine: `Vulkan · IntegratedGpu · Intel(R) Graphics (ADL GT2)` |
| 2026-11-30 | the corpus cache, **5 111 files** on disk (2 235 photos: 2 556 previews 32.9 MiB, 2 506 face crops 7.0 MiB, 24 model files, the DB 29.4 MiB); `settings_measurement` in `tests/settings.rs`, release (M31.4) | `db::db_space` + `storage::usage` — what “Settings → Storage” pays when the pane opens, measured once per visit | **13.0 ms** for the facts of the file and the four folder walks, **2.5 µs a file** (`walkdir` + one `metadata`); the two database rows read one number — `db_bytes` **30 793 728 B** = `file_bytes` **30 793 728 B**, 2.6 MiB of it free pages. The owner's archive (≈46 000 previews plus ~50 000 face crops) resolves to **≈0.2–0.3 s once per opening**, never per frame |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh cache and DB for every run, release build (M31.1) | `photocat index` with the `runs` row written in the same commit as the last batch; two cold runs | **63.0 s** and **68.9 s** (the 59.6–70.2 s spread of M29.5–M30.2, so the row costs nothing visible), 2 230 done, 1 error (the known broken JPEG); the row carries `threads 12`, `bytes 22 809 843 057`, `phases {"walk":0.002,"process":62.99,"write":0.0}`, `outcome done` and the CLI line as `detail`; a second unchanged run writes `done 1 / skipped 2 229` in 0.0 s; `SIGKILL` leaves `outcome interrupted` with no `finished_at` (the test of `index_batches`) |
| 2026-11-30 | a temporary catalogue with **50 runs** (a 200-character folder, one row opened) and an empty one, release (M31.2) | the frame of `App::reports_modal` at 1240×840, 900×700 and 700×600 — sixteen frames after four warm-up frames (`tests/reports.rs`) | **0.12 ms** p50 / 0.13 ms p95 at 1240×840, **0.10 / 0.13 ms** at 900×700, **0.09 / 0.10 ms** at 700×600; the window reads the rows once, when it opens, so a frame pays no query — only the column widths (four `mono_width` measurements over 50 rows) and the rows that are visible |
| 2026-11-30 | the corpus, 2 230 files / 21.2 GiB, a fresh cache and DB per run, release build (M31.2) | `index --jobs 16` with the row of the pass moving with every batch — done, total, bytes and seconds — two cold runs, then a `SIGKILL` 12 s in | **63.2 s** and **65.4 s** — inside the 59.6–70.2 s spread of M29.5–M31.1, so the `UPDATE` of the row (inside the transaction the batch commits anyway) costs nothing measurable; the killed run leaves `outcome interrupted`, `total 2230`, `done 371`, `bytes 3 390 260 507`, `seconds 11.0` and no `finished_at`, and the window shows it as “371/2230 · interrupted · 1859 left” |

| 2026-12-01 | the corpus, 2 230 files / 21.2 GiB, a fresh DB per run over the warm preview cache, release build (M32.1) | `index --jobs 16` on the code before the change and on the one-read code, five runs each, interleaved; peak RSS polled from `VmHWM` every 50 ms | **no measurable change**: medians **52.7 s** before and **52.6 s** after (ranges 51.8–60.5 s and 51.9–53.0 s); peak RSS **1 392 728 KiB → 1 267 232 KiB**. A photo's bytes are now read once and serve the hash, the frame and the EXIF facts (three reads before), and a file larger than one worker's share keeps the streaming path and is counted in the report. The premise of the milestone — the double read is worth up to 15 % — does not hold with a warm page cache: the second read is free and 85 % of a run is decoding and re-encoding (M32.5's target). What the change buys is two `open`s and one full read per file on a cold cache, a network share (M32.3) and Windows |

| 2026-12-01 | the corpus, 2 230 files / 21.2 GiB (1 972 photos, 258 videos), a fresh DB per run over the warm preview cache, release build (M32.2) | `index --jobs 16` with the pass split into a photo phase and a video phase, the writer flushing between them; a second connection reads the catalogue every 50 ms | three runs: **52.8 / 54.2 / 62.7 s** (inside the M32.1 range, so the split costs nothing); the report says **Фото: 1 972 файла (3.8 ГиБ) за 45.3–46.6 с · Видео: 258 файлов (17.4 ГиБ) за 7.3–8.5 с**; the first video row appears **46.5 s and 47.9 s** into its run, and at that moment the catalogue already holds **all 1 972 photos and no others** — the grid is complete while the videos are still ahead |

| 2026-12-01 | the corpus, 2 230 files / 21.2 GiB (1 972 photos, 258 videos), a fresh DB per run, release build (M32.5) | `index --jobs 16` with the preview, the dHash and the sharpness computed from a DCT-scaled frame (Linux: libjpeg-turbo at the 1/8…1/2 scale); four runs with the previews already cached, then one with a fresh `PHOTOCAT_CACHE`; `dupes --max-dist 6` on the new catalogue | **12.1 / 12.7 / 13.0 / 13.5 s** against the **52.6 s** of M32.1 (4.1×), the photo phase **5.3–5.5 s** against 45.3–46.6 s (8.5×), the video phase unchanged at 6.5–7.8 s; a cold preview cache **22.9 s** (1 972 previews written in the 5.6 s photo phase, 258 `ffmpeg` runs in 17.1 s), previews 33 MB, one error (the known broken JPEG). The 12 032×9 024 JPEG reports its own pixels while its frame is 1 504×1 128. The hashes changed as ADR 0061 says: **99 groups / 231 files / 213.1 MiB** against **101 / 234 / 210.3 MiB**, seven groups with another composition |

| 2026-12-01 | the corpus root on this machine (an SSD), release build (M32.3) | `core::media::probe` — one `Read` loop over eight files at most, 16 MiB at most, 2 s at most; then the same reading from `settings` by the next pass | **778.6 MiB/s** (15.9 MB in 19.4 ms, and 655.6 MiB/s on a second run of the same probe) → `Fast` → **12 readers**, the budget's threads; the second pass read the stored number and probed nothing; `doctor` prints `…/Фотографии с телефона: the medium reads 778.6 MiB/s · 12 threads`; the probe file's size and mtime are unchanged after it |

| 2026-12-01 | the corpus, 2 230 files / 21.2 GiB (1 972 photos, 258 videos), release build (M33.1) | `storage::preview_estimate` — 20 photos of the catalogue decoded at each profile with the encoder the pass writes with, then a real `index --jobs 16` into a fresh cache at two of them | a preview costs **320-q75 11 735 B** → 26.2 MB for the 2 234 files of the catalogue → **514 MiB** for the owner's 45 941 files; **320-q70 10 773 B** (−8.2 %) → 472 MiB; **256-q75 8 133 B** (−30.7 %) → 356 MiB; **480-q75 22 752 B** (+94 %) → 997 MiB. What the pass really wrote: `thumbs/320-q75/` **27 099 956 B / 2 229 files = 12 158 B** each and `thumbs/256-q70/` **17 162 275 B / 2 229 = 7 700 B** — the estimate is within 2–4 % of the disk. The estimate itself costs 0.31–0.39 s for 20 photos |
| 2026-12-01 | the corpus, 2 230 files / 21.2 GiB, a fresh DB, an empty preview cache, release build (M33.1) | `index --jobs 16` with the default profile, then again after the profile was changed to 256 px / quality 70 | a cold **320-q75** pass **32.7 s** (photos 6.6 s, videos 25.9 s with 258 `ffmpeg` cover frames); the same catalogue on 256-q70 **28.2 s**, **0 unchanged** — every file is rendered into the new folder while `thumbs/320-q75/` stays byte-for-byte; the pass that already has its profile skips **2 229 files in 0.5 s** (the one broken JPEG is read again) |
| 2026-12-01 | 20 corpus photos, 320 px on the long side, PIL 13 with libwebp against the JPEG the pass writes (M33.1) | `JPEG q75` / `WebP lossless` / `WebP q75` of the same frame | **11 190 B** / **68 752 B** (6.1× — 3.0 GiB against 490 MiB for 45 941 files) / **7 666 B** (−31 %). Lossless WebP is refused for its size (`image` 0.25 encodes no other), lossy needs libwebp, a C dependency the owner refused (ADR 0007, amendment) |
| 2026-12-01 | the corpus DB of 2 237 files, 2 233 CLIP vectors and 2 498 face vectors, 30 793 728 B (M33.2) | the payload of `embeddings.vec` and `faces.embedding` before and after the f16 migration, then a `VACUUM` of the same copy (the statement behind “Compact”) | a row **2 048 B → 1 024 B** both tables: `embeddings` **4 573 184 → 2 286 592 B**, `faces` **5 115 904 → 2 557 952 B** (−4.85 MB of payload). The file after its `VACUUM` **27 299 840 → 14 356 480 B** (−12 943 360 B, **−47.4 %**): the payload halves by 4.8 MB, so **8.1 MB of the win is the page packing** — one 2 KiB BLOB in a 4 KiB page became two rows of 1 KiB in the same page. Projected at the measured 1 024 B a row, the owner's 45 941 files hold ~49.6 MB of vectors instead of ~99.2 MB |
| 2026-12-01 | the corpus DB of 2 237 files, 31 262 tag rows, 14 labels, one source (M33.4) | `dbstat` per object and page before and after the schema-14 migration, then a `VACUUM` of the same copy | the text table and its three b-trees **2 043 904 + 2 035 712 + 1 544 192 + 823 296 = 6 447 104 B** for 31 262 rows — **206.2 B a row**; the integer table **679 936 B**, **21.75 B a row**, and no index beside it; the file after its `VACUUM` **14 356 480 → 9 109 504 B** (−36.6 %). Projected at 21.75 B, the owner's 643 000 rows take **14.0 MB (13.3 MiB)** instead of 132.6 MB (126.4 MiB) |
| 2026-12-01 | the same corpus DB, release build (M33.4) | a copy of the schema-13 file opened by `photocat stats --db` (the migration runs on `open`), then a second open of the migrated file | the rebuild of 31 262 rows takes **±18 ms** (25 ms with the migration inside the command against 7 ms for the next open); every `(file, label, weight, source)` triple is byte-identical to the text table (31 262 rows compared), `eval --labels a-phone` keeps top-1 85.4 %, top-3 97.6 % and confident 79.7 %, `search "торт"` the same files at 8 ms, `faces --list` and the `organize` dry run identical. `ocr --dry-run`, the one pass that reads every visible tag, takes **33 ms against 38 ms** with the old `idx_tag` in place — the scan of a 690 KB table is not slower than a scan of its copy |
| 2026-12-01 | the same corpus DB, release build (M33.2) | a copy of the schema-12 file opened by `photocat stats --db` (the migration runs on `open`) three times, then a second open of the migrated file | the rewrite of 4 731 vectors takes **30 / 35 / 37 ms**; the next open writes nothing and costs **5–8 ms**. `eval --labels a-phone` gives the same numbers before and after the migration — top-1 **85.4 %**, top-3 **97.6 %**, confident tag **79.7 %** (69 photos), “furniture” 13 of 13 at the 70 % percentile (threshold 0.235) — and `faces --list` is identical line for line (637 group lines, the same sizes). `search "торт" --repeat 6` finds the same three files with the same cosines to three decimals at **8 ms** a query either way; `embed --retag` over the migrated store rewrites the same **31 262** `(file, tag, source)` rows, every score within **5.3e-5** of the f32 value |

| 2026-12-01 | this machine (16 cores), release build (M34.3) | `photocat --check-updates` on a fresh DB (the `200` answer, no `ETag`) three times, then on the same DB (the `304` answer with `If-None-Match`) three times | **263 / 285 / 295 ms** for the first look and **249 / 274 / 284 ms** for “no news” — the TLS handshake and the DB open dominate, so a `304` costs the same as a `200` and saves only the rate limit. The answer `releases/latest` of `photocat` v0.1.0 is **15 464 B** (seven assets) in plain JSON; the body is read through a 256 KiB cap. The default daily mode makes **365 requests a year** per installation, a weekly one 52 |
| 2026-12-01 | the owner's cache on this machine: **9 250 files** (the corpus previews, the face crops, 24 model files, the DB 7 938 048 B, the models 1 204 451 811 B inside the same cache folder) (M34.8) | `App::open_about` — the one walk the “About” card does when it opens: `metadata` of the database, a recursive size of the cache and of the models folder, `PRAGMA user_version` | **38.8 ms** once per opening, **4.2 µs a file**; the card then sits on the numbers and costs no read and no request per frame. The chip in the status bar reads a `Release` parsed once when the rows are reloaded (`App::available_update`), so a frame measures one word and makes no connection |

| 2026-12-02 | this machine, the real weights of `~/.cache/photocat/models`: the CLIP ViT-B/32 multilingual tower **217.5 MiB** and buffalo_l **182.4 MiB** — 399 936 000 B together (M35.2) | `check::check_all` — every sha256 of both sets in one thread (`cargo test --release -p photocat-ml -- --ignored hashing_both_weight_sets --nocapture`), then the settings pane under 1240×840 headless frames with the check in flight (`PHOTOCAT_BENCH_DB=<copy> cargo test --release -p photocat-ui -- --ignored the_check_of_the_weights --nocapture`) | **0.238 / 0.238 / 0.241 s** warm (1.6 GiB/s, the page cache warm; the first, cold read of the 182.4 MiB face set alone cost 136 ms in M35.1), a second pass the same. What it replaced blocked the frame: the CLIP-only check was **137–141 ms** (`models check`, 4–5 ms of it the start) and the People page's face check 108–111 ms, each on the thread that draws. The frame during the check: 42–46 frames, the worst **5.61 / 5.76 / 7.36 ms** (9.34 ms on the first run, which also opened the pane) against the 16 ms budget — the pane draws a spinner, and the answer lands on the next frame |


Rule: numbers without a corpus and a date do not enter the table.

## The budget of a pass: 80 %, per file (M30.2, ADR 0058)

The machine's facts (M30.1) become a `sysinfo::Budget { threads, mem_limit }` that every pass builds
once, before its pool. The defaults are 80 % of the cores and 80 % of the RAM **available now**; the
settings are a cap and can only lower them (`min(setting, 80 %)`), so the owner's rule is a ceiling
and not a suggestion. The thread count is lowered a second time by the memory: a worker holds one
photo, so `mem_limit / photo_reserve(0, None)` is the number of photos the RAM can feed, and a
machine with many cores and little RAM gets fewer workers by itself. On a 768 MiB cgroup over 8
cores the budget resolves to 3 threads of 6, not 6.

`photo_reserve(file_bytes, dims) = file_bytes + w * h * 7` is the honest reservation of one decoded
photo: three bytes a pixel for the `RGB8` frame, one for the grey copy the dHash and the sharpness
read, and the rest for the scaled copy and the encoder — 168 MB at 24 megapixels, 84 MB at 12. The
pass reads the size from the image header (`derive::image_dimensions`, no decode) and holds
`budget.acquire(...)` until the file is done; a video reserves only its own bytes, because its frame
is decoded by `ffmpeg` in another process. A file larger than the whole budget takes the whole budget
and is decoded alone, and a worker that does not fit waits for the others to give their memory back
instead of pushing the machine into swap; the wait is counted and printed by the report
(` (1.2 s waiting for memory)`).

`index`, `embed`, `ocr` and `faces` take `budget.threads()` for their `rayon` pool; the ONNX sessions
take it through `embed::session` (`intra = threads`, `inter = 1`: the pass already spreads files over
the threads, a second level would multiply the count past the budget). The model weights sit beside
the budget in the 20 % the rule leaves: 182–393 MiB against a limit measured in gigabytes. On a
cgroup v2 system — a container — Linux reports `min(MemAvailable, memory.max - memory.current)` as
available RAM, so the budget follows the container, not the host it runs on.

`doctor` prints the budget this install resolves to (`budget: 8 threads · 9.7 GiB RAM (80 % of the
cores and of the available RAM, or the settings, whichever is lower)`), and the pass reports append
the waiting time when a worker had to wait.

## Long passes: cancel and resume

Indexing, CLIP and OCR run in a background thread. The index commits a batch a second (M29.1, see
§ Indexing flow), CLIP and OCR hold one transaction per run. The DB can be read meanwhile (`WAL` +
`SCHEMA_VERSION`), and the pass can be interrupted with "Stop":
`Progress::cancel()` sets the flag, the workers check it between files (OCR — also inside a batch of
documents), the started file is finished, the transaction is committed, and `Stats.cancelled` says
"stopped". Resuming is the same pass again: unchanged `sha256` values are skipped, so "Resume (N)"
finishes the remainder. The `tesseract` process runs with `OMP_THREAD_LIMIT=1`, so that N workers do
not take all cores and the window does not stutter.

## External programs

The app is one Rust binary; everything that needs a C stack runs as a process (ADR 0019). The path
to each program is a setting (ADR 0020): an empty field means a `PATH` lookup, a non-empty one means
starting that file. The lookup, the launch and the Windows console suppression live in
`crates/photocat-core/src/tools.rs`: `derive` asks for `Tool::Ffmpeg`/`Tool::Tesseract`, not for a name as a string. The
weight downloader needs no program: it is an HTTPS client inside the binary (ADR 0047).

| Program | Module it works for | Setting | Without it |
|---|---|---|---|
| `ffmpeg` | `derive::analyze_video` | `tool_ffmpeg` | a video in the index without a preview and dHash, an error in the counter |
| `ffprobe` | `derive::video_probe` | `tool_ffprobe` | a video without duration and resolution |
| `tesseract` | `derive::ocr_image` | `tool_tesseract` | OCR is off (the button is greyed out, `ocr` suggests a path) |

**Checking a path.** On save the program is started with its version flag (`-version` for
ffmpeg/ffprobe, `--version` for tesseract). The GUI writes the outcome or the error to the
status line and does not save a non-working path; `settings --tesseract PATH` in the CLI exits with
code 2 on an error and writes nothing to the DB. There is nothing to check for an empty path — the
program is looked up in `PATH` at work time.

**A limited feature says so (M26.2).** The same `version()` check that `doctor` runs decides whether
the status bar carries a warning mark: `App::refresh_tool_states` probes the three programs once on
load and after the programs are saved, and a program that does not start goes into
`tools_missing` — no process is started on a frame. The mark's dialog shows per program its state
line and what is lost, then the command of the running system: `tools::installer()` chooses it by
the target and, on Linux, by what is really installed (`/etc/arch-release` or `/usr/bin/pacman` —
Arch; `apt`/`apt-get` — Debian/Ubuntu), with the official pages named when nothing is recognised.
The command is only copied to the clipboard and the pages are only named: the app installs,
downloads and opens nothing (AGENTS.md §1), and the mark disappears in the same frame the program
starts.

**Finding the programs (M26.3).** "Find the programs" in "Settings → External programs" and in
"Text on photos" looks for all three at once: `Tools::candidates` names the order — a path the owner
set (it comes alone: an explicit path is checked, never overwritten), then `PATH`, then
`tools::standard_places()` — `%ProgramFiles%\ffmpeg\bin`, `%ProgramFiles%\tesseract-ocr`,
`%LOCALAPPDATA%\Programs`, `%LOCALAPPDATA%\Microsoft\WinGet\Links`, the scoop and chocolatey shims on
Windows; `/usr/bin`, `/usr/local/bin` and `/opt/*/bin` on Linux; `/opt/homebrew/bin` and
`/usr/local/bin` on macOS. The first candidate that is a file is started with the same `version()`
check as "Check and save the programs", one program at a time and in a background thread — three
launches cost 107 ms here, so the press never blocks a frame and the button is disabled while it
runs. Only a program that starts is written into its field; a missing one does not stop the others.
The report under the buttons has one line per program ("found ffmpeg 6.1.2 at /usr/bin/ffmpeg",
"found tesseract at … but it does not start: …", "not found: tesseract") and, when something is
missing, the same `tools::installer()` command block the warning dialog of M26.2 shows. Nothing is
installed, downloaded or opened; the press is repeated after the install.

**`doctor`** prints for each program the version, where the path comes from (settings or `PATH`),
the file it found, why it is needed and what breaks without it; then the tesseract languages against
`settings.ocr_lang` (`rus+eng` by default), the CLIP model and the DB size. Since M30.1 it opens
with the machine itself — cores, RAM and the RAM available now — read once by
`core::sysinfo::MachineFacts` (22 µs in M30.1, 29.5 µs with the cgroup pair of M30.2, on the
16-core machine of 2026-11-30, ADR 0057); since M30.2
the next line is the `Budget` the passes receive, lowered by the settings and by the memory (ADR
0058). A missing program is a state, not a crash: only its own kind of work is disabled.

## Cross-platform

The target is Linux (ADR 0014), but the code has no dead ends: the cache is found through
`PHOTOCAT_CACHE` (a portable copy names it itself, ADR 0050) or
`XDG_CACHE_HOME` / `LOCALAPPDATA` / `HOME`, symlinks use `#[cfg(unix)]` and `#[cfg(windows)]`, and
`ffmpeg`/`ffprobe`/`tesseract` come from the settings or `PATH` (`tools::Tools`) and are started
without a console window on Windows. A known limitation: non-UTF-8 names (allowed on Linux) are lost
when the path is written to SQLite via `to_string_lossy`; video and OCR need the respective programs
in `PATH` (without tesseract only OCR is lost — everything else works, the weight download included,
because it is the binary's own HTTPS client, ADR 0047).
What exactly is present on the machine is printed by `photocat doctor`; packages are installed with
the OS package manager (Arch: `tesseract` + `tesseract-data-rus` + `tesseract-data-eng`,
Windows/macOS — their own ffmpeg and tesseract builds) — and the app names that command for the
system it runs on instead of asking the owner to look it up (M26.2).
| 2026-12-01 | the corpus DB of 2 237 files, schema 14 → 15, release build (M33.5) | `dbstat` per object and page before and after the rebuild of `files`, then a `VACUUM` of each copy | the table **819 200 → 487 424 B**: **366.2 → 217.9 B a row** (as found; after a `VACUUM` at both ends **708 608 → 487 424 B**, 316.8 → 217.9). The four indexes: `sqlite_autoindex_files_1` (the path) 282 624 → 282 624, `idx_sha` **188 416 → 94 208** (a 32-byte BLOB against 64 hex characters), `idx_taken` 65 536 → 65 536, `idx_dhash` 45 056 → 40 960. The dropped hash copies: `ocr` 167 936 → 135 168 B, `face_scans` 163 840 → 32 768 B (`faces` and `embeddings` keep their pages: a row is still 4 to a page, though 64 B smaller). The file after `VACUUM` at both ends **9 109 504 → 8 658 944 B** (−450 560, −4.9 %) |
| 2026-12-01 | the same corpus DB, release build (M33.5) | a copy of the schema-14 file opened by `photocat stats --db` (the migration runs on `open`), then `stats`, `dupes`, `organize`, `faces --list`, `ocr --dry-run` and `search` on the migrated copy | the migration and a full `stats` **45 ms**; 2 237 files keep their ids, every `sha256` is a 32-byte BLOB, 7 `cameras` rows, `taken_src` codes read back as `exif`/`filename`/`mtime`. `dupes --max-dist 6` 101 groups / 236 files / 211.9 MiB, `organize` dry run the same plan, `faces --list` the same named groups, `ocr --dry-run` 361 candidates, `search "торт"` the same files at **9 ms** |
| 2026-12-01 | the corpus, 2 230 files / 21.2 GiB, a fresh DB and an empty preview cache, release build (M33.5) | `index --jobs 16` into a temporary DB and a temporary cache, then a repeated pass | the first pass **26.1 s** (photos 5.8 s, videos 20.0 s), 1 known error, all 2 230 hashes 32 bytes, `cameras` 7 rows; the next pass **0.5 s**, 2 229 unchanged and the one broken JPEG read again — the derived preview path matches what the pass wrote |
| 2026-12-01 | a copy of the corpus DB of 2 237 files / 31 262 tag rows / 4 731 vectors as M33.5 left it — 30 793 728 B, 4 KiB pages, `auto_vacuum = none`, 7 518 pages of which **2 163 free** (8.4 MiB) — release build (M33.6) | the offered “Compact” — `db::vacuum` on the copy, which sees a stale layout and rebuilds with `page_size = 8192`, `auto_vacuum = INCREMENTAL` — then `stats --tables` on the result; to separate the page size from the reclaim, a second copy `VACUUM`ed at 4 KiB first and rebuilt the same way | the whole file **30 793 728 → 7 938 048 B** in **24 / 28 ms**, 969 pages of 8 KiB, nothing free. The page size alone: 8 658 944 B / 2 114 pages → **7 938 048 B / 969 pages**, **−720 896 B, −8.3 %**; `faces` 3 424 256 → 2 932 736 B and `embeddings` 3 063 808 → 2 621 440 B (**−14.4 %** each — 7 rows of 1 KiB to a page instead of 3), `files` 487 424 → 491 520 B, `tags` 593 920 → 598 016 B, `idx_sha` 94 208 → 98 304 B |
| 2026-12-01 | the same converted corpus copy with a contiguous block of tags, text and faces deleted — 7 938 048 B, 969 pages, **2.2 MiB free** (286 pages) (M33.6) | `db::vacuum` on the current layout: `PRAGMA incremental_vacuum` read to its last row, then a checkpoint — against the 24 ms a rebuild of the same rows costs | **7 938 048 → 5 595 136 B** (969 → 683 pages) in **6 ms**, `rebuilt = false`; 8 400 of the 31 262 tag rows stay, `tags` 598 016 → 172 032 B. `execute_batch` steps a statement once, so the trim reads the pragma's rows to the end — one step gives back exactly one page |
| 2026-12-01 | the rebuilt copy of the corpus DB (7 938 048 B, 8 KiB pages, 969 pages), release build (M33.6) | `stats --tables` — `dbstat` per b-tree — and then `stats`, `dupes`, `organize`, `faces --list`, `ocr --dry-run` and `search` on the rebuilt file against the same commands on the untouched copy | `stats --tables` names **45 b-trees**; the leaders are `faces` 358 pages / 2 932 736 B (36.9 %), `embeddings` 320 / 2 621 440 B (33.0 %), `tags` 73 / 598 016 B, `files` 60 / 491 520 B, `idx_sha` 12 / 98 304 B, and the line under them says `page 8192 B · 969 pages · file 7 938 048 B, of which 0 B is free · auto-vacuum incremental`. Against the untouched copy: `stats` identical line for line, `dupes --max-dist 6` **99 groups** both sides, the same `organize` plan, `faces --list` the same 637 lines, `ocr --dry-run` 361 candidates, `search "торт"` the same files at 8 ms against 10 ms |
| 2026-12-02 | the face weights of `~/.cache/photocat/models/faces` — `det.onnx` 16 923 827 B and `rec.onnx` 174 383 860 B, **191 307 687 B** in place; this machine (16 cores), release build (M35.1) | the ignored twin `faces::tests::hashing_the_face_weights_costs` — `faces::check_model`, the same call the old “Check the face model” button made inside the frame — twice in one process | sha256 of the two files **108–111 ms** warm (three runs: 111.2 / 110.1 / 109.9 ms, and **136.2 ms** on the first, cold read): that is what a press of the button cost on the frame thread. The check itself is unchanged and the passes still make it; the button is gone |
| 2026-12-02 | the corpus cache (`~/.cache/photocat/photocat.db`, 2 230 files) with the real face weights in place, release build (M35.1) | the ignored window measurement `a_write_from_the_window_keeps_every_frame_under_16_ms` on the People screen: three warm-up frames, then every frame while a group name is saved | the worst frame **8.91 ms**, 39 frames in 0.19 s, the press 0.05 ms — the page paints without reading the weights, where the removed button had frozen it for 108–136 ms |
| 2026-12-02 | the corpus, 2 230 files, 21.2 GiB incl. 258 videos, **warm page cache**; this machine (16 cores), release build (M40.1) | `index --jobs 12 --readers 12 --diag` against `index --jobs 12 --readers 3 --diag`, a fresh cache and a fresh DB each | 12 readers: **24.0 s** — photos 7.1 s, videos 16.6 s; 3 readers: **39.6 s** — photos 15.0 s (2.1× slower), videos 24.2 s (1.46×). The video step split at 12 readers: `ffprobe` **46.4 s**, cover `ffmpeg` **105.6 s**, reading the cover back 0.6 s, 0 covers reused — the phases run 9.2 of 16 cores; at 3 readers 2.25 of 16, and the probe alone is 18.0 s. The medium read 5.1 GiB/s streamed, 3.1 GiB/s scattered: on an SSD in the page cache the number says nothing about a disk |
| 2026-12-02 | the same corpus, the same runs (M40.1) | the diagnostic block itself: the ten slowest files, the container table, the failures | every one of the ten slowest is a video (4.17 s down to 2.18 s, all `mov/mp4`), so the block names the phase and the class without a single guess; the one soft failure of the corpus — `P_20200724_154351.jpg`, “The image format could not be determined” — is now kept in the block and in the run row instead of only on stderr |
| 2026-12-02 | the same corpus, cold page cache (first run after the release build), this machine | `index --jobs 12 --diag`, a fresh cache and a fresh DB | **32.1 s** — photos 6.3 s, videos 25.4 s; `ffprobe` 65.6 s, cover 159.1 s, cover read back 0.9 s, 1.13 s a video of wall time. The second machine's pass was 7.1 s a video at 3 readers: **the same shape, two orders of magnitude apart**, which is what the block was built to explain |
| 2026-12-01 | the demo catalogue of the screenshots — 94 Pexels photos, 91 visible, five albums, five named face groups — debug build (M39.1) | `bash docs/screenshots.sh --shots`: the preview pass into a working copy of the demo cache, then `gui --shots` over 14 screens in English and in Russian | **28 pictures in 40.3 s** (the first run, before the 320 px profile existed, 43.0 s), each a 1600×966 JPEG, 5.2 MiB in `docs/screenshots`; the cheapest screen settles in 10 frames, the model screens in about 30; two runs of one commit give byte-identical files except the timing in the status bar of the two search pictures |
| 2026-12-04 | the workspace at 0.3.0, `x86_64-unknown-linux-gnu`, `rustc 1.99.1`, this machine (16 cores), the release build as it was (M43.1) | `ls -l target/release/photocat` before and after a hand `strip`, then `size -A` and `nm --print-size --size-sort --demangle` grouped by crate | **95 393 792 B (91.0 MiB)** written, **75 019 808 B (71.5 MiB)** stripped: `.text` 55.5 MB, `.rodata` 6.0 MB, `.eh_frame` 5.3 MB, `.gcc_except_table` 2.8 MB, `.rela.dyn` 2.6 MB. By symbol: ONNX Runtime with Eigen, MLAS and protobuf **≈ 21 MiB**, `core`/`std`/`alloc` and the other 600 crates **≈ 27 MiB**, the C libraries underneath (SQLite 0.8, ring 0.4, Oniguruma 0.1, the H.264 tables) **≈ 5 MiB**, the unwinder's tables 8 MiB |
| 2026-12-04 | the same tree with `[profile.release]` `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"` and `image` without its `default-formats` (M43.1) | one `cargo build --release` | **60 329 104 B (57.6 MiB)**, already stripped: **−14.0 MiB** against the hand-stripped file and **−33.4 MiB** against what the same command wrote before. `.text` 46.9 MB, `.eh_frame` 3.69 MB, `.gcc_except_table` 1.61 MB. LTO alone (the `image` change left out) 62 115 984 B, so the format trim is 1.70 MiB |
| 2026-12-04 | 640×480 Baseline, 300 frames (`V_20171126_183116.mp4`), this machine (M43.1) | `play --decode-only --frames 300`, three runs per build | before **343.6 / 363.8 fps**, after LTO **353.1 / 333.6 / 356.6 fps** — the same within noise; with `opt-level = "s"` **282.3 / 290.4 fps**, which is 20 % slower and why that lever is refused (ADR 0069) |
| 2026-12-04 | copies of the same tree, so the release keeps its renderer and its formats (M43.1) | the levers ADR 0069 leaves out, measured one at a time | `eframe` on `glow` instead of `wgpu`: **69 173 152 B** stripped against 75 019 808 B (−5.8 MiB); the `image` trim alone −3.0 MiB; `opt-level = "s"` on top of everything **46 847 368 B (44.7 MiB)** |

## The size of the binary (M43)

The release is one file, and the owner's first question about a program that "only indexes folders"
was why that file is 95 MB. Nothing of his is in it — no photo, no path, no database, and the weights
(217.5 MiB of CLIP, 182.4 MiB of faces) are downloaded separately. The bytes are code, and almost all
of it is other people's code compiled in.

Rust has no stable ABI: a crate is never a `.so` the system keeps for every program that wants it, so
`Cargo.lock`'s 630 packages are compiled into the binary, every generic is monomorphised for the
types we use, and the binary keeps the unwind tables that turn a panic into a message. The five heavy
families, from a symbol scan of the 0.3.0 build (ADR 0069):

- **ONNX Runtime, ≈ 21 MiB** — the CPU kernels of CLIP and the face models, linked whole from a
  107 MB `libonnxruntime.a`; the runtime registers every operator it was built with, so the linker
  cannot drop what the two models never call.
- **the window, ≈ 10 MiB** — egui/eframe, `winit`, Wayland and X11, `accesskit`, `zbus`, the font
  stack (`skrifa`, `harfrust`, `read_fonts`) and `wgpu` with `naga`, a shader compiler that ships
  whole; the renderer alone is worth 5.8 MiB of the file when it is `glow` instead.
- **the decoders, ≈ 10 MiB** — `image` with `bmp`/`gif`/`jpeg`/`png`/`tiff`/`webp` (before the trim:
  `exr` 1.05 MiB for a format no view opens, and the other optional formats), and
  `rusty_h264`/`h265`/`aac`/`jpeg` for the built-in player.
- **the foundations, ≈ 1.5 MiB** — SQLite in the binary (`rusqlite`'s bundled copy), rustls with ring,
  Oniguruma for the tokenizer.
- **the unwinder, 8 MiB before LTO** — `.eh_frame` and `.gcc_except_table`, the price of `panic!`
  unwinding instead of aborting.

A 1999 game with the same "it does a lot and fits in kilobytes" reputation was built the other way
round: its renderer talked to DirectDraw that the operating system already had, its art and sound were
data files read from the disc, and its executable linked the C runtime and nothing else. Today's
cheap binary is the shared system library, and Rust programs do not get one.

What can still be done is in ADR 0069 with its price: the ML runtime is the one big block, and moving
it out (`ort`'s `load-dynamic`) trades 21 MiB of binary for a 29.3 MB `.so`. The shipped artifacts
follow the binary: the 0.3.0 release was 20 210 396 B of `.deb`, 26 988 829 B of Arch package and
29 377 926 B of portable Linux folder; the same tree now builds a binary 20 % smaller, and the
compressed artifacts shrink with it.
