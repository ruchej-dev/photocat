# STATUS

> From M21 on this file is written in English; the older entries were translated from the Russian
> original in M21.8 and the numbers were kept. See `plan/I18N.md`.

STATE: done:M43.1 (the release binary is 57.6 MiB instead of 91.0: one `cargo build --release` now
writes the file that ships — `[profile.release]` with `lto = "fat"`, `codegen-units = 1`,
`strip = "symbols"`, and `image` without its `default-formats` — 95 393 792 B → 60 329 104 B
(75 019 808 B when the packaging stripped the old build by hand) on 2026-12-04, with the player's
decode rate unchanged (343.6/363.8 fps before, 353.1/333.6/356.6 after); the answer to the owner's
"why almost 100 MB" is written down — ONNX Runtime ≈ 21 MiB, the window ≈ 10, the decoders ≈ 11, the
foundations ≈ 1.5, the unwinder 8, our own eight crates 1.7 — and `opt-level = "s"`, `panic =
"abort"`, `ort`'s `load-dynamic`, `glow` instead of `wgpu`, `upx` and a "lite" build without `ort`
are each measured or costed and refused in ADR 0069) → released:0.3.0 (2026-12-03 — the tag was made on the merge of PR #1 after the version tool
took 0.2.0 to 0.3.0 by `auto` (the `[Unreleased]` section had `Added`), both changelogs opened
`## [0.3.0] — 2026-12-03` above a new empty `[Unreleased]`, and the release carries M40.1, M41.1 and
M42.1; the first tag run built all five platforms and then failed in “Publish the GitHub release” —
the publish job read `CHANGELOG.md` without a checkout (`awk: cannot open CHANGELOG.md`), so the
workflow gained the checkout in PR #2 and the tag was deleted and re-made on `aca180e` (no release
had been published for it); the second run built Linux 6m55s, Arch 9m4s, Windows 7m36s, macOS 8m6s
and published at 10:46:57Z with 20 210 396 B of `.deb`, 26 988 829 B of the Arch package,
29 377 926 B of the portable Linux folder, 35 205 808 B of the Windows zip, 27 959 591 B of the
macOS `.dmg` and 49 281 612 B of its `.tar.gz` plus `SHA256SUMS.txt`, and the channel posted the
announcement in 6 s; macOS `codesign` failed once with no message and passed on the rerun — recorded
as the known flaky step, not fixed) → done:M42.1 (the manual page: `packaging/photocat.1` is one roff file with NAME, SYNOPSIS,
DESCRIPTION, COMMANDS for every subcommand of `--help`, OPTIONS, FILES, ENVIRONMENT, EXIT STATUS,
EXAMPLES, NOTES and SEE ALSO — the archive is read only, the two actions that touch a file are
explicit, the weights are downloaded after consent, and no version or date is hardcoded, so the one
version stays in `Cargo.toml`; the `.deb` installs `/usr/share/man/man1/photocat.1.gz`, the Arch
package installs the plain page, and the portable Linux and macOS archives carry it next to the
binary; the new `packaging/check.sh` renders the page with `man --warnings`, validates the desktop
entry when `desktop-file-validate` is present and checks the six icon sizes, and both CI and the
Linux release call it; `packaging/linux/install-deps.sh` now installs `man-db` and
`desktop-file-utils`; `docs/PACKAGING.md` and the portable README name the path and `man ./photocat.1`)
→ done:M41.1 (help in both languages and the eleven-step tour of the key functions: “Help” in
the top bar opens one card of nine topics — getting started, the views, search and filters, tags and
the model, people and faces, albums and export, integrity, keys, privacy and the two network uses —
whose 65 strings live in the new `terms/help.rs` and go through `i18n::t`, so the card is English or
Russian with the window; the accent “Take the tour” runs eleven steps, each darkens everything but
one control, frames it in the accent, changes the view to the function behind the card and gives the
view it was opened from back at the end — the rects are recorded by the frame that draws the widgets
(`App::note_tour`), not guessed from the layout, and Next/Back/Skip/Esc/←/→ move it; the module
budget forced the vocabulary into `model_help.rs` and the folder-picker home out of `App::new`; three
new UI tests cover the card in both languages, the “Help” and “Take the tour” targets, “Next”, the
recorded rects and the view restored after the finish) → released:0.2.0 (2026-12-01 — `packaging/version.sh release --push` took 0.1.0 to 0.2.0 by
`auto` (the `[Unreleased]` section had `Added`), moved `Cargo.toml` and the eight workspace crates of
`Cargo.lock`, opened `## [0.2.0] — 2026-12-01` in both changelogs above a new empty `[Unreleased]`,
committed "Release 0.2.0" and tagged `v0.2.0`; the release carries the work of M28–M39 — the
documentation pictures drawn by the window, the file menu, the honest full screen, the versioning
tool, the model check, the version and the release check, the read-once index, the DCT-scaled
decode, the preview profiles, the f16 vectors, the 8 KiB page layout, the AVI/TS/MJPEG player and
the runs table. The tag had to be moved once: the first matrix run failed on Windows, and the cause
was ours — `build.rs` wrote the icon path into the resource script unescaped, so `rc.exe` read the
Actions workspace `D:\a\…` as a control character (`file not found: \?\D:…`); `rc_path` strips the
verbatim prefix and doubles every backslash (f07bbda), the tag was deleted and re-made on that
commit (no release had been published for it), the second run was green — Linux 6m53s, Windows
11m26s, macOS 8m57s, Arch 7m39s — and the release was published at 16:10 UTC with 20 107 196 B of
`.deb`, 26 829 089 B of the Arch package, 29 216 783 B of the portable Linux folder, 35 158 265 B of
the Windows zip, 27 924 247 B of the macOS `.dmg` and 49 218 372 B of its `.tar.gz` plus
`SHA256SUMS.txt`, and the channel announcement posted in 6 s. One unexplained failure: the macOS
packaging step of the first run died at `codesign` with no message and passed untouched on the
second — recorded as flaky, not fixed) → done:M39.2 (the owner's review of M38.2: the system full screen of the viewer is honest now
— the frame itself is the screen. The modal is shown with `Frame::NONE` and a black backdrop, so the
dialog's rounded frame and its 24 px of air are gone; the header, the tools row, the series strip and
the right column are not drawn at all and the picture well is the whole screen (a test compares the
drawn well with the 1240×840 frame — and proves the check is worth something by being false on the
windowed viewer); the transport lies over the bottom edge on a plate of the `card` tone at 92 %, in
the same one order, with "Leave full screen" at its head, in an `egui::Area` anchored
`CENTER_BOTTOM` — an area, not space, so the picture behind it does not move — and it goes away
2.5 s after the pointer and the keys fall silent (`Viewer::overlay_until`/`overlay_rect`,
`VIEWER_OVERLAY_S`), the pointer resting on the plate keeping it; F11, Esc and the plate's own word
stay the ways out; three UI tests new: the well covers the screen and the header and the tools are
gone, the plate sits on the bottom edge, the controls hide and a key brings them back) → done:M39.1 (the pictures of `docs/SCREENSHOTS.md` are taken by the window itself:
`photocat gui --shots DIR` walks 14 documented screens in English and in Russian, puts the window
into the state a screen needs, waits until the previews, the model and the passes have settled and
saves the frame through egui's own `ViewportCommand::Screenshot` at 1600×966 — no screen grabber, no
click automation, no compositor; the setups live in the new `crates/photocat-ui/src/shots.rs` (591
lines, one function per screen, the language written into the settings before the window opens, the
release check marked as done so the pass has no network), the preview profile is pinned to 320 px
(`Auto` follows the screen scale, and the first run drew 91 "no preview" tiles on a 1.5× screen),
and the pointer state is emptied every frame — a run that kept it differed from the next one by an
album card's tooltip; `docs/screenshots.sh` copies the demo database into `<demo>/work`, hardlinks
`thumbs/` and `faces/`, takes the pass, copies only the changed files into `docs/screenshots`,
refreshes the generated block of the document and `--check` proves that every picture has both
languages, every link a file, every file a link and the block the files — 28 pictures in 40.3 s,
two runs byte-identical except the timing in the status bar of the two search pictures; the Russian
set is linked from every section again (it was orphaned when the Russian mirror went away in M23),
the search caption moved from "horses" to "beach" (the word is in the translation table, so the
Russian picture asks «пляж»), and the search status line stopped printing five decimals of
milliseconds) → done:M38.2 (the owner's review of the grid and the viewer: a right click on a tile or a row
opens the file menu — "Copy the path", "Copy the name", "Open in the file manager" — and the last
one selects the file on macOS (`open -R`) and Windows (`explorer /select,`), on Linux through the
new `core::open::in_file_manager` — `org.freedesktop.FileManager1.ShowItems` over `gdbus` or
`dbus-send`, then the default manager's own `--select` (`nautilus`, `dolphin`, `caja`, `thunar`),
then its folder — started without waiting; PCManFM has no select verb and is never handed the file
(`pcmanfm <file>` opens the photo in an image viewer, found by the owner), so it gets the folder;
the large preview with the path on hover is
now `settings.hover_preview`, off by default, with a switch in "Settings → Interface", and the tile
tooltip is not drawn at all while it is off; the viewer has a system full-screen mode —
"Full screen"/"Leave full screen" in the tools row and F11, `ViewportCommand::Fullscreen`, the
header, the tools and the playback bar stay over the frame, and closing the viewer always gives the
window back; the playback bar is one order for a photo and a video — ⏮ ▶/⏸ ■ ⏭, the volume next to
the transport, the seek bar or the 3/5/10 s interval, "In the system viewer" for both, the ■
disabled while nothing runs, the old right-hand stops and the separate "Slideshow" word gone; the
new `Icon::Fullscreen` is drawn as four brackets; tests: 210 UI — incl. a right click on a tile
giving the three words, F11 entering and leaving the full screen, and the playback row keeping one
line and one order — + 3 new core tests of the URI, the default manager and its select flag +
1 new data roundtrip of the setting + clippy clean + `check.sh`, and `timeout 6 ./target/debug/photocat gui` opens the window and
stays (exit 124) with no output) → done:M38.1 (versioning has a tool: `packaging/version.sh check|bump|release|tag` — the next
number is automatic: `bump` without one (or `auto`) takes minor when `[Unreleased]` has `Added` and
patch otherwise, a major bump is typed by hand; `bump` moves the workspace number in `Cargo.toml`,
brings the eight workspace crates in `Cargo.lock` along with `cargo update --workspace --offline`,
turns `## [Unreleased]` into `## [X.Y.Z] — DATE` in both changelogs and leaves a new empty section
above it; `release` is bump + a commit of exactly those four files + the tag (one command), it
refuses a malformed, unchanged or older number, an existing `vX.Y.Z`, an empty `[Unreleased]` and,
before the tag, a dirty tree; `check` prints the manifest, both headings and the tag (`GITHUB_REF`
or `HEAD`) and exits 1 on a disagreement, and `check.sh` §8 now calls it instead of keeping a second
copy of the comparison; `--dry-run` writes nothing, `--date` names the date, `--push` pushes, a
check costs 17–25 ms and a bump dry run 32 ms; in a scratch git repository `release` took 1.2.3 →
1.2.4 from `### Fixed`, committed `Release 1.2.4`, tagged `v1.2.4` and passed `check`, and a real
bump on the repository touched exactly `Cargo.toml`, `Cargo.lock` and the two changelogs) → done:M35.2 (one “Check the model” in Settings → AI model verifies every downloaded weight set —
the active CLIP tower and buffalo_l — in one background thread: the new `photocat-ml/src/check.rs`
(`check::check_all`) hashes 399 936 000 B and answers one line per model with its size and verdict,
the button spins with `WordButton::pending`, the worst frame during the hashing is 5.61–7.36 ms
(9.34 ms on the first run) and the wall time 0.238–0.241 s warm against the 137–141 ms the CLIP-only
press used to block the frame for; the state line says “verified 2 min ago” from the new
`settings.model_checked_at` (epoch seconds of `db::now()`) through the new `db::ago_in`, and it now
says “never checked yet” where it used to claim “Downloaded · verified” for a check nobody had made;
a set that is not downloaded is skipped rather than failed, the moment is stamped only when every set
on disk matches, and a damaged file names itself and the `models download`/`faces download` command
that repairs it — a frame test presses the button with both sets in a temp folder and reads the
danger line, `crates/photocat/tests/model_check.rs` pins both refusals, and the People page keeps
nothing of the check) → done:M35.1 (the People page stopped repeating the passes: the “Check the face model” button
and `FaceSettingsPress::Check` are gone, and the state line says why — “buffalo_l · 182.4 MiB · in
place · checked at the start of every pass”, one 11 px line with no target of its own; the press used
to re-hash both weight files **on the frame thread**, 191 307 687 B → **108–111 ms** warm (**136 ms**
on the first, cold read), and the page now paints without a single read (the worst frame with the real weights in place
**8.91 ms**); the verification still happens where it always did, `faces::check_model` in front of
`FaceModel::load`, and a new integration test shows both sides of it — a weight file cut to 1 KiB is
refused as “is damaged (det.onnx) … sha256 …” and a missing one names `faces download --yes`; three
UI strings left the table, one entered it, the People page's frame test names the check in both
languages and fails if the button returns) → done:M33.6 (a new database is laid out for the rows it holds and an old one is converted on
request: `schema::init` sets `page_size = 8192` and `auto_vacuum = INCREMENTAL` before the first
table, an existing file keeps its layout, `DbSpace` reports it, and "Settings → Storage" offers
"Compact" once while it is older — the pass rebuilds a stale layout (journal switched to rollback
for it, because SQLite ignores a new page size in WAL) and only trims a current one with
`PRAGMA incremental_vacuum`, `Compaction.rebuilt` saying which; `stats --tables` prints `dbstat` per
b-tree, hidden from `--help`; on the corpus DB 30 793 728 B with 2 163 free pages of 4 KiB
→ 7 938 048 B / 969 pages in 24–28 ms, the page size alone 8 658 944 → 7 938 048 B (−8.3 %) with
`faces`/`embeddings` −14.4 %, and 2.2 MiB of free pages trimmed in 6 ms — ADR 0066) →
done:M33.5 (a file row is numbers and bytes — `sha256` a BLOB of 32, `kind`/`taken_src`
one-byte codes, `camera` an id into `cameras`, and the preview path derived from the hash and the
profile, so `thumb` is gone and `embeddings`/`ocr`/`faces`/`face_scans` keep no copy of the hash; the
four `invalidate_*_after_sha_change` triggers read `files.sha256`; schema 15 rebuilds `files` in one
transaction with every id kept, 45 ms; `files` 819 200 → 487 424 B / 366.2 → 217.9 B a row, the four
indexes 581 632 → 483 328 B, `ocr` 167 936 → 135 168 and `face_scans` 163 840 → 32 768 B, the file
after `VACUUM` 9 109 504 → 8 658 944 B; on a migrated copy `stats`/`dupes`/`organize`/`faces --list`/
`ocr --dry-run`/`search` answer as before, a fresh index 26.1 s and 0.5 s repeated — ADR 0065) →
done:M33.4 (a tag row is four numbers — `tags(file_id, tag_id, source_id, score)` WITHOUT ROWID with the labels and the sources in two integer dictionaries, and no secondary index because on a WITHOUT ROWID table it is a second copy of every row: 206.2 → 21.75 B a row on the corpus, 6 447 104 → 679 936 B of store, the file after a VACUUM 14 356 480 → 9 109 504 B, the migration ~18 ms, every tag identical and the gate holding — ADR 0064) → done:M33.2 (a stored vector is f16 and two rows share a 4 KiB page: `embeddings.vec` and `faces.embedding` hold a `dtype` column, schema 13 rewrites an f32 store once in one transaction a thousand rows at a time, the conversion is ours in `db::vectors` (ADR 0063); a row 2 048 → 1 024 B, the corpus DB after a `VACUUM` 27 299 840 → 14 356 480 B, −47.4 % of which 8.1 MB is paging, the migration 30–37 ms for 4 731 vectors, and the gate holds — top-1 85.4 %, top-3 97.6 %, confident 79.7 %, the same face list and the same 8 ms a search) → done:M33.1 (the preview is a profile: `derive::Profile { side, quality }` names a folder of the cache, `settings.preview_size` (`Auto` = 320 × the screen scale — the window writes `settings.ui_scale` like the renderer's name — or 256/320/480/640) and `settings.preview_quality` (60–90) decide it, the path is `thumbs/<side>-q<quality>/<2>/<sha>.jpg` and `files.thumb` carries it, so a changed pair starts a new folder beside the old one and the next pass renders every file once (`preview_ok` refuses another profile's file); "Clear the previews…" clears this profile or every one, and the "Previews" block in "Settings → Storage" shows the side, the quality and an estimate measured on 20 photos in a background thread with the same JPEG encoder the pass writes with — 320-q75 11 735 B a preview → 514 MiB for 45 941 files, 256-q75 8 133 B → 356 MiB, 480-q75 22 752 B → 997 MiB, and the real cache came within 2–4 % of it; a profile change re-rendered 2 230 corpus files in 28.2 s and left the old folder untouched; lossless WebP measured 6.1× JPEG, so JPEG stays — ADR 0007 amendment) → done:M32.3 (the medium is measured, not asked from the OS — `core::media::probe` reads up to 16 MiB of the folder (eight files, two seconds, reading only), the class it gives (`Fast` ≥ 500 MB/s, `Medium` 100–500, `Slow` < 100) decides the readers of the pass (all of the budget's threads, a quarter, two), the reading is stored per folder in `settings["media:<root>"]` for a week, and the same sentence (“the medium reads 778.6 MiB/s · 12 threads”) stands in the CLI line, in `runs.media` and in `doctor`; measured on the corpus root 778.6 MiB/s = 15.9 MB in 19.4 ms → 12 readers, the next pass served from the store; ADR 0062 explains why the plan's four platform readers became one measured read) → done:M32.4 (half: the readers follow the measured medium; the order of the walk and the batch size wait for a spinning disk to measure them against) → done:M32.5 (the index decodes a JPEG at a fraction of its pixels — `derive::fast_frame_bytes` with one `dct_factor` shared with the viewer, the preview, the dHash and the sharpness from that frame, the row still carrying the original's pixels (`analyze_frame_at`); a JPEG libjpeg-turbo refuses falls back to the full decode (14 corpus files would have lost their preview) and a non-JPEG never reaches it; the hashes therefore change, so `settings.hash_algo` (`dct8/linux`, `full` elsewhere) re-reads the whole catalogue once and `Stats::rehashed` says it in the report; measured on the corpus the photo phase **45.3–46.6 s → 5.3–5.5 s** and `index` **52.6 → 12.7 s** (12.1 / 12.7 / 13.0 / 13.5), a cold preview cache 22.9 s, the duplicate scan **99 groups / 231 files / 213.1 MiB** against 101 / 234 / 210.3; ADR 0061) → done:M32.2 (the index pass is two phases — the walk is split by `derive::kind_of` into photos and videos, `run` sends `Msg::Flush` after the photo phase and the writer answers once the batch is committed, so the catalogue holds every photo before the first video row is written; each phase has its own counters (`Progress::{start_phase, phase}`) so the progress line of the window and of the CLI reads “Photos 1/2 · 1 972/1 972”, and the report ends “· Фото: 1 972 файла (3.8 ГиБ) за 45.3 с · Видео: 258 файлов (17.4 ГиБ) за 7.3 с”, with `photos`/`videos` in the `runs` row's `phases`; measured on the corpus 52.8 / 54.2 / 62.7 s — the split costs nothing — and the first video row appears 46.5 s / 47.9 s in, when all 1 972 photos are already there; `index::run_with` takes the preview folder, so a test writes nothing into the owner's cache) → done:M32.1 (a photo is read once: `index::read_photo` opens the file a single time, the first 64 KiB give the frame's size so the budget of M30.2 is asked for `photo_reserve(size, dims)` before the frame is held, and the rest goes into one buffer that serves `derive::sha256_bytes`, `load_oriented_bytes` and `exif_meta_bytes` — three readers over one read instead of three reads of the same file; `derive::analyze_frame` takes a frame that is already decoded, a file above one worker's share (`mem_limit / threads`) keeps the streaming path and `Stats::streamed` prints “N read twice” in the report; a test indexes a FIFO, which can only be opened once, so a pass that read the file twice would hang; on the corpus five interleaved runs of each side say **52.7 → 52.6 s** median (the second read was already free from the page cache, and 85 % of a run is decoding) and peak RSS **1 392 728 → 1 267 232 KiB**) → done:M31.2 (the “Pass reports” window: `ui/screens/reports.rs` reads the last 50 rows of `db::runs::recent` once when it opens from the pass word of the status bar or from “Settings → Storage”, one 20 px row per run in mono 10 — date in the window's clock, kind, `done/total`, bytes through `db::human_in`, the duration and the result, “done” quiet, “stopped”/“interrupted” in the accent with “· N left”, “failed” in `danger`; the whole row is one target and its line, counters, report and phases stand under it in the same scroll, the columns measured from the right edge so 700×600 keeps every one; “Copy as text” and “Copy as CSV” put the table on the clipboard and write no file; the index now moves its `runs` row with every batch (`Run::progress_in`, inside the commit the batch makes anyway) so a `SIGKILL` leaves `total 2230 / done 371 / bytes 3.4 GB / 11.0 s` and the row says “1859 left”; `index` 63.2 / 65.4 s, the window 0.12 ms a frame with 50 rows) → done:M31.1 (every pass writes its own row: schema 12 adds `runs(kind, root, media, threads, total, done, skipped, errors, bytes, seconds, phases, outcome, started_at, finished_at, detail, lang)`, `db/runs.rs` inserts it as `interrupted` before the work and writes the truth when the pass ends — the index inside the writer's last batch commit, a pass that returns an error as `failed` through `Drop` — and prunes the table to the last 200 rows; `phases` is one JSON object and `detail` is the CLI's own report line; all eleven kinds are wired (`index`, `embed`, `retag`, `ocr`, `faces`, `recluster`, `trash`, `export`, `verify`, `manifest`, `compact`), the file-level passes take an `Option<&Path>` catalogue so a test never writes into the owner's cache, and on the corpus `index` took 63.0 / 68.9 s in two cold runs with the row in place; a `SIGKILL` leaves `outcome interrupted` with no `finished_at`) → done:M31.4 (the sizes in “Settings → Storage” are measured when the pane opens and dropped by the next reload: `storage::usage` takes the one number `db::db_space` gave, so “Database” and “Database file” are the same bytes, the “Compute the used space” button and its icon leave the pane, and `reload()` — the end of a pass, a cleaning, another catalogue — throws the numbers away while the compaction puts its own `after` back so the pane needs no read; 13.0 ms for 5 111 cache files on the corpus cache, 2.5 µs a file, and a frame test fails if the two rows read two measurements) → done:M36.2 (the export folder is chosen, not typed: the folder field starts empty with the hint “not picked yet” and the Linux example left the dictionary, a “Choose the folder…” button opens the built-in picker of M24.4 in a new export role (`FolderPick::ExportTarget` — the same drives, path field and sub-folder list, ending with “Choose this folder” and never with “Add and index”, so an export cannot connect a catalog), the chosen folder lands in `export_out` and the dialog comes back with its album, template and plan; a test asserts the export role adds no catalog while the catalog role still adds one, and the picker fits 700×600 in both roles) → done:M36.1 (a path has one spelling: `core::path` with `strip_verbatim`/`display`/`under`, `index` stores the stripped form, schema 11 rewrites the verbatim rows of an existing DB once (only `path`, nothing else), and `db::under_root` plus the export's target check compare through it — before this a Windows row (`\\?\C:\…`) matched no folder the owner picked, so the folder switch and the per-catalog passes matched nothing at all) → done:M37.4a (the frame path is measured and no longer guessed: `play` prints the decoder's cost and the conversion's cost per frame next to the presented rate, `doctor` prints the renderer the window last opened with — `Vulkan · IntegratedGpu · Intel(R) Graphics (ADL GT2)` here — and the window repaints at the file's own rate (a 15 fps file every 67 ms, a 60 fps one every 16) instead of a fixed 33 ms with a 25 ms conversion gate that halved every clip above 40 fps; measured 1.6 + 0.7 ms per AVI frame, 17.8 + 1.2 ms per 1080p frame) → done:M37.5 (the same files play with their sound: the demuxers of the `rff` family drop an AVI's 8-bit PCM and a QuickTime `ulaw`, so `player/audio_codec.rs` reads that one field from the container header when the codec comes back unknown, `has_audio()` is “a decoder exists”, the sound card is asked for 20 ms instead of a ten-second buffer, the “cannot keep up” warning fires only when the sound is really turned off, and an AVI's missing packet timestamps come from a packet counter — AVI 10.0 s at 29.1 fps for 30 fps (was 11 s of wall time at PTS 0), MOV 15.0 fps, played 24 000 samples per 0.5 s at 48 kHz) → done:M37.3 (a frame the converter cannot draw is a refusal with the format's name, not a black window: the presentation stops with “the frame format … is not supported”, `playback_failed` remembers the file and the reason, and the viewer shows the same card that a refused file gets — reason, “Copy the reason”, `ffplay`/the system player by a press — measured on a fake 12-bit frame in a test and on the moved 4:2:2 branch) → done:M37.2 (the frame formats the archive's cameras wrote: `to_rgba` draws 4:2:2, 4:4:4 and packed `Rgb24` beside 4:2:0 8/10-bit, with the chroma divisors of the format and the rotated branch; a JPEG is full range and BT.601 when the container says nothing, which was half the brightness; `Лиза поёт бяки -буки.MOV` 0/588 → 588/588 converted frames at 0.1 ms each, and its first frame now matches ffmpeg's decode) → done:M37.1 (every extension the indexer accepts has a demuxer: `rff-format-avi` and `rff-format-ts` (Apache-2.0, the same family, ADR 0059) registered beside mp4/mkv, `.3gp`/`.3g2` aliased to the mp4 demuxer in one place, and a test walking `derive::VID_EXT` so the promise and the player cannot drift apart; `P1300517.AVI` 300/300 frames, 640×480, 30 fps, 0.3 ms a conversion) → done:M30.2 (one budget for every pass: `core::sysinfo::Budget { threads, mem_limit }` with `acquire(bytes) -> Guard` — 80 % of the cores and of the RAM available now, lowered by the settings and again by the memory, so 8 cores in a 768 MiB cgroup resolve to 3 threads of 6; one decoded photo reserves `file + w * h * 7` from its header, a video only its bytes, a file bigger than the budget takes the whole budget and is decoded alone, and a worker that does not fit waits and the report says for how long; `index`, `embed`, `ocr` and `faces` follow it, `embed/session.rs` gives `ort` `intra = threads`, `inter = 1`, Linux reports a cgroup v2 `memory.max` as the container's RAM, and `doctor` prints the budget this install resolves to — on the corpus `index` 68.4 / 67.9 / 68.4 s at 1.04 GiB RSS and 7.4 of 16 cores, `embed` 93.5 s at 411 MiB, `ocr` 85.2 s at 391 MiB, and in a 4 GB / 2-core Docker container 1 thread · 3.2 GiB, 284.1 s and 618 MiB of RSS with no swap) → done:M30.1 (the machine's facts in one module: `core::sysinfo::MachineFacts { cores, ram_total, ram_available }` is read on Linux, Windows and macOS behind one `#[cfg(unix)]`/`#[cfg(windows)]` pair, and ADR 0057 chooses our own 308-line file over `sysinfo`; `photocat doctor` prints the three numbers and the 80 % default budget — 12 of 16 threads and 9.6 GiB of the 12.0 GiB available — and one read costs 22.4 µs) → done:M29.7 (the archive is only read, and a test says so: `tests/archive_untouched.rs` snapshots every path, size, mtime and sha256 — folder mtimes included — runs the pass set and compares the tree after each pass; a `SIGKILL` at a random point leaves it identical and the next run sweeps every `.part`; on the corpus 2 231 entries hashed in 18.7 s, killed at 737 rows, the next run 1 493 indexed + 737 unchanged, nothing left behind) → done:M29.6 (an index run that dies with the process leaves its mark in `settings.index_run` — the folder, the start and the count of finished files — and a window opened after it says one line and offers the same run again; on the corpus `SIGKILL` 12 s in left the mark at 384 files, the next run 1 846 indexed + 384 unchanged and no mark; index time 61.8–67.7 s against the 59.6–65.7 s of M29.5) → done:M29.5 (every file the app creates is written into `<name>.part` and renamed, the leftovers of a killed run are swept by the next pass and a preview is registered only after the rename; indexing 62.8 / 65.7 s before, 59.6 / 60.8 s after, a killed corpus run left 1 `.part` and no broken preview) → done:M29.4 (a pass disables exactly four actions and each names the pass, what is left and the way out; the worst frame 4.4 ms on the corpus) → done:M29.3 (the name of a face group is saved on a thread with a spinner on the button; the worst frame 9.5 ms on the corpus) → done:M29.2 (the status bar's two slots: the pass word and the last message, a failure in the danger tone until the owner answers or dismisses it) → done:M29.1 (the index commits in batches, the lock is free within a second) → done:M21.1 (mechanism, shell), M21.2 (grid), M21.3 (file card and inspector), M21.4a (duplicates screen), M21.4b (calendar), M21.4c (faces), M21.4d (trash), M21.4e (integrity), M21.4f (left panel blocks, settings panes), M21.5 (viewer, player controls, folder dialogs, storage confirmation), M21.6 (CLI reports), M21.7a (the architecture document), M21.7b (the interface document), M21.7c (the decisions log), M21.8a (`plan/STATUS.md`), M21.8b (`plan/BACKLOG.md`), M21.8c (the remaining `plan/*.md`), M21.9 (the repository skills), M15.6 (the multilingual SigLIP 2 model and the calibration of the tag weight), M15.7 (a blind labelled check on two folders; ADR 0042), M15.6 tail (the fp16 towers against int8 — int8 costs no tag quality, ADR 0043), M13d (panning the zoomed frame in the full screen), M22.1 (two themes, one token palette; ADR 0044), M22.2 (the main screen after the mock-up: three cell views, 10 px gap, EXIF-oriented previews), M22.2a (the list view scales with the size slider and the slider never disappears), M22.2b (scrolling: a wheel notch is a third of the screen, a trackpad swipe coasts after the fingers lift), M22.3 (the left panel: the five newest years and tag chips), M22.4 (the month heading pinned while scrolling), M22.5 (the calendar after `photocat_2`/`photocat_12`: the year and month layers, the day list) → done:M23.1 (English source: 206 identifiers renamed, the table inverted, `tests/source_language.rs` guards the rule), M23.2 (L0/L1 modules), M23.3 (every L2 module, the default tag labels in English), M23.4 (`app.rs`: comments, literals, the `match lang` blocks), M23.5 (the test messages and `scripts/`; the guard checks message positions), M23.6 (the corpus pass: the numbers on 2230 files and the OCR candidate regression it caught), M24.1 (the model download is the binary's business: `scripts/fetch-model.sh` is gone), M24.2 (the binary downloads the weights itself: `ureq` + `rustls` in place of `curl`; ADR 0047), M22.0 (the owner's mock-ups are in `docs/references/mockups/`), M22.6 (the albums: the card header, the sub-album cards with covers, one scroll area for them), M22.7 (the full-screen viewer: the header and the tools row with words, 1:1 and a turned view, the series strip of the day, the face chips, the inspector inside), M22.8 (the settings dialog after `photocat_4`, and the mock-up's icons as drawn geometry on every button; ADR 0048), M22.9 (the screens without a mock-up: duplicates, faces, trash and integrity built from
the parts of the main screen), M22.10 (dialogs and reports: one card frame, one accent button, mono
numbers), M22.11 (the light theme pass: the palette's contrast is a test, the light accent is `#b45309`, every screen renders in both themes without a colour of its own), M22.12 (the right panel keeps its 280 px: the own-tag row fits, no frame leaves the window, and the first status line follows the settings language), M22.13 (every action button carries an icon: six chained `.button(` calls and the one menu became `WordButton`s, and the guard now fails on a chained button or a word-only menu), M22.14 (a tile is a card again — the preview on the `field` well, the body on `card` — and the file card follows `photocat_1`: the preview card, the identity row, the "Shooting params" block, album and tag chips, the engine row; `card_block` counts its own line), M22.15 (the tile preview fills the whole 4:3 frame with a centring crop instead of the letterbox: `cover_rect`; every other preview stays fitted whole), M22.16 (the right panel after `photocat_12`: its own 280 px without a side-panel margin, a 44 px header band with the mock-up's "×", the card on 12 px of air, the format badge, the location pin, the folder glyph of an album chip and the framed "#" own-tag row), M22.17 (the word of a card chip acts and only the "×" removes: a tag click filters the grid by that tag and the accent marks the filter, the album word opens the album), M22.18 (the own-tag row: the word button became a bare 22 px "+", so the field is ~190 px of the 255 px card instead of 81), M22.19 (the top strip, the one-row content ribbon and the floating selection bar after `photocat_1`: the mark, one search field, the "Tiles" pill, the state, the icon details toggle and "Settings"; the chip row only while a filter is on; the years in three columns of two rows), M22.20 (the albums after `photocat_3`: the card grid at the root, the control row with the filter, the order and the Cards/List look, the breadcrumb and the tree inside an album, the card date from `updated_at`, and the "add photos to an album" dialog with three entrances), M22.21 (the album card opens from the root — the open-album action used to be dropped there — and its cover is a mosaic of up to four of its first photos: `AlbumNode::covers`, `cover_cells`, `paint_cover_mosaic`), M22.22 (the ribbon at the albums root hides the dead "Tile / Rows / List" switch), M22.23 (on the whole Albums screen the ribbon's cell views are hidden and the "Cards / List" switch drives both the album cards and the album's photos: `App::grid_cell_style`; the global cell view of the other screens stays), M22.24 (every album tree row carries a folder glyph and is one click target; an album without a preview gets a real folder icon instead of the "▸" mark), M22.25 (a long file name is cut to the room the size leaves, so the right panel keeps its 280 px and the grid no longer jumps when a photo is selected; the "All files" switch of an album is translated), M22.26 (the People screen after the owner's look: the tile's "pick" and "not him" are round icon targets, the group list moved into the right panel with the best face of each group as its icon, and the dead "Tile / Rows / List" switch and details toggle left the screen), M22.27 (the trash's per-tile "restore" became a round icon target, the word lives in the hint), M22.28 (the full screen: a "×" closes it, the face boxes moved to the "Show faces" tool, and a click on a face opens the right panel with all of its photos), M22.29 (an album cover has no margins: every cell of the mosaic is filled and cropped, the 4 px radius survives the crop) → done:M25.1 (the tag filter accumulates: `tag_filters: Vec<String>`, AND over every picked tag above its own threshold, no "all tags" chip but a caps "Tags" heading with a bare 20 px reset) → M25.2 (the year cloud: the five newest years as 18 px chips and a "…" that filters exactly the older ones, the year a filter of its own — `YearPick`, `App::year_filter` — instead of the path field, and the pins at 666.5 / 692 px on the corpus) → M25.3 (the path/date field explains itself: its tooltip says the text is a part of the path or of the ISO date and points at "Semantic / By text", and the year is a filter of its own with its own chip) → M25.4 ("No date · N" and "No preview · N" as two honest toggle chips over the whole index; clearing the previews nulls `files.thumb`, so the next index rebuilds them) → M25.5 (the summary leaves the left panel: the numbers live in the status bar and the two "missing" chips, and the frame gains the 40 px — measured on the corpus, cloud ends 702.5 px, model block 717 px, strip 812 px) → M25.6 (the threshold is pinned above the scroll and the tag cloud opens it; "Model settings" left the panel, the model lives only in Settings; measured: threshold 621 px, cloud 685.5 px at 840, years 941 px at the owner's 1021) → M25.7 (the two archive buttons explain themselves: the index tooltip names the skip rule, the cache-only write and the stop/resume; "Refresh" promises no file read) → M25.8 (the state word moves into the status bar: the pill left the top strip and the search field grew to 646 px, the bar names the running pass or "N passes" with a hint that lists all seven) → M25.9 (the location row: the five-decimal EXIF coordinates and a copy target, no place name and no network — ADR 0049 asks the owner which of the three options he wants) → M25.10 (the calendar's years and months layers: one card per year of the archive and the twelve month cards under it; measured at 4.63 / 4.69 ms p50 on the corpus) → M25.11 (the week tiles of the month and the seven days of the week, the photos below on every layer; measured at 4.44 / 4.61 ms p50) → M25.12 (the photos of the period stand under the tiles of every layer in the ribbon's cell view; measured with them: years 4.62, months 4.83, weeks 4.66, days 13.66 ms p50) → M25.13 (the text block moves into "Settings → Text on photos", with the `tesseract` path; the panel stops carrying a once-a-month feature) → M24.4 (the Windows release: an MSVC build from Linux, the VC++ runtime and DirectML in the folder, the esaxx fast path off — ADR 0050 — and the folder picker with drive buttons and a path field) → done:M26.12 (the Lumix `P1050016.MOV` is MJPEG/PCM and now plays in the built-in player; when a file is refused nothing is started — the viewer names the reason and offers `ffplay`/the system player only by an explicit press; measured 30.1 fps in the Windows exe under Wine) → M26.1 (an archive folder is switched off without losing its rows: `settings.roots_off`, one filter in `App::reload` before the rows reach `items`, a tick box in the folder list, `stats` naming the hidden folders; on the corpus 2234 files the switch hides 4 files / 4.8 MiB and the shown set is 2230) → M26.2 (a warning mark for a limited feature and its OS-specific info dialog: `tools::installer()`, `tools_missing` filled by the probe of `refresh_tool_states`, the amber `Warning` target in the status bar, `App::limited_modal` with the command to copy and no network) → M26.3 ("Find the programs": `tools::candidates` keeps the order field → `PATH` → the standard places of the system, `find_all` starts the first candidate in a background thread and writes only a program that starts, the report under the buttons is one line per program plus the install command of M26.2 when something is missing; measured 106.7 ms for three launches) → M26.4 (the Windows top strip is exactly 32 logical px at every scale: the well and the pill no longer fill the row, so a pass row cannot ratchet the strip up) → M26.5 (the face settings move to the People screen: the model, its licence, the consent and the download with its "Stop", the threshold and "Rebuild groups" live in the People screen's block, and the settings dialog keeps seven sections) → done:M26.6 (a layout that survives a narrow window: the ribbon's row is measured on an invisible ui — one row down to 836 px in English and 984 px in Russian, then a second wrapping row, then the layout switch into the "Sort" menu; below 670 px the whole left panel scrolls; every dialog clamps to the window and scrolls its body) → done:M26.7 (the catalog block after `photocat_1`: the pill, its dropdown and the scope) → done:M26.8 (the database gives the space back: SQLite's `VACUUM` behind “Settings → Storage”, the file's size and free share before the press, a “Compact” progress row without a “Stop”; on a copy of the real DB 29.4 MiB → 25.9 MiB, 3.0 MiB of free pages given back in 0.086 s) → done:M26.9 (a catalog chooses which passes run over it: three boxes per root in the folder list, `settings.root_passes` holding only the exceptions, one `Settings::pass_allows` decision used by `embed`, `retag`, `ocr` and `faces`, the skip named in every pass and report, and a confirmed “forget” of derived rows only) → done:M26.10 (the People screen: the crossed-head split keeps the open group and the scroll, an emptied group simply leaves the list, and “Split the picked (N)” takes the ticked strangers out in one transaction — `db::split_faces`) → done:M26.11 (a named person is recognized in every catalog: `faces::match_named` matches the free faces to the named groups at the end of a rebuild, right after a name is saved and in `faces --recluster`; the tile marks an automatic match `auto <cosine>`, a named group carries “Detach the auto-matched (N)”, `faces --dry-run` plans the step without writing, and two sliders in the People block hold the closeness and the lead over the next person; on the corpus the closest free face sits 0.448 from a named person, so the default 0.50 matches nothing until the slider moves) → done:M26.13 (the settings dialog keeps one size in every section: the tag dictionary's five-action row and its two-field row wrap instead of asking 716 px of a 520 px column, the model's path row wraps and its field shrinks to the room left, every section keeps the same frame at 1240×840, 900×700 and 700×600 in both languages, and the scroll offset belongs to the section) → the owner's review of the Windows build, 2026-11-26 — thirteen tasks in `plan/BACKLOG.md` § M26: the folder switch, a warning mark for a limited feature with an OS-specific info dialog, "Find the programs" in the settings, the too-tall Windows top strip (screenshot `~/Pictures/Screenshots/Screenshot from 2026-11-26 22-18-14.png`), the face settings moving to the People screen, a layout that survives a narrow window, the catalog pill with its dropdown after `photocat_1` (the mock-up's "Рабочий каталог" block; done in M26.7), the database vacuum, per-catalog passes (faces, tags, text), the People screen's split that keeps the group open (with a multi-split for the ticked faces), the automatic match of a new face to an already named person in every catalog, the built-in video player as the only player (the codec-out-of-scope offer is explicit, not an automatic ffplay window), and the settings dialog that keeps one size in every section (before M26.13 the frame was 794×654 in six sections and 966×654 in "Tags", where the dictionary's action row asked for 716 px inside the 520 px column; now it is one size per window size) — both reviews are closed: the M25 one (the years, the path/date field, the two "no" filters, the summary, the pinned threshold, the two archive buttons, the state word, the location row, the four calendar layers and the text block) and the M26 one (all thirteen tasks of the 2026-11-26 review); → done:M24.3 (a clean install: an empty cache, no models, no external programs: 176 KiB and 13 ms cold, 120 files in 4.7 s, the 217.5 MiB model in 35.5 s, nothing needs ffmpeg or tesseract, three defects found and fixed) closed the M24 queue; → done:M26.14 (the settings of the People screen left the left panel for the page that owns the faces: the model with its licence and its download, the three thresholds in one wrapping row, the counters and the two passes at the top of the page, while the group list stays the right panel of a wide window and the left panel of a narrow one, and the "all together" switch stands with the tiles it changes); → done:M26.15 (the changelog: `CHANGELOG.md` + `CHANGELOG.ru.md` in Keep a Changelog format — `[Unreleased]` on top and the first line of development `0.1.0` (2026-11-22 … 2026-11-27) with 24 `Added`, 7 `Changed`, 5 `Fixed` and one `Removed` bullet, each naming its milestone — plus the rule in `AGENTS.md`/`AGENTS.ru.md` §6 that every change writes its line into both files in the same commit) → done:M26.16 (the People page keeps its thresholds behind one "Tuning" switch with the three values on it: the page opens with the model line, the licence, one line of counters and one row of actions, the group on screen starts at y 223 instead of under a stack of sliders, and the matching sliders count in the background what they would propose — 82 ms at 0.40 on the corpus) → done:M26.17 (an automatic face match waits in a quarantine: schema 10 adds `face_matches`, `faces::match_named` proposes and moves nothing, the People screen's "Quarantine · N" sub-list and `faces --quarantine`/`confirm`/`reject` answer them, "Detach the auto-matched" and the `auto` mark left the screen — on the corpus at 0.40, 23 proposals to 5 named people, the default 0.50 proposes nothing) → done:M26.18 (the settings of the duplicates screen left the left panel for the page that owns the groups: the threshold as one sentence with its slider, one row of actions — “Find groups”, “Export the plan”, “Copy the list” — the summary, the two hints and the sharpness note above the cards, borrowing the rows and the groups and reporting the press — `DupesSettings`/`DupesPress`; the left panel draws no settings of this screen, the threshold opens the page at 110 px and the first group follows at 311 px on a 1240×840 window); `plan/M22-ui-spec.md` §6; the owner's re-read of the M15.7 labels runs in parallel; SigLIP 2 stays opt-in and the default stays the multilingual CLIP. Interface language: chosen in Settings, detected from the system locale on the first launch, English when unknown; every visible surface of the window goes through `t()` and every CLI report prints the same language from `settings.lang`. Interface theme: dark by default, light and "follow the system" in Settings → Interface. The mock-up set is in `docs/references/mockups/` and digested in `plan/M22-ui-spec.md`; screens without a layout follow its rules. Renaming originals was rejected by the owner — §1 AGENTS.md stays unchanged.

Renaming originals was rejected by the owner — §1 AGENTS.md stays unchanged.
→ done:M26.19 (the mark: the cat-aperture logo and its lockup in `assets/` — a 256 px PNG
embedded in the binary and handed to the window as its icon, ADR 0052; no new dependency,
+46 KiB to the 90 MB binary, the icon decodes in a test and the window lives to the smoke
timeout).
→ done:M27.1 (the architecture: the inventory, the module budget in `check.sh` — 700 lines per file,
800 per `impl`, 200 per function, `BUDGET_EXEMPT` only shrinks — and § "Modules and crates" of
`docs/ARCHITECTURE.md`; ADR 0055 is accepted) → done:M27.2 (`main.rs` is the parser and the dispatch
only; thirteen subcommands live in `crates/photocat-cli/src/`, the shared report line in `cli/report.rs`) →
done:M27.3 (`db.rs` is a folder by subject; the schema, `SCHEMA_VERSION`, `open` and `init` live in
`db/schema.rs`) → done:M27.4 (`i18n.rs` is a folder: `lang.rs`, `table.rs` and `terms/` by screen
area) → done:M27.5 (`organize/`, `verify/`, `player/`, `embed/` and `faces/` are folders; no call
site changed) →
done:M27.6 (the screens — `dupes`, `faces`, `people`, `albums`, `album_tree`,
`album_dialogs`, `calendar`, `calendar_layers`, `trash`, `integrity` and `integrity_report` — and
then the settings dialog (`ui/screens/settings/`, step 6b) left `app.rs` for `ui/screens/`; the
window is identical; steps 1–4 moved the theme, the text, the icons, the buttons, the image
helpers, the widgets and the frame metrics, then the shell, then the grid and the cells, then the
inspector and the viewer; step 6c moved the folder list (`ui/screens/folders.rs`); step 6d moved
the pass pumps to `ui/actions/` and the chrome to `ui/window.rs`; step 6e moved the content of the
frame to `ui/content/`, so `impl eframe::App` is a 16-line router; step 6f moved the rest of
`impl App` — the rows, the albums, the selection, the passes, the faces and `new` — to
`ui/actions/`; step 6g moved the vocabulary of the window to `ui/model.rs`, the month heading to
`ui/screens/month_heading.rs` and the `WordButton` widget to `ui/buttons.rs`; step 6h moved the
whole test module out of `app.rs`; step 6i split it into `ui/tests/` — the harness in `mod.rs` and
one file per screen — so `app.rs` is 456 lines and every test is found by the screen it checks) → done:M27.7 (the workspace: `crates/photocat-{core,data,engine,ml,player,ui,cli}` and the
binary `crates/photocat`; the layer map is a compile error, `cargo tree` states the crate graph in
`check.sh`, and no command, word or byte on disk changed) → done:M27.8 (the closing measurement:
`derive/`, `export/`, `icon/` and `reload` split, `BUDGET_EXEMPT` empty, the documents name the
crates);
the product builds the 2026-11-27 plan asked
for (ADR 0056) shipped as the release pipeline of 2026-11-29 — ADR 0053 and 0054 — with one
difference at the time: the man page was missing (added in M42.1).
→ done:M28.3 (AUR: the PKGBUILD AUR carries is built from the release tarball with a real checksum, `push-to-aur.sh` commits the PKGBUILD and its `.SRCINFO`, and the name `photocat` was free; the channel: an `announce` job posts a plain-text message with the version and the release link, guarded by two secrets) → released:0.1.0 (2026-11-29 — the tag `v0.1.0` published a `.deb` 19 616 072 B, an Arch package
25 732 482 B, a portable Linux folder 27 954 723 B, a Windows zip 33 307 055 B, a macOS `.dmg`
26 386 590 B and `.tar.gz` 46 395 953 B with `SHA256SUMS.txt`; all five jobs green; the Arch job
needed `makepkg` run from its own directory — `-p path` is refused) → done:M28.1 (deploys: a tag builds a `.deb`, an Arch package, a portable Linux folder, a Windows
zip and a macOS `.dmg` on GitHub Actions; the Linux floor is glibc 2.39 — Ubuntu 24.04+, Debian 13+,
Mint 22+ — because the prebuilt ONNX Runtime needs glibc 2.38 and GCC 13, measured on 22.04; the
binary 69.1 MiB, the `.deb` 18.7 MiB, and `ort` no longer drags OpenSSL into the build; ADR 0053) →
done:M34.1–M34.8 (the version, the release check and the identity of the build: `Cargo.toml` is the
one number frozen by `core/build.rs` into `PHOTOCAT_VERSION`/`PHOTOCAT_BUILD_DATE`/`PHOTOCAT_COMMIT`,
`photocat --version [--json]` prints it and the file this build takes from a release, `doctor` adds
the date, the commit and that asset, and the Windows exe carries the mark and a `VERSIONINFO` written
from the same number (ADR 0068); the check is the second and last network use — one fixed GET of
`releases/latest` with the four headers GitHub asks for, consent asked once, `ETag`/`304` caching,
5 s and one attempt, silent on every failure, `photocat --check-updates` for a script (ADR 0067); a
newer release is one chip in the status bar and one card that shows the notes as plain lines, the
file for this system and one press that opens it in the browser — the app installs nothing; “Settings
→ General” holds the version, the update check and an “About” card with the mark, the author, the
Apache-2.0 text, the files the app keeps and a diagnostics copy that names no archive path; measured
on this machine: a check 263/285/295 ms cold and 249/274/284 ms with an `ETag` (the TLS handshake and
the DB open dominate), the answer 15 464 B, the “About” card 38.8 ms for 9 250 cache files, 365
requests a year in the daily default) → closed:M32.4 (the rest of the medium profile — the order of
the walk and the batch size on a slow medium — dropped at the owner's decision of 2026-12-01: he has
no HDD numbers to plan or judge it with, and an unmeasured tuning is a guess; the readers already
follow the measured medium) → closed:M33.3 (the separate memory-mapped vector file was the
conditional half of M33 and M33.2 was enough: f16 and the page packing took the store −47.4 % with
the gate unchanged, and a second store would add a file to keep in step with the rows) → done:M40.1 (the owner's 2026-12-02 report of a pass that took five hours on the Mint machine —
17 986 files, 283.2 GiB, 15989.1 s, videos 14301.8 s of it, 7.1 s a video, and 3 readers of 12 —
turned into a diagnosis instead of a guess: `index --diag` prints and keeps the machine, the readers
against the budget and who chose them, the medium streamed and scattered (the new
`media::probe_random`), the seconds in `ffprobe`, in the cover frame and in reading the cover back,
the cost per container, the ten slowest files and the failures with their text (they used to be lost
with stderr); `index --readers N` / `PHOTOCAT_READERS` forces the readers for an A/B, and
`doctor --probe` measures every folder now. Measured on the corpus, warm page cache: 12 readers
24.0 s against 3 readers 39.6 s, photos 2.1× better, videos 1.46×, the video phase using 9.2 of 16
cores against 2.25; the ordinary report line is unchanged — the block is opt-in)

**M35.2 (done) — one press verifies every weight set, off the frame.** Settings → AI model had a
“Check the model” that hashed the 217.5 MiB CLIP tower **inside the frame** (137–141 ms over
`photocat models check`, 4–5 ms of it the start) and checked nothing else, while the face weights had
lost their own button in M35.1 because every pass verifies them anyway. The owner's question of
2026-11-30 — why the check was on the People page and not in the settings — is answered in one place
now: the pane owns the press, and the press covers both sets.

The check itself is a new L2 module, `photocat_ml::check`: `check_all(&settings)` hashes the active
CLIP model through `embed::check_model_in` and `buffalo_l` through `faces::check_model` in one thread
and answers a `CheckReport` of `SetReport`s — a title (the CLIP catalogue title, which the pane
translates, or the face model's id), the bytes on disk and a `SetOutcome`: `Verified`, `Absent` or
`Failed(text)`. `Absent` is not a failure: the face model is optional, so a folder without it is
skipped and the line says “not downloaded”. A failure carries the text the pass itself would show,
so the pane and the status bar speak the same words; both messages grew the command that repairs the
file in the same change (`photocat models download --id …`, `photocat faces download --yes`), which
`crates/photocat/tests/model_check.rs` pins.

On the pane, `App::start_model_check` spawns the thread and `pump_model_check` reads the answer; the
button is a `WordButton::pending` spinner while the receiver is live, and a press on it starts
nothing. The answer lands in three places: `self.model_check` (one 11 px line per model under the
state, a failure in the danger tone), the status bar (one sentence naming both models and their
sizes, or the failure that names the file and the way out), and `settings.model_checked_at` — but
only when every set that is on disk matched. The moment is epoch seconds from `db::now()`, so it
survives a restart, and the state line words it with the new `db::ago_in` (“just now”, “2 min ago”,
“3 h ago”, “2 d ago”): “Downloaded · 217.5 MiB · verified 2 min ago”. Before any press the line says
“… · never checked yet” — the old “Downloaded · verified” claimed a verification the session had not
made, and it is gone from both languages together with the string that only it and the old button
used.

**Measured on this machine (release), the real weights in `~/.cache/photocat/models` (399 936 000 B).**
The check itself: **0.238 / 0.238 / 0.241 s** warm over three runs, and a second pass the same. The
frame, with the check in flight over the corpus catalogue (`PHOTOCAT_BENCH_DB=<copy>`, 1240×840): 42–46
frames, the worst **5.61 / 5.76 / 7.36 ms** and **9.34 ms** on the first run, which also opened the
pane — inside the 16 ms the criterion asks. What it replaced blocked the frame for **137 / 138 /
141 ms** over the CLIP set alone.

**Files.** `crates/photocat-ml/src/check.rs` (new), `crates/photocat-ml/src/lib.rs`,
`crates/photocat-ml/src/{embed/download,faces/mod}.rs` (the repair command in both messages),
`crates/photocat-data/src/db/settings/mod.rs` (`model_checked_at`),
`crates/photocat-data/src/db/human.rs` (`ago_in`), `crates/photocat-ui/src/screens/settings/model.rs`
(the pane and the thread), `crates/photocat-ui/src/actions/pump.rs` (`pump_model_check`),
`crates/photocat-ui/src/actions/init.rs` and `app.rs` (the two fields),
`crates/photocat-core/src/i18n/terms/settings.rs` (eight entries in, two out),
`crates/photocat-ui/src/tests/settings.rs` (the frame test and the ignored measurement),
`crates/photocat/tests/model_check.rs` (new), `docs/UI.md` §Settings, `docs/ARCHITECTURE.md`
(§Measurements and the module tree), `plan/BACKLOG.md` §M35.

**Checks.** `cargo test` **487 passed, 0 failed, 29 ignored**; `cargo clippy --all-targets` clean;
`cargo test --test source_language` 3; `bash .pi/skills/enforce-architecture/scripts/check.sh`
**52 checks, 0 violations**; `rust-analyzer diagnostics .` 0 errors.

**Left.** M35 is closed, and with it the queue M29–M35. What remains waits for the owner: M37.4b —
his Windows numbers for `2 156.MOV` (criterion 3) and the frame path that follows them (5); M28.2 —
a Linux package for Ubuntu 22.04/Debian 12, which needs his call on the older glibc floor.

## Where we are

**0.3.0 (released 2026-12-03) — the help card, the tour and the manual page are out.** The owner
asked for the version, a commit, `dev` pushed, a pull request and a release; the branch went through
PR #1 (`Release 0.3.0: help, the tour and the manual page`) after 509 local tests, clippy, the
source-language check, the architecture check and `packaging/check.sh`, and all five CI jobs passed.

**The release found two defects of the process, both fixed before the tag stayed.** The publish job
of `release.yml` had no `actions/checkout`: it read `CHANGELOG.md` in an empty runner and the first
0.3.0 run built every artifact and then died with `awk: cannot open CHANGELOG.md`. PR #2 added the
checkout, the tag was deleted and re-made on the merge commit (`aca180e`; no release had been
published for the old one), and the second run published. macOS `codesign` failed once with no
message and passed on the rerun — the same flaky step recorded after 0.2.0, still not fixed.

**The release itself.** Linux 6m55s, Arch 9m4s, Windows 7m36s, macOS 8m6s, publish 19s, channel 6s;
published at 10:46:57Z with `.deb` 20 210 396 B, Arch 26 988 829 B, portable Linux 29 377 926 B,
Windows zip 35 205 808 B, macOS `.dmg` 27 959 591 B and `.tar.gz` 49 281 612 B, `SHA256SUMS.txt`
579 B. The official Arch package is in `dist/photocat-0.3.0-1-x86_64.pkg.tar.zst`: 25.74 MiB
compressed, 70.11 MiB installed, sha256 `53174572dcca27c7e25b30d5ff373544cad6af86caf662a00026d49ff1f6b557`,
`namcap` with no errors; its binary prints `photocat 0.3.0` and its `photocat.1.gz` renders.

## Where we are

**M43.1 (done 2026-12-04) — the release binary is 57.6 MiB instead of 91.0.** The owner looked at
`target/release/photocat`, saw almost 100 MB and asked why a program that indexes a folder is that
big; the honest answer was three separate causes, and only the first of them was our build. The
archive is not in the binary and neither is our code: of the 71.5 MiB that a stripped 0.3.0 build
held, the eight workspace crates are 1.7 MiB.

**What the number was.** `cargo build --release` wrote 95 393 792 B (91.0 MiB) — no LTO, sixteen
codegen units and the whole symbol table, 20 MiB of names and addresses that nothing reads at run
time. The packaging stripped that by hand, which is why the 0.2.0 tarball carried a 75 948 128 B
binary and the owner's own build did not.

**What it is now.** `[profile.release]` gained `lto = "fat"`, `codegen-units = 1` and
`strip = "symbols"`; one command writes 62 115 984 B (59.2 MiB). `image` lost its `default-formats`
and keeps the formats that are read (`bmp`, `gif`, `jpeg`, `png`, `tiff`, `webp`) plus `rayon` — EXR,
DDS, HDR, ICO, PNM, QOI and TGA were compiled in and reachable from no view — for 1.70 MiB more:
**60 329 104 B (57.6 MiB)**, −14.0 MiB against the hand-stripped file and −33.4 MiB against what the
same command wrote before. `avif` went too: the crate's `avif` feature is the AVIF *encoder*
(`ravif` + `rav1e`) while reading needs `avif-native` and dav1d, so an `.avif` file is answered “The
image format Avif is not supported” with the feature on and off alike — checked against the 0.3.0
build on the same seven files, and the seven files (JPEG, PNG, GIF, WebP, TIFF, BMP, AVIF) index with
the same two soft failures before and after. `.text` 55.5 → 46.9 MB, `.eh_frame` 5.3 →
3.69 MB, `.gcc_except_table` 2.8 → 1.61 MB.

**Where the rest goes.** A symbol scan of the 0.3.0 build: ONNX Runtime with Eigen, MLAS and
protobuf ≈ 21 MiB (linked whole from a 107 MB `libonnxruntime.a`, and the runtime registers every
operator it was built with), the window ≈ 10 MiB (egui/eframe, `winit`, Wayland/X11, `accesskit`,
`zbus`, the font stack, `wgpu` with `naga`), the decoders ≈ 10 MiB (`image` with `exr` and the other
formats before the trim, the `rusty_*` H.264/HEVC/AAC/JPEG decoders), the foundations ≈ 1.5 MiB
(SQLite, rustls with ring, Oniguruma), the unwinder 8 MiB before LTO, our own crates 1.7 MiB.
Rust has no stable ABI, so none of this is a shared library the system keeps for other programs.

**What was refused, with its price.** `opt-level = "s"` writes 46 847 368 B (44.7 MiB) but takes the
H.264 decoder from 356–364 fps to 282–290 on the 640×480 clip — a fifth of the player for 13 MiB.
`panic = "abort"` saves ≈ 4 MiB of unwind tables and kills the window on a worker panic (and the
`photocat stats | head -3` quiet exit rides on the hook). `ort`'s `load-dynamic` moves ≈ 21 MiB out
of the binary into a 29 345 384 B `.so` — more on disk, not less; it stays a glibc recipe in M28.2.
`glow` instead of `wgpu` is −5.8 MiB and waits for M37.4b, which is measuring whether Vulkan is the
faster frame path. A "lite" build without `ort` (≈ 36 MiB) would mean two artifacts to build, test
and explain. All six are in ADR 0069.

**Not slower.** `play --decode-only --frames 300` on `V_20171126_183116.mp4`: 343.6 / 363.8 fps
before, 353.1 / 333.6 / 356.6 fps after — the same within machine noise. `stats`, `dupes --max-dist 6`
and the `organize` dry run give the same answers.

**Files.** `Cargo.toml` (the profile and the `image` features), `docs/{DECISIONS,ARCHITECTURE,
PACKAGING}.md`, `plan/{STATUS,BACKLOG}.md`, both changelogs.

**Checks.** `cargo clippy --all-targets` clean; `cargo test --test source_language` 3;
`bash .pi/skills/enforce-architecture/scripts/check.sh` **51 checks, 0 violations**; the release
build runs and prints `photocat 0.3.0`, `stats`, `dupes` and `doctor` answer as before. The shrunken
`image` reads the six formats it kept: seven files made from one corpus photo (JPEG, PNG, GIF, WebP,
TIFF, BMP, AVIF) index with the same two soft failures as the 0.3.0 build — the 16-bit TIFF ffmpeg
wrote and the AVIF no build can read — and five previews, before and after.

**M42.1 (done 2026-12-03) — the manual page.** The M28.1 plan asked for `photocat.1` and the release
went out without it; the owner named the missing task. The page is now one roff file in the source
tree and every Linux package carries it.

**What the page says.** `packaging/photocat.1` has the sections a `man 1` page is read in — `NAME`,
`SYNOPSIS`, `DESCRIPTION`, `COMMANDS` grouped by the work (the window and the catalogue, duplicates
and the showcase, integrity, search and the model, people and text, albums, settings), `OPTIONS`,
`FILES`, `ENVIRONMENT`, `EXIT STATUS`, `EXAMPLES`, `NOTES` and `SEE ALSO` — and names every
subcommand of `--help`: `gui`, `index`, `stats`, `doctor`, `dupes`, `organize`, `verify`, `manifest`,
`embed`, `tags`, `search`, `clusters`, `eval`, `models`, `faces` with its six actions, `ocr`,
`albums` with its seven, `export`, `settings`, `--version` and `--check-updates`. The invariants are
on the page and not only in the repository: the archive is read only, the two actions that touch a
file are explicit and confirmed, the weights are downloaded after consent and checked by sha256, and
the data lives under `~/.cache/photocat` (or `$XDG_CACHE_HOME/photocat`, or `$PHOTOCAT_CACHE`).
`PHOTOCAT_READERS`, `PATH` for `ffmpeg`/`ffprobe`/`tesseract`, exit status and six examples are
there too.

**Where it is installed.** `packaging/linux/make-deb.sh` writes
`/usr/share/man/man1/photocat.1.gz` with `gzip -9n`; `packaging/arch/PKGBUILD` installs the plain
`photocat.1` and lets pacman compress it; `packaging/linux/build-in-docker.sh` and the Linux release
job copy it into the portable folder; `packaging/macos/make-app.sh` puts it into the macOS `.tar.gz`.
The page has no version and no date in `.TH`, because the project keeps one version in
`Cargo.toml` (ADR 0068) and a second copy would go stale on the next release.

**The check.** `packaging/check.sh` (new) renders the page with `man --warnings`, fails on any
warning, validates `packaging/linux/photocat.desktop` when `desktop-file-validate` is installed and
checks the six icon sizes (16/32/48/64/128/256). `packaging/linux/install-deps.sh` installs
`man-db` and `desktop-file-utils`, and both `.github/workflows/ci.yml` and the Linux release job run
the check, so a roff typo or a missing icon stops a pull request and not a release. It passes here:
the desktop entry is valid, the man page renders without warnings, the package files are in order.

**The first Arch build found a packaging defect.** A package of this working tree was built with
`makepkg` (a temporary PKGBUILD, because `packaging/arch/PKGBUILD` builds the released tag): `dist/photocat-0.2.0-1-x86_64.pkg.tar.zst`, **26.08 MiB** compressed and **71.59 MiB** installed, a
cold build **5m 00s** and the repack **2m 02s** (this machine, `makepkg`; the first build needed
`CFLAGS`/`LDFLAGS` of Arch unset for the `ring` assembly, the release container keeps them).
`namcap` then reported the icon theme missing and the optional programs unnamed: the PKGBUILD now
depends on `hicolor-icon-theme` and carries `optdepends` for `ffmpeg` and `tesseract` (with the
`rus`/`eng` data). The package's binary prints `photocat 0.2.0`, `--help` works and the installed
`photocat.1.gz` renders the same page.

**Files.** `packaging/photocat.1` (new), `packaging/check.sh` (new),
`packaging/linux/{make-deb.sh,build-in-docker.sh,install-deps.sh,README.txt}`,
`packaging/arch/PKGBUILD`, `packaging/macos/make-app.sh`, `.github/workflows/{ci,release}.yml`,
`docs/PACKAGING.md`, `plan/BACKLOG.md`, both changelogs.

**Checks.** `bash packaging/check.sh` — 3 lines, no warnings; `cargo test --workspace` **509 passed,
0 failed, 29 ignored**; `cargo clippy --all-targets` clean; `cargo test --test source_language` 3;
`bash .pi/skills/enforce-architecture/scripts/check.sh` **51 checks, 0 violations**. The `.deb` build
itself was not run here (`dpkg-deb` is not installed on this machine); the stage line is the one
Debian's own packaging uses and the archive is checked by the release job on Ubuntu 24.04.

## Where we are

**M41.1 (done 2026-12-02) — help in two languages and the tour of the key functions.** The owner
asked for an in-app reference and a tour of the key functions. The answer is one dialog and one
overlay, not a manual: "Help" in the top bar (the last word of the tools, next to "Settings") opens a
card shaped like "Settings" — nine topics with icons on the left, the scrolling text on the right,
the accent "Take the tour" and "Close" in the footer — and the tour walks eleven steps through the
window itself.

**The card.** The topics are "Getting started", "The views", "Search and filters", "Tags and the AI
model", "People and faces", "Albums and export", "Integrity and the archive", "Keyboard and
pointer" and "Privacy and the network". Every word is an English key in the new
`crates/photocat-core/src/i18n/terms/help.rs` (65 pairs) and passes through `t()`, so the card
follows "Settings → Interface" without a second file. It names no path of the archive, promises only
the actions the code has (the OS trash after a confirmation, the two network uses and nothing else)
and lists the keys that really work: Enter in the search, Esc, Ctrl+A, ←/→/Space/I/F11 in the full
screen and the right click on a tile.

**The tour.** Eleven steps: welcome, the working catalog, the seven views, search by meaning,
duplicates and series, people, albums, the calendar, integrity, the trash and settings. A step sets
the view that shows the function, dims the window except the control, frames the control in a 2 px
accent line and puts a 390 px card beside it — right, left, below or above, always inside the window
and never over the target. "Next", "Back", "Skip the tour", Esc and ←/→ move it; the card says "Step
N of 11" and the last step offers "Finish". The view the tour was opened from comes back at the end
with one line in the status bar.

**The rects are measured, not guessed.** `App::note_tour` records the rect of every control the
frame draws (the brand, the catalog block, the whole navigation and each of its seven rows, the
search well, the filter block, the details panel and the "Settings" button); `begin_frame` clears
the list, so a narrow window, another language or a pass row moves the spotlight exactly with the
control. The tour is painted after the content (`App::ui`), including the "Integrity" frame that
returns early.

**What the budget changed.** The vocabulary did not fit `model.rs` (700 lines): the topics, the
anchors, the steps and the running tour moved to `model_help.rs` (247 lines), re-exported from
`model.rs`. `App::new` was at 204 lines, four over the function budget, so the folder picker's home
became `picker_home()`. No dependency was added and no file on disk is written by any of this.

**Files.** `crates/photocat-core/src/i18n/terms/help.rs` (new), `i18n/terms/mod.rs`, `i18n/table.rs`,
`crates/photocat/tests/source_language.rs`; `crates/photocat-ui/src/model_help.rs` (new),
`screens/help.rs` (new), `screens/tour.rs` (new), `screens/mod.rs`, `model.rs`, `lib.rs`, `app.rs`,
`actions/init.rs`, `actions/pump.rs`, `window.rs`, `shell/top_strip.rs`, `shell/left_panel.rs`,
`screens/inspector.rs`, `widgets.rs`, `icon/{mod,brush,files}.rs`, `tests/help.rs` (new),
`docs/UI.md`, `docs/ARCHITECTURE.md`, `plan/I18N.md`, `plan/BACKLOG.md`, both changelogs.

**Checks.** `cargo test --workspace` **509 passed, 0 failed, 29 ignored**; `cargo clippy
--all-targets` clean; `cargo test --test source_language` 3; `bash
.pi/skills/enforce-architecture/scripts/check.sh` **51 checks, 0 violations** (the module budget
forced `model_help.rs` and `picker_home`); `rust-analyzer diagnostics .` 0 errors. The UI tests
cover the English and Russian card, the "Help" target, the "Take the tour" target, "Next" and the
view restored after the last step.

## Where we are

**M40.1 (done 2026-12-02) — a slow index run says why.** The owner sent the pass of his Mint machine
from `runs`: 17 986 files, 283.2 GiB, **15989.1 s** (4:26:29), “Photos: 15976 files (48.8 GiB) in
1677.5 s · Videos: 2010 files (234.5 GiB) in 14301.8 s · the medium reads 100.9 MiB/s · 3 threads”
and 6 errors. The arithmetic alone says three things: **89 % of the run is the video phase**; the
283.2 GiB at the measured 100.9 MiB/s would be 48 minutes, so the pass was not bound by the medium;
and “3 threads” is `Medium::readers(budget)` — a quarter of a budget of 12, i.e. a machine with 15+
cores working with 3. What it could not say is *why* a video cost 7.1 s, and that is the question
this milestone answers.

**What `--diag` prints and keeps.** The report line of M32.2 is unchanged and still one line; with
`--diag` a block follows it — `index::diag`, one clock read a file, `None` inside without the flag:
the OS, the cores, the RAM, the `ffmpeg` version; `readers: 3 of 12 · the medium gives 3` or
`forced, the medium would give 12`; `the medium: 821.2 MiB/s streaming · 504.6 MiB/s scattered`
(the new `core::media::probe_random` — a 64 KiB chunk from the middle of up to twelve files, reads
only, ≤ 4 MiB and ≤ 2 s); the folder, the preview profile, the hash algorithm against the stored
one; `ffprobe` / cover / cover-read-back seconds, covers written, reused and restarted; a line per
container with its files and seconds; the ten slowest files; the failures with their text. The
block is stored in the run row's `detail`, so the Reports screen, its text copy and its CSV carry it
without a schema change. `index --readers N` and `PHOTOCAT_READERS` override the readers the medium
chose — the lever without which a machine nobody sits at cannot be A/B-ed.

**The failures stop being lost.** The soft error of a file (a video without a cover, an image that
does not decode) was printed to stderr from inside `photo::process` and nowhere else; `process` now
answers the text, the worker prints it once, counts it and keeps it (the first 20), so the six files
of that run would be named after it.

**Measured on the corpus (warm page cache, this 16-core machine, release), fresh cache and DB each.**
12 readers: **24.0 s** — photos 7.1 s, videos 16.6 s; 3 readers: **39.6 s** — photos 15.0 s, videos
24.2 s. The video split at 12 readers: `ffprobe` 46.4 s, the cover `ffmpeg` 105.6 s, reading the
cover back 0.6 s — 9.2 of 16 cores busy in that phase, against 2.25 at 3 readers. Cold cache, 12
readers: 32.1 s, 1.13 s a video. The second machine's 7.1 s a video is therefore **not** explained
by the readers alone — the block exists to say what it is, and the next pass there names it.

**Files.** `crates/photocat-engine/src/index/{diag.rs,report.rs}` (new), `index/{mod,photo,writer,tests}.rs`,
`crates/photocat-core/src/{media,derive/video,derive/tests}.rs`,
`crates/photocat-cli/src/{index,doctor,lib}.rs`, `crates/photocat-core/src/i18n/terms/reports.rs`,
`crates/photocat-ui/src/actions/passes.rs`, `crates/photocat-ui/src/tests/shell.rs`,
`crates/photocat-core/src/i18n/tests.rs` (the new module in the source scan),
`docs/ARCHITECTURE.md` (§Indexing flow, §Measurements), `plan/BACKLOG.md` §M40, both changelogs.

**Checks.** `cargo test --workspace` **506 passed, 0 failed, 29 ignored**; `cargo clippy --all-targets`
clean; `cargo test --test source_language` 3; `bash .pi/skills/enforce-architecture/scripts/check.sh`
**51 checks, 0 violations** (the module budget forced `index/report.rs` out of `index/mod.rs` and
the medium loop out of `doctor::run`); `rust-analyzer diagnostics .` 0 errors. `photocat index --diag`
was run end to end on the corpus in both languages.

**Left.** The numbers from the Mint machine: `photocat doctor --probe`, then
`photocat index --diag --readers 12 --db /tmp/probe.db` on a copy of 20 videos. The readers heuristic
(ADR 0062 — one streamed sample for a decode-bound pass) is **not** changed on a guess: the scattered
number it now prints is the evidence a change would need.

## Where we are
**0.2.0 (released 2026-12-01) — the version is up and the release is out.** The owner asked for the
release after M39.2 went to `main`; `packaging/version.sh release --push` did the whole step: `auto`
took **minor** because `[Unreleased]` had `Added`, so 0.1.0 → 0.2.0 in `Cargo.toml` and in the eight
workspace crates of `Cargo.lock`, `## [Unreleased]` became `## [0.2.0] — 2026-12-01` in both
changelogs with a new empty section above it, and the same command committed those four files and
made the annotated tag `v0.2.0` after `version.sh check` printed one number four ways.

**The first matrix run found a real defect of ours.** Four jobs in, Windows failed:
`the Windows resources compile: RC.EXE failed to compile specified resource file`, and above it
`error RC2135 : file not found: \?\D:^H\photocat\photocat^Hssets\photocat.ico`. `build.rs` had
written `Path::display` of the canonicalized icon straight into the `.rc` script: an `.rc` string is
not a raw path — `\a` is a bell — and the Actions workspace is `D:\a\photocat\photocat`, the one
path where the first backslash is followed by a letter that is an escape. `rc_path` (f07bbda) drops
the `\\?\` prefix `canonicalize` adds and doubles every backslash, which is exactly the escape an
`.rc` string needs; a one-off `rustc` check of the function printed
`D:\\a\\photocat\\photocat\\assets\\photocat.ico` for the workspace path. The resource
embedding is M34.6's code and had never run on Windows: v0.1.0 was tagged before it existed, and the
manual `workflow_dispatch` runs of 2026-11-29 finished in 11–21 s because they publish and build
nothing.

**The tag was moved, on purpose and once.** The `v0.2.0` tag pointed at the release commit, whose
Windows build cannot succeed, and no GitHub release had been published for it (the publish job had
failed with `release not found`). Deleting a tag is not something to do lightly: it is written down
here, the tag was re-created on the commit with the fix and the fix's changelog line lives in the
`[0.2.0]` section, so the notes of the release describe what a user actually downloads.

**`--push` now pushes what it says.** `release --push` had always pushed the tag alone while its
usage line and `docs/PACKAGING.md` promised "the branch and the tag", so the release commit of 0.2.0
stayed on this machine until a `git push origin main` was typed by hand. `tag()` takes the branch
name, pushes the branch first and the tag second (a tag never names a commit `origin` lacks), prints
both in the dry run and in the "push it with" line, and refuses to push a detached head. Verified in
a scratch repository with a bare `origin`: `release --push` took `1.2.3`-style `main` → `Release
0.3.0`, and `git ls-remote origin` listed `refs/heads/main` and `refs/tags/v0.3.0` on the same commit.

**The second run, all green.** Linux 6m53s, Windows 11m26s, macOS 8m57s, Arch Linux 7m39s, then
"Publish the GitHub release" 13 s and "Post to the channel" 6 s. The release
(`https://github.com/ruchej-dev/photocat/releases/tag/v0.2.0`, published 16:10 UTC) holds
`photocat_0.2.0_amd64.deb` 20 107 196 B, `photocat-0.2.0-1-x86_64.pkg.tar.zst` 26 829 089 B,
`photocat-0.2.0-linux-x86_64.tar.gz` 29 216 783 B, `photocat-0.2.0-windows-x86_64.zip`
35 158 265 B, `photocat-macos-0.2.0.dmg` 27 924 247 B, `photocat-macos-0.2.0.tar.gz` 49 218 372 B
and `SHA256SUMS.txt`. Both branches — `main` and `refactor` — stand on `f07bbda`, the release commit
is `e3e3534` under it.

**The notes of the release were empty, and that is fixed.** The publish step asked GitHub for
generated notes, and this repository has no pull requests — the body of `v0.2.0` said one line,
"Full Changelog: compare/v0.1.0...v0.2.0", while `CHANGELOG.md` had the whole story. The workflow now
cuts the `## [X.Y.Z]` section of `CHANGELOG.md` out with `awk` (on `index`, not a regex, so a dot in
the number is a dot), prints it as the body with the changelog link under it, and fails the publish
when the section is missing instead of shipping an empty release; the body is written to
`$RUNNER_TEMP`, not into `dist`, or it would be uploaded as an asset. The published `v0.2.0` was
edited by hand with the same cut and kept its `<!-- photocat-announce: 11 -->` marker, so the
announcement still counts as done and a later manual run edits that message instead of posting a
second one.

**The channel post says what changed.** It used to be one text for every release — version,
platforms, what the program does, links — so a reader could not tell 0.1.0 from 0.2.0 without
following a link. `packaging/telegram/whatsnew.sh CHANGELOG.ru.md VERSION 6` now prints up to six
bullets of that version's section of the journal, at most two from one `###` group, each joined to
one line and cut at its lead: the part before the first colon or dash when that lands between 30 and
240 bytes, otherwise 200 bytes on a comma (or a space) with an `…`; the milestone tag, the backticks
and the bold marks are dropped. A semicolon is not a cut on purpose — the second half of
"wrote 746.91174 ms; whole milliseconds now" carries the verdict, and cutting there says the
opposite. `LC_ALL=C` makes the runner's mawk and this machine's gawk count bytes the same, and a cut
at a space is safe in UTF-8. `@WHATSNEW@` in `message.ru.md` and `message.md` takes the block; a
version without a section stops the job rather than posting "a new release" with nothing in it.

The post of `0.2.0` in `@ruchej_dev` was edited in place — `workflow_dispatch` with
`announce=0.2.0 edit=true`, message 11, `{"ok":true}` and `edit_date` 1796142779 — so the channel has
one post with the changes in it and no second notification. A dry run before it printed the same text
the repository builds: 2 053 bytes, six lines, «Что нового в 0.2.0».

**One failure nobody explained.** The macOS packaging step of the first run stopped right after
`codesign` printed "replacing existing signature" and exited 1 without a reason; the same script on
the same machine passed on the second run, and nothing in the diff touches macOS. It is written down
as flaky, with the note that a second occurrence needs `codesign --verbose` and `hdiutil` without
`-quiet` to have anything to read.

**Files.** `crates/photocat/build.rs` (the `rc_path` helper and the script's icon field),
`.github/workflows/release.yml` (the notes step, `body_path`, the `@WHATSNEW@` step),
`packaging/telegram/whatsnew.sh` (new), `packaging/telegram/message{,.ru}.md`, `packaging/version.sh`
(the branch in `tag --push`), `docs/PACKAGING.md` (§ How a release is made, § The channel post),
`CHANGELOG.md` + `CHANGELOG.ru.md` (the fix in the `[0.2.0]` section), `Cargo.toml`, `Cargo.lock`,
both changelog headings and the tag — the last four by `packaging/version.sh`.

**Checks.** `packaging/version.sh check` — `ok: one version, in one place — 0.2.0` with `tag at
HEAD v0.2.0`; `cargo build` and `./target/debug/photocat --version` print `photocat 0.2.0`
(`{"version":"0.2.0","asset":"linux-x86_64.tar.gz","date":"2026-12-01"}`); `cargo test` **500 passed,
0 failed, 29 ignored**; `cargo clippy --all-targets` clean; `check.sh` 51 checks; the four platform
jobs of the tag run green.

## Where we are

**M39.2 (done) — the system full screen is honest.** The owner's review of M38.2: "режим просмотра
на полный экран должен показывать картинку или видео в полный экран без окна, без рамки окна, т.е
честный полный экран". The flag, F11 and `ViewportCommand::Fullscreen` were already there, but the
screen itself was a dialog: `egui::Modal` with `Frame::popup` (a rounded card, a 1 px line and a
shadow) and 24 px of air all around, and inside it the header, the tools row, the playback bar and
the series strip — so the picture was the smallest thing on the display it was supposed to fill.

**What the screen is now.** In the system full screen the modal is built with `egui::Frame::NONE`
and `backdrop_color(Color32::BLACK)`, its content is the whole content rect, and only `viewer_body`
is drawn into it: the frame covers the display edge to edge, nothing else. The controls are one
plate — the `card` tone at 92 %, a 1 px `border`, 12/6 of air — pinned to the bottom edge, carrying
the transport unchanged (⏮ ▶/⏸ ■ ⏭, the volume, the seek bar or the 3/5/10 s interval, "In the
system viewer") with "Leave full screen" at its head, because the tools row that used to hold that
word is gone.

**Three attempts, two of them wrong (they are the record of why the code looks as it does).** The
plate was first placed by a `bottom_up` child ui reserved with `scope_builder`: the allocation grew
the modal, the modal grew the screen, and a frame later the well was `[0, −30] − [1240, 870]` and
the transport drew below the display. A `new_child` (no reservation) fixed the growth but anchored
the plate 12 px too low. What works is an `egui::Area` anchored `Align2::CENTER_BOTTOM` with
`fade_in(false)`: it lies over the picture in its own layer, changes no layout, is painted after the
modal and takes input because it sits above the modal's layer. The plate's width comes from
`ctx.content_rect().width() − 26` (`set_min_width`), so it reaches both edges.

**The controls go away.** A full screen that keeps a bar on it is not a full screen. `Viewer` holds
`overlay_until` (an `Instant`) and `overlay_rect` (where the plate lay); a moving pointer (any input
event, `InputState::events`) or a pointer resting inside the plate gives another `VIEWER_OVERLAY_S`
(2.5 s, `frame.rs`), the deadline is a `request_repaint_after`, and the frame that takes the plate
away is drawn by it. Entering the full screen shows the plate once, so the way out is visible.

**Tests (210 → 214 UI).** `the_full_screen_is_the_frame_alone` collects the filled rectangles of a
frame: in the full screen one of them is the whole screen and it is not the black backdrop; the same
check run on the windowed viewer is false, which is what makes it evidence. It also asserts that
"Back to the grid", "Fit", "Rotate", "Inspector" and "Full screen" are not drawn and that "Leave
full screen" sits below y = 700 on an 840 px screen.
`the_controls_of_the_full_screen_go_away_while_the_pointer_rests` puts `overlay_until` in the past,
sees the transport gone and a `←`/`→` key bring it back. `the_word_on_the_plate_leaves_the_full_screen`
presses at 70,814 — the head of the plate — and the press reaches the area, which is what proves the
controls are not blocked by the modal underneath them. `f11_switches_the_viewer_full_screen_and_back`
keeps its meaning, and the hint of the tools-row word now says what the mode does
("F11 — the frame alone on the screen; the controls come back when the pointer moves").

**Files.** `crates/photocat-ui/src/screens/{viewer.rs,viewer_parts.rs}`,
`crates/photocat-ui/src/{model.rs,frame.rs}`, `crates/photocat-core/src/i18n/terms/inspector.rs`
(one hint out, one in, and "F11 — the window back as it was"),
`crates/photocat-ui/src/tests/{viewer.rs,mod.rs}`, `docs/UI.md` (the full-screen mode row, the
keyboard table and the one exception to "nothing only on hover"), both changelogs.

**Checks.** `cargo test` **500 passed, 0 failed, 29 ignored**; `cargo clippy --all-targets` clean;
`cargo test --test source_language` 3; `bash .pi/skills/enforce-architecture/scripts/check.sh`
**51 checks, 0 violations** (`viewer.rs` 660 lines, `viewer_parts.rs` 630, every fn under 200).

**Looked at, not measured.** The pixels: the window drew the full screen for both languages through
the M39.1 pass with a temporary probe screen (removed after the look) on the demo catalogue — the
picture fills the 1600×966 frame edge to edge with no frame around it, the plate sits on the bottom
edge, and the words read "Leave full screen · ⏮ ▶ ■ ⏭ · interval: 3 s 5 s 10 s · In the system
viewer" and «Выйти из полного экрана» in Russian. The owner's own display is still the last word,
and no headless number can say whether a photo looks right over a black screen.

## Where we are

**M39.1 (done) — the screenshots are taken by the window.** `docs/SCREENSHOTS.md` promised every
screen in two languages while the pictures were grabbed by hand, so a change of the interface left
them describing a window that no longer exists: after M38.2 the viewer's picture still showed the
"Slideshow" word that the one playback row removed. The window now draws its own pictures.
`photocat gui --shots DIR` (`crates/photocat-ui/src/shots.rs`) holds a table of 14 screens — the
file name of the document and one function that puts the window into the state a click would have
produced — and a runner that opens the database in the language of the screen, marks the release
check as done (no request during the pass), draws frames until no pass receiver, no photo job and no
new preview texture is left for four frames in a row (six at the least, 1 200 at the most) and then
asks egui for the frame it just painted.

**Three things made the pass non-deterministic, all found by running it twice.** The preview profile
followed the screen scale (`Auto` is 320 × 1.5 on this machine, so every screen after the first
looked for `480-q75` and drew 91 "no preview" tiles) — the pass now pins the 320 px profile and lets
the indexing pass render it into the working copy. The window opened under the owner's cursor, so an
album card carried its note as a tooltip in one run and not in the next — the pass empties
`InputState.pointer` every frame (an `Event::PointerGone` pushed into `events` is dropped: eframe
builds a fresh input from the raw one each frame). And the settings of one screen leaked into the
next (an open album left `grid_sort = Album`, and the calendar that followed reported "settings
saved" in its status bar) — every screen now starts from `DateDesc` and `Months`.

**`docs/screenshots.sh`** copies the demo database into `<demo>/work`, hardlinks its `thumbs/` and
`faces/` there (a preview pass adds files, it never rewrites one), runs the pass into a temporary
folder, copies only the files that changed and refreshes the generated block of the document
(`14 screens in 2 languages: 28 pictures, 1600×966, 5.2 MiB`). `--check` writes nothing and fails
when a picture has no twin in the other language, when a link of the documents has no file behind
it, when a file is shown by no document, or when the block disagrees with the files. `--prepare`
builds the demo cache from a folder of demo photos the caller names (`--prepare DIR`: `index`,
`embed`, `ocr`, `faces` — the script holds no archive path of its own); the albums and the face names
are the owner's judgement and stay a by-hand step, written down in the document.

**Measured on this machine (debug build, the demo catalogue of 94 photos).** 28 pictures in
**40.3 s** (the first ever run, before the 320 px profile existed, 43.0 s); the document's set of
pictures is **5.2 MiB**. Two runs of one commit give byte-identical files except the status-bar
timing of the two search pictures — the word search names the time of the real pass, and that is the
one number a shot cannot freeze.

**Also in this change.** The Russian set was orphaned: `SCREENSHOTS.ru.md` was deleted with the
Russian development documentation (M23) and no document linked its 14 files since; every section now
names its Russian twin. The search picture asks for "beach"/«пляж» — the word lives in the
translation table, so the pass holds no Cyrillic of its own — and the status line stopped printing
`746.91174 ms` for a search that took 747.

**Files.** `crates/photocat-ui/src/shots.rs` (new), `crates/photocat-ui/src/{lib,app}.rs`,
`crates/photocat/src/main.rs` (`--shots`), `crates/photocat-ui/src/actions/pump.rs` (the
milliseconds), `docs/screenshots.sh` (new), `docs/SCREENSHOTS.md` (every section, the demo catalogue
and how the pictures are made), `docs/ARCHITECTURE.md` (the module tree and §Measurements),
`AGENTS.md` §5, both changelogs, `.pi/prompts/update-docs.md` (new).

**Checks.** `cargo test` **497 passed, 0 failed, 29 ignored** (three of them new: the distinct names
of the screens, both languages planned, the JPEG resampled to 1600×966); `cargo clippy --all-targets`
clean; `cargo test --test source_language` 3; `bash .pi/skills/enforce-architecture/scripts/check.sh`
**51 checks, 0 violations**; `rust-analyzer diagnostics .` 0 errors; `docs/screenshots.sh --check`
green.

## Where we are

**M35.1 (done) — the People page stopped repeating the passes.** The plan's defect was a button that
hashed 182.4 MiB inside the frame: the page offered “Check the face model” while every face pass
already calls `faces::check_model` before `FaceModel::load` (`crates/photocat-ml/src/faces/embed.rs`),
and the model line beside the button already said “in place”. The button and
`FaceSettingsPress::Check` are gone, together with the three strings only it used
(“Check the face model”, “the face model is checked: sha256 matched”, “the face model is not ready”);
the line grew one clause instead — `checked at the start of every pass` — so the page still answers
the question the button asked, in words that are true on every press of “Find faces”.

The check did not move: it is still the sha256 of both files, made by the pass that is about to load
them, and `crates/photocat/tests/face_weights.rs` pins it — a models folder of two 1 KiB files is
refused with the file's name and both hashes, and a folder with `det.onnx` gone names
`faces download --yes`. That test lives with the integration tests because it builds and clears a
folder of its own under the OS temp dir, which the archive guard allows there and not in `src/`.

**Measured on this machine (release).** What a press used to cost: `check_model` over the two weight
files of `~/.cache/photocat/models/faces` (191 307 687 B) took **136 ms cold and 108 ms warm**, all of
it on the frame thread. What the page costs now: the worst frame of the People screen with the real
weights in place, from the ignored window measurement over the corpus cache (2 230 files),
**8.91 ms**; 39 frames in 0.19 s while a group name was saved.

**Files.** `crates/photocat-ui/src/screens/faces.rs` (the state line, the variant gone),
`crates/photocat-ui/src/content/press.rs` (the branch gone), `crates/photocat-core/src/i18n/terms/settings.rs`
(one entry out, one in), `crates/photocat/tests/face_weights.rs` (new), `crates/photocat-ml/src/faces/tests.rs`
(the ignored twin that times the hash), `docs/UI.md` §Faces, `plan/BACKLOG.md` §M35.

**Checks.** `cargo test` **484 passed, 0 failed, 27 ignored**; `cargo clippy --all-targets` clean;
`cargo test --test source_language` 3; `bash .pi/skills/enforce-architecture/scripts/check.sh`
**52 checks, 0 violations**; `rust-analyzer diagnostics .` 0 errors.

## Where we are

**M33.6 (done) — the file is as big as its rows, and a new file is laid out for them.** The plan
said the file is not bigger than the rows inside it; the corpus database as M33.5 left it was
30 793 728 B with **2 163 free pages** of 4 KiB and a `VACUUM`-only way to give them back. Two
pragmas now live in `schema::init`, before the journal switch — the last moment they can be chosen:
`page_size = 8192` and `auto_vacuum = INCREMENTAL`. An existing file keeps its page size, because
SQLite ignores a new one on a non-empty database and a schema step never rewrites a file behind the
owner's back; `db::DbSpace` carries `page_size` and `auto_vacuum`, and "Settings → Storage" shows
them as a `Layout:` row and offers "Compact" while they are older than the new ones — the offer is
gone with the press.

The compaction grew a second face. A stale layout needs a `VACUUM`, and the journal has to leave
WAL for it — SQLite ignores `page_size` while WAL is on, because the `-wal` file carries the old
one — and comes back afterwards. A file that already has the layout is only **trimmed**:
`PRAGMA incremental_vacuum`, the one operation `auto_vacuum = INCREMENTAL` exists for, so the common
"I deleted rows, give the space back" needs no rebuild and no disk the size of the file. The pragma
returns one row per page given back, and `execute_batch` steps a statement once, so `space::trim`
reads the rows to the end — one step gives back exactly one page. A trim that leaves free pages
falls back to one `VACUUM`, and `Compaction.rebuilt` says which of the two happened. `stats --tables`
is the measuring tool the milestone asked for: a hidden flag that prints `dbstat` per b-tree — every
table and index with pages, bytes and share, then the page size, the page count and the vacuum mode —
and `dbstat` is compiled into the bundled SQLite, so the owner needs no `sqlite3`.

**Measured on the corpus DB (2 237 files, 31 262 tags, 4 731 vectors), release build.** The file as
M33.5 left it — 4 KiB pages, `auto_vacuum = none`, 7 518 pages, 2 163 free (8.4 MiB) — rebuilt by the
offered "Compact": **30 793 728 → 7 938 048 B**, 969 pages of 8 KiB, nothing free, in **24 / 28 ms**.
To separate the page size from the reclaim, a copy was `VACUUM`ed at 4 KiB first: **8 658 944 →
7 938 048 B** (2 114 → 969 pages, **−720 896 B, −8.3 %**), with `faces` 3 424 256 → 2 932 736 B and
`embeddings` 3 063 808 → 2 621 440 B (**−14.4 %** each: 7 rows of 1 KiB to a page instead of 3),
`files` 487 424 → 491 520, `tags` 593 920 → 598 016, `idx_sha` 94 208 → 98 304 B. A converted copy
with a contiguous block of rows deleted (7 938 048 B, **2.2 MiB free**) was trimmed in **6 ms** to
**5 595 136 B** with `rebuilt = false`, against 24 ms for a rebuild of the same rows. The rebuilt
copy answers `stats` identically line for line, `dupes --max-dist 6` the same **99 groups**,
`organize` the same plan, `faces --list` the same 637 lines, `ocr --dry-run` 361 candidates and
`search "торт"` the same files at 8 ms against 10. Tests: +4 in `db/tests.rs` — a new file is 8 KiB
with incremental auto-vacuum, an older file keeps 4 KiB on `open` and converts on `vacuum` with
every row kept, a current layout is trimmed with `rebuilt = false`, the `dbstat` split names a table
and its indexes — and +1 in the window: the storage pane names the layout it keeps and the one it
gets. `cargo test` **464 passed, 0 failed, 25 ignored**, clippy clean, `source_language` 3,
`check.sh` 47 checks / 0 violations, `rust-analyzer diagnostics .` 0 errors. ADR 0066.

**M33.5 (done) — a file row is numbers and bytes, and the preview is derived.** The plan said 366 B
a row is more than the file is worth, and the measurement agreed: on the corpus `files` was 819 200 B
for 2 237 rows and its four indexes another 581 632 B, with the same 64-character hash spelled out
again in `idx_sha`, `embeddings`, `ocr`, `faces` and `face_scans`. Schema 15 rebuilds `files` once, in
one transaction, with every id kept: `sha256` is a **BLOB of 32 bytes**, `kind` and `taken_src` are
**one-byte codes**, `camera` is an id into **`cameras(id, name UNIQUE)`** (written on first sight,
never reused), and **`thumb` is gone** — the path is
`thumbs/<side>-q<quality>/<2>/<sha[..24]>.jpg` from the settings profile. A `FileRow` still carries
the hex, the kind as a word, the source as a word and the camera name, so no screen, pass or test
signature changed; the mapping lives at the DB boundary in `db::files`.

The four derived tables lose their copy of the hash. It was there because the trigger compared it, but
the trigger reads `files.sha256` and deletes the derived rows when it changes, so a row that exists is
current. `embedding_shas`/`ocr_shas`/`face_scan_shas` now join `files`, and `face_scan_plan` asks "no
scan row" instead of comparing strings. The cost of that trade is that a preview is no longer a
stored claim: `index::preview_ok` and the window's missing-preview pass ask the disk, and the embed
pass checks that a derived preview is really there before it decodes it.

**Measured on the corpus DB (2 237 files, schema 14 → 15).** `files` **819 200 → 487 424 B**,
**366.2 → 217.9 B a row** (after a `VACUUM` at both ends 708 608 → 487 424, 316.8 → 217.9). The four
indexes: path autoindex 282 624 → 282 624, `idx_sha` **188 416 → 94 208**, `idx_taken` 65 536 →
65 536, `idx_dhash` 45 056 → 40 960 — the hash alone gives back 94 KB. The dropped copies: `ocr`
167 936 → 135 168 B, `face_scans` 163 840 → 32 768 B (`faces` and `embeddings` keep their pages: a
row is still four to a page, though 64 B smaller). The file after `VACUUM` **9 109 504 → 8 658 944 B**
(−450 560, −4.9 %), the migration and a full `stats` **45 ms**. On the migrated copy `dupes`
101 groups / 236 files, `organize` the same plan, `faces --list` the same named groups, `ocr --dry-run`
361 candidates and `search "торт"` the same files at **9 ms**; a fresh index of the corpus (2 230
files, empty cache) took **26.1 s** (photos 5.8, videos 20.0) and the next pass **0.5 s**, 2 229
skipped, so the derived path matches what the pass wrote. Tests: +1 in `db/tests.rs` — a changed hash
drops the tags, the vector, the text, the faces, the scan mark and the hidden tag, and the row carries
a 32-byte BLOB. The one visible consequence: a cache from before M33.1 (flat `thumbs/<2>/…`) is not
named by any derived path, so the first index after the upgrade renders the previews once.
`cargo test` **459 passed, 0 failed, 25 ignored**, clippy clean, `source_language` 3, `check.sh` 47
checks / 0 violations, `rust-analyzer diagnostics .` 0 errors. ADR 0065.

**M33.4 (done) — a tag row is four numbers, and the index that "stayed" had to go.** The plan said
`tag` and `source` are repeated 643 000 times; the measurement said the row itself is only half of
it. `tags` now holds `(file_id, tag_id, source_id, score)` — the labels live in `tag_names(id, tag)`,
the sources (`clip:<model_id>@v<n>`) in `tag_sources(id, source)` — and an id is written on first
sight and never reused or deleted, so a row and its word cannot drift apart. `tag_defs.tag_id` (the
owner's slug) keeps its meaning through a rename of its label, and the recompute writes the rows
under the new one. A label in a row is a number now, and the whole store of tags is one
`WITHOUT ROWID` b-tree keyed `(source_id, file_id, tag_id)`: both hot reads — one model's tags in file
order (`db::load_tags`) and one file's tags — are a prefix of the key.

The plan asked to keep `idx_tag(tag_id, score)` "for the tag filter", and the measurement refused:
on a `WITHOUT ROWID` table a secondary index carries the primary key columns, so it was **a second
copy of every row** — 598 016 B, 19.1 B a row on the corpus — and no SQL filters by a tag (the window
loads the tags once and filters in memory). The one query that was faster with it, `load_visible_tags`
over every model (`ocr`, the album export), scans a 690 KB table instead: `ocr --dry-run` measured
**33 ms without the index against 38 ms with it**. The hint was wrong and ADR 0064 records why.

Measured on the corpus DB (2 237 files, 31 262 rows, 14 labels, one source): the text table with its
three b-trees **6 447 104 B → 679 936 B**, **206.2 → 21.75 B a row** (9.5×), and the file after the
`VACUUM` behind “Compact” **14 356 480 → 9 109 504 B** (−36.6 %). Projected at 21.75 B the owner's
643 000 rows take **13.3 MiB** instead of 126.4 MiB. The migration (`tag_ids`, one transaction, the
new table built beside the old and swapped) costs about **18 ms** for 31 262 rows and leaves the text
table untouched if it is killed. The gate: all 31 262 `(file, label, weight, source)` triples are
byte-identical after it, `eval --labels a-phone` keeps top-1 **85.4 %**, top-3 **97.6 %** and
confident **79.7 %**, `search "торт"` finds the same files at 8 ms, `faces --list` and the `organize`
dry run are identical. Tests: +3 in `db/tests.rs` — a row holds four numbers and the dictionaries keep
their ids across two passes and two sources, a schema-13 text table is rewritten once with its
weights and its CLIP trigger intact, and renaming a label keeps the definition's id while the rows
move to the new word. `cargo test` **458 passed, 0 failed, 25 ignored**, clippy clean,
`source_language` 3, `check.sh` 47 checks / 0 violations, `rust-analyzer diagnostics .` 0 errors.

**M33.2 (done) — a stored vector is f16, and two rows share a page.** A 512-number CLIP vector took
2 048 B and a face vector the same, and a 2 KiB BLOB in SQLite's 4 KiB page is half a page of air —
so the saving was never only the numbers. `embeddings.vec` and `faces.embedding` are now f16
little-endian and hold a `dtype` column that names the form of the row it stands on: a schema-12
database is still read as f32 until schema 13 rewrites it once, in one transaction, a thousand rows
at a time, so a killed process rolls the whole step back and no row is half-converted. The
conversion is ours — `db::vectors::{f32_to_f16, f16_to_f32}`, round to nearest and ties to even,
with `f16_to_f32` exact — because `f16` is still unstable on stable Rust and forty lines are not a
dependency (ADR 0063). All five readers (`embed::search`, `embed::kmeans`, `embed::tags::retag`,
`faces::clusters`, `faces::matches`, and `eval` on top of them) go through `db::load_embeddings` and
`db::load_faces`, which decode by the row's `dtype`, so not one line of the ML crates changed.

Measured on the corpus DB (2 237 files, 2 233 CLIP vectors, 2 498 face vectors, 30 793 728 B): a
vector row **2 048 → 1 024 B** — `embeddings` 4 573 184 → 2 286 592 B, `faces` 5 115 904 →
2 557 952 B — and the file after the `VACUUM` behind “Compact” **27 299 840 → 14 356 480 B**,
**−47.4 %**; the payload accounts for 4.8 MB of that and **8.1 MB is the page packing**, which is the
number to remember for M33.5 and M33.6. The migration costs **30–37 ms** for 4 731 vectors, and the
next `open` writes nothing (5–8 ms). The gate holds: `eval --labels a-phone` gives top-1 **85.4 %**,
top-3 **97.6 %**, confident **79.7 %** (69 photos) and the same “furniture” threshold before and
after; `faces --list` is identical line for line (637 rows); `search "торт"` returns the same three
files with the same cosines at **8 ms** a query either way, and `embed --retag` writes the same
31 262 `(file, tag, source)` rows with every weight within **5.3e-5** of its f32 value (a tenth of
the 0.01 a confident tag leads by). Tests: +4 in `db/tests.rs` — every one of
the 65 536 f16 bit patterns reads back exactly (NaN payloads aside), a normalized 512-dim vector
keeps its direction in f16 (worst component 6e-5, cosine > 0.9999), an embedding and a face row take
a kilobyte and read back, and a schema-12 store is rewritten once by schema 13 with its values
intact. `cargo test` **455 passed, 0 failed, 25 ignored**, clippy clean, `source_language` 3,
`check.sh` 47 checks / 0 violations, `rust-analyzer diagnostics .` 0 errors (138 `cfg(test)`
weak warnings).

**M33.1 (done) — the preview is a profile, and the owner sizes it.** The `320` lived in `index.rs`
and a 768 px window on a 2× screen upscaled it. A preview is now named by two settings — the long
side and the JPEG quality — and the pair is a **folder** of the cache:
`thumbs/320-q75/<2>/<sha>.jpg`. `Auto` is 320 × the screen scale, and the window writes
`settings.ui_scale` the way it writes the renderer's name, so a pass started from the CLI renders
for the screen the owner works on. `files.thumb` carries the profile with the path, so a changed
pair never rewrites a file the rows still point at: the next pass renders every file into the new
folder (`preview_ok` refuses another profile's preview) and the old one stays until it is cleared.

Two cleanings became one button with two scopes: "Clear the previews…" opens a confirmation that
names the current profile and offers "Clear every preview…" as its second button. The "Previews"
block in "Settings → Storage" shows the side, the quality and the honest estimate — 20 photos of the
catalogue rendered in a background thread **with the same encoder the pass writes with**, projected
over the rows that have a preview, so the number cannot drift from the cache.

**Measured on the corpus (release).** A preview costs **320-q75 11 735 B** (→ 514 MiB for the
owner's 45 941 files), **320-q70 10 773 B** (−8.2 %, 472 MiB), **256-q75 8 133 B** (−30.7 %,
356 MiB) and **480-q75 22 752 B** (+94 %, 997 MiB); the estimate takes 0.31–0.39 s for its 20
photos. What the disk really got: `thumbs/320-q75/` 27 099 956 B / 2 229 files = **12 158 B** a
preview, `thumbs/256-q70/` 17 162 275 B / 2 229 = **7 700 B** — within 2–4 % of the estimate. A
profile change re-read **all 2 230 files** (0 unchanged) in **28.2 s** (photos 5.8 s, videos 22.1 s
— 258 `ffmpeg` cover frames) and left `thumbs/320-q75/` byte-for-byte; a pass whose profile is the
one already rendered skipped **2 229 files in 0.5 s**. A cold 320-q75 pass took 32.7 s.

**On the owner's screen.** The window wrote `ui_scale = 1.5` (a Wayland desktop), so `Auto` resolves
to **480-q75** there — ≈ 997 MiB for 45 941 files — and the estimate line says so before the pass
runs. The setting can be lowered to 256 or 320 in the same block; the corpus measurements above were
taken at 1.0, where `Auto` is the old 320.

**No WebP, and the number behind it.** `image` 0.25 encodes WebP lossless only, and lossless at
320 px is **68 752 B against JPEG's 11 190** — 6.1× (3.0 GiB against 490 MiB for 45 941 files).
Lossy WebP would be 7 666 B (−31 %) but needs libwebp, a C dependency the owner refused. ADR 0007 is
amended with the profile, the table and this measurement.

Tests: +4 (`a_preview_profile_names_its_folder`, `the_estimate_measures_the_photos_it_can_read`,
`an_empty_sample_projects_to_nothing`, the profile half of `a_row_whose_preview_is_gone_is_read_again`).
`cargo test` **450 passed, 0 failed, 25 ignored**; `clippy --all-targets` clean; `check.sh` 47 / 0;
`source_language` 3; `rust-analyzer diagnostics .` 0 errors. The budget split `db/settings.rs` into `db/settings/{mod,enums}.rs` and
"Storage" into four functions.


**M32.3 (done) — the medium is measured, and the readers follow.** The plan asked the operating system
what the medium is (`/sys/block/<dev>/queue/rotational`, `GetDriveTypeW`, `statfs`) and would have
written three platform readers blind for one number. ADR 0062 takes the measured road instead: what a
pass needs is how fast *this* folder comes *now*, and that is one `Read` loop.

`core::media::probe(folder)` walks at most four levels for at most eight files, reads up to 16 MiB and
stops at two seconds; it writes nothing, and its test checks the file it read is byte-for-byte the
same. `Reading { bytes, seconds }` answers `bps()`, and `Medium::of(bps)` is the class: `Fast` (≥ 500
MB/s) reads with every thread the budget has, `Medium` (100–500) with a quarter of them (two at least),
`Slow` (< 100) with two. A folder that cannot be measured keeps the old behaviour exactly.

The number is not a transient: `db::set_media_reading` stores `{bytes, seconds, at}` under
`settings["media:<root>"]` and `db::media_reading` trusts it for a week, so a share that takes two
seconds to answer is paid for once a week rather than on every pass. The pass says what it measured in
three places — the CLI line and the status bar (“the medium reads 778.6 MiB/s · 12 threads”), the
`runs` row's `media` field (the “Pass reports” window shows it), and `doctor`, which prints the stored
reading per catalogue folder without touching a disk.

Measured on the corpus root (an SSD behind the page cache): **655.6–778.6 MiB/s** — 15.9 MB in 19.4 ms on the first probe, 655.6 on a later one —
so `Fast` and 12 readers; `index` took 15.5 s and the unchanged second run 0.5 s, which served the
stored reading instead of probing. The single-reader `Read` speed is what a laptop SSD gives; on a
spinning disk the same number comes out around 100–150 MB/s and the pass halves its readers, which is
the whole point.

**What is not done, and why.** M32.4's second lever — walking in path order on a slow medium to stop
the head from thrashing, and a batch size that follows the medium — waits for a spinning disk to
measure it against. There is none on this machine and no share to fake one with, and an unmeasured
tuning is a guess. The lever that matters, how many files are read at once, is in.

Tests: +3 (`the_medium_decides_the_readers`, `a_probe_reads_a_sample_and_writes_nothing`,
`the_medium_is_measured_once`). `cargo test` **447 passed, 0 failed, 24 ignored**, `clippy --all-targets`
clean, `check.sh` 47 / 0, `source_language` 3, `rust-analyzer diagnostics .` 0 errors. ADR 0062, one
measurement row and one bullet in `docs/ARCHITECTURE.md`, one line in each changelog.

**M32.5 (done) — the biggest win of the milestone: a JPEG is no longer decoded whole.** M32.1 removed
the second read and the measurement said the truth: reading was ~10 s of a 52.6 s run and **85 % was
decoding and re-encoding**, because a 24 MP JPEG was decoded in full to make a 320 px preview, an 8×8
gradient hash and a 512 px sharpness measure. ADR 0028 already had the cheaper road for the viewer —
libjpeg-turbo decodes straight to 1/8, 1/4 or 1/2 of the pixels — and the index now takes it.

`derive::fast_frame_bytes(bytes, max_side, orientation)` reads the JPEG header, picks the coarsest DCT
scale that still covers the preview (`dct_factor`, one function shared with `fast_view`), decompresses
into RGB, applies the EXIF rotation and answers the frame **together with the original's pixel size**:
the frame in hand of the corpus' 108 MP photo is 1 504×1 128 while the row says 12 032×9 024, which is
what `analyze_frame_at` is for. Only a JPEG goes to turbojpeg (`FF D8 FF`), and a file libjpeg-turbo
refuses — 14 corpus files, GIFs included in the first attempt — falls back to the full `image` decode,
so nothing that used to index loses its preview. Every other system keeps the full decode, exactly as
ADR 0028 says.

**The hashes change, and that is a decision, not a side effect.** A gradient hash over a 1/8 decode is
not the same 64 bits as over the full frame: on the corpus `dupes --max-dist 6` gives **99 groups /
231 files / 213.1 MiB** against **101 / 234 / 210.3 MiB**, with seven groups of another composition.
Two hash spaces in one catalogue would be a quiet lie, so `settings.hash_algo` names what wrote the
rows (`dct8/linux`, `full` elsewhere) and a mismatch makes the next pass re-read every file — the row
is stored after the run, so a pass that dies half-way repeats it instead of leaving a mixed catalogue.
`Stats::rehashed` puts one line into the report: “the hashes changed: every file was read again”, so
the first run after an upgrade explains why it took minutes. The owner re-indexes himself, as he said.

**Measured** (corpus, 2 230 files, release, `--jobs 16`): `index` **12.1 / 12.7 / 13.0 / 13.5 s**
against 52.6 s — **4.1×** — the photo phase **5.3–5.5 s** against 45.3–46.6 s (8.5×), the video phase
unchanged at 6.5–7.8 s; a cold preview cache (a fresh `PHOTOCAT_CACHE`) **22.9 s**, of which the photos
5.6 s (1 972 previews written) and the videos 17.1 s (258 `ffmpeg` runs over 17.4 GiB). One error, the
known broken JPEG, as before.

Tests: +3 (`a_scaled_frame_reports_the_pixels_of_the_original` — a 2 600×1 800 JPEG, the row's size and
a 320 px preview; `the_dct_scale_decodes_a_fraction_of_the_frame` — the 1/8 frame is 325×225, a small
frame and a PNG take the full decode; `a_catalogue_of_another_algorithm_is_read_again` — the marker,
the forced re-read, and the next pass trusting the rows again). `cargo test` **444 passed, 0 failed, 24
ignored**, `clippy --all-targets` clean, `check.sh` 47 / 0, `source_language` 3, `rust-analyzer
diagnostics .` 0 errors. ADR 0061, one measurement row and one bullet in `docs/ARCHITECTURE.md`,
`CHANGELOG.md`/`.ru.md` one line each.

**M32.2 (done) — the photos first, the videos second.** The milestone's second promise was the order
of the work: a photo is a decode of its own and a video is an `ffmpeg` process that serves one cover
frame, so a grid that waits for 258 videos waits a long time for nothing. `index::run` now partitions
the walk by `derive::kind_of` and runs the same closure over the photo slice and then over the video
slice; between them it sends `Msg::Flush` down the writer's channel and waits for the writer's answer,
which comes after the commit — so the photo rows are in the file, not in a transaction, when the first
video is opened.

Two counters, not one: `db::Progress` gained a `Phase { label, done, total }` (`start_phase`, `phase`),
`tick` moves both the run's counters and the phase's, and the readers show the phase when there is one
— the CLI prints “Photos 1/2 · проиндексировано 1 972/1 972 файлов, ошибок 0”, the window's progress
bar reads “indexing: Photos 1/2 · 1 972/1 972” and keeps the run's own fraction, because “how much of
the whole is done” is the question a bar answers. The labels are translated (`Photos 1/2`/`Фото 1/2`,
`Videos 2/2`/`Видео 2/2`).

The report and the record: `Stats.phases: Vec<PhaseStats { key, label, files, bytes, seconds }>`; the
CLI line ends with both phases, and the `runs` row's `phases` carries `photos` and `videos` beside
`walk`, `process` and `write`, so the “Pass reports” window shows where the seconds went without a
second measurement. `index::run_with` takes the preview folder from its caller (`run` hands it
`db::cache_dir()/thumbs`), which is what lets a test index a folder without writing into the owner's
cache.

Measured on the corpus (2 230 files, a fresh DB per run, warm previews), with a second connection
reading the catalogue every 50 ms: **52.8 / 54.2 / 62.7 s** — inside the 51.9–53.0 s of M32.1, so the
split and the flush cost nothing — photos **45.3–46.6 s** and videos **7.3–8.5 s** of the run; the
first video row appears **46.5 s and 47.9 s** into its run, and at that moment the catalogue already
holds **all 1 972 photos and no videos**. A `Stop` in the video phase now leaves the photos complete,
which it could not promise before.

Tests: +2 (`a_flush_commits_the_phase` — a row and a flush with a 30 s batch timer, so only the flush
can commit; `the_phases_are_photos_then_videos` — three PNGs and one undecodable `.mp4` through
`run_with`, the phase keys, the counters, the rows and the report line). `cargo test` **441 passed, 0
failed, 24 ignored**, `clippy --all-targets` clean, `check.sh` 47 / 0, `source_language` 3,
`rust-analyzer diagnostics .` 0 errors.

**M32.1 (done) — a photo is read once.** The milestone promised up to 15 % of an index run, because
reading the 21.2 GiB corpus takes 10 s of the 65 s. The measurement says the premise is wrong: five
interleaved runs of the old code and of the new one on the corpus give medians of **52.7 s and
52.6 s** (ranges 51.8–60.5 s and 51.9–53.0 s), so the second read was already free — the page cache
holds the file until the decode asks for it, and 85 % of a run is decoding and re-encoding, which is
M32.5's target and not M32.1's. What the change does buy is the shape of the work: one `open`, one
read, and one buffer that answers everything a row needs.

`index::read_photo` opens the file once. The first 64 KiB (`HEAD`) go to
`derive::dimensions_from_head`, so the budget of M30.2 is asked for `photo_reserve(size, dims)`
*after* the header and *before* the frame — the reservation is the same number a separate header
read gave it; then the rest of the file follows into the buffer. `derive::sha256_bytes` hashes it,
`derive::load_oriented_bytes` decodes the frame from a `Cursor` (the EXIF rotation still applied
inside the decoder), and `derive::exif_meta_bytes` reads the date, the GPS point and the camera from
the same bytes; `derive::analyze_frame` is the rest of the old `analyze_image`, now taking a frame
instead of a path. A photo larger than one worker's share of the budget (`mem_limit / threads`)
keeps the streaming path of M30.2 — `sha256_file`, `analyze_image`, `exif_meta` — because holding it
would be the whole budget of one worker; `Stats::streamed` counts those files and the report says
“**N read twice: larger than one worker's share**”, so the number of reads per file is never a
guess. A video always takes that path: its frame is decoded by `ffmpeg` in another process, so only
its bytes are ours.

The one-read rule is held by a test rather than by a comment: `a_photo_is_read_once` indexes a
**FIFO** fed by a writer thread — a FIFO can be opened for reading exactly once, and a second `open`
waits for a writer that never comes, so a pass that read the file twice hangs and the test fails on
its timeout instead of passing quietly. `the_bytes_and_the_file_give_the_same_row` compares the
buffer path with the streaming path on the same PNG (sha256, sizes, dHash, sharpness, preview, date)
and `a_photo_over_one_workers_share_is_read_twice` pins the fallback with a one-byte budget. Peak
RSS on the corpus went **down** (1.36 → 1.27 GiB): the buffer replaces the second read instead of
adding to the frame.

Tests: +3 in `index`; `cargo test` **439 passed, 0 failed, 24 ignored**, `source_language` 3, clippy
clean, `check.sh` green, `rust-analyzer diagnostics .` 0 errors. `docs/ARCHITECTURE.md` gained the
row and the “A photo is read once (M32.1)” bullet of § Indexing flow, `plan/BACKLOG.md` § M32 the
measured correction of its own premise, and `CHANGELOG.md`/`CHANGELOG.ru.md` one line each.

**M31.2 (done) — the “Pass reports” window, and an interrupted row that knows something.**
The owner asked “сколько времени заняла индексация, чтобы сформировать отчёт”, and M31.1 gave the
numbers a place to live; this gives them a screen. `crates/photocat-ui/src/screens/reports.rs` reads
the last 50 rows of `db::runs::recent` **once**, when the window opens, so a frame pays no query, and
draws one 20 px row per run in mono 10: the start in the window's clock, the kind as the CLI names it,
`done/total`, the bytes through `db::human_in`, the duration (`12.5 s` under a minute, `M:SS` above)
and the result — “done” in `text_dim`, “stopped”/“interrupted” in the accent with “· N left”, “failed”
in `danger`. The whole row is one click target; the opened row's line stands **under it in the same
scroll**: `kind · result` with the files left, the folder (`meta_row`, wrapped — a 200-character path
is the test), the start and the end, the media and the thread count, the counters (“3421 of 45941”,
“skipped: N”, “errors: N”), the caps `REPORT` with the line the CLI printed and `PHASES` with the
steps, the most expensive first (the stored JSON object comes back alphabetised, so `RunRow::phases`
sorts it by cost — that is the question it answers). The four right-aligned columns are measured from
the right edge (`mono_width`) once per frame, so the header and every row share their edges and
700×600 keeps all six columns. The footer is two copies and “Close”, one dialog at a time: the
storage pane's “Open the pass reports” closes Settings and opens the report over the grid. The
word of the status bar is **always** there — the running pass, “N passes” or “Ready” — with the
message after it: hiding “Ready” whenever a message existed took the entrance away exactly when
the report is wanted (the first version did, and the owner asked where the window was).

**A killed row that knows how far it got.** M31.1's row was `interrupted` with four zeros, which
cannot “say how many files were left”. `Run::progress_in` now moves `done`, `total`, `bytes` and
`seconds` **inside the transaction the index batch commits anyway**, next to the M29.6 mark, and only
while the row is still `interrupted`. Measured on the corpus: `index` **63.2 / 65.4 s** (inside the
59.6–70.2 s spread, so the `UPDATE` costs nothing measurable), and a real `SIGKILL` 12 s in leaves
`total 2230, done 371, bytes 3 390 260 507, seconds 11.0, outcome interrupted, finished_at NULL` —
the window shows “371/2230 · interrupted · 1859 left”. The longer passes that write one row at the end
(`embed`, `ocr`, `faces`, `export`, `verify`) have no count in an interrupted row and the window says
“the pass reported no count” instead of inventing one.

**Measured** (release, temporary catalogues): the window with **50 runs**, one of them opened and a
200-character folder, costs **0.12 ms** p50 / **0.13 ms** p95 at 1240×840, **0.10 / 0.13 ms** at
900×700 and **0.09 / 0.10 ms** at 700×600 — the columns and the visible rows, no query.

Tests: **+7** in `tests/reports.rs` — the table and its accent, the opened row and the phases, the two
copies (with a quote-aware CSV check), the empty/full window at three sizes in both languages with a
200-character path, the status-bar word as the first way in and “Open the pass reports” in the
storage pane as the second — plus `db::runs` gained one (`a killed row says how far it got`: the
numbers, `left()`, a late batch that cannot overwrite a finished row, and a row of an older build
that reads as no phases) and `Dialog::Reports` joined the card/palette walk of every dialog.
`cargo test` **436 passed, 0 failed, 24 ignored**; clippy clean; `check.sh` 47 / 0;
`source_language` 3; `rust-analyzer diagnostics .` 0 errors; the budget 0 over.

**M31.1 (done) — every pass leaves one row.** The report the owner asked for (“Где-то завести окно с информацией, сколько времени заняла индексация”) starts with a place to keep the numbers. Schema 12 adds `runs`: one row per pass with the kind, the folder and media it read, the threads, the totals (`total`, `done`, `skipped`, `errors`, `bytes`), the seconds, the phases as JSON, the outcome, both timestamps, the CLI's own report line and the language. `crates/photocat-data/src/db/runs.rs` owns the writes: `Run::start` inserts the row as `interrupted` **before** the pass touches anything, `finish`/`finish_in` replace it with the truth, and `Drop` turns a pass that returned an error into `failed` — so a killed process leaves a row that says “interrupted” instead of no row at all. The index calls `finish_in` inside the writer's last commit, so its report and its last batch are one transaction; every other pass writes its row at the door. The table keeps the last 200 rows (pruned inside the same transaction). All eleven kinds are wired: `index`, `embed`, `retag`, `ocr`, `faces`, `recluster`, `trash`, `export`, `verify`, `manifest`, `compact` — `faces` calls the rebuild without its own row, the file-level passes (`verify`, `manifest`, `export`) take an `Option<&Path>` catalogue so a folder pair can be checked without a catalog and a test never touches the owner's cache. `phases` for the index is `walk`, `process` and the last commit; for the others their whole time.

**Measured** (corpus, 2 230 files / 21.2 GiB, a fresh cache and DB per run, release): `index` **63.0 s** and **68.9 s** in two cold runs — inside the 59.6–70.2 s spread of M29.5–M30.2, so the row costs nothing visible; the row carried `threads 12`, `bytes 22 809 843 057`, `phases {"walk":0.002,"process":62.99,"write":0.0}`, `outcome done` and the printed line as `detail`; the second unchanged run wrote `done 1 / skipped 2 229` in 0.0 s. The `SIGKILL` test of `index_batches` now also asserts the killed row is `interrupted` with no `finished_at` and the finished one is `done` with `walk`/`process`/`write` present.

Tests: **+5** (four in `db::runs` — interrupted until finished, a dropped pass is `failed`, `finish_in` follows its transaction, the 200-row bound; one in `verify` — a run lands in the catalogue it was given), and the kill test gained the two assertions. `cargo test` **429 passed, 0 failed, 23 ignored**; clippy clean; `check.sh` 47 / 0; `source_language` 3; `rust-analyzer diagnostics .` 0 errors; the budget under its limits (`tags.rs` gave its report types to `embed/stats.rs`).

**M31.4 (done) — the sizes in “Storage” are measured, not remembered.** The pane kept one number
until the owner pressed “Compute the used space” again, so a run that grew the file left
“Database: 63.7 MiB” over “Database file: 380.5 MiB” — two rows of the same file, disagreeing. Now
`settings_storage` measures when the pane opens: `db::db_space` reads the file once (size and free
pages) and `storage::usage(db_bytes, models_dir)` takes **that** number instead of reading the file
a second time, and the four folder walks follow; the button and its `Calculate` icon are gone from
the pane and the table. `App::reload()` — the end of every pass, a cleaning, a switch of the
catalogue — drops both cached values, and the compaction pass puts its own `after` back so the pane
needs no second read. Measured on this machine's corpus cache, **5 111 files** on disk (2 235 photos,
2 556 previews, 2 506 face crops, 24 model files) with `settings_measurement` in the release build:
**13.0 ms** for the facts of the file and the four walks, **2.5 µs a file**, the two rows both
**30 793 728 B** with 2.6 MiB of free pages; the owner's archive (≈46 000 previews and ~50 000 face
crops) resolves to some **0.2–0.3 s once per opening**, never per frame. Tests: `+1`
(`the_storage_pane_measures_when_it_opens_and_forgets_at_the_end_of_a_pass`: the numbers appear with
no press, the two database rows are equal, a compaction that ends leaves `storage_usage` empty and
its own file size in place) and the i18n check lost the button's word; `cargo test` **424 passed, 0
failed, 23 ignored**, clippy clean, `source_language` 3, `check.sh` 47 checks / 0 violations,
`rust-analyzer diagnostics .` 0 errors. The measurement hook of `settings_measurement` prints the
price of a visit; `docs/ARCHITECTURE.md` § Measurements has the row, `docs/UI.md` the pane and the
word list.

**M36.1–M36.2 (done) — the two things the Windows build got wrong about paths and folders.** The
owner's report of 2026-11-30 had two halves, and the first was not cosmetic.

- **The verbatim path.** `canonicalize` on Windows answers with `\\?\C:\Users\…`, 0.1.0 stored it,
  and it surfaced in the file card, the viewer and every report. The real harm: a row spelled that way
  could not be compared with the folder the owner picked (`C:\Users\…`), so on Windows the folder
  switch (M26.1) and the per-catalog passes (M26.9) matched **no row** — they did nothing, silently.
  `crates/photocat-core/src/path.rs` now owns the shapes (`strip_verbatim`, `display`, an `under`
  that is component-wise, ignores the verbatim form and the case of a Windows path), `index` stores
  the stripped form, `db::under_root` and the export's target check go through it, and a DB of an
  older version is rewritten once by schema 11 — only the rows whose path carries the prefix, only
  the `path` column (a re-index would otherwise have added a second row per file: the path is
  `UNIQUE`; ADR 0060 records the exception to “the rows are the identity”).
- **The export folder.** The field carried the hint `/mnt/disk/export — the folder exists already`
  (its Russian twin said `/mnt/disk/выгрузка`) and there was no way to choose a folder. The field
  starts empty and says “not picked yet”; “Choose the folder…” opens the built-in picker of M24.4 in
  its **export role** — one component with two endings (`FolderPick::AddRoot` /
  `FolderPick::ExportTarget`) instead of a second dialog — and the export role can never add a
  catalog. The chosen folder becomes `export_out`, the dialog returns with its album, template and
  plan, and typing or pasting a path still works.

Tests: **+6** — four in `core::path` (the prefix, the two-way Windows comparison, the POSIX rules,
the shown form), one for the schema 11 rewrite (a prefixed row and a POSIX row: one changes, one
does not, none is added or lost), one for the picker's two roles. `cargo test` **423 passed, 0
failed, 23 ignored**; clippy clean; `check.sh` 47 / 0; `source_language` 3; the budget 0 over; the
export dialog and both picker roles fit 700×600. ADR 0060, `docs/ARCHITECTURE.md` (the `path` module
and the section), `docs/UI.md` (the export dialog and the picker), `CHANGELOG.md`/`CHANGELOG.ru.md`.

**M37.4a (done) — “slow” has a side, and a rate that follows the file.** Three of M37.4's five
criteria did not need the owner's machine, so they are in:

- `play` prints **both halves of the cost next to the presented rate**: `decode 17.8 ms/frame, the
  frame → RGBA 1.2 ms/frame, a frame every 42 ms` for the 1080p file, `1.6 + 0.7 ms` for the AVI,
  `0.8 + 0.4 ms` for the MJPEG `.MOV`. If the presented rate sits far below what those allow, the
  presentation or the renderer is the limit and not the decoder — which is the question the owner's
  Windows report needs answered (M37.4b, below, collects his two numbers).
- `doctor` names the window's renderer: the window writes `settings.ui_renderer` once per change
  (backend, device type, device name from `wgpu`'s adapter) and `doctor` prints
  `window: Vulkan · IntegratedGpu · Intel(R) Graphics (ADL GT2) (as the window last opened)`. A
  remote session that falls back to a software rasterizer (`Cpu`, WARP on Windows) is now one line
  away without a profiler.
- **The window follows the file's rate.** It repainted every 33 ms and converted a frame at most once
  in 25 ms, so every clip above 40 fps was drawn at 30. The presentation publishes the distance
  between its last two frames and the viewer repaints at that distance, taking one frame per
  repaint: a 15 fps file asks for 67 ms, a 60 fps one for 16. `video_tex_at` (the gate) is gone.

Still open in M37.4 and waiting for the owner: **M37.4b** — his two commands on the Windows machine,
and the decision they lead to (`WGPU_BACKEND=gl`, a smaller `max_width`, slice-parallel decoding).
Tests: **+0**; `cargo test` **417 passed, 0 failed, 23 ignored** (the `settings` round trip now
covers `ui_renderer`); clippy clean; `check.sh` 47 / 0; `source_language` 3.

**M37.5 (done) — the same files, with their sound and at their own speed.** The owner's second
report (“не играет. Быстро проматывает кадры без звука… тормознуто играет без звука”) was right: the
first three tasks made the pictures appear and nothing else, and I had checked `--decode-only`, not
playback.

- **An AVI has no timestamps at all.** `rff-format-avi` puts none on any packet and its `time_base`
  is one frame, so every frame landed at zero and the file was drawn as fast as the decoder went
  (the CLI stopped at its 10 s guard with `last PTS 0.00`). `video_loop` now counts packets and uses
  the counter as the clock, and the length comes from the AVI header's frame count — 10.0 s and
  29.1 fps for a 30 fps source. A container without a sample index seeks by dropping packets.
- **The sound had no decoder.** `rff-format-avi` keeps only 16-bit PCM and 32-bit float
  (`pcm_format`), `rff-format-mp4` maps the QuickTime PCM entries but not G.711: both files came back
  `CodecId::None`, the player started the audio thread anyway, said “with sound” and played silence.
  `player/audio_codec.rs` (228 lines, four tests) reads exactly the field those demuxers drop — the
  AVI `strf` `wFormatTag`/`wBitsPerSample` and the QuickTime sample-entry fourcc — and only when the
  codec is unknown: the AVI's 8-bit PCM and the MOV's `ulaw` both decode now. `has_audio()` means
  “a decoder exists”, `has_audio_track()` tells the viewer which of “no sound” and “this sound format
  is not supported” it is, and the audio thread is not started without a decoder.
- **The sound card got a ten-second buffer.** With `BufferSize::Default` a PipeWire device answered
  with a buffer of **ten seconds**: the first callback swallowed the whole ring (`played` 480 001
  samples for a 10 s file at 0.5 s, ring 0), so the sound arrived in bursts and “Stop” waited. 20 ms
  is asked for now, with the device's own size as the fallback; `played` grows **24 000 samples per
  0.5 s** at 48 kHz, i.e. real time, and the ring keeps its 4 s.
- **The false “cannot keep up”.** `audio_lag` was set by a starving counter that fired during the
  first 300 ms of every file, while the device was still opening, and the status claimed the sound
  was off while it played. The flag now has one cause: the presentation turning the sound off after
  two catch-ups.

Tests: **+11** in `photocat-player` (four for the AVI/QuickTime audio tables and the RIFF walk,
seven from M37.1–M37.3). `cargo test` **417 passed, 0 failed, 23 ignored**; clippy clean; `check.sh`
47 / 0; `source_language` 3; the budget 0 over. ADR 0059 carries the sound and the clock,
`docs/ARCHITECTURE.md` the four rules and a measurement row, `CHANGELOG.md`/`CHANGELOG.ru.md` one line
each.

**M37.1–M37.3 (done) — the video the archive holds but the player did not play.** The owner's report of
2026-11-30 (“2 156.MOV видео на windows тормозит, остальные даже не воспроизводятся”) was two holes
in the player, and the third file was not a defect at all.

- **`P1300517.AVI` was an “unknown video format”** when the index had accepted it: `format_registry()`
  held mp4 and mkv only, while `derive::VID_EXT` promises `mp4 mov avi mkv m4v 3gp webm mts`. Now
  `rff-format-avi` 0.8.3 and `rff-format-ts` 0.8.3 are registered beside them (Apache-2.0, the same
  family as ADR 0031, pure Rust, only in `photocat-player`), and `.3gp`/`.3g2` — the ISO base media
  files the phones of 2006–2012 wrote, which no crate claims — resolve through one alias table in
  `demux.rs::format_name`. The test `every_video_extension_of_the_indexer_opens` walks `VID_EXT` and
  asserts a working demuxer for each, so the indexer's promise and the player cannot drift apart
  again; the list of extensions has one owner, read as a dev-dependency.
- **`Лиза поёт бяки -буки.MOV` decoded 588 frames and drew none**: it is MJPEG `yuvj422p`, and
  `to_rgba` accepted `Yuv420p`/`Yuv420p10` only, returning `None` for every frame — silently. The
  converter now takes the format's own chroma divisors (4:2:0 halves both axes, 4:2:2 the width
  only, 4:4:4 neither) in both the straight and the rotated branch, plus packed `Rgb24` for a JPEG
  decoder that cannot go planar: **588/588 frames**, 0.1 ms each.
- **A JPEG's colour is its own.** The container of a 2008 camera carries no tag, so the untagged
  default (limited range, BT.709 above 720 px) drew the same frame at **half** ffmpeg's brightness:
  mean R/G/B 10.5 / 5.7 / 1.6 against 22.3 / 16.6 / 9.9. `coefficients` now reads the codec id —
  `CodecId::Jpeg` is full range and BT.601 — and the AVI's first frame lands at 22.4 / 18.4 / 10.0
  with at most 4 of 255 per pixel of difference from ffmpeg's decode.
- **A refusal instead of a black window (M37.3).** `to_rgba` returning `None` used to drop frame
  after frame until the file ended. Now the presentation stops with “the frame format … is not
  supported”, `App::playback_failed` files it under the open file, and the viewer shows the card a
  refused file already gets (M26.12): the reason, “Copy the reason”, `ffplay` and the system player
  behind an explicit press. The rest of the out-of-scope formats (12-bit, NV12) stay refused by name.
- **The 1080p file is not these defects.** `2 156.MOV` (H.264 High 1080p, 24 fps, 17.1 Mbit/s)
  decodes at **52.2 fps** on Linux and **42.0 fps** in the Windows executable of 2026-11-27 under
  Wine, and presents **23.9 fps** for a 24 fps source on both: the player holds real time here, with
  a 1.75–2× margin and a single-threaded decoder, while ffmpeg does the same file in 3.0 s of wall
  time (40×). What is slow on the owner's Windows machine is decode or presentation headroom, and
  M37.4 collects that machine's own two numbers (`play --decode-only` and `--frames 600`) before
  anything is changed for it.

Tests: **+7** in `photocat-player` (the registry walks `VID_EXT`; a 4:2:2 frame reads its own chroma
row; 4:4:4 has chroma per pixel; `Rgb24` keeps its channels; a JPEG is full range and BT.601 at
1920 px; the presentation refuses a 12-bit frame with its name; the message names the format) and
**+1** in `photocat-ui` (a refusal while playing offers the same way out). `cargo test` **413
passed, 0 failed, 23 ignored**;
clippy clean; `check.sh` 47 / 0; `source_language` 3; the module budget 0 over. ADR 0059 records the
decision, `docs/ARCHITECTURE.md` gains the containers, the frame formats and two measurement rows,
`CHANGELOG.md`/`CHANGELOG.ru.md` one line each.


**M30.2 (done) — one budget for every pass.** The 80 % rule of M30 now has a body:
`crates/photocat-core/src/sysinfo.rs` holds `Budget { threads, mem_limit }`, built once by each pass
before its pool. `Budget::new` takes the settings as a cap — `min(setting, 80 %)`, never above — so
the owner's rule stays a ceiling; the thread count is lowered again by the memory, because every
worker holds one photo: `mem_limit / photo_reserve(0, None)` is the number of decoded photos the RAM
can feed, and a 768 MiB cgroup over 8 cores resolves to **3 threads of 6** without anyone choosing a
number.

**The reservation.** `photo_reserve(file, dims) = file + w * h * 7` — the `RGB8` frame, the grey copy
the dHash reads and the scaled copy and encoder: 168 MB at 24 MP, 84 MB at 12 MP. The pass reads the
size from the image header (`derive::image_dimensions`, no decode) and holds the guard until the file
is done; a video reserves its own bytes only, because `ffmpeg` decodes its frame in another process.
A file larger than the whole budget takes the whole budget and is decoded alone; a worker that does
not fit waits on a `Condvar`, and the wait is counted: `Spend { peak, waits, waited }` rides in the
`index`/`ocr`/`faces` report as ` (1.2 s waiting for memory)`. Nothing swaps on purpose and no pass
is killed behind the owner's back.

**Threads and models.** `index`, `embed`, `ocr` and `faces` take `budget.threads()` for their `rayon`
pool and for `Model::load`/`FaceModel::load`. The new `crates/photocat-ml/src/embed/session.rs` is
the only place an ONNX session is built: `intra = threads`, `inter = 1`, because the pass already
spreads files over the threads and a second level would multiply the count past the budget. The
weights (182–393 MiB) live in the 20 % the rule leaves free. The cgroup pair costs the fact read:
22.4 → **29.5 µs** per call (M30.2, release), still nothing for a start and a page opening.

**Containers.** On Linux the available RAM is now `min(MemAvailable, memory.max - memory.current)` of
cgroup v2 when a limit is set. Without that branch a container was told about the host's 15.4 GiB and
the budget promised memory it could not get; the 4 GB / 2-core measurement below depends on it.

**The numbers** (release, corpus 2 230 files / 21.2 GiB, a fresh DB in `/tmp`, peak RSS polled from
`VmHWM`, all in a systemd scope with `MemorySwapMax=0`): `index --jobs 8` **67.7 / 67.9 / 68.4 / 70.2 s**
against the 59.6–67.7 s of M29.5–M29.7 (the machine's load sets the spread; 8 threads is below the
machine's 12, so the budget changed nothing in the pool), peak RSS **1 089 696 KiB** (1.04 GiB) of
the 9.7 GiB budget, **0 B** of swap, and 498–505 s of user CPU over 68 s = **7.4 of 16 cores** (46 %).
`embed --refresh --jobs 8 --batch 8` **93.5 s** for 2 229 files, peak RSS **421 164 KiB** (the
217.5 MiB model and the 8-preview batches). `ocr --jobs 4` **85.2 s**, 356 of 357 candidates, peak RSS
**400 368 KiB**. `faces --jobs 2` on the 120-photo quick corpus **32.6 s**, 112 faces in 67 groups,
peak RSS **629 364 KiB** (the 182.4 MiB model and two full frames).

**The 4 GB / 2-core container** (`archlinux:base-devel`, `--cpus 2 --memory 4g --memory-swap 4g`,
the corpus read-only, the host binary mounted): `doctor` sees **2 cores · 4.0 GiB available** — the
cgroup, not the host — and resolves **1 thread · 3.2 GiB**; the index runs **284.1 s**, peaks at
**633 192 KiB** of RSS (618 MiB) and **0 B** of swap. 259 errors: the minimal image has no `ffmpeg`
for the 258 videos, plus the known broken JPEG. The cgroup's own `memory.peak` reaches its 4 GiB
ceiling on page cache alone, which is the kernel's accounting, not the pass's RSS. The 768 MiB /
8-core scope resolves to **3 threads · 612.2 MiB** and is recorded in `docs/ARCHITECTURE.md`.

**One honest caveat.** The first attempt at the full-corpus `faces` run (8 workers, swap off in the
scope) drove this 15 GiB machine into a hard freeze after ~3 minutes; it was not repeated, and the
full-corpus `faces` row stays M30.5's job. The cause is not established: 8 workers of 84–168 MB each
is what the 80 % rule allows, the same 8 frames were decoded before M30.2, and the harness had swap
off in the scope. What the budget adds is the number: the pass now knows what it holds, and M30.5
can put that number on a chart.

`doctor` prints the budget this install resolves to, and the Russian line went through `count()`
(`3 потока`, not `3 потоков`). Tests: +6 in `sysinfo` — the 80 % and the caps, the memory-fed thread
count, a reservation that waits for room and counts the wait, the sentence the report carries in
both languages, a file larger than the budget, the cgroup `max` parsing — and no test changed
meaning. `cargo test` **405 passed, 0 failed, 23 ignored**;
clippy clean; `check.sh` 47 / 0; `source_language` 3; `rust-analyzer diagnostics .` 0 errors; the
Windows and macOS branches of `photocat-core` compile. ADR 0058 records the decision, `docs/
ARCHITECTURE.md` gained the section and six measurement rows, `CHANGELOG.md`/`CHANGELOG.ru.md` one
line each.

## Where we are

**M30.1 (done) — the machine's facts in one module.** The 80 % rule of M30 starts with knowing what
the machine has, and that reader is `crates/photocat-core/src/sysinfo.rs`:
`MachineFacts { cores, ram_total, ram_available }`, one `read()` and the two defaults M30.2 will
spend — `default_threads()` (80 % of the cores, never zero) and `default_ram_limit()` (80 % of the
RAM **available now**, not of the total, so a busy machine gives a pass less). Cores come from
`std::thread::available_parallelism`, affinity included; RAM from exactly one pair of branches:
Linux reads `/proc/meminfo` (`MemAvailable`, with the free + buffers + cache fallback of kernels
before 3.14), Windows calls `GlobalMemoryStatusEx` from kernel32, macOS asks `sysctl(3)` for
`hw.memsize`/`hw.pagesize` and `host_statistics64` (`HOST_VM_INFO64`, the call behind `vm_stat(1)`)
for the free and inactive pages — the macOS branch sits under `#[cfg(unix)]` beside the Linux one,
and every system call has its `SAFETY` comment. A failed read is zero, not a guess: the caller
decides what “unknown” means.

**Why not `sysinfo`.** The crate is MIT and licence-compatible, so this is not a licence refusal.
It is a “three numbers, twice a session” refusal: `sysinfo` is built for a long-running monitor
(process lists, per-disk usage, temperatures, a refresh thread) and brings its own dependency tree
and a mutable `System` handle into every build, the release pipeline included. ADR 0057 records the
trade, the licence and what we would do without our code: one `System::refresh_memory()` call and a
public surface of one struct, so a later switch touches no call site.

**The number.** `photocat doctor` now opens with two lines, in both languages:

```
machine: 16 cores · 15.4 GiB RAM · 12.0 GiB available
budget: 8 threads · 9.7 GiB RAM (80 % of the cores and of the available RAM, or the settings,
whichever is lower)
```

One `read()` costs **22.4 µs** on this 16-core machine (`machine_facts_measurement`, release, a
thousand reads), so reading at start and again on every opening of the Resources page costs a frame
nothing. The App-level read lands with the page that shows the numbers (M30.3); since M30.2 the
callers are `doctor` and every pass that builds its budget. The two unit tests assert the real machine
(cores ≥ 1, RAM > 0 on the three systems, available ≤ total) and the 80 % arithmetic (1 of 1 core,
12 of 16, 9.6 of 12.0 GiB). The Windows and macOS branches compile (`cargo check -p photocat-core
--target x86_64-pc-windows-msvc` and `--target aarch64-apple-darwin`); only the Linux one runs here.
`docs/ARCHITECTURE.md` gained the module, its row in the layer map and
the measurement; `CHANGELOG.md`/`CHANGELOG.ru.md` the `doctor` line.

## Where we are

**M29.7 (done) — the archive is only read, and a test says so.** “The originals do not suffer” rested
on a grep: `check.sh` forbids `remove_file` and `rename` outside the cache. Its dynamic half lives in
`crates/photocat/tests/archive_untouched.rs`. `every_pass_leaves_the_archive_as_it_was` builds a real
tree — 24 photos, a year folder with a folder inside it, a name with a space — snapshots every path,
size, mtime and sha256 (folder mtimes included, so a `.part` created and swept beside an original is
caught by the mtime alone), and runs the pass set, comparing the tree after each one: `index`,
`embed --retag`, `ocr --dry-run` and `ocr`, `faces --dry-run` and `faces`, `dupes` and the dry run of
`organize` with its target outside the archive. The weights are 217.5 MiB of CLIP and 182.4 MiB of
faces and cannot be committed, so the two ML passes are stubbed by their planning forms, which need
no weights, and their full runs are started too: a pass that finds no model must refuse by naming
the `models` folder — a panic or any other failure is a defect the test does not swallow.
`a_killed_run_leaves_the_archive_as_it_was` is M29.1's scenario again: 120 photos of 1600 px, the run
killed with `SIGKILL` the moment a random number of rows (1 to 40) has been committed, the archive
compared, the next run finishing the job, and at the end not one `.part` or `.tmp` anywhere under
the tree or the cache.

The guard bites, proved by breaking the app on purpose. A `.part` written beside every original fails
with “the set of files changed after index: 27 entries became 51”; the same part created and removed
inside the pass fails on the folder's mtime (178 076 956 → 225 078 458 ns) — so both halves of the
snapshot are load-bearing, the file set and the directory's time. On the owner's corpus (`#[ignore]`d,
`PHOTOCAT_BENCH_CORPUS`, release): 2 231 entries hashed in **18.7 s**, the run killed at **737 rows**
38.3 s in, the archive identical, the next run **1 493 indexed + 737 unchanged + 1 error** (the known
broken JPEG) in **38.8 s**, and nothing left behind. The two ordinary tests cost **9.2 s** of the
suite. `check.sh` §3 keeps the static rule and its line now names the test as the dynamic half. No
production file changed: `index.rs` and `storage.rs`, named in the plan, turned out to be innocent.
Tests: +2 passing, +1 `#[ignore]`d measurement; `cargo test` **397 passed, 0 failed, 22 ignored**,
clippy clean, `source_language` 3, `check.sh` 47 / 0, `rust-analyzer diagnostics .` 0 errors.

## Where we are

**M29.6 (done) — an interrupted run leaves a mark.** An index run that dies with the process used to
look exactly like a healthy one: the rows it had committed stayed, and nothing said the pass had
stopped in the middle. The run now writes `settings.index_run` — `{ started, root, count }`, one JSON
value like `root_passes`, so the schema and the file's `user_version` stay as they are — before the
pool starts, and the writer thread moves `count` **inside the same transaction as the batch it
commits**, so the mark never counts fewer files than the rows that landed. A resumed run finishes
thousands of files and writes a handful of rows, so the count also moves on the batch timer, in a
transaction of its own, and only when it moved. The end of the run — complete, stopped or failed —
clears the mark in one line after the writer joined, so a mark on disk means one thing: the process
died. `db::RunMark` lives in `crates/photocat-data/src/db/run_mark.rs`, its own subject file: `settings.rs` was at
659 of the 700 lines the budget allows.

The window reads the mark in `reload` — not while its own index pass runs, whose pass row is the
news — and the top strip draws one line under the pass rows: “the last pass was interrupted after
1 234 files” (the count through `i18n::count`, so the plural follows the language: “1 файл”,
“1 234 файла”), the folder name and the `YYYY-MM-DD HH:MM` of the start in grey, a “Index again”
button that starts the ordinary pass over the same root through `index_roots`, and a 20 px “×” whose
`App::dismiss_run_mark` removes the value for good. Nothing starts by itself: the line is a fact and
a button, never an automatic retry. A second window on the same database while a run goes there sees
the mark of that run — only the run itself knows it is alive — and that is written down in
`docs/ARCHITECTURE.md` § Indexing flow.

Measured on the corpus (2 230 files / 21.2 GiB, a fresh cache on the home disk, release):
`index --jobs 16` took **67.7 / 63.0 / 61.8 / 62.9 s** against the **59.6–65.7 s** of the four M29.5
runs, so the mark costs nothing measurable. `SIGKILL` 12 s in left **384 rows** and the mark
`{"count":384,…}` — the count and the rows agree exactly; the same pass again took 62.0 s, said
**1 846 indexed + 384 unchanged** and left no mark. Tests: +1 in `db/tests.rs` (the mark round-trips,
a broken value is no mark), +2 in `index.rs` (the count follows the finished files, not only the
rows; the mark leaves when the run is over), +2 frame tests in `ui/tests/shell.rs` (the line, the
button and the “×” in one frame, no pass started, the note gone after the press; the line fits
700×600 in Russian), and the M29.1 kill test now also asserts the mark after `SIGKILL` and its
absence after the run that finishes. `cargo test` **395 passed, 0 failed, 21 ignored**, clippy clean,
`source_language` 3, `check.sh` 47 checks / 0 violations, `rust-analyzer diagnostics .` 0 errors.
`App::new` stayed under its 200 lines by making `PickScope::default()` the initial set (`View` and
`KindFilter` carry a `#[default]`) instead of a 13-line literal.

**M29.5 (done) — a crash never leaves a half-file.** `photocat_core::atomic` is now the one place
that finishes a write: the bytes go into `<name>.part` beside the target and the part is renamed
into place — one step, one folder, no cross-device rename. It carries every file the app creates:
the preview (`derive::analyze_image`, `derive::save_thumb`), the video cover (ffmpeg writes the part
with an explicit `-f image2`, because a `.part` extension says nothing about the container, and the
frame is renamed when the process ends), the face crop (`faces::clusters`) and the showcase/export
copy (`atomic::copy`). A `.part` is never read as a preview, and the leftovers of a killed run are
removed before the next pass works: `sweep_parts` runs over the thumbs folder at the start of an
index, over the faces folder at the start of a face pass and over the export target before its
listing is read — a stale part there could otherwise be mistaken for an already exported file of the
same content. `files.thumb` is written only after the rename, and `index::preview_ok` additionally
checks that the named preview exists and is not empty: a row is a promise about a file, and a
preview whose bytes were lost with the power (or whose folder was emptied by hand) is rebuilt
instead of leaving a hole that no pass would fill.

The plan's "`<name>.tmp` / `<name>.part`" became one suffix, `.part`, so one sweep can find them all.
Two things came out of the measurement. The rename costs **nothing**: two runs of the corpus before
the change **62.8 / 65.7 s**, two after **59.6 / 60.8 s**. An `fsync` per preview, which the first
version had, cost **8–14 %** (71.2 / 71.6 s) and was dropped: a preview is derived data, the plan
asks for a rename, and `preview_ok` repairs the one case the flush would have covered. A copy of an
original is still flushed before its rename, because that file is not derived data. The guard of
`check.sh` gained one precise exception for `crates/photocat-core/src/atomic.rs` — it renames
`<name>.part` and removes `.part` files, never an original — and its line now names the module.

The guard is a test, not a promise: `crates/photocat/tests/crash_writes.rs` copies a tree of eight
12 MB PNGs twice — `organize --copy --apply` and `export --apply` — and at the moment a `.part`
appears it freezes the run with `SIGSTOP` (so the state is not a race), asserts that nothing under
the final name is a piece of a file, kills the process with `SIGKILL`, asserts the source tree is
byte-identical by size, mtime and sha256, then runs the pass again and asserts one whole copy per
source and **no `.part`** anywhere. With the old direct `std::fs::copy` the same test fails at the
first step — no part ever appears, so the run finishes with no window to look at. On a real corpus
run: `SIGKILL` 12 s in left 382 previews on disk and exactly **1 `.part`**, every preview a
decodable JPEG; the next run swept the part, kept 360 rows as “unchanged” and finished with **0
parts, 0 zero-length, 0 undecodable** previews. Tests: +4 unit tests in `atomic.rs` (the part beside
its target, a copy that is complete or absent, the sweep, a restarted write), +1 in
`derive/tests.rs` (a preview that cannot be renamed is an error and leaves no part), +2 in
`index.rs` (a preview that is not written is not registered; a row whose preview is gone or empty is
read again) and +2 integration tests. `cargo test` **389 passed, 0 failed, 21 ignored**, clippy
clean, `source_language` 3, `check.sh` 47 checks / 0 violations, `rust-analyzer diagnostics .` 0
errors.

## Where we are

**M29.4 (done) — an action a pass makes impossible is disabled and says why.** `App::busy_reason`
is the one place that answers what a run blocks: `BusyAction::{Compact, ClearPreviews, ClearFaces,
RebuildGroups}` and `PassKind`, which now also names the passes of the top strip (the status bar,
the progress row and a reason take the label from one place). The reason is the pass, what is left
of it and the way out — ““Indexing” is running, 412 files to go — wait, or press Stop” — built from
the pass's own `Progress`; a pass that has not counted its work yet names itself without a number,
and `VACUUM` promises neither a count nor a “Stop” because it has neither. The four buttons are
drawn with `add_enabled` and `on_disabled_hover_text`: the compaction (any pass holds the file), the
two cleanings and “Rebuild groups” (the pass that writes the same rows). A confirmation opened
before the pass started cannot write underneath it either — the press is refused with the same
reason and becomes a failure on the bar (`StorageAction::busy`).

The list stays short on purpose: since M29.1 the database is writable between batches, so a save, a
tag and a duplicate decision keep working during a run, and `a_run_takes_away_only_the_four_actions`
walks the seven views and every settings section, comparing the disabled targets with and without a
pass — nothing beyond the four loses its click. “Rebuild groups” is not disabled by its own pass:
that row turns into “reclustering…” and “Stop”, so the way out stands where the action was.

The guard is a frame test, not a promise: `no_button_a_pass_disables_lacks_a_reason` hovers every
button the run disabled (the tooltip delay set to zero) and asserts the exact reason is painted.
Two new strings for the reason table and one for an empty group list; the test harness now records
whether a target is enabled, which is what makes a dead button findable without a window. Measured
on a copy of the corpus DB (2 235 files), release, headless at 1240×840 and 700×600 in both
languages with an index pass running: the worst frame **4.37 / 4.30 ms** in English (1240×840 /
700×600) and **4.35 / 4.18 ms** in Russian, 4.18–4.41 ms across three runs; the four reasons
together **1.6 µs**. Tests: +4 passing in `tests/busy.rs` (the
reason and its pass, the honest list, the hover guard, the confirmation that cannot write under a
pass) and +1 `#[ignore]`d measurement; `cargo test` **381 passed, 0 failed, 21 ignored**, clippy clean, `source_language` 3, `check.sh` 47
checks / 0 violations, `rust-analyzer diagnostics .` 0 errors.

## Where we are

**M29.3 (done) — a write from the window runs off the frame, and the button says it is working.**
The name of a face group is the one write that reads the whole database: `faces::label` writes the
label and then runs `match_named` over every face. It leaves the frame now — `save_face_name`
names the start (“saving the name “…””, “removing the name…”) and spawns a thread that sends
`FaceNameReply { label, result }`; `pump_face_passes` reads it and `apply_face_name` writes the
answer. `WordButton` gained `pending`: the glyph becomes a 300° arc of the accent turned by the
frame clock, the word goes `text_dim`, the button takes no click at all (`Sense::hover`) and every
such frame asks for a repaint; the hint reads “saving the name…”. The row keeps its width, so the
page does not move on the press.

The answer was the other half of the freeze: it called the full `reload`, and `reload` drops the
texture cache — **198 ms in a single frame** on the corpus, most of it decoding the thumbnails
again. A saved name moves no face (M26.17: `match_named` only writes `face_matches`), so
`refresh_face_rows` re-reads just the labels and the proposals, and the answer frame is **9.5 ms**.

Measured on a copy of the corpus DB (2 237 files, 2 498 faces, 637 groups), release, the People
screen at 1240×840: the press **0.05 ms**; 10 frames while the thread ran (the save itself ~0.25 s
of thread time), the worst **9.5 ms**; an own tag **0.36 ms**; a decision on a duplicate
**0.23 ms**. Tests: +1 frame test in `tests/faces.rs` — the arc of the accent inside the button, the
dim word, no second press, “saving the name” then “the group is named: “Ann”” on the bar, and the
group really carries the name — and +1 `#[ignore]`d measurement in the same file
(`PHOTOCAT_BENCH_DB`); `keep_duplicate` is `pub(crate)` so the measurement presses the real path.
`cargo test` **377 passed, 0 failed, 20 ignored**, clippy clean, `source_language` 3, `check.sh` 47
checks / 0 violations, `rust-analyzer diagnostics .` 0 errors.

## Where we are

**M29.2 (done) — the status line keeps the last message, in its own tone.** The bar has two slots
(M29.2): the dot and the pass word — one pass by name, “N passes” for more — and, after a “·”, the
last message. A running pass no longer hides the message, which is what the owner saw when a name
saved in People during indexing failed with “database is locked” and the bar said “Indexing”.
The tone belongs to the text: `App::status_error: Option<String>` holds the failed text and
`status_failed` compares it with the current message, so any later message clears the tone by
itself — not one success path had to learn about it. `App::fail()` marks a failure (69 sites in 18
files call it) and draws it in `danger` with a 16 px “×” (“Dismiss the message”, the new term in
`i18n/terms/shell.rs`); a fact stays in `text_med`, and “Ready” stands when neither a pass nor a
message is there. A failure survives the end of a pass — `pump_passes` saves it and restores it when
nothing failed in that frame — and a reload: `apply_loaded` and `note_hidden_roots` leave a standing
failure alone. The message takes the room the counters leave (260 px stay for them) and is cut to
one line with the whole text in its hint.

Two defects fell out of the work. `save_face_name` wrote the message and *then* reloaded, and
`apply_loaded` wrote the count line over it — the name of a group was never announced on a healthy
database; the reload now runs first. And a long success message could push the counters off the bar.
Three write paths that lived inside a closure moved into a method so a test can reach them:
`save_face_name`, `add_own_tag` (`card_tags.rs`) and `move_to_trash` (`trash.rs`, called by the
card). Tests: +2 frame tests in `tests/shell.rs` — the two slots, the danger tone, the dismissal,
the pass end and a later fact (a 780-character failure keeps its “×” and the counters inside
1240×840), and the five failure paths (the name save, an own tag, an album name, the app trash, the
face split) against an unreachable database, each asserted in `danger` by its colour. `cargo test`
**376 passed, 0 failed, 19 ignored**, clippy clean, `source_language` 3, `check.sh` 47 checks / 0
violations, `rust-analyzer diagnostics .` 0 errors.

## Where we are

**M29.1 (done) — the index commits in batches, so the database is writable during a run.**
`index::Batch { rows: 500, every: 1 s }` and one final commit when the pool drops its sender;
`HAND_OVER` keeps the write lock free for 250 ms after each batch, because a bare commit frees it
for microseconds only and SQLite's busy handler retries at most every 100 ms. Measured on the corpus
(2 230 files, 21.2 GiB, a fresh cache each run): a decision written from a second connection during a
run waits **at most 1.04 s** at 1 batch a second, 0.11 s at 10 and 0.02 s at 100, and is never
refused — 841 / 1 457 / 1 719 writes, 0 errors; the run costs **nothing measurable** — 57.1 s with one
transaction for the whole run (the code before the change), 56.6 s at 1 batch a second, 55.7 s at 10,
58.3 s at 100 (**+2.1 %**). The plan's 2 s interval was wrong and the measurement said so: a waiting
writer waits out one whole interval, so 2 s measured 2.04 s. `busy_timeout` 2 s → 5 s. After
`SIGKILL` mid-run the file passes `PRAGMA integrity_check`, keeps every committed row and the next run
reports them as "unchanged". Tests: +3 unit (the writer: a batch lands mid-run, a second connection
writes, a stop keeps the rows) and `crates/photocat/tests/index_batches.rs`, +1 `#[ignore]`d
measurement there (`PHOTOCAT_BENCH_CORPUS`); `cargo test` **374 passed, 0 failed, 19 ignored**,
clippy clean, `source_language` 3, `check.sh` 47 checks / 0 violations, `rust-analyzer diagnostics .`
0 errors. The archive guard of `check.sh` now names its subject — the production sources; an
integration test may clear the tree it made under the OS temp dir.

**M27.8 (done) — the closing measurement and the documents that stop lying.** The last four
`BUDGET_EXEMPT` items are split and the list is **empty**: `derive.rs` is `derive/` by subject
(`hash`, `exif`, `preview`, `video`, `text`, `vision`), `organize/export.rs` is `export/` by step
(`plan`, `names`, `apply`, `cache`, `cli`), `icon::paint_icon` is `icon/` (a `Brush` with the
primitives and four geometry groups: `shell`, `views`, `files`, `player`), and `library::reload` is
`load_index` + `apply_loaded` with a `Loaded` struct. No behaviour changed and no test body was
edited: the moves are `use` paths and the visibility each new module needs. The code is **56 181
lines in 181 files** (from 52 104 in 17; production 39 878), the biggest production file is
`crates/photocat-ml/src/embed/model.rs` at **697** lines, and the crate count stays **8**. Measured
on this machine: `cargo build --release` **3 min 47 s** from scratch and **8.8 s** after `touch
crates/photocat-ui/src/screens/grid.rs`; `cargo test` **6 min 07 s** cold and **7.4 s** warm, **370
passed, 18 ignored**; `cargo test --test source_language` 3 checks; `check.sh` **47 checks, 0
violations**; clippy clean; `rust-analyzer diagnostics .` 0 errors. The documents name the crates
and their modules: `docs/ARCHITECTURE.md` (the crate table, the module tree and the dated row in
§ Measurements), `AGENTS.md` §3, `plan/I18N.md`, `docs/UI.md`, `docs/DECISIONS.md`, the four skills
and this record; no document names the old one-crate `src/` tree as the code's home.

**M27.7 (done) — the workspace: eight crates, so the layer map is a compile error.** `Cargo.toml` is a
virtual manifest and the code lives in `crates/`: `photocat-core` (4 583 lines: `derive`, `tools`,
`i18n`, `flags`), `photocat-data` (5 113: `db`, `storage`, `recycle`), `photocat-engine` (4 625:
`index`, `dupes`, `organize`, `verify`), `photocat-ml` (5 434: `embed`, `faces`, `ocr`, `eval`),
`photocat-player` (1 857: `player`), `photocat-ui` (31 710), `photocat-cli` (2 237) and the binary
`photocat` (70). `crates/*/src` is **55 629 lines in 164 files**, from 55 581 in 159: the only new
lines are the five `lib.rs` headers, and `ui/mod.rs`/`cli/mod.rs` became `lib.rs` of their crates.
Not one function or test body changed — the edits are `use` paths, `include_str!`/`include_bytes!`
paths and `index::Existing`/`can_skip`, which the frame test reads and which are `pub` now. Three
things moved from the table of ADR 0055: `eval` to ml (it reads the CLIP tags, so engine would drag
`ort` in), `recycle` to data (it needs `db`, `i18n`, `trash`), and the flag reader to core (`dupes`,
`organize` and `verify` parse their own arguments in L2; asking the CLI crate would be an upward
edge). `cargo tree -e normal` shows no upward edge.

`check.sh` shrank from 261 checks to **47**: the layer greps and the "egui only in the window" grep
became one `cargo tree -e normal -p <crate>` assertion per crate plus a manifest check that
`egui`/`eframe`, `ort`/`tokenizers`, every `rff-*`/`cpal` and `ureq` are declared by exactly one
crate; the archive, network, English, budget and DECISIONS checks keep their meaning.
`crates/photocat/tests/source_language.rs` walks `crates/*/src` and names files relative to
`crates/`; it still fails on the same things. `cargo test` runs 385 tests (18 ignored by design) and
the 3 guard tests pass; `cargo clippy --all-targets --locked -- -D warnings` is clean;
`rust-analyzer diagnostics .` reports 0 errors; the GUI lives to the 6 s smoke timeout.

**Behaviour, measured on the real 2 230-file DB.** `stats`, `dupes --max-dist 6`, the `organize` dry
run, `albums list --tree`, `models list`, `doctor`, `search "торт" --top 5` and
`clusters --k 5 --out` are byte-identical to the binary built from the parent commit; `cargo build
--release` still makes one `photocat`.

**Size.** Linux: 94 088 712 B, from 90 551 056 (+3.9 %). The Windows exe of ADR 0050 **links** —
`cargo xwin build --release` for `x86_64-pc-windows-msvc` — at 66 213 888 B, from 62 598 144
(+5.8 %), so criterion 5's ±2 % is missed. The extra is per-crate codegen, not code: the source
grows only by five `lib.rs` headers, and the lock gains no dependency. Two profiles were measured and
rejected: `lto = "thin"` 67 361 792 B (+7.6 %), `lto = true` 57 020 928 B (−8.9 %) — neither lands in
±2 %, so the release profile stays as it was. On this machine the `cargo xwin` link also needs
`-L native=~/.cache/cargo-xwin/shim`, because the SDK spells `DirectML.lib`/`PathCch.lib` in lower
case and the shim holds the expected names (cargo-xwin 0.24.2, ADR 0050); this is the environment,
not the code.

**M27.6, step 6i (done) — M27.6 is closed.** The 10 548-line test module became `crates/photocat-ui/src/tests/`:
`mod.rs` (1 820) is the harness — `window_frame`, `window_layout`, `dialog_parts`,
`strict_overlap`, the shape collectors, the event builders and the builders of rows, albums,
settings and calendars — and one file per screen lies next to it: `shell.rs` (1 262), `grid.rs`
(1 035), `albums.rs` (954), `faces.rs` (753), `inspector.rs` (669), `viewer.rs` (594),
`calendar.rs` (592), `settings.rs` (550), `integrity.rs` (474), `folders.rs` (467), `library.rs`
(428), `layout.rs` (357), `dialogs.rs` (311), `dupes.rs` (282), `icons.rs` (261), `theme.rs` (216)
and `trash.rs` (101). `app.rs` is **456** production lines; `#[cfg(test)] mod tests;` sits in
`ui/mod.rs` and every test path is `ui::tests::<screen>::*`. The 192 `#[test]` functions and the 9
`#[ignore]` measurements are the same; the only edits inside a test body are three `super::faces`
names, now `super::face_pass` (the harness owns the name `faces` for the screen's test module), and
the `include_str!` paths stayed valid at the same folder depth. `budget.awk` and
`tests/source_language.rs` now treat a file under a `tests/` folder like `tests.rs` — test code from
the first line, outside the production budget, free to compare Russian data. `cargo test` 367 + 3,
clippy clean, `check.sh` 261 / 0, `rust-analyzer diagnostics` 0 errors.

**M27.6 is closed (2026-11-30).** `app.rs` is **456** lines: the struct `App`, `run`,
`first_lang`, `window_icon`, `date_source`, `file_name`, `dialog_width`, `dialog_height`,
`score_percentile`, the `note_target` door of the tests and the 16-line `impl eframe::App` router.
Step 4 moved the inspector, the file card and the viewer; step 5 moved every screen — "Integrity",
"Trash", "Duplicates & series", "People", "Albums" and "Calendar" — one by one; the window stayed
identical at every move. Step 6a moved the album dialogs, step 6b the settings dialog with its seven
panes, the storage confirmations and the limited-feature info, step 6c the folder list with the
built-in picker, step 6d the prologue and the fourteen pumps to `ui/actions/` and the chrome to
`ui/window.rs`, step 6e the frame's content to `ui/content/`, step 6f the rest of `impl App` to
`ui/actions/`, step 6g the vocabulary to `ui/model.rs`, the month heading to `ui/screens/` and the
`WordButton` to `ui/buttons.rs`, and step 6h the whole test module out of the file. Step 6i closed
the last acceptance criterion — the tests live next to what they check (see below). M27.7 (the
seven crates) followed; M27.8 closed the milestone.

**The queue after M27 (planned 2026-11-30).** `plan/BACKLOG.md` § "The queue after the
refactoring" holds seven milestones, in dependency order: M29 (a pass stops owning the window —
batch commits, an honest status line, a background save with a spinner, disabled actions with a
reason, atomic writes, an interrupted-run mark, a crash test), M30 (the machine's resources — the
facts, the 80 % budget, the settings, the live numbers in the status bar), M31 (the pass report —
a `runs` row per pass and a window with the numbers, plus the stale sizes in "Storage"), M32
(indexing speed and the medium — one read per file, photos before videos, per-medium profiles,
ETA), M33 (the cache and the database — preview profiles, f16 vectors, a tag row of four numbers,
a slimmer `files` row), M34 (the version from GitHub, the consent-gated check of `releases/latest`,
the update notice with the release notes and a download that opens the GitHub release in the
browser — installation stays manual — plus an “About” card with the version, the author, the
licence and the paths, and the Windows exe's icon and VERSIONINFO resource), M35 (the model
controls in one place: the People page
loses the duplicate "Check the model", Settings checks both weight sets in the background).
M27.8 closed the workspace move; M29 is the first task of this queue.

**The documentation is English only (2026-11-30).** The owner stopped the Russian translation of
the working documents: `AGENTS.ru.md`, `plan/*.ru.md`, `docs/*.ru.md`, the mock-up notes and the
four skills are deleted, every English document lost its "Russian version" line, and `AGENTS.md`
§6, `plan/I18N.md` and the changelog carry the rule. Russian remains a product surface only —
`crates/photocat-core/src/i18n/terms/`, the CLI help and report strings, `CHANGELOG.ru.md`, `README.ru.md`,
`docs/index.ru.md`, the package readme and the channel post — because nothing reads a development
document in Russian except the owner, who reads the source in English.

**M27.6, step 6h (done, with one part left).** The test module left `app.rs`: the 10 548-line body is
`crates/photocat-ui/src/tests/`, declared as `#[cfg(test)] mod tests;`, so every test path (`ui::tests::<file>::*`)
and every `super::` reference stayed as it was; only the six `include_str!` paths gained `../`.
`app.rs` is **494** production lines. `budget.awk` counts a `tests.rs` module as nothing, so the test
file is outside the budget. What the acceptance criterion still asks is a per-screen split (each
screen's tests next to it under `ui/tests/`); that is left for the next step, and this file keeps
the harness and all 367 tests together for now. `cargo test` 367 + 3, clippy clean, `check.sh`
257 / 0, `rust-analyzer diagnostics` 0 errors.

**M27.6, step 6g (done).** The last production code left `app.rs`, which is now **492** production
lines, from 1 003 and under the 700-line budget, so its `BUDGET_EXEMPT` entry is gone (4 items now,
from 5). `ui/model.rs` (335) holds the vocabulary of a window — the reply types of the background
passes, `View`, `KindFilter`, `YearPick`, `StorageAction`, the viewer's records, `SettingsTab`,
`AlbumPick`, `PickScope`, the three hints, the sort table and `pick_kind`/`sort_label`/
`cmp_date_none_last`; `ui/screens/month_heading.rs` (150) holds the month groups and the pinned
heading (`month_groups`, `MonthHead`, `month_header`, `draw_sticky_month`); the `WordButton` widget
implementation joined its type in `ui/buttons.rs` (246, from 179). `app.rs` re-exports all of them,
so not one call site or test body changed. The window is identical: `cargo test` 367 + 3, clippy
clean, `check.sh` 248 / 0, `rust-analyzer diagnostics` 0 errors.

**M27.6, step 6f (done).** The rest of `impl App` left `app.rs` for `crates/photocat-ui/src/actions/`: `library.rs`
(495 — `reload`, the catalogs and their facts, the pins, `filtered`/`ordered`, the preview cache and
the missing set), `albums.rs` (479 — the tree, the open node, the dialogs, the export plan and its
start, `album_apply`, the picker, `init_calendar`), `selection.rs` (262 — `save_settings`, the
filters that reset the pick, the scope, `select_one`/`pick_clicked`/`pick_all`, the keys, the cell
style), `passes.rs` (243 — index, CLIP, OCR and the word search), `face_actions.rs` (188 — the face
pass, the groups, the split and the quarantine) and `init.rs` (209 — `App::new`). `app.rs` is now
**1 003** production lines, from 2 816, and holds the struct, `impl eframe::App` (16 lines), the
small types, `score_percentile` and the tests; there is no `impl App` in it at all, so that entry
left `BUDGET_EXEMPT` (5 items now, from 6). The 282-line `reload` moved with the rows and keeps its
number under the new path. The window is identical: `cargo test` 367 + 3, clippy clean, `check.sh`
242 / 0, `rust-analyzer diagnostics` 0 errors.

**M27.6, step 6e (done).** The content of the frame left `app.rs` for `crates/photocat-ui/src/content/`: `mod.rs`
(654) holds `ContentState` — the rows, the groups, the albums and the faces taken out of `App`, the
calendar, the filters, the ribbon and the ~45 presses — `content` (55: the tile cache leaves `App`
too, so the drawing can still borrow the settings), `content_state` (1), `content_title` (85: the
name and the facts of each view), `draw_content` (1: the one `CentralPanel` and its ribbon),
`draw_view` (1: the dispatch) and the six bodies — `draw_grid`, `draw_albums`, `draw_dupes`,
`draw_calendar`, `draw_faces`, `draw_trash` — each holding the borrows its screen needs; `press.rs`
(415) holds `apply_content` and the eleven press groups — the rows come back first (`return_rows`),
then the duplicates threshold, the view settings, the album requests, the chips, the tiles and the
trash, the face settings, the quarantine and the face groups. `ContentState` is the context and the
press struct the 6d note asked for. `impl eframe::App for App` is **16** production lines and `ui` is
gone from `BUDGET_EXEMPT` (6 items now, from 7); `app.rs` is **2 816** production lines, from 3 581.
The window is identical: `cargo test` 367 + 3, clippy clean, `check.sh` 231 / 0, `rust-analyzer
diagnostics` 0 errors.

**M27.6, step 6d (done).** The frame started to leave `app.rs`. `crates/photocat-ui/src/actions/` (M27.6's
`actions/` in the tree) holds what a frame does besides drawing: `mod.rs` (the note) and `pump.rs`
(485: `begin_frame` — the palette, the coasting scroll and the pick-keys — then the fourteen pumps of
the background passes in four groups: `pump_index_passes` (161: indexing, CLIP tags, the recompute,
the compaction, a word search and the download), `pump_text_passes` (47: OCR and the program search),
`pump_face_passes` (115: the faces, the count of the matching sliders and the face weights) and
`pump_file_passes` (89: the trash, the album export and the integrity check), with `pump_passes`
calling the four). `crates/photocat-ui/src/window.rs` (89) holds the chrome: `draw_window_chrome` — the top strip and
the status line, the left panel, the card or the group list on the right, the nine dialogs, the two
photo polls and the "Integrity" form, which ends the frame with `true` instead of the old `return`.
`sync_pick_scope` and `pick_keys` are `pub(crate)`; no test body changed. `impl eframe::App for App`
fell 1 281 → 771, under the 800-line budget, so its `BUDGET_EXEMPT` entry is gone — the list falls
8 → 7. `app.rs` is **3 581** production lines, from 4 096, its `impl App` 1 811, and `ui` is 769,
from 1 279 — the last function over the budget, and what step 6e has to split: the central block
takes `self.items`, `self.groups`, the albums and the faces by `std::mem::take` into ~40 locals that
the drawing closures write back, so it needs a context and a press struct of its own, the way the
screens got `DupesPress` and `AlbumsPress`. The window is identical: the frame tests pass without
edits. `cargo test` 367 + 3, clippy clean, `check.sh` 224 / 0, `rust-analyzer diagnostics` 0 errors.

**M27.6, step 6c (done).** The folder list and the built-in picker left `app.rs` for
`ui/screens/folders.rs` (617 lines): `roots_modal` (67: the modal, the header, the scroll over the
folders and the footer), `root_row` (48: the tick that shows or hides a catalog, the name with the
catalog-menu mark and the three actions), `root_passes` (54: the faces/tags/text boxes and
"Forget…"), `root_forget_row` (33: the confirmation, DB rows only), `roots_footer` (26),
`apply_roots_press` (133: every press applied after the dialog closes — `RootsPress`), and the picker
with `refresh_picker` and the two `drive_roots` variants. The 374-line `roots_modal` is gone from
`BUDGET_EXEMPT` — the list falls 9 → 8 — and `REFRESH_HINT` moved with the button that reads it.
`index_roots` and `refresh_root_counts` are `pub(crate)`, `roots_modal` and `picker_modal` are
`pub(crate)`, and the picker's source guard now reads `screens/folders.rs`, so no test body changed.
`app.rs` is **4 096** production lines, from 4 644, and its `impl App` is 1 816, from 2 366. The
window is identical: the frame tests pass without edits. `cargo test` 367 + 3, clippy clean,
`check.sh` 222 / 0, `rust-analyzer diagnostics` 0 errors. What is left of M27.6 is the frame itself:
`impl eframe::App for App` (1 281) with `ui` (1 279).

**M27.6, step 6b (done).** The settings dialog left `app.rs` for `crates/photocat-ui/src/screens/settings/`: `mod.rs`
(275 lines: the modal with its section list and the per-section scroll, `settings_section`, the
"Interface" and "Indexing & duplicates" panes), `model.rs` (296: the catalogue, the state with its
sha256 check, the folder and the limit, the consent and the download), `tags.rs` (503: the three
thresholds, the dictionary editor and its five actions), `storage.rs` (288: the facts of the cache,
the compaction and the three confirmations with the modal) and `programs.rs` (571: the programs of
ffmpeg/ffprobe/tesseract, "Find the programs", the "Text on photos" pass and the limited-feature
dialog with its install hint). Two functions were over the 200-line budget and were split by what
they drew, so both `BUDGET_EXEMPT` entries fell away: `settings_model` (236) is now
`settings_model_pick`, `settings_model_state`, `settings_model_folder` and `settings_model_download`,
and `settings_tag_dictionary` (202) is now `tag_dictionary_rows` and `tag_dictionary_actions`. The
list falls 11 → 9. `SettingsTab::ALL`, `icon` and `label` and `dialog_height` became `pub(super)`,
and `settings_modal`, `settings_section`, `storage_modal`, `limited_modal`, `settings_model`,
`settings_tags`, `settings_storage`, `settings_text`, `settings_tools`, `refresh_tool_states`
and `apply_tool_search` are `pub(crate)`, so no call site or test body changed except the source
guard of the picker (`the_folder_picker_never_uses_the_available_width`), which bounded the picker
by the doc comment of `storage_modal` — a neighbour that moved; it now ends at the method's own
closing brace. `app.rs` is **4 644** production lines, from 6 462, and its `impl App` is 2 366,
from 4 159. The window is identical: the frame tests pass without edits. `cargo test` 367 + 3,
clippy clean, `check.sh` 220 / 0, `rust-analyzer diagnostics` 0 errors. Step 6 continues with the
folders and the picker, and then the frame itself.

**M27.6, step 6a (done).** The album dialogs left `app.rs` for `ui/screens/album_dialogs.rs`
(404: the album name and parent dialog, the "add photos to an album" chooser and the export
plan). `AlbumPick` stayed in `app.rs` and its fields became `pub(crate)`; `album_pick_commit`,
`album_commit_dialog`, `export_build`, `export_plan_key`, `export_dialog_open`, `export_show_plan`
and `export_start` are `pub(crate)` so the dialogs call them. `app.rs` is **6 462** production
lines, from 6 852, and its `impl App` is 4 159. The window is identical: the frame tests pass
without edits. `cargo test` 367 + 3, clippy clean, `check.sh` 203 / 0, `rust-analyzer diagnostics`
0 errors. Step 6 continues with the settings dialog, the folders and the picker, the storage and
the limited-feature info.

**M27.6, step 5f (done) — step 5 is closed.** The "Calendar" screen left `app.rs` for
`ui/screens/calendar.rs` (653: `CalScale`, the 16 date helpers, `CalCtx`, the body, the heading of
the layers and the photos of the picked period) and `ui/screens/calendar_layers.rs` (566: the
year, month, week and day layers, each a function of its own; the biggest 149 lines). The four
blocks used to be one 711-line arm; the layer functions take `CalCtx` and copy the picked
year/month/day/scale/week in and out, so the drawing code inside them did not change. The test
re-exports keep the old paths (`super::days_in_month`, `super::weeks_of_month`, …). `app.rs` is
**6 852** production lines, from 7 848. The window is identical: the frame tests pass without
edits. `cargo test` 367 + 3, clippy clean, `check.sh` 201 / 0, `rust-analyzer diagnostics` 0
errors. Step 5 of six is closed; step 6 (the dialogs) is next.

**M27.6, step 5e (done).** The "Albums" screen left `app.rs` for `ui/screens/albums.rs` (526:
`AlbumDialog`, `AlbumAction`, `AlbumsCtx`, `AlbumsPress` and the body — the control row, the
breadcrumb, the root cards, the tree, the album actions and the photos in album order) and
`ui/screens/album_tree.rs` (197: `album_label`, `album_visible`, `album_tree_row`,
`draw_album_tree` and `album_header`). The tree stayed a file of its own, so both files keep the
budget. `app.rs` is **7 848** production lines, from 8 469. The window is identical: the frame
tests pass without edits. `cargo test` 367 + 3, clippy clean, `check.sh` 197 / 0,
`rust-analyzer diagnostics` 0 errors. Step 5 of six; `calendar` is the last screen.

**M27.6, step 5d (done).** The "People" screen left `app.rs` for two files: `ui/screens/faces.rs`
(409: `FaceSettingsPress` and `FaceSettings` — the model, the counters, the passes and the tuning;
its 305-line `draw` is split into the model, the counters, the actions and the tuning) and
`ui/screens/people.rs` (472: `FacesCtx`, `FacePress`, the body and the quarantine, the "all
together" search and the open group as four functions, the biggest 153 lines). The `FacesCtx`
holds the state taken out of `App` for the frame; `cells` and `face_cells` are passed beside it,
so the thumbnail borrows do not outlive the arm. `app.rs` is **8 469** production lines, from
9 145; `BUDGET_EXEMPT` falls 12 → 11, and the 305-line `draw` is gone from the list. The window is
identical: the frame tests pass without edits. `cargo test` 367 + 3, clippy clean, `check.sh` 193 /
0, `rust-analyzer diagnostics` 0 errors. Step 5 of six; next are `albums` and `calendar`.

**M27.6, step 5c (done).** The "Duplicates & series" screen left `app.rs` for
`ui/screens/dupes.rs` (236: `DupesPress`, `DupesSettings` and the body — the threshold, the pass,
the plan and the groups as cards of tiles). The 305-line `draw` is split into the threshold, the
actions and the facts, each under 45 lines. `app.rs` is **9 145** production lines, from 9 332.
The window is identical: the frame tests pass without edits. `cargo test` 367 + 3, clippy clean,
`check.sh` 187 / 0, `rust-analyzer diagnostics` 0 errors. Step 5 of six; next are `faces`,
`albums` and `calendar`.

**M27.6, step 5b (done).** The "Trash" screen left `app.rs` for `ui/screens/trash.rs` (184: the
body with the facts and the two actions, the emptying confirmation and the background move to the
OS trash; `TrashPress` carries the two presses back to the frame, and `App::trash_modal` /
`App::start_trash` moved with it). `app.rs` is **9 332** production lines, from 9 453. The window
is identical: the frame tests pass without edits. `cargo test` 367 + 3, clippy clean, `check.sh`
184 / 0, `rust-analyzer diagnostics` 0 errors. Step 5 of six; next are `dupes`, `faces`, `albums`
and `calendar`.

**M27.6, step 5a (done).** The "Integrity" screen left `app.rs` for `ui/screens/integrity.rs`
(588: the form — the three paths, the three buttons, the reminder and the report — split into
`integrity_fields`, `integrity_reminder` and `integrity_result`, so the 305-line `integrity_panel`
is gone and its `BUDGET_EXEMPT` entry with it) and `ui/screens/integrity_report.rs` (171:
`IntegrityOutcome` with the verdict, the status line and the report). The passes keep their place
in `App` — `integrity_plan`, `integrity_start` and `note_integrity` moved with the types and are
`pub(crate)`; `IntegrityJob`, `IntegrityOutcome`, `IntegrityPlan` and `IntegrityReply` are
re-exported from `app.rs`, so `ui/shell/top_strip.rs` and the 192 test bodies did not change.
`app.rs` is **9 453** production lines, from 10 159; `BUDGET_EXEMPT` falls 13 → 12. The window is
identical: the frame tests pass without edits. `cargo test` 367 + 3, clippy clean, `check.sh` 181 /
0, `rust-analyzer diagnostics` 0 errors. Step 5 of six; the remaining screens are `trash`, `dupes`,
`faces`, `albums` and `calendar`.

**M27.6, step 4b (done).** The viewer left `app.rs` for five files in `ui/screens/`: `viewer.rs`
(606: the list for paging, `open_viewer`, the steps, the series of the day, `face_focus_for`, the
orchestrator `viewer_modal` (158), `viewer_advance` and `viewer_apply`, with the per-frame records
`ViewerActions`, `ViewerView`, `ViewerMedia` and `ViewerCtx`), `viewer_media.rs` (397: the photo
queue, the player and `viewer_load`), `viewer_parts.rs` (533: the header, the tools, the body, the
playback bar and the refused-video card), `viewer_frame.rs` (367: `draw_viewer_image`, the turn,
the face chips, the series strip and `clamp_pan`) and `viewer_face_panel.rs` (180). The 855-line
`viewer_modal` is gone — the header, the tools, the body and the playback bar are functions under
the 200-line budget — so its `BUDGET_EXEMPT` entry is gone too and the list falls 14 → 13. `app.rs`
is **10 159** production lines, from 12 007, and 20 712 in total, from 22 560. The viewer structs
and the moved methods are `pub(crate)`; `Viewer` gained `Clone`, so the apply pass writes it back
without a move. The window is identical: the frame tests pass without edits and the 192 `#[test]`
functions are untouched. `cargo test` 367 + 3, clippy clean, `check.sh` 175 / 0,
`rust-analyzer diagnostics` 0 errors. Step 4 of six is closed; step 5 (the screens) is next.

**M27.6, step 4a (done).** The inspector left `app.rs` for
`ui/screens/`: `inspector.rs` (551: `details_panel` and the 44 px band, `file_card` and the one
`file_card_content` entry, `card_preview`, `card_identity`, `card_albums`, `card_text` with
`highlight_job`) and `card_tags.rs` (278: `card_ai_tags`, `card_own_tags`). The 656-line card
function became five, each under the 200-line budget, so its `BUDGET_EXEMPT` entry is gone and the
list falls 15 → 14. `app.rs` is **12 007** production lines, from 12 762, and 22 560 in total, from
23 315. The window is identical: the frame tests (`window_frame`, `dialog_parts`) pass without
edits and the 192 `#[test]` functions are untouched. `cargo test` 367 + 3, clippy clean, `check.sh`
163 / 0, `rust-analyzer diagnostics` 0 errors. Step 4a of step 4; the viewer was next.

**M27.6, step 3 (done).** The grid and the cells left `app.rs` for `ui/screens/`: `grid.rs` (282:
`draw_files` and the three cell views — `draw_tiles`, `draw_flow`, `draw_list` — with
`frame_aspect`, `row_fit`, the three list metrics and `caption_date`), `cards.rs` (556: the file
tile `draw_cell` and `caption_name`, the face tile `FaceCells`, `FaceTile` and `draw_face_cell`),
`album_cards.rs` (432: `album_card_size`, `cover_badge`, `cover_cells`, `paint_cover_mosaic`,
`draw_album_cell`, `album_row_height`, `draw_album_row`, `album_covers`, `draw_album_cards`,
`album_cards_of`, `album_sort_label` and `album_date`) and `mod.rs` (6). Three files, not the plan's
two: the file tile, the face tile and the album cards came to ~1 250 lines, so `cards` split by
subject and every file stayed under the 700-line budget (step 1 added `buttons.rs` and `image.rs`
for the same reason). `app.rs` was **12 762** production lines, from 13 969, and 23 315 in total,
from 24 522; the tree grew by 69 lines — the module headers and the imports. `caption_name` is
re-exported from `app.rs`, so `ui/shell/catalog.rs` did not change; the other moved helpers are
`pub(crate)`, and `app.rs` re-imports what it still calls, so not one call site or test body
changed. The window is identical: the frame tests (`window_frame`, `dialog_parts`) pass without
edits and the 192 `#[test]` functions are untouched. `cargo test` 367 + 3, clippy clean, `check.sh`
158 / 0, `rust-analyzer diagnostics` 0 errors. Step 3 of six; the inspector and the viewer were
next.

**M27.6, step 2 (done).** The shell of the window left `app.rs` for
`crates/photocat-ui/src/shell/`: `top_strip.rs` (490: the mark, the search well, the "Tiles" pill, the pass rows,
the verify banner and the reminder check), `catalog.rs` (435: the catalog pill, its menu, the scope
and the storage actions), `left_panel.rs` (280), `ribbon.rs` (277: the measured title/controls row and
the `ribbon` entry point that replaced the inline block), `chips.rs` (258: `Chips`, `FilterClear`,
the drawn chips), `tags.rs` (230), `faces_block.rs` (200),
`selection.rs` (123), `model_block.rs` (111), `years.rs` (106), `status_bar.rs` (104) and `mod.rs`
(14). `app.rs` was **13 969** production lines, from 16 397, and 24 522 in total, from 26 950; the
whole tree grew by 200 lines — the module headers and the two new entry points. The moved methods
and free helpers are `pub(crate)`, `App` and its fields are `pub(super)`, and `app.rs` re-imports
what it still calls, so not one call site or test body changed. The window is identical: the frame
tests (`window_frame`, `dialog_parts`) pass without edits and the 192 `#[test]` functions are
untouched. `cargo test` 367 + 3, clippy clean, `check.sh` 152 / 0 (the count follows the files),
`rust-analyzer diagnostics` 0 errors. Step 2 of six; the grid and the cards were next.

**M27.6, step 1 (done).** The single `app.rs` now lives in the UI crate (`crates/photocat-ui/src/app.rs`), and the first of the six moves
took out the parts every screen is built from: `theme.rs` (300 lines: the
palette, the radii, the scroll profile, `apply_theme`), `text.rs` (67: mono numbers, caps headings,
width measuring), `icon.rs` (694: `Icon`, `paint_icon` at 475, the play overlay, the round tile
targets), `buttons.rs` (179: `WordButton` and the icon buttons), `image.rs` (116: `load_texture`,
`fit_rect`, `cover_rect`, the three preview painters), `widgets.rs` (608: chips, rows, blocks, the
dialog frame) and `frame.rs` (211: the layout metrics, `PickClick`, `Cells`). `app.rs` is 16 397
production lines (18 384 before) and 26 950 in total (28 644). The plan named five files; the move
adds `buttons.rs` and `image.rs`, because the icons, the buttons and the preview code did not fit
one 700-line file without a new exemption. `check.sh` gives `crates/photocat-ui/src/` its own `ui` layer (the old
`app` list), the egui rule names the folder instead of `app.rs`, and `BUDGET_EXEMPT` stays at 15:
`paint_icon` moved with its 475 lines to `icon.rs`, and the `app.rs` ceiling fell to 16 397. The
window is identical — the frame tests (`window_frame`, `dialog_parts`) pass without edits, and the
192 `#[test]` functions are unchanged. `cargo test` 367 + 3, clippy clean, `check.sh` 129 / 0,
`rust-analyzer diagnostics` 0 errors. Step 1 of six; the shell was next.

**M27.5 — the L2 modules become folders (done).** `crates/photocat-engine/src/organize/` (1 484 production
lines) is `organize/`: `plan.rs` (312) builds the dry-run plan, `apply.rs` (53) creates the
hardlink, copy or symlink, `export.rs` (987) copies an album and `mod.rs` (167) holds the `organize`
command; the helpers the three files share stay `pub(super)`. `crates/photocat-engine/src/verify/` (1 104) is `verify/`:
`compare.rs` (451) holds the two-copy check and `manifest.rs` (550) the `sha256sum` snapshot, with
the report helpers both share in `mod.rs` (130). `crates/photocat-player/src/player/` (1 594) is `player/`: `demux.rs`
(131) opens the container and hands out packets, `decode.rs` (409) turns packets into frames and
RGBA, `audio.rs` (386) feeds the sound card and `present.rs` (293) holds the clock and the drop
rule; `mod.rs` (418) is the `Player` facade and the `play` command. `crates/photocat-ml/src/embed/` (1 928) is
`embed/`: `model.rs` (697) holds the catalogue and the ONNX session, `download.rs` (333) the
consented fetch with sha256, `tags.rs` (676) the dictionary and the two passes, `search.rs` (72) the
cosine search and the tag filters, `kmeans.rs` (187) the clusters. `crates/photocat-ml/src/faces/` (1 249) is
`faces/`: `detect.rs` (134) the SCRFD pass, `align.rs` (87) the five-point crop, `embed.rs` (168)
the ArcFace session, `clusters.rs` (479) the scan and the grouping, `matches.rs` (296) the
quarantine proposals, `mod.rs` (145) the model files and the download. The public surface is
unchanged — `organize::cli`, `organize::export_cli`, `verify::cli`, `verify::manifest_cli`,
`player::Player`, `player::cli` and every `embed::` and `faces::` name are re-exports, and no call
site was rewritten. Measured: the dry-run plan of the real 2 230-file DB, the reports of a
three-file comparison, `play --decode-only` on `VID_20230107_203018.mp4` (369 frames, 47.3 fps
before / 47.6 after), a `--retag` of the real 2 233-file DB (31 262 tag rows byte-identical), the
`search` and `clusters` reports and `faces --recluster` on the same DB (2 498 faces, 637 groups, the
same partition and match scores; only the numeric cluster IDs are assigned afresh) are the same;
`check.sh` maps the folders to their layers and `BUDGET_EXEMPT` falls 19 → 15 (the `organize` file
became `organize/export.rs` at 987; the `verify`, `player`, `embed` and `faces` entries are gone).
`cargo test` 367 + 3, clippy clean, `check.sh` 120 / 0, `rust-analyzer diagnostics` 0 errors.
M27.5 is closed; M27.6 takes `app.rs` next.

**M27.4 — `i18n.rs` becomes `i18n/`.** The 2 352-line file is a folder: `lang.rs` keeps the mechanism
(`Lang`, `t`, `fill`, `count`, the month, weekday and plural words), `table.rs` the ordered list of
the ten area tables, and `terms/` one file per screen area — `shell`, `grid`, `inspector`, `dupes`,
`faces`, `albums`, `calendar`, `settings`, `reports`, `dialogs`. `pairs()` flattens the areas once,
so `t()` keeps one signature and one lookup; the 1 966 lines of the table are byte-identical after
the move (1 201 pairs), and the headless frame tests of the viewer, the card and the settings dialog
pass unchanged. A new test fails on a key repeated across areas and on an empty translation. The
biggest file is `terms/reports.rs` at 603 lines. `check.sh` treats every file under `crates/photocat-core/src/i18n/` as
the `i18n` layer; `BUDGET_EXEMPT`: 20 → 19. Measured: `cargo test` 367 + 3, `cargo clippy
--all-targets` clean, `check.sh` 89 checks / 0 violations, `rust-analyzer diagnostics` 0 errors. The
owner's review is the last word.

**M27.3 — `db.rs` becomes `db/`.** The 3 243-line file is now eight subject files under `crates/photocat-data/src/db/`:
`schema.rs` (the only place the DDL, `SCHEMA_VERSION`, `open` and `init` live), `settings.rs`,
`files.rs`, `albums.rs`, `tags.rs`, `faces.rs`, `progress.rs`, `human.rs`; `mod.rs` holds the module
list and the re-exports only. `init` was 271 lines and is split into `create_tables` (183) and
`migrate` (85), so it left `BUDGET_EXEMPT`; the biggest file is `settings.rs` at 659 lines.
`check.sh` treats every file under `crates/photocat-data/src/db/` as the `db` layer, and the budget script counts a
`tests.rs` module as test code. The saved `sqlite3 .schema` dump of a fresh DB and of a copy of the
real 2 230-file DB is identical before and after; the real DB keeps its sha256, mtime, size and
`user_version = 10` when `db::open` runs. `BUDGET_EXEMPT`: 22 → 20. Measured: `cargo test` 366 + 3,
`cargo clippy --all-targets` clean, `check.sh` 89 checks / 0 violations, `rust-analyzer diagnostics`
0 errors. The owner's review is the last word.

**M27.2 — `main.rs` becomes `cli/`.** The 1 847-line file is **85 lines**: the flag reader is
`cli/flags.rs`, `usage`, `language` and the broken-pipe hook are `cli/mod.rs`, and the dispatch is one
line per command. Thirteen subcommands moved to `crates/photocat-cli/src/` — `index`, `stats`, `embed`, `faces`,
`ocr`, `search`, `models`, `settings`, `albums`, `tags`, `eval`, `clusters`, `doctor` — with
`report.rs` holding the shared progress line, the download spinner and `short_version`. `dupes`,
`organize`, `verify`, `manifest`, `export` already had their entry in their L2 module and stay there;
`play` moves with the player, not with the reports. `albums::run` was 294 lines and is now a
dispatcher of seven functions, the biggest 54. `check.sh` walks every crate's `src/` recursively and treats the
whole `crates/photocat-cli/src/` folder as the `cli` layer (85 checks now, up from 56), and `tests/source_language.rs`
walks it too. The saved dump of `--help` plus 24 empty-archive commands — stdout, stderr and exit
codes, wall times masked — is byte-identical before and after. `BUDGET_EXEMPT` fell from 25 to 22:
`main.rs`, its 1 177-line `main()` and `albums_cli` left the list. Measured: `cargo test` 366 passed
+ 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 85 checks / 0 violations,
`rust-analyzer diagnostics` 0 errors. The owner's review is the last word.

M27.1 opens the architectural refactor the owner asked for on 2026-11-27: no god modules, no
28 000-line file, and the layer map as something a machine checks instead of a `grep` nobody runs.
The task moves no code — it agrees on the target and makes the budget countable.
`docs/ARCHITECTURE.md` § "Modules and crates" now holds the crate table of ADR 0055, the module tree
of `ui/`, `cli/`, `db/` and the L2 folders, and the numbers M27 starts from (measured 2026-11-28,
production lines before `mod tests`): the old `src/` (now `crates/`) was **52 104 lines in 17 files**, `app.rs` **28 895**
(18 381 production + 10 514 tests) with `impl App` **9 061**, `impl eframe::App for App` **2 935**
and its `ui()` **2 933**, `viewer_modal` 855, `file_card_content` 656; `db.rs` 4 753 with `init` 271;
`i18n.rs` 2 594; `main.rs` 2 179 with `main()` 1 177. The first measurement in ADR 0055 claimed
13 279 lines for the `impl eframe::App` block; that number does not reproduce, the ADR now carries
the re-measured one. `scripts/budget.awk` measures one file (comments and string literals are
stripped before the braces are counted, the test module is excluded) and `check.sh` §7 compares it
with `BUDGET_EXEMPT`: **25 items today** — 10 files, 2 `impl` blocks, 13 functions. The list only
shrinks: an item that grows past its recorded number fails the check, an entry that is now under the
budget fails too (remove it), and so does an entry whose item no longer exists. The four failure
modes were injected and caught. `AGENTS.md` §3 and the `enforce-architecture` skill carry the rule
and the way to check one file by hand. Measured: `cargo test` 366 passed + 3 guard tests,
`cargo clippy --all-targets` clean, `check.sh` 56 checks / 0 violations (one more than the 55 of
M26.13 — the budget), `rust-analyzer diagnostics` 0 errors; no code moved, so the window is the same
one. The owner's review is the last word.

M24.3 closes M24: the clean-install pass itself, on an empty cache with no models and then with no
external programs either. The numbers are in `docs/ARCHITECTURE.md`; here is what the pass saw and
the three defects it found.

**An empty cache.** With `XDG_CACHE_HOME=$(mktemp -d)` and the release binary the first command
(`stats`) creates `<cache>/photocat/photocat.db` — 176 KiB (180 224 B, with the seeded 14-tag
dictionary) — in **13 ms** and stores `lang=ru` from the locale; `models list` says "not downloaded"
for three models and "over the limit" for SigLIP 2, `settings` shows the three programs found in
`PATH`, `doctor` lists them as optional, `ocr --dry-run` finds 0 of 0 candidates, `faces --dry-run`
names the missing face model, and no pass starts by itself. The window opens (`timeout 6`, exit 124,
no output) and draws "модель не скачана" in the search field and in the model block, "теги ещё не
посчитаны — нажмите «Посчитать теги»", "Добавьте каталог кнопкой «+» блока каталога, затем нажмите
«Переиндексировать» в его меню" and the amber warning mark of M26.2 in the status bar. It made no
`thumbs/`, though the acceptance criterion names it: `app::run` now creates the previews folder next
to the DB before the window opens.

**The first folder without a model.** A folder of **120 files** (104 JPG, 14 MP4, one GIF and one
TIFF, 2.1 GiB) copied from `день рожденья` and `январь 2018` indexed in **4.7 s**, 120/120, 0
errors, 119 previews (1.9 MiB), the DB 220 KiB; `stats` (14 videos / 1.8 GiB, 106 images /
306.6 MiB, none without a date), `dupes` (2 groups, 4 files), `organize` dry run (56 day folders over
2017–2026) and the calendar data are all there without CLIP, while `embed` and `search` refuse with
"no files of the model … download it in the Settings or with `photocat models download --id …`"
instead of a broken pass. The window on the same cache draws the grid by months with the previews,
the two videos as "no preview" cells, "Без превью · 2", the years 2018–2024 and "модель не скачана".
The folder list's own path is a test now:
`the_folder_list_indexes_the_first_catalog_with_no_model` starts `App::index_roots` — the "Reindex"
action of the catalog menu — with no model and finds the row and the reloaded window.

**The model by consent.** `models download --id clip-vit-b32-multilingual --yes` took **35.5 s** for
**217.5 MiB** in 4 files with every sha256 matched (~6.1 MiB/s); `embed` then made 120/120 vectors and
tags in **10.7 s**, `search "cake"` returned 30 results in 9 ms and `search "торт"` 5 in 10 ms. With
the network down (a dead proxy) the downloader went through the compatible models, three attempts per
address, and after **36 s** said which URL failed and which model is over the limit; no partial file
stayed in the models folder and `stats` and `models list` kept working.

**No external programs.** With `PATH` pointing at an empty folder, `doctor` names each program "не
работает … No such file or directory" and what is lost; indexing 5 photos and 2 videos took **0.2 s**
and put all 7 rows in, with 2 errors ("видео без превью … running ffprobe … No such file or
directory") and the videos without dHash or duration — the photos are untouched; `ocr --dry-run`
names tesseract as not found and `ocr` refuses with the message that names the program and the
language packs, while "Settings → Text on photos" disables the pass with "tesseract does not start —
set its path above"; 148.6 MiB of the English CLIP model downloaded with no program of any kind,
because the downloader is the binary's own HTTPS client (ADR 0047). The window in that state has the
grid, the amber warning mark, and the People block's consent line with a disabled "Download the face
model".

**Three defects, fixed in the same change.** (1) `faces` without the weights printed "download them in
the settings (with consent) or: ./target/release/photocat faces download --yes" — a path that is
wrong on every installed copy; it names the command now. (2) The clean start made no `thumbs/`;
`app::run` creates it. (3) `photocat stats | head -2` panicked with "failed printing to stdout:
Broken pipe (os error 32)" and a Rust backtrace note; a panic hook turns exactly that case (a
`println!` that failed on a closed pipe — checked as "failed printing to" plus "pipe", which also
covers Windows' "The pipe is being closed") into a quiet exit 0, and every other panic keeps its
message (`a_closed_pipe_is_not_a_crash`).

**Checks.** `cargo test` 360 passed (2 new), `cargo test --test source_language` 3, `cargo clippy
--all-targets` clean, `check.sh` 55 checks / 0 violations, `rust-analyzer diagnostics` 0 errors. The
owner's review on the real window is the last word.

M26.13 is the last task of the review: the settings dialog keeps one size in every section. The
owner's words were "чтобы не прыгало при смене раздела". The measurement came first, all seven
sections × two languages × three window sizes, and named the rows: the tag dictionary's five-action
row ("Add to the dictionary", "Recompute tags", "Export JSON", "Import JSON", "Restore the defaults")
was one `ui.horizontal` of 716.1 px (751.7 in Russian) inside the 520 px column, its per-tag row
(tick, 130 px label field, percentile, "Remove from the dictionary") and its two-field row asked
420.1 px, and the model's path row (a 380 px field plus "Apply the path") 513.1 / 525.3 px. A
horizontal row does not wrap and its width propagates through the pane up to the frame, so "Tags"
was 966×654 (1002 in Russian) against 794×654 in the other six, and at a 700×600 window "AI model"
grew to 763 px. The rows are `ui.horizontal_wrapped` now, the model path field takes the room it
leaves (120…380 px) and the prompt field of a new tag likewise; nothing in a section is clipped.
The scroll offset had the same kind of leak: one `id_salt("settings-scroll")` for all sections meant
the pane of the next section opened where the previous one was scrolled, so the salt carries the
section (`("settings-scroll", tab as u8)`) and each one starts at its top. Measured after (two
frames, the modal knows its size on the second): 794×654 in all 14 section-language pairs at
1240×840, 794×652 at 900×700, 652×552 at 700×600 — one size per window size, the frame and the
"Close" never move, and a 20-row dictionary with 47-character labels and 200-character prompts keeps
the same rectangle. Tests: `the_settings_dialog_keeps_one_size_in_every_section` (14 frames × three
sizes, plus "no word reaches past the 520 px pane"),
`a_long_tag_label_does_not_resize_the_settings_dialog`,
`a_section_switch_starts_the_pane_at_its_top` (a wheel scroll of the Tags pane, then a switch; it
fails on the shared id salt). Measured: `cargo test` 358 passed (3 new), `cargo test --test
source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer
diagnostics` 0 errors. The owner's review on the real window is the last word.

Before and after, the frame of the dialog (content 760×620 plus the 34 px of the card):

| size | section | before (En / Ru) | after | the row that asked too much |
|---|---|---|---|---|
| 1240×840 | six sections | 794×654 / 794×654 | 794×654 | — |
| 1240×840 | Tags | 966×654 / 1002×654 | 794×654 | the five-action row 716.1 / 751.7 px |
| 900×700 | six sections | 794×652 / 794×652 | 794×652 | — |
| 900×700 | Tags | 966×652 (left −33, off the window) / 1002×652 | 794×652 | the same row |
| 700×600 | five sections | 652×552 / 652×552 | 652×552 | — |
| 700×600 | AI model | 763×552 / 775×552 | 652×552 | the path row 513.1 / 525.3 px in a 402 px pane |
| 700×600 | Tags | 966×552 / 1002×552 | 652×552 | the same row |

M26.11 is the eleventh task of the review: a face named once is found in every catalog. Detection
already ran everywhere the pass is allowed, but the match of a *new* face to an *already named*
person did not happen — a named group is pinned, so the clustering pass never compared a new face
with it, and the owner would have had to name the same grandmother once per folder. One step,
`faces::match_named(db_path, &settings)`, closes that: it reads the named groups' members once and
the free faces once (a free face is `manual = 0` and not in a named group; a catalog with faces off
and a switched-off folder are skipped through `Settings::pass_allows`) and gives every free face the
best cosine per named group. The face joins the best group only when it is at least
`settings.face_match` (0.50) close **and** leads the second named group by
`settings.face_match_margin` (0.03); the rest are counted by reason — “{} left — the lead was too
small”, “{} left — no named person is close enough” — and in the same words in both languages.
It runs at the end of `faces::recluster` (which is the tail of the pass, of “Rebuild groups” and of
`faces --recluster`) and right after a name is saved, so “Save the name” and `faces label` report
“matched N faces to M named people” at once; `faces --dry-run` runs the same code with the writes
off (“would match …”). The decision is one transaction (`db::apply_named_matches`: `manual` stays 0,
the cosine goes into the new `faces.match_score` — schema 9, added by `ALTER TABLE` with the data
kept), and a group the move emptied is swept. The tile of an automatic match wears `auto 0.57` in
mono 10 on a scrim at the foot of the frame and its hint names the similarity; the crossed-head
target splits it off, and a named group offers “Detach the auto-matched (N)”: after a confirmation
it moves every `manual = 0` face of the group into one new unnamed group and pins them
(`db::detach_auto_faces`), so the next step leaves them alone. A rebuild clears `match_score` — an
assignment by the clustering or by the owner is not a match, and the tile must not keep saying
“auto”. The two numbers are sliders in the People block (“A face joins a named person at: 0.50”,
“and leads the next person by: 0.03”), saved on release, with the hint of M26.11. The comparison runs
in parallel over the free faces. Measured on a copy of the real DB (2234 files, 2498 faces in 621
groups, 5 named with 908 members between them, 1587 free faces): the closest free face is **0.448**
from a named person (p99 0.423, p95 0.345; 24 faces above 0.40, 175 above 0.30), so the default 0.50
matches **nothing** on this archive and the step is inert until the owner moves the slider — at 0.30
the first pass matches 167 faces to 4 people, 8 left for a small lead, in 73 ms, and a second pass
matches 342 more because the matched faces join the reference set of their group. One pass of 1587 ×
908 vectors: 555 ms single-threaded → **73–80 ms** with `rayon`. Measured: `cargo test` 355 passed
(4 new), `cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55
checks, `rust-analyzer diagnostics` 0 errors. The owner's review on the real window is the last word.

M26.10 is the tenth task of the review: undoing a wrong merge stays where the owner is. The
crossed-head target on a face tile still moves that stranger into a new unnamed group, but the
screen no longer jumps there: the open group stays selected, its tiles lose the split face, the
counters drop by one and the new group appears in the list without being opened; a group emptied by
the split disappears from the list (an unnamed one is deleted, a named one stays and says “No faces
in this group.”), and the selection clears without opening another group. The tick mode gained
“Split the picked (N)”, enabled inside a group with at least one ticked face: `db::split_faces`
moves every picked face into its own new group in one transaction (each gets `manual = 1`, a face
that is not in the database is counted and does not abort the others), `delete_empty_face_clusters`
runs once, the ticks clear, the group stays open and the status says how many left. “Name the
picked people” stays the inverse — the ticked faces are gathered into one group, named or not — and
the per-tile split keeps its place with the hint “this screen stays here”. Measured: `cargo test`
351 passed (2 new), `cargo test --test source_language` 3, `cargo clippy --all-targets` clean,
`check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors. The owner’s review on the real window is
the last word.

M26.9 is the ninth task of the review: a catalog chooses which passes run over it. A folder of
paintings, screenshots or plain junk is indexed and browsable, but the expensive analysis does not
chew on it: the folder list gives every root three boxes — “Faces”, “Tags”, “Text on photos” — all
ticked, each with a hint that names what the pass does and what is lost when it is off. The choice
is data, not a schema change: `settings.root_passes` holds only the exceptions, as JSON `{"<root>":
["faces", "text"]}` of *disabled* passes, so a missing or empty value means every pass on every
root; `load_settings` drops the keys of roots that are gone and `save_settings` writes only current
roots. One helper decides — `db::Settings::pass_allows(path, Pass)` with `Pass::Faces | Tags | Text`:
it refuses everything under a root switched off for display (M26.1), then the most specific root
that holds the path decides, and a file outside every root allows the pass. `embed` (and `--retag`
and `--refresh`, which therefore clears only allowed roots), `ocr` (the heuristic and every explicit
file) and `faces` (the scan and `--recluster`, which leaves the faces of a forbidden root in their
groups) all go through it. Every pass counts what it left alone and names the reason — “N skipped —
their folders have faces/tags/text off” in the GUI facts, in the CLI report and in both `--dry-run`
plans. Off is never a deletion: vectors, tags, text, faces and clusters stay visible; a separate
per-catalog action “Forget the faces, tags and text of this catalog” asks once and removes only the
derived rows (`db::forget_catalog_derived`), while the file rows, the owner’s own tags, the previews
and the archive stay. Indexing, previews, duplicates and the calendar are not part of the switch.
The three pass boxes sit under every path in the folder list, and the per-photo “Recognize text” is
dimmed with the hint that names the box. Measured on a copy of the real DB with
`Pictures/wallpapers` faces and text off: `faces --dry-run` says “1970 photos, 0 still without
faces” and “4 skipped — their folders have faces off”; `ocr --dry-run` says “357 candidates of 1974
photos” and “4 skipped — their folders have text off”; with the main catalog’s tags off, `embed
--retag` says “0/0” and “2229 skipped — their folders have tags off”. `cargo test` 349 passed (3
new), `cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55
checks, `rust-analyzer diagnostics` 0 errors. The owner’s review on the real window is the last
word.

M26.8 is the eighth task of the review: the database gives the space back. Rows that leave the
DB — a catalog removed from the index, the index reset, tags and faces wiped after a file changed,
deleted album rows — leave free pages in the SQLite file, and the file never shrank. “Settings →
Storage” now shows the file's facts before the press — “29.4 MiB, of which 3.0 MiB is free” from
`db::db_space` (`freelist_count × page_size`) — and “Compact the database…” is live only while at
least 1 MiB **and** 5 % of the file is free (`DbSpace::worth_compacting`), so a second press is a
no-op rather than a pass that does nothing. The press asks for confirmation: the file is rebuilt in
place, the archive, the previews, the faces and the models are untouched, the app reads nothing from
the database while it runs, `VACUUM` cannot be stopped and it needs free disk space of about the
file's size. The pass runs off the UI thread as `db::vacuum`, the top strip shows a “Compact”
progress row with no “Stop” target (the M25.8 state word counts it too) and the status reports
“29.4 MiB → 25.9 MiB”; `App::reload` waits for the pass, so no read reaches the file while it is
rebuilt. The hint names where the free pages come from. Measured on a copy of the real DB: 30 793 728
→ 27 140 096 B (29.4 → 25.9 MiB, 774 of 7518 pages given back) in 0.086 s; afterwards 2234 files,
31 206 tags, 2498 faces, 435 OCR rows and 2 albums are intact and `PRAGMA integrity_check` is ok; a
second call reports the same numbers twice. Measured: `cargo test` 346 passed (2 new), `cargo test
--test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics` 0 errors. The owner's review on the real window is the last word.

M26.7 is the seventh task of the review: the catalog block follows `photocat_1`. The path field with
"Start indexing" and "Refresh" left the left panel: the caps "Working catalog" carries the bare
"+" (the folder picker), and one 40 px pill stands under it — the 28 px `folder_special` well, the
name in mono 12 cut with an ellipsis, "86.4 GiB · 7 370 files" in mono 10 and the chevron. A click
opens the storage menu and it stays open until a click outside: the mock-up opens it on hover, which
is refused, because a hover-only menu is unreachable without a pointer. The menu has the caps header
"Storage catalogs", "All catalogs" with the total and a check, one row per root (its last path
segment, the full path and the on-disk state in the hint, the count), a rule, "Connect a catalog…"
(the picker) and "Re-index" with the M25.7 hint. A row is a **scope**, not a filter of a text field:
`App::catalog_scope` lives in memory, and `App::reload` drops the rows of the other roots before
they reach `items` — the same one-filter rule as M26.1 — so the grid, the calendar, the duplicate
groups, the faces, the trash, the tag counts and every counter see one set; the open album's photos
are filtered by the same rule in `set_album_rows`. The pill takes the scope's facts, the chips row
adds "catalog: Name ×" and the selection is cleared with the reason in the status, as any other
filter does. `catalog_facts` and `catalog_visible` are read once per `reload`, before the scope, so
the menu can name every root even while one is in scope. A switched-off catalog keeps its row,
dimmed with the word "off" and a target to switch it on; its gear opens the folder list on that root
in the accent, where "Index this catalog" (a 20 px target, `index_roots` indexes one root) and
"Refresh" live; the path is typed only in the picker now, and "Add and index" indexes exactly the
folder that was just connected. The pin lost 33 px: the threshold stands at y 588 and the "Tags"
heading at 652.5 instead of M25.6's 621 / 685.5, and the years land at 908 px in the owner's 1021 px
window instead of 941. The menu rows are selects, not action buttons (`Button::selectable`), the
same exception as the `ComboBox` of the mock-up; everything is in `PAIRS` and the whole block is
drawn in both languages. Measured: `cargo test` 344 passed, `cargo test --test source_language` 3,
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors; on
the real DB the grid's scroll frames cost p50 5.73 ms (175 fps) against the 5.51–5.72 ms of
M26.6/M25.10, so the pill is not paid for; the new test
`a_catalog_scopes_every_view_and_the_menu_lists_the_roots` puts two roots in a temp DB and checks
the pill, the menu words inside a 1240×840 window, the scope (the grid, the trash, the chip, the
status), the DB intact at four rows, "All catalogs", the switched-off row and its way back on, and
the gear opening the folder list in focus. The owner's review on the real window is the last word.

M26.6 is the sixth task of the review: the layout survives a narrow window. The owner's "при узком
окне вся вёрстка плывёт" had one cause in the ribbon and one in the panel heights, and the fix for
the first is a measurement rather than a breakpoint. `ribbon_controls_width` lays the controls out on
an invisible ui (an empty clip, `set_invisible`) and `ribbon_title_width` does the same for the title
and its facts, so the row decides before it draws: while both fit with `RIBBON_ROW_GAP` (24 px) to
spare the ribbon stays one row; otherwise the controls take a second `HEAD_ROW_H` (24 px) row and
`horizontal_wrapped` lets them wrap instead of colliding; and when even the smaller group does not
fit, the "Flat / By months" switch leaves the row for the "Sort" menu — which now carries the layout
under a "Layout" line in every window, so the switch never has a single entrance. The numbers are
measured, not guessed: with the longer Russian words the full group keeps one row down to 984 px of
window (English 836 px), and without the switch down to 793 px (English 675 px) — a fixed 900 px
constant, the plan's original breakpoint, collided at 900×700 in Russian, where the facts ran 57 px
under the "By months" button. Because the
tiles' cache already borrows `App` inside the content panel, the ribbon reads and writes a
`RibbonState` copy of the cell view, the order and the layout, and `App::ui` applies it to the settings
after the frame. The second cause: the left panel's pinned part needs 670 px (`LEFT_PIN_H`), and a
600 px window used to clip the two "missing" chips and the threshold — now `left_panel_body` scrolls
as a whole (`left_panel_scrolled`), and the pin keeps its meaning only while the pinned part fits; the
panel budget of M25.6 does not move, because above 670 px the pin path is the same one
(`the_left_panel_pins_the_threshold_above_the_tag_cloud` still finds the threshold above the cloud). The
calendar's month card cuts its name to the room the counter leaves (`caption_name`), the folder
picker's page addresses wrap, and every dialog asks `dialog_width`/`dialog_height` — its design size,
never more than the window minus 48 px of margin and the 34 px its card adds — so the settings dialog
is 652×552 at 700×600 instead of hanging 47 px off the left edge, and its body still scrolls.
Measured: `the_layout_survives_a_narrow_window` renders 700×600, 900×700, 1100×800, 1240×840,
1691×1021 and 2539×1000 in both languages over seven screens and nine dialogs, and asserts no word and
no interactive target outside the window, no two of them overlapping (the widgets report their own
rects through `tests::note_target`, clipped to what the frame shows), the ribbon's row at 700 and 1240,
the card at `DETAILS_MIN_W`, the left panel's scroll at 700×600. On the real DB the grid's scroll
frames cost p50 5.51 ms (182 fps) against the 5.72 ms of M25.10, so the three measuring passes of the
ribbon are not paid for. `cargo test` 343 passed,
`cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics` 0 errors. The owner's review on the real window is the last word.

M26.5 is the fifth task of the review: a screen owns the settings of its own view. The "People" pane
of the "Settings" dialog moved onto the People screen, where its numbers and its buttons are read
next to the faces they act on — the state line `buffalo_l · 182.4 MiB · in place / not downloaded`
and the licence line "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use" at
10 px, the consent tick and the accent "Download the face model" while the weights are missing or
coming, the progress bar at the block's width with `face files: N/M` and one "Stop", "Check the face
model" once they are in place, then the merge threshold (its long hint is the slider's tooltip now)
and "Rebuild groups". `SettingsTab::Faces` and `settings_faces` are gone: seven sections remain, and
the section list, its mono values and the dialog's frame lose one row — the M26.13 plan now counts
seven sections. A "Stop" for the download needed a check the downloader never had: `embed::copy_body`
bails when the progress is cancelled and `fetch_with_fallback` does not retry a stopped transfer, so
a press ends the transfer within a 64 KiB chunk instead of downloading 176 MiB to the end, and the
status says "the face model download is stopped: the pass can be started again" rather than
reporting a failure. The pass row in the top strip, the group list in the right panel and the DB
schema are untouched. Measured: `the_people_screen_owns_its_face_model_settings` renders the screen
at 1240×1400 and finds the model line, the licence, the consent, the download and its hint, `face
files: 0/2` with a "Stop", `Merge threshold: 0.45` and "Rebuild groups", then renders the dialog at
1240×840 in both languages and finds no "People"/"Лица" row in the section list (the old code fails
it). On a copy of the real DB the People screen costs p50 10.16 ms in the dark palette and 10.11 ms
in the light one (against 10.27 / 9.61 of M22.26 — the model block adds nothing measurable), and the
dialog is one section shorter at p50 5.68–7.79 ms (128–176 fps) on its seven sections. `cargo test`
342 passed, `cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55
checks, `rust-analyzer diagnostics` 0 errors. The owner's review on the real window is the last word.

M26.4 is the fourth task of the review: the top strip is as tall as the design says. The cause was a
feedback loop, not a scale factor — the search well and the "Tiles" pill were given the row's height
and the row the panel's, so every child that appeared (a pass row, the reminder) was kept for good:
the strip read 42 px at rest and 100 px after one pass row here, and ~105 pt in the owner's Windows
build after indexing, OCR and the face pass. `App::top_bar` now draws one row of exactly `TOP_H`
(32 logical px) and spends it with `advance_cursor_after_rect`, so the pass rows and the reminder
start under it; the well is pinned at `SEARCH_H` (28 px) and the pill at `PILL_H` (26 px), and the
well's row height comes from `interact_size.y`, which `horizontal` reads before its closure (the old
code set it inside, so the row was 26 px instead of 20 and the well 38). The panel reserves `TOP_H`
from the first frame and drops egui's own separator line, because the bar paints its 1 px bottom line
itself. Measured: the band is 32.0 px at `pixels_per_point` 1.0, 1.5 and 2.0, the well 28 px, the pill
26 px, the content panel begins at 32 px, and after a progress row the strip returns to 32 px —
`the_top_strip_is_top_h_at_every_scale_and_never_ratchets` fails on the old code with "at 1 the strip
is 42 px instead of 32". `cargo test` 341 passed, `cargo test --test source_language` 3,
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors. The
real window is the owner's review.

M26.3 is the third task of the review: the owner types no paths. `tools::candidates` names the
order — a path he set (alone: checked, never overwritten), then `PATH`, then `tools::standard_places()`
(`%ProgramFiles%\ffmpeg\bin`, `%ProgramFiles%\tesseract-ocr`, `%LOCALAPPDATA%\Programs`, the WinGet
links, the scoop and chocolatey shims; `/usr/bin`, `/usr/local/bin`, `/opt/*/bin`; Homebrew);
`find_all` starts the first candidate that is a file with the same `version()` check "Check and save"
runs, one program at a time and in a background thread (three launches cost 106.7 ms here, measured),
and writes only a program that starts — a missing one does not stop the others and the button is
disabled while the search runs. "Find the programs" stands in both "External programs" and "Text on
photos"; the report under the buttons is one line per program ("found ffmpeg 6.1.2 at
/usr/bin/ffmpeg", "found tesseract at … but it does not start: …", "not found: tesseract") and, when
something is missing, the `install_hint` block of M26.2 with the command of the running system and
"press “Find the programs” again after installing". Nothing is installed, downloaded or opened, and
the warning dialog of M26.2 now points at the button. Measured: `cargo test` 340 passed (the
candidates order, the empty-only rule on a temporary folder with a fake script, and the report in both
languages in a headless frame), `cargo test --test source_language` 3, `cargo clippy --all-targets`
clean, `check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors. The real window is the owner's
review.

M26.2 is the second task of the review: a limited feature says so before the owner hunts for the
reason. `tools::installer()` names the package manager of the running system — by the target, and on
Linux by what is really installed (`/etc/arch-release` or `pacman` — Arch, `apt` — Debian/Ubuntu),
with the official pages named when nothing is recognised — and holds the command, the page list and
the language-pack note per system. `App::refresh_tool_states` fills `tools_missing` from the same
probe `doctor` runs, so no frame starts a process; while that list is not empty the status bar draws
the amber `Warning` mark 16 px after the state word (the hint "some features are limited — click for
the details"), and a click opens `App::limited_modal`: one row per program with its state line and
what is lost without it, "How to install on <system>:" with the command in mono on the `field` tone,
the note about the language packs, the download pages as plain words, the honest line that the app
installs and downloads nothing and opens no browser, where the path goes in "Settings", the accent
"Copy the commands" and "Close". Nothing is installed and nothing is opened: the command goes to the
clipboard and the status says so. The mark and the dialog leave in the same frame the program starts
— a saved or a corrected path — and with all three found there is no mark. Measured: `cargo test`
337 passed (the new `a_missing_program_leaves_a_warning_mark_and_its_dialog` with a broken tesseract
path, and the `tools::the_install_lines_follow_the_running_system` unit test), `cargo test --test
source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer
diagnostics` 0 errors; the dialog is 674×333 px at 1240×840 with its card inside the frame, and the
frame test reads it in both languages. The sentence that points at "Find the programs" waits for
M26.3, when the button exists: today the dialog points at the path fields, which is the truth of this
build.

M26.1 is the first task of the owner's Windows-build review: an archive folder can be switched off
without losing its rows. `settings.roots_off` holds the switched-off paths in the same
newline-separated form as `roots` (no schema change, no `SCHEMA_VERSION` bump), the folder list gives
every root a tick box (ticked — shown; cleared — the path dimmed, the word "off", the hint
"off: its files are hidden from every view; the rows, the previews and the files on disk stay"),
and one filter in `App::reload` drops the rows of a switched-off root before they reach `items` —
so the grid, the calendar, the albums, the duplicates, the faces, the trash, the semantic search, the
tag counts and the status bar see one visible set. The counters that used to come from the DB alone
(face photos, OCR files, the trash) are recomputed over that set in the same pass; the per-root counts
come from the DB (`db::root_file_counts`) so a switched-off folder still shows how much it holds.
Indexing skips a switched-off root, and the face, tag and text passes skip it too; switching it back
on reads nothing from disk. `stats` names the switched-off folders with their own count and prints
the shown set apart from the total; `index` says it skipped a switched-off folder and exits 0.
Measured on a copy of the real DB (2234 files, two roots, 21.2 GiB): switching
`~/Pictures/wallpapers` off names it in `stats` with 4 files / 4.8 MiB, the shown set becomes 2230
files, the total stays 2234, and `index` on that root writes no row. `cargo test` 335 passed,
`cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics` 0 errors. The switch is about showing, not deleting: `stats` and the
status line say so, and the docs (`docs/UI.md` § Screens and § States, `docs/ARCHITECTURE.md`
§ Data) state it.

Since M23.1 the code speaks English as the repository always claimed. M23.1 renamed the 206
Cyrillic identifiers and inverted the table (`PAIRS` is English → Russian, `i18n::russian(en)`
replaced `english(ru)`, `i18n::count` takes a noun key); ADR 0046 reverses ADR 0040's direction and
keeps its mechanism. M23.2–M23.4 converted every module: `i18n`, `derive`, `tools`, `db`, `storage`,
`dupes`, `eval`, `ocr`, `faces`, `organize`, `verify`, `recycle`, `index`, `player`, `embed`, `main`
and `app.rs` — 720 comment lines and 200 literals in the GUI alone, and the 40 hand-written
`match lang` blocks are gone: one English source string, one Russian translation. Progress rows and
refusals follow `settings.lang`, the byte units live in `i18n::units`, the default tag labels are
English and reach the Russian window through `i18n::word`. `tests/source_language.rs` guards the
rule with an empty `PENDING` list: a Russian comment or literal in `crates/` fails, only the CLIP
prompts, the `labels.csv` keywords and the `--by` aliases stay exempt. Measured: `cargo test` 236
passed, `cargo clippy` clean, `check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors; with the
owner's database `photocat stats` prints Russian under `lang=ru` and English after
`settings --lang en`, 2234 files either way.
M23.5 finished the code: 205 Russian message strings inside `#[cfg(test)]` in ten modules became
English (assertion messages, `expect` texts, four `#[ignore]` reasons, a bench `println!`) and
`scripts/fetch-model.sh` speaks English, comments and all nine runtime messages; what a test compares
stays data — the Russian label the window must show, album and tag names, OCR text, a query. The
guard grew a third check, `test_messages_are_english`: a Russian literal in a message position of
`assert!`/`assert_eq!`/`assert_ne!`/`debug_assert*!`/`panic!`/`bail!`/`anyhow!`, in `.expect("…")` or
in `#[ignore = "…"]` fails; the arguments a test compares are not messages and are left alone.
Measured: `cargo test` 236 + 3 guard tests passed (the same 236 as M23.4 — only messages changed),
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors; one
injected Russian message and one injected Russian `expect` text were both caught.
M23.6 ran the pass the acceptance rule asks for; the numbers are in `docs/ARCHITECTURE.md`
§ Measurements: indexing 67.7 s, 101 duplicate groups / 234 files / 210.3 MiB, `embed` 160.6 s
(126.1 s on a quiet machine), 31 206 tags, `ocr` 357 candidates into 356 files with 66 584
characters in 138, and every report printing the same numbers under both languages. Two findings:
(1) the duplicate count fell from 103 to 101 because of M22.2's oriented dHash — `51d6d78`, the code
from before M22.2, still gives exactly 103/238/214.1 MiB on a fresh index, and the two lost pairs are
portrait shots of one field taken 4 s apart, where the 9×8 gradient grid lands on near-flat bands;
(2) a real regression the pass caught — the OCR candidate heuristic had lost its content branch,
because the tag dictionary was looked up by `settings.model_id`, empty until the owner picks a model.
`db::text_tag_labels` now reads the labels of the `document`/`screenshot` ids from every dictionary,
so 357 candidates are proposed again instead of 203
(`a_confident_document_tag_counts_without_a_saved_model_choice` fails on the old code).

M22.14 is the owner's review of the right panel and the tile view after M22.13. A tile takes the
`card` tone with the preview on a `field` well (the mock-up's `surface-container-highest`): the well
used to be the `canvas` tone of the grid itself, so a fitted snapshot had no visible tile around it
and read as a photograph at full size with a caption — the preview is still fitted whole. The file
card follows `photocat_1` block by block: the info glyph, the preview as a 4:3 card with all four
corners cut and the duration badge of a video, the identity row (name in the numeric family in the
accent, size on the right), the mono path, a `card_block` "Shooting params", album chips, AI tags as
a caps row with `CLIP <weight>%` and chips "tag 30% ×" (the weight and the percentile in the hint),
own tags as chips, the engine name next to "Text on the photo". The exposure badges and the
share/favourite/delete circles stay refused. A defect of `card_block` surfaced with it: the block
forgot its own 1 px line and was 2 px wider than the 280 px panel, pushing the panel past the window
(M22.12's rule) — counted now. `the_light_ground_is_neutral_and_the_tile_well_is_the_field` and
`the_file_card_fits_the_right_panel` cover both; 279 tests, `cargo test --test source_language` 3,
`clippy` clean, `check.sh` 55 checks, `rust-analyzer diagnostics` 0 errors.

M22.15 answers the owner's next look at the tile: "in tile mode the photograph is shown in its own
proportions and fitted into the tile square; it must fill the whole tile, as it used to be". The
fitted letterbox is gone: `cover_rect` scales the preview by the larger ratio and centres it, so the
photo covers the 4:3 frame edge to edge — the proportions are kept, nothing is stretched, and the
sides that do not fit are cut (a portrait above and below, a panorama at the sides). This is the
mock-up's own crop that §5 q. 4 had refused. Only the grid tile fills: `draw_cell` takes a
`ThumbFit`, the tile view passes `Filling`, the proportion rows `Whole`, and the calendar, the
series strip, the album cover and the file card keep `paint_thumb`'s fit — a preview is never
cropped where the whole shot matters. The cell-view tooltip says so: "a 4:3 frame, the snapshot
fills it, the sides are cut". `a_portrait_covers_the_tile_and_keeps_its_proportions`,
`a_panorama_covers_the_tile_by_height`, `a_square_covers_the_whole_tile`,
`a_zero_size_does_not_break_the_cover` and `the_tile_draws_the_preview_over_the_whole_frame` (a real
160×320 preview in a 200×150 frame draws a 200×400 picture, no margin) cover it; 284 tests,
`cargo test --test source_language` 3, `clippy` clean, `check.sh` 55 checks, `rust-analyzer
diagnostics` 0 errors.

Since M17 the owner chooses how he looks at the archive: "By months" (as in PhotoPrism) or "Flat",
and the order — date ↓ (default) / date ↑ / name / size. Both settings live in `settings`
(`grid_layout`, `grid_sort`) and survive a restart; the order is computed by one function
`App::ordered`, which the grid and the full screen flipping use (the M18 selection uses it too).
Since M18 actions apply to several files at once: Ctrl/Cmd+click adds and removes, Shift+click takes
a range in grid order, Ctrl+A — everything found, Esc and a click on empty space — nothing; a change
of view/filter/search/order drops the selection with the reason in the status. The selection lives
in memory only; it is not written to the settings.

Since M19 there are albums: a tree with subalbums and a file order, DB rows only. Since M20 a ready
album is exported to disk as **copies** of the files: the structure and the order repeat the tree,
nothing is overwritten, a repeat is idempotent. The originals do not change. The chip
"Album “Name” ×" opens and closes the set, "Album order" works only inside an album.
Since M9 there is the "Integrity" screen: two folders, a sha256 manifest and a check without a
terminal; the report is the same as the CLI's, the pass runs in the background and stops with
"Stop". Since M10 the app itself reminds about the due date: the banner "Time to check the archive"
with "Check" and "Remind later", but the heavy pass starts only on a click; the date, the result and
the report of the last pass live in `settings` and `<cache>/photocat/verify-last.txt`. Since M11
similar shots are searched above 20 thousand through a block index of dHash: on the corpus the same
103 groups in 0.017–0.025 s, 50 thousand synthetic — in 0.446 s.
Since M22.3 the left panel says where the files are, not only how to filter them: the five newest
years with their counts open the scrolling part right under the pinned filter (a 20 px cell in two
columns of three rows, mono 11 on the left, mono 10 at the right edge, the picked year on the accent
fill), a click writes the year into the date filter and a second click — or "All years", drawn only
while a year is picked — clears it. The block is drawn on the grid and the calendar only: the
duplicates, faces, trash and integrity screens have a context of their own. The tag menu became
chips: 20 px, mono 11, the word with the count of snapshots after a middle dot, the picked chip in
the accent, the width following the text and never the state, so a click never moves the row. The
rows of the pinned "Summary" went from 26 to 16 px, which is where the years live. Measured with a
headless frame at 1240×840: the scrolling part starts at 560 px, the years end at 680 px, the pinned
"Summary" starts at 692 px — every year is seen without a scroll, and a pick moves nothing. Four
tests: the year click narrows the filter (and drops a semantic search), the drawn rows carry the
counts while an empty year is absent, all five rows stand above the summary in a frame at 840 px, and
two chip frames hold the same words in the same places.
Since M22.5 the calendar is drawn from the mock-ups `photocat_2`/`photocat_12`: the year layer is
twelve month cards (4×3, 92 px, a 6 px gap) with the mono number and the month's name, the counter,
a 16:10 cover of the month's first snapshot fitted whole, the volume bar and the size, above a caps
line "12 MONTHS OF 2024" with the facts of the year in mono on the right; the month layer is the
caps weekday row and 96 px day cells with the number in mono 11, the counter as a badge on
`accent_soft`, up to three thumbnails and a bar against the busiest day. A cell that holds files
keeps the card tone and a 1 px line, an empty one the panel tone, a picked one the `accent_soft` fill
and a 1 px accent frame — one helper (`cal_cell`) owns all three states, so the old `faint_bg_color`,
the `from_gray` numbers and the blue 2 px stroke are gone. Under the year, month and week layers the
selected day is a list with the time, the name and the size (the shared `draw_list` with
`Cells::time_only`), and an empty month leads to the nearest month with files. Measured on the real
DB (2232 files, release): the year layer p50 5.56 ms (180 fps), the month layer p50 5.85 ms (171 fps),
and the whole year layer fits a 1240×840 window.
Since M22.6 the albums screen follows `photocat_3` inside its tree (the owner's decision, spec §5 q. 7):
the view heading is "Albums" with the count, and the open album has its own card header — the name at
14 px with "N files · M sub-albums · size" in mono 11 and the app trash after it — over the same action
row; the primary "+ New album" carries the accent. A sub-album is a card of the width of the "Tiles"
slider: a 16:10 canvas cover with the sub-album's first snapshot fitted whole (a folder mark when it has
none), the name at 13 px, the count of files and the size in mono 10, the card tone with a 1 px border
and the accent line under the cursor. The cards scale with the slider, so they take one row, two at
most, the rest scrolls, and the snapshot grid keeps 220 px — measured before the cap: eight cards pushed
the grid out of a 840 px window. The album chip stays in the chips row and "Album order" keeps its
place in the Sort menu.
Since M22.20 the albums screen is the mock-up's card grid, and photos have a way into an album that is
not a trip through the tree. The root of the view is the cards of the top level albums — a 16:10 cover
with the first snapshot fitted whole, "N sub-albums" at the top left and "N files" at the bottom right
on black 60 % plates, the name at 13 px and "size · date" in mono 10, 10 px of air on every side; the
open album keeps the 2 px accent frame and the accent name. The control row under the ribbon filters
the album names, orders the cards ("Album order" by default — the order of the export stays data —, "By
update", "By name", "By file count", "By size"), switches to a 38–57 px list row and carries the
primary "+ New album"; `settings.album_sort` and `settings.album_list` keep the choice (two key/value
rows, no schema change). The tree stays inside an album under the breadcrumb "All albums › … › here",
because there the nesting matters, and the root no longer repeats it. The date on a card is the day of
the last change: `AlbumNode` gained `updated_at`, and `add_to_album`, `remove_from_album` and
`move_in_album` touch it. The way into an album is one dialog with three entrances — the mock-up's
dashed "+ Add" chip of the file card (one photo), "Add to an album… (N)" in the floating selection bar
(the marked photos) and "Add the picked ones (N)" inside an album (straight into the open album): it
lists the albums with their paths and counts, filters by name and has a field for a new album, so a
name there makes a root album and fills it in the same press; rows only, a repeat does not duplicate.
Refused: the mock-up's per-card "⋮" (an icon-only target; the actions belong to the open album) and its
floating album bar ("Open · Export · Delete" duplicates the action row).
Since M22.21 a click on a card at the root opens its album: the "open the album" action used to be
thrown away while no album was open yet, so the grid of the top level was a dead end. The cover of a
card is a mosaic of up to four of the album's first photos: `AlbumNode::covers` carries four previews
in the album order (`db::ALBUM_COVERS`, `albums_tree` reads them in one pass and skips a file without a
preview or in the trash), and the card paints one photo whole, two in columns, three as a left half
with a right stack, four as a 2×2 grid with 2 px seams (`cover_cells`, `paint_cover_mosaic`); the list
row uses the same mosaic in its 16:10 well, and the tree hint says "the cover shows its first photos
in order". The mosaic keeps `paint_thumb`'s fitted whole preview, so no snapshot is cropped on an album
card (M22.15's rule). Measured on a copy of the real DB (2232 files, 1240×840 headless frames): eight
sub-album cards with four real previews each — p50 7.38 ms, p95 9.87 ms; the same screen with one
preview per card before the change gave 7.41 / 12.40 ms, so the three extra cells cost nothing
measurable. `cargo test` 305 passed (four new tests), `cargo test --test source_language` 3,
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors; the
window lives through `timeout 6`.
The owner's next report: "не работают кнопки переключения в список и плитку альбомов". The album
look switch did not act on the photos either — it changed only the sub-album cards, and an album
without sub-albums looked dead. M22.22 first hid the ribbon's grid switch at the albums root only;
the owner's screenshot from inside an album ("Садик", four files) showed the bottom "Список /
Плитки" still doing nothing to the four snapshots. M22.23 finishes it: the ribbon's cell views are
hidden on the whole Albums screen, and its "Cards / List" drives both the album cards and the photos
(`App::grid_cell_style`: Cards → tiles, List → list, while `settings.cell_style` of the other screens
stays untouched). Tests: `the_album_look_switch_changes_the_photos` (inside an album with two photos
a click on "Список" stores the choice and makes the grid a list, "Плитки" brings the tiles back, the
global Rows view stays) and `the_albums_view_holds_one_look_switch` (one "Список" at the root and
inside an album, the ribbon's "Плитка / Ряды" gone). `cargo test` 307 passed, `cargo test --test
source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer
diagnostics .` 0 errors.
The owner asked why the album lists have no icons. The tree rows were bare selectable labels, and an
album without a preview drew a "▸" glyph in its card or list-row well. M22.24 gives every tree row a
14 px folder glyph (`album_tree_row`), makes the whole row one click target — the glyph is not a dead
spot — and draws the real folder icon in an empty album card or list row. The open tree row keeps the
`accent_soft` fill and the 2 px accent edge. The test
`a_click_on_the_folder_glyph_of_a_tree_row_opens_the_album` clicks 12 px left of the name and lands
in the sub-album. `cargo test` 308 passed, `cargo test --test source_language` 3, `cargo clippy
--all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors.
The owner's next report: the right panel on the Albums screen does not match its mock-up; in the
"All files" look of an album, clicking a photo makes the tile sizes jump and the panel is cut off.
The cause was one row of the file card: the identity row printed the whole file name in a horizontal
`Label`, so a long name demanded more than the 255 px card, the ScrollArea widened to 306.5 px and
the right panel grew past the window edge (1691 px) — and because the panel's width feeds the central
panel, the grid recomputed its columns and the tiles jumped on the next click. M22.25 cuts the name
to the room the size leaves (`shorten`, the full name in the hint) and the "All files" switch of the
album now goes through `t()` instead of a hard-coded English string. Measured on a copy of the real
DB at 1691×1021: before the fix the panel rect was 1412–1718.5 (306.5 px), the tiles 176 → 181 px
after selecting a file; after it the panel is 1412–1691 (279 px) and the tiles stay 176 px. Test
`a_long_file_name_does_not_widen_the_right_panel` (a long name, the panel at the window edge, no
frame or word past the window, the tile widths before and after the selection equal). `cargo test`
309 passed, `cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55
checks, `rust-analyzer diagnostics .` 0 errors.
Since M22.7 the full screen is the mock-up's `photocat_5/6`: a 58 px chrome of the header ("Back to the
grid", the name at 14 px, the date and the facts in mono 11, "N of M" in the accent) and the tools row,
where every tool is a word with a hint — "Zoom out" · the percentage · "Zoom in" · "Fit" · "1:1" ·
"Rotate" · "Text on the photo" · "In the system viewer" · "Inspector". "1:1" shows one image pixel per
screen pixel (so the ceiling went to `MAX_ZOOM` 800 %); "Rotate" turns the *view* by 90° through a
rotated mesh and the file on disk, the DB and the preview stay as they are, the next file opening
unturned. Under the frame the series strip names the day ("SERIES · 2019-12-17 · 16 files") and draws
a window of up to sixteen 64×48 neighbours of that day with the position inside the day, the current one
framed in the accent; a click jumps there (`viewer_goto`). A window, not a scroll area — one scroll per
region holds. The face chips mark every face the model found (`Lisa (92%)` in a dark plate over a 1.5 px
accent box, turned with the view) and are read once per file through `db::load_face_boxes`. "Inspector"
— or I — opens the same `file_card` in a 280 px right column, so the card has a second caller and not a
second copy. Measured on the real DB (2232 files, release, 1240×840 headless frames) with sixteen
neighbours and a face chip: p50 6.91–8.65 ms (116–145 fps), p95
7.73–10.45 ms; with the inspector on p50 6.89–7.89 ms, p95 9.47–11.46 ms over four runs — the
series is computed on a file change, not every frame (it cost 9.66 ms before).
Since M22.8 the settings dialog is the mock-up's `photocat_4` and the window has the mock-up's icons.
The section list sits under a caps 10 px line "SETTINGS SECTIONS": seven rows of 28 px with a 14 px
icon, the 13 px label and a mono 10 value at the right edge that shows the state before a click (the
interface language, the model's dimensions, the files in the index, the enabled tags, the face
threshold, `2/3` of the external programs); the active row carries the `accent_soft` fill and a 2 px
accent edge on the left, and a value is dropped when it would touch its word (the widest Russian
label keeps its room). The panes keep their content — the mock-up's autostart, tray, GPU and backup
are still refused (spec §5 q. 5) — and "Interface" keeps the language and the theme with the hint
that the theme changes neither files nor the database. The owner asked for the mock-up's icons on
every button: `paint_icon` grew from the five player signs to 62 glyphs of the Material Symbols
family by name, drawn as geometry — no icon font, no image, the binary does not grow (ADR 0048). Every
action button is one `WordButton`: a 14 px icon, 6 px, the word, the accent on the one main action of
a screen and the danger border on the OS-trash path. The kinds of 20 px target that cannot hold both
keep their word alone (per-tile `keep`/`restore`, the "×" of a chip, the album tree's triangle, the
"×" of an album row), the two round targets on a face tile are icon-only (M22.26), and menus keep
words; a source test fails on a button built
outside `WordButton`. The wider buttons pushed the controls of the content panel into the heading —
right-aligned they began at x 288 and ran over "All files · 2232 files" on a 1240 px window with the
details panel open — so the heading keeps its row (title, facts, "Tiles" slider on the right) and the
controls (three cell views, "By months / Flat", "Sort") take a second row of 20 px buttons that wraps
instead of clipping, with a constant height across views (M22.2a holds). Measured on the real DB
(2232 files, release, 1240×840): the settings dialog p50 6.89–8.01 ms (125–145 fps), p95 ≤ 8.13 ms
over the seven sections; the grid pass p50 6.73–6.84 ms (146–149 fps), unchanged against M22.2b's
6.4–6.7 ms.
Since M22.10 every dialog of the window is the same card: the `card` tone, a 1 px `border` line, the
8 px radius and 16 px of air inside — a modal used to be egui's `Frame::popup`, the frame of a menu
with the 6 px `menu_corner_radius` and 6 px of air — and its title is a 14 px subheading, because the
type scale has no 16. The five action dialogs carry exactly one accent button (the export dialog's
"Export N files" was a plain button and is the main action now); the trash confirmation, the one
button that touches the disk, wears the `danger` line and no accent. A number of a dialog lives in a
facts row of its own in mono 11 ("2 files" per folder root, "1 file · 18.4 MiB", "2 albums · 2 files",
"export: 3/8") instead of inside a translated sentence, and the export report is a mono 11 body in a
scroll area with a copy button. Measured on a copy of the real DB: folder list p50 0.03 ms, export
with a 500-line plan p50 0.18 ms, the other dialogs 0.02–0.08 ms.
Since M22.11 both themes are measured, not eyeballed. The light palette took the drawn screen's amber
`#d97706`, which reads 2.91:1 on the panel and 2.86:1 on the selection fill — under the active
navigation row, a picked chip, a picked year and a confident tag, all body text. The light accent is
now the light design system's own `amber-focus` `#b45309` (4.58:1 on the panel, 5.02:1 on the card,
4.51:1 on the selection fill) with `#92400e` for its hover, and the active navigation row sits on the
`card` tone with a 2 px accent edge — the tone the specification's §2.5 always named — instead of the
`field` tone (4.07:1 → 5.02:1). The two `danger` values rose one step for the same reason (dark
`#ef4444` was 4.34:1 on the card, now `#f45c5c` 5.07:1; light `#dc2626` 4.41:1 on the panel, now the
design system's error `#ba1a1a` 5.90:1). Everything else held: every screen writes no colour of its
own in either palette, the light ground is the cool `canvas-base` `#f8fafc` with no warm cast (a tile's
frame is painted in `canvas`), dark stays the default and the choice survives a restart. Three tests
hold it: `both_themes_pass_the_contrast_ratio` (WCAG 2.1 over every pair the screens paint),
`the_light_ground_is_neutral_and_the_tile_frame_is_the_canvas`, and
`every_screen_paints_only_the_tokens_of_its_theme` (grid, four calendar layers, albums, full screen —
plus the four screens without a mock-up and all seven dialogs in their own tests).
Since M16 the GUI shell is rebuilt after the PhotoPrism model: side navigation in two groups with
counters, search in the top bar, a content panel with filter chips and a tile size, the grid
grouped by months from the newest, an inspector with the file name and "label — value" rows
(ADR 0033). Since M22 the shell is painted from the owner's mock-up (ADR 0044): one token palette with
two themes (dark by default, light and "follow the system" in the settings), radii 4/6/8, amber as the
only signal, monospace numbers, a 32 px top strip with the search and the state, a 28 px bottom strip
with the counters, the working folder moved into the left panel, and a tile card with a 22 px caption
band (name + date), and three cell views — the mock-up's 4:3 tile (default), proportion rows and a
list (M22). Since M13d a zoomed frame in the full screen is dragged with the mouse: at a scale above
100 % a detail is looked at, not the centre of the frame.

`photocat` can: index a folder (sha256 + dHash + sharpness + EXIF + preview), find exact copies and
similar shots, show them in the GUI, suggest the best frame per group, keep the decision
"keep / spare" in the DB and export a CSV plan, arrange by dates with links. Since M3 it also
computes CLIP embeddings locally, searches by meaning with English text ("cake", "sea", "document"),
shows tags in the card and filters by them, collects 30 clusters into a report for review.
Since M6 faces are found locally: SCRFD finds boxes and 5 points, ArcFace gives a 512-dimension
vector, aligned crops are grouped by cosine, a group can be named and split with the crossed-head
button on a face tile.
Since M7 the showcase is configurable: `organize --by day|month|event`, the name from the template
`{date} {time} {camera} {tag} {orig} {ext}` (or the original one), `--exclude-dup` leaves out the
files marked as spare; the originals still do not change — the showcase is a hardlink/copy/symlink.
Since M4 videos are no longer a blind spot: each has a 320 px cover frame, a dHash over the frame,
the duration and the resolution (with the phone rotation taken into account), re-encodes merge into
duplicates.
Since M4b there are "Settings": the model folder, the path and the size limit, consent to download
and a sha256 check; a second (English) model at 148.6 MiB; a tag can be removed from a photo (the
decision is in the DB); the calendar shows a month with day thumbnails and drills down through the
layers year → month → week → day on a double click. Videos now take part in the CLIP search too (the
cover frame).
Since M5 receipts, certificates and book pages are searched by words: `tesseract` walks over
documents and screenshots, the text lies in the DB and is searched by FTS5, a highlighted excerpt is
visible in the card. On the corpus 435 candidates were recognized in 106 s, a text search takes
2–3 ms. In the card a button recognizes only the selected shot; the batch pass is a separate button
with the number of candidates. Indexing, CLIP and OCR stop with the "Stop" button and continue from
the remainder; during a pass the window responds, because reading the DB no longer bumps into DDL
and the writer lock. Since M5c the paths to `ffmpeg`, `ffprobe`, `tesseract` and `curl` are fields
in "Settings": empty — from `PATH`, non-empty — the given file; the path is checked by running the
version and is not saved if it does not work. `doctor` shows the version, the file found, the source
of the path and what breaks without the program. Since M8 the archive can be compared with a copy:
`verify A B` compares sizes, and counts sha256 only on a match, `manifest` writes a manifest in the
`sha256sum` format, `verify --manifest` checks against it. Both commands only read the archive.

## M17 — the grid layout and the sort order (2026-11-23)

The owner asked for a switch "as now — by dates / a flat grid, as before" and for sorting.
Done in `crates/photocat-ui/src/app.rs` and `crates/photocat-data/src/db/`; the DB schema did not change (`settings` is key/value), the
data and the originals were not touched.

- **Switches in the view header**, next to "Tiles N": "By months / Flat" and the "Sort" menu with
  "Date: newest first" (default), "Date: oldest first", "Name", "Size: largest first". The fifth
  option "Album order" appeared with albums (M19).
- **"Flat"** — one continuous grid without month headers. **"By months"** — the former headers
  "May 2024 · N files · size"; with "oldest first" the months run from the old to the new.
  "No date" is the last group in both directions.
- **The order is total and stable:** the key is the date (or the name, or the size), then `id`, so
  equal dates do not swap between frames. One function `App::ordered`; the grid and the flipping in
  the full screen take the same one, there is no second sorting place.
- **A semantic search sets the order itself:** while there are `semantic_hits`, sorting and grouping
  are muted with the hint "the search sets the order", the results are a flat list by relevance, the
  chip "by relevance: N files" with its "×" drops the search.
- **The settings survive a restart:** `settings.grid_layout` (`months|flat`),
  `settings.grid_sort` (`date_desc|date_asc|name|size_desc`); an unknown value from an old DB — the
  default value, without a crash. `SCHEMA_VERSION` was not bumped.
- **Documents:** `docs/UI.md` (the switches, the single order, unavailability during a search),
  `.pi/skills/add-view/SKILL.md` (the display settings — in `settings`, the data of a view — in
  `App`).

Checks: `cargo test` — 118 passed (was 112; the new ones: the flat order by date in both directions,
"No date" at the end, the reversal of the months, name and size, the order = relevance during a
search, the settings roundtrip in `db`, a window frame without month headers in "Flat"); `cargo
clippy --all-targets` — clean; `enforce-architecture` — 39 checks, 0 violations; `timeout 6
./target/release/photocat gui --db /tmp/photocat-m17.db` (a copy of the real DB, 2230 files) — code
124, no crashes. No logic measurements are required: the layout does not change indexing, duplicates,
CLIP, OCR and faces.

Tails: the month header is still not pinned while scrolling (sticky is a separate task), in the
calendar the order stayed chronological — the sorting concerns the "All files" view.
Multiple selection of tiles was a separate task then — done in M18.

## M18 — multiple selection of tiles (2026-11-23)

The owner: without selecting several files an album (M19) and any action over a group stay work on
one file at a time. Done only in `crates/photocat-ui/src/app.rs`; the DB schema, indexing, duplicates, CLIP, OCR,
faces, the player and the trash were not touched, the originals did not change.

- **Clicks:** a plain one — one file, Ctrl/Cmd — add/remove, Shift — a range by `App::ordered`
  (not by ascending id: the newest are on top on the screen), a click on empty space and Esc — nothing,
  Ctrl+A — everything found. The kind of a click is read by one function `pick_kind`.
- **Visible without hovering:** a picked tile has an accent outline and a tick in a circle; the count
  "picked N · size" — in the chips row (through `db::human()`), next to it "Pick all (M)" and
  "Drop the selection". In the inspector — the last clicked file and the line "N picked"; in the
  status on the right — "Picked N · last: name".
- **Another set drops the selection:** `PickScope` (view, query, type, tag, search, order, layout)
  is compared once per frame; a change of any field clears `picked` and writes the reason
  ("selection dropped: the path/date filter changed"). "Pick all" takes only what is visible now.
- **Memory only:** `App.picked: BTreeSet<i64>` + `pick_anchor`; nothing is written to `settings`,
  after a restart it is empty. `reload` keeps only the files that are still in the index.

Checks: `cargo test` — 124 passed (was 118; the new ones: Ctrl adds/removes, Shift takes a range in
order, a reversed range gives the same set, modifiers → action, "pick all" takes only what is
visible, Esc drops the selection through a headless window frame, a change of filter/order/view
drops it with a reason, the chips row and the card show the count); `cargo clippy --all-targets` —
clean; `enforce-architecture` — 39 checks, 0 violations; `timeout 6
./target/release/photocat gui --db /tmp/photocat-m18.db` (a copy of the real DB, 2230 files) — code
124, no crashes. No logic measurements are required: the selection does not touch indexing,
duplicates, CLIP, OCR and faces.

Tails: arrows/Home/End and a rubber-band rectangle with the mouse are not assigned (outside M18); the
selection lives only in the grid — "Duplicates", "Faces" and "Trash" kept their one-file actions.

## M19 — albums: a tree with an order, data in the DB only (2026-11-23)

The owner builds a tree of albums ("Dacha 2024 → May, June", "Lisa → 1 year") so that it turns into
a ready physical folder. Done in `crates/photocat-data/src/db/`, `crates/photocat/src/main.rs`, `crates/photocat-ui/src/app.rs`, `crates/photocat-data/src/storage.rs`; schema
4 → 5, the data and the originals were not touched.

- **Schema:** `albums(id,parent_id,position,name,name_key,note,created_at,updated_at)` and
  `album_files(album_id,file_id,position,added_at)`; `parent_id=0` — the root, the name is unique
  among siblings case-insensitively, the order is dense 0..n−1 for files and subalbums, one snapshot
  is one row in an album (`PRIMARY KEY(album_id,file_id)`), different albums are allowed. Only
  `CREATE TABLE IF NOT EXISTS`, `SCHEMA_VERSION` 5.
- **`db`:** `create_album`, `rename_album`, `move_album` (a cycle is forbidden), `delete_album`
  (recursively, rows only), `add_to_album` (idempotent), `remove_from_album`,
  `move_in_album`, `albums_tree`, `album_items`, `albums_of_file`/`album_refs_of_file`,
  `album_path`. Deleting `files` rows (an index reset, "remove a folder") clears `album_files` and
  compacts the order — there are no dangling references, `PRAGMA foreign_keys` was not enabled.
- **CLI:** `albums list [--tree] | new | rename | move | add | remove | delete | show`; paths are
  the `files.path` key, files are not opened. `delete` without `--yes` shows the contents and exits
  with code 2; a cycle/a repeated name — code 1; success — 0.
- **GUI:** the view "Albums (N)" in the "LIBRARY" group, a tree with indents and triangles,
  "+ New album / + Subalbum / Rename / Move to… / Up / Down / Delete", tiles of subalbums and the
  `draw_cell` grid in the album order. "In the album / All files" — a temporary look to pick the
  shots (M18) and press "Add picked"; the chip "Album “Name” ×". In the card — the "Albums" row with
  "×" (removes the row only). "Export to disk…" was muted at the time of M19; since M20 it works
  (see § M20).
- **Order:** `db::GridSort::Album` ("Album order") is in the menu only inside an album; outside it
  the sorting returns to date ↓. The grid, the full screen and the selection take the order from one
  function `App::ordered`. A change of album/mode drops the selection with a reason.

Checks: `cargo test` — 135 passed (was 124; the new ones: a 3-level tree and the counters, the order
and the renumbering, uniqueness among siblings, a refusal on a cycle, recursive deletion,
idempotency, an empty/long/repeated name, the trash, the cleanup when a file is deleted, the 4→5
migration, the chip and the album order, a window frame with the tree and the buttons); `cargo
clippy --all-targets` — clean; `enforce-architecture` — 39 checks, 0 violations. Migration of a copy
of the real DB (2230 files): version 5, the files intact, the DB 25 403 392 → 25 411 584 B.
`albums add` of 500 files into a 3-level tree — 25 ms, a repeat — 19 ms ("500 were already there"),
the DB +28 KiB, the positions 0..499. `timeout 6 ./target/release/photocat gui --db
/tmp/photocat-m19-gui.db` — code 124, no crashes.

Tails at the time of M19: the export to disk — closed in M20; "Move to…" in the GUI puts the album at
the end of the list (`--position` exists only in the CLI); the order of subalbums on disk will be
alphabetical (the owner's decision, M20); drag&drop, "smart" albums by a filter and a handmade cover
were not done.

## The queue after M16 (2026-11-23)

The owner asked for: a switch "as now — by dates / a flat grid, as before", sorting by dates, his own
folders as data in the DB (not on disk) and an export of such a folder to disk with a decision on
name collisions. Then he specified: the folders are **"Albums"** with **nesting**, the purpose of an
album is a **physical folder with ordered data**, the export is **files, not links**, the structure
on disk repeats the album structure. The request about renaming files on disk was withdrawn by the
owner.
The owner's rule: **all operations are on data, not on files; files are touched only by special
tools** (a plan → a confirmation → a report).

| ID | What | Depends on | Document |
|---|---|---|---|
| M17 | "By months / Flat" and sorting (date ↓/↑, name, size) ✅ | — | `plan/BACKLOG.md` § M17 |
| M18 | Multiple selection of tiles: Ctrl/Shift, "pick all", a counter ✅ | M17 | § M18 |
| M19 | Albums in the DB: a tree with nesting, a file order, rows only | M18 | `plan/M19-albums.md` |
| M20 | Export of an album as a physical folder: the album structure, file copies, name collisions | M19 | `plan/M19-albums.md` §6 |

**Words.** The owner decided (2026-11-23): not "folders" but **"albums"** — "Folders (N)" in the
interface are already taken by the archive folders (`settings.roots`), hence `albums` in the code and
"Albums" on the screen. The old "album = a calendar day" is cancelled: a day stays a day, an album is
an explicit set of files.

**The export is copies, not links.** Links stay with `organize` (the showcase); `export` has no link
mode: the goal of an album is a ready folder that can be handed over or uploaded without the archive.

**Renaming originals is cancelled.** The owner first asked for renaming files on disk, then withdrew
it (2026-11-23): §1 AGENTS.md does not change, `fs::rename` is still absent from `crates/`, no exception
appears in `check.sh`. A mass edit of names stays outside the application.

## Measured on real data (2026-11-22)

Corpus: `~/Documents/nasty/mail_media/Фотографии с телефона`, 2230 files, 21.2 GiB (1972 photos,
258 videos).

| Metric | Value |
|---|---|
| Indexing (`--jobs 16`, release) | 64.9–69.3 s, 0 errors (before M4) |
| Indexing with video (`--jobs 16`, release, M4) | 84.7 s (+20 s for 258 videos), 1 error — the known broken JPEG |
| Videos with a cover and a dHash | 258/258, total duration 3:19:46, ffmpeg failures 0 |
| DB without CLIP | 1.3 MB |
| DB with CLIP vectors and tags | 11 MB (vectors 3.85 MiB, tags 13 797 rows) |
| Previews (320 px) | 29 MB of photos + 4 MB of video covers = 33 MB |
| The CLIP model (4 files, sha256) | 217.5 MiB |
| CLIP embeddings of 1971 photos (`--jobs 8 --batch 8`) | 66.9 s (34 ms/photo), 0 errors |
| A repeated `embed` | 0.025 s, 1971 skipped by sha256 |
| A search over 20 120 vectors | 48–51 ms per query (including 40 MiB of BLOBs from SQLite) |
| Clusters (`--k 30`) | 1.6 s, 30 clusters × 12 examples |
| A confident tag (0.22 + a lead of 0.01) | for 1122 of 1971 photos: children 540, animals 202, document 170, screenshot 119, food 54, holiday 23, beach 14 |
| Duplicates/series at `--max-dist 6` | 103 groups, 238 files, 214.1 MiB "spare" |
| CLIP embeddings of photos + videos (`--jobs 8 --batch 8`) | 2229/2229 in 77.3 s (34.7 ms/file), 0 errors, 15 603 tags, the DB 12 MB |
| The search "cake" over 2229 vectors | 11 ms, videos and photos with a cake on top |
| Clusters of 2229 files, k=30 | 1.0 s |
| Downloading `clip-vit-b32-en` (148.6 MiB, 3 files) | 18.8 s, sha256 matched; the 100 MiB limit rejects both models, the 160 MiB limit picks the English one |
| Files without a dHash | 1 (the broken JPEG; videos now have a dHash) |
| Files without a date | 0 (EXIF 92%, the rest — the file name/mtime) |
| OCR candidates (`ocr --dry-run`) | 435 of 1972 shots (no EXIF camera or a confident "document"/"screenshot" tag), 1 ms |
| OCR of 435 candidates (`--jobs 8`, tesseract 5.5.4 rus+eng) | 106.2 s (0.24 s/file), 434/435 — 1 broken JPEG, 146 with text, 66 444 characters |
| OCR at `--jobs 4` | 169.8 s — 1.6 times slower, the same text |
| A repeated OCR | 0.0 s, 434 skipped by sha256 |
| A text search (434 texts) | 2–3 ms per query ("sberbank", "invoice", "2023") |
| The DB before / after OCR | 12.4 → 12.7 MB (+276 KiB: the text and FTS5) |
| OCR quality by eye | a Sberbank receipt, an invoice and a book page are read in full; a price list with glare — partially |
| `verify` of two copies of the corpus (`--jobs 8`) | 19.9 s, 2230/2230 matched, 2 × 21.2 GiB read, 0 errors |
| `verify` of a copy with 1 changed, 1 appended, 1 deleted and 1 extra file | 16.1 s; matched 2227, size 1, contents 1, only in A 1, only in B 1; code 1 |
| `manifest` of the corpus (`--jobs 8`) | 10.1 s, 2230 rows, 193 KiB, 0 errors |
| `verify --manifest` over the corpus | 11.4 s, 2230/2230 matched; `sha256sum -c` reads the same file |
| `verify --manifest` over a changed copy | 8.9 s; matched 2227, changed 2, missing in the folder 1, missing in the manifest 1; code 1 |

A search check by eye: "cake" → the first frame is a pie on a board; "document" → the first photo
of a page with the task text. The tags "children"/"animals" on the control frames matched the
contents.

## Interface (2026-11-23): the shell after the PhotoPrism model

The analysis of the current interface, the options and the choice — `plan/M16-interface.md`; the
decision — ADR 0033. Only `crates/photocat-ui/src/app.rs` changed; the DB schema, indexing, duplicates, CLIP, OCR,
faces, the player, the trash and the network were not touched.

What changed:

- **The frame has one style:** step 8×6, button 10×4, target 32×26, radius 4 px, shadows off, the
  palette comes from `visuals()`, the accent is the same. Panel sections and cards without
  `Frame::group` — flat.
- **The left panel:** two groups — "LIBRARY" (All files, Calendar, Faces) and "TOOLS" (Duplicates and
  series, Trash); an item has its number on the right (files, groups, faces, the trash). The
  "Filter" section: path/date and a single choice "All / Photos / Videos" instead of the "images
  only" checkbox. The tile slider moved from the panel to the view header — the panel no longer
  scrolls when the selection is empty (the budget is kept).
- **The content panel:** the view title 18 px, the facts 12 px, on the right "Tiles N" and the
  slider; below, a chips row of the active filters with "×" and "found N of M". A chip removes only
  its own filter; the row is always there, so the header does not jump.
- **The grid:** groups by months from the newest to the oldest, the header "May 2024 · 132 files ·
  5.4 GiB", inside a month the newest on top, "No date" is the last group. The tile step is 2 px,
  hovering gives an outline and a cursor. The order lives in the drawing: `filtered()` still returns
  row indices.
- **The inspector:** a preview, the file name 14 px, the path 11 px, the actions, then "label —
  value" rows (a 72 px column) instead of a stack of "label above value".

Checks without a window: `cargo clippy --all-targets` clean; `cargo test` — 112 passed (the new test
`сетка_группирует_по_месяцам_от_свежих` runs a full window frame through
`eframe::Frame::_new_kittest`, checks the order of the months, the order inside a month and "No
date"); `enforce-architecture` — 39 checks, 0 violations. A short run
`timeout 6 ./target/release/photocat gui --db /tmp/photocat-ui.db` (a copy of the real DB, 2230
files) — code 124, no crashes. At 1240 px: 1240 − 260 − 280 ≈ 700 px of the centre − 2×8 margins;
four 150 px tiles + three 2 px gaps = 606 px — 4 columns remain. No logic measurements are required:
the layout does not change indexing, duplicates, CLIP, OCR and faces.

Tails: the month header is not pinned while scrolling (`ScrollArea` in egui does not give a sticky
row without manual drawing); there is no multiple selection of tiles — that is a separate task, not
a hidden feature. The keyboard shortcuts (Ctrl+I, Ctrl+F, F5, arrows) are still in `docs/UI.md`
§Debt.

## Interface (2026-11-22): three columns and "Settings" in a dialog

Rebuilt after the owner's mock-up (`photocat_2.html`): the top bar in two rows (the folder,
"Index", "Refresh", "Settings"; the "Semantic / By text" switch, the query, "Find", "Reset"), on the
left — the application map (4 views, a filter, the view context, the model, the text, a pinned
"Summary"), in the centre — the grid with the view title and the counter, on the right — "File
details" with a 4:3 preview, metadata, tags and text, below — a status row with the selected file.
"Settings" became a 760×620 dialog with six sections (model, indexing, tags, faces, storage,
programs) instead of a separate view. The right panel is not drawn when the window is narrower than
1200 px — the card moves to the left so that the grid keeps 4 columns.

Checked by a run on the corpus (2230 files, the DB 22 MB): the grid, the selection, the card with a
preview, tags and the recognition button; the view "Duplicates and series" (103 groups, 214.1 MiB);
the "Settings" dialog with the sections; the mode without the right panel. `cargo clippy
--all-targets` — no remarks, `enforce-architecture` — 33 checks ok. No logic measurements are
required: the layout does not change indexing, duplicates, CLIP and OCR. The decision is recorded in
`docs/DECISIONS.md` 0024, the rules — in `docs/UI.md`.

Tails: in the mock-up "Settings" opened with a gear — the word "Settings" was kept, an icon without
a label is forbidden by the findability rules. The pass progress moved to the third row of the top
bar so that the buttons do not shift when it starts. The keyboard shortcuts (Ctrl+I, Ctrl+F, F5,
arrows) are still not done — they are in `docs/UI.md` §Debt.

## M13 — the owner's remarks after a review (2026-11-22)

Closed in `crates/photocat-ui/src/app.rs`, `db.rs`, `embed.rs`, `faces.rs`, the new `recycle.rs`/`storage.rs`.

- **The full screen**: a double click on a tile and a button in the card; a 1920 px frame is decoded
  in the background, ←/→, a 3 s slideshow, zoom, the whole OCR text next to it, "Watch the video" —
  ffplay with sound, "Stop the video" — close the player.
  Closing returns to the same view/filter/day/group; the history is not reset.
- **Faces**: a click on a face leads to the calendar day (or to all files with a selection if there
  is no date); "pick" on crops + "Name the picked people"; group checkboxes + "Photo where everyone
  is together (N)".
- **The right panel** closes with "Hide" and comes back with "Details"; the calendar is no longer
  cut.
- **The calendar**: "Year / Month / Week", navigation with the arrows, a click on a month/day changes
  the scale.
- **Duplicates/tags**: labels for "keep", "Export the plan", "Compute tags"; 14 CLIP hints
  (furniture, interior, clothes, nature, city, transport, plants); "Compute tags" from the ready
  vectors; own tags in the card and in the filter.
- **Folders**: the button "Folders (N)", the built-in folder picker, several roots in one indexing,
  "Remove from the index" without deleting files.
  a confirmation; the cleanup goes through the OS trash (`trash`), then the index rows.
- **Storage**: the sizes of the DB/previews/faces/models on a button; a cleanup of
  previews/faces/the index with a confirmation; `storage.rs` deletes only inside `<cache>/photocat/`.
- **Tiles/scrolling**: a 100–260 px slider, textures load 8 per frame, smooth scrolling animation is
  on.

Checked: `cargo test` — 79 passed, 3 ignored, `clippy` — clean, `check.sh` — 38/0. Migration of a
copy of the real DB (22 MiB, 2230 files) from schema 2 to 4: the data is intact, `trashed_at` and
`user_tags` appeared. `timeout 6 gui` on the copy — code 124, no crashes. The owner reviews the
pixels and the gestures.

Tails: above 100% zoom there is no panning; own tags are manual; video — the external player; there
were no separate albums then (an album = a calendar day); there is no model cleanup (consent only).
Albums as explicit sets — M19, `plan/M19-albums.md`.

## M13b — fixes after a review (2026-11-22)

The owner reviewed M13 and found: the full screen loads for seconds, videos have no preview and do
not play, the calendar is cut on the right, there are two tag buttons and photos disappeared by
tags, an empty day from "Faces", it is unclear how to index an added folder, indexing is slow.

- **The full screen.** The 320 px preview from the cache is shown at once (without waiting), the
  1920 px frame is loaded on top of it. The selected file is decoded in advance in the background
  (`prefetch_photo`), fast ←/→ drop the old stream and do not wait for it. A measurement on a
  108 MP JPEG (36 MB, 12032×9024): the former full decode + thumbnail — 1.33 s, the new TurboJPEG
  1/4 path — 0.54 s; the 320 px preview is visible at once. On 12–14 MB — about 0.2–0.3 s.
- **Video.** The old DB did not know about covers; the incremental indexing recomputes 258 videos and
  creates 258/258 covers + the duration in 10.2 s. In the full screen "Watch the video" opens
  `ffplay` — video and sound in a separate window, all ffmpeg codecs. There is no manual frame
  stream and no separate audio stream any more.
- **The calendar.** The cells were counted without `item_spacing`, so 7 columns ran over to the
  right and hid the counter. The grid step is fixed at 4 px, the width is counted from it; the week
  header too. The right edge and the file count are in place now.
- **Tags.** One button "Compute tags" is left: it computes the missing embeddings and then recomputes
  the labels over all ready vectors. The tag filter now takes **any** weight above the threshold,
  not only the top one: with 14 hints a photo with children no longer disappears from "children" if
  "clothes" turned out slightly higher.
- **Faces → the calendar.** The transition resets the old search/filter, which could hide the shot;
  the day opens with the photo.
- **Folders.** The field on top is filled with the first folder. The folder picker has "Add and
  index" and "Add without indexing"; after adding, the index starts by itself.
- **Indexing.** A repeated pass does not read unchanged files: the key is path+size+mtime, plus a
  recount of videos without a cover/duration. On a copy of the real DB: 1971 photos skipped, 259
  files processed in 10.2 s; a repeated pass — 0.024 s. The threads are rayon, the DB write is a
  separate writer, not on the UI thread.

Checked: `cargo test` — 79 passed, 3 ignored, `clippy` — clean, `check.sh` — 38/0. The measurements
are in the § below.
Left: panning above 100% zoom; video seeking and exact sound sync; models are not cleaned.

## M13c — smooth flipping and the slideshow (2026-11-22)

The owner: when flipping there is first a blurry version, then a sharp one; imv flips smoothly. Done:

- One background decoder with a queue: the current, the next, the previous and +1; a cache of up to
  4 RGBA frames, a queue of up to 8 jobs. When flipping, the next frame is usually ready.
- The blur is gone: the 320 px thumbnail is shown only in the centre and is not stretched; while
  there is no next frame, the **previous sharp** one stays on the screen with the note "loading the
  next one".
- Along the way: JPEG on Linux through the TurboJPEG DCT scale (108 MP: 1.33 s → 0.52 s), a preview
  at once, the selected frame is preloaded on a click/hover.
- The slideshow: an interval of 3/5/10 s, space — start/stop, in a loop, the next frame is flipped
  only after decoding, so the transitions are sharp. ←/→ reset the timer.
- Video: "Watch the video" launches `ffplay` — video and sound in a separate window; the codec and
  seeking inside ffplay, without a manual frame stream.

Checked: `cargo test` — 79 passed, 3 ignored, `clippy` — clean, `check.sh` — 38/0. The TurboJPEG
measurements are in § M13b and `docs/ARCHITECTURE.md`.

## M14 — the built-in video player (2026-11-23)

The owner demanded a built-in player: cross-platform and without external dependencies. ADR 0029
("video — the external ffplay") is cancelled by ADR 0030; the dependencies are recorded in ADR 0031.

**What was done.** `crates/photocat-player/src/player/` — L2 without egui: demux `rff-format-mp4/mkv`, decode H.264
(`rusty_h264`), HEVC (`rusty_h265`), AAC (`rff-codec-aac`), sound `cpal`. Two threads: the decode
holds a queue of 3 frames, the presentation goes by the clock (the master is the sound, otherwise the
wall clock). The frame is converted to RGBA with integer arithmetic by the container matrix, with
rotation; in the GUI it is drawn as a texture in the full screen. "Watch the video", "Pause"/"Play",
"Stop the video", the "0:12 / 0:22" bar with seeking, the volume slider. `ffplay` stayed a fallback
if the player refused the codec.

**Checked on the corpus** (release; the machine under someone else's load, load ~10, governor
powersave — the numbers are understated):

| Metric | Value |
|---|---|
| Decoding 640×480 Baseline | 244.9 fps (conversion 0.8 ms/frame) |
| Decoding 1280×720 Baseline | 58.0 fps (1.6 ms) |
| Decoding 1920×1080 Baseline | 36.4 fps (4.6 ms) |
| Decoding 2520×1080 High | 23.6 fps (3.5 ms) |
| Decoding HEVC Main 1920×1080 | 26.3 fps (2.8 ms) |
| Showing 1920×1080 with sound | 29.5 fps at 30 fps of the source, the sound plays, no lag |
| Showing 1280×720 (a 9 fps source) | 9.2 fps — exactly real time |
| Showing 2520×1080 with sound | 11.6 fps: the sound is the master, frames are dropped (the decode of 23.6 < 30) |
| The same file without sound | 22.9 fps — a slowed video instead of a black screen |
| A seek to 10 s | the first frame 0.11 s, the position 10.01 s |
| Pixels against `ffmpeg` | orientation and colour matched: the mean \|Δ\| 0.63 per channel, max 3 |
| The first frame | 0.07–0.35 s depending on the size |

**Checks:** `cargo test` — 94 passed (15 new player tests: YUV→RGB, the range, rotation, the
resampler, the channels, the clock, the codec registry, the duration), `clippy --all-targets` —
clean, `check.sh` — 39/0 (the `player` module is registered in the layer map), `timeout 8 gui` —
code 124, no crashes. The sound was checked by the fact of playback (the PipeWire device opened,
`played` grows); the owner checks it by ear.

**Honest limits.** 4K H.264 does not play (it needs ~14 fps at 30). At 2520×1080 High the decode is
slower than real time — frames are dropped, and with a lag > 1.5 s the sound is switched off. The
`rff`/`rusty_*` crates are pre-1.0; H.264 Baseline/High, HEVC Main, AAC-LC were checked. Frame
formats other than 4:2:0 8/10 bit and the VP9/Opus codecs go to the external `ffplay`.

## M14b — the player reworked after the owner's review (2026-11-23)

The owner: "the video does not just stutter — it barely moves, the sound too; I pressed stop and
could not close the program". The causes were found and fixed.

- **The sound and the video shared one decode thread.** While a frame was decoded, the audio ring
  emptied, the sound choked, and the clock was counted by played samples — and slowed down together
  with the sound. The video waited for that clock: hence "barely moves" for both. Now three
  threads: video, sound (its own demuxer), presentation. The sound is the master only while there is
  data in the ring; otherwise the wall clock drives.
- **`stop()` waited for the threads (`join`) on the interface thread** — the window froze. Now a
  flag + the threads exit by themselves, without waiting: an exit after five frames — 0.42 s.
- **The frame is downscaled to 1280 px** before presentation: 2520×1080 into a texture is 10.9 MB
  per frame, 1280×548 — 2.8 MB. The texture upload in the GUI is limited to 30 times per second.
- **A lag no longer turns the video into a slideshow.** Without sound the clock follows the decoder
  (slowly, but smoothly). With sound the tolerance is 0.5 s, a catch-up by seeking no more than once
  in 1.5 s; two catch-ups in 4 s — the sound is switched off with an honest note in the status.
- **A seek requested before the threads started was lost** — the generation counter now starts from
  zero.

Measurements (a machine without someone else's load, load ~2):

| Metric | Value |
|---|---|
| Decoding 640×480 / 720p / 1080p / 2520×1080 | 331 / 72 / 50 / 27.7 fps |
| Decoding HEVC Main 1080p | 25.3 fps |
| Showing 1080p with sound, 900 frames | 29.8 fps — real time, the position 29.95 s in 30.2 s |
| Showing 720p (a 9 fps source) | 9.2 fps — real time |
| Showing 2520×1080 with sound | 22.9 fps (the decode 27.7), the lag ≤ 0.5 s, the sound plays |
| A seek to 10 s | the first frame 0.11 s, the position 11.96 s |
| An exit after 5 frames | 0.42 s |

- **`cargo run` is debug, and it was to blame for the "stutters" after delivery.** A pure debug
  profile decodes 1080p at 2.2 fps against 41.9 in release (19 times): the video turned into a
  slideshow, although the intermediate run went from the release binary. The dev profile in
  `Cargo.toml` is configured (dependencies `opt-level = 3`, our code `opt-level = 1`): `cargo run`
  now gives 39.0 fps of decoding and 29.2 fps of presentation with sound.

Checks: `cargo test` — 94 passed, `clippy --all-targets` — clean, `check.sh` — 39/0,
`timeout 8 gui` (release and debug) — code 124 (the window is alive). The owner checks the sound
and the gestures.

## M14c — flipping in the full screen and the playback panel (2026-11-23)

The owner: "when flipping forward-backward a video should change to the next file; now flipping
shows nothing. Add a playback panel with icon buttons and a big play button in the centre if the file
is a video".

The cause of "shows nothing" was found in the code, not in the player:

- **The former frame covered the video.** In the full screen the layer order was "the player frame →
  the full frame → the former sharp frame → the thumbnail". A video never has a full frame, so the
  former shot (`viewer_tex`) stayed on the screen always. Now the former frame is kept only for
  `kind == "image"`, and for a video the cover frame is shown.
- **Flipping did not stop the player.** The ←/→ buttons changed `idx`, but `video_id` stayed from
  the old file, and `poll_video` kept drawing the old video over the new one. Now there is one point
  of a file change — `App::viewer_step`: first `stop_video`, then `idx`. The player frame is drawn
  only if `video_id` matches the open file.
- **The slideshow got stuck on a video**: the readiness of the next frame was checked by
  `photo_cache`, and a video does not get there. Now a video is considered ready at once (it has a
  cover).
- **The playback panel.** ⏮ ▶/⏸ ⏭ — 32 px icon buttons drawn with geometry (`paint_icon`), not
  emoji; for a shot ▶ starts the slideshow, for a video — play/pause. Next to it: the time
  `0:12 / 0:22`, seeking, a sound icon and a slider, "Stop the video". Space on a video —
  pause/resume, as in players; on a shot it stayed the slideshow.
- **A big ▶ button in the centre of the video frame** (a 76×76 plate, the note "video · press ▶ to
  play"), a click on the frame — play/pause too; on pause the button comes back.
- **The end of a video opens the next file** (`video_ended`), except the last one in the list.

Checks: `cargo test` — 99 passed (was 94; 5 new: flipping in a loop, stopping the video on a file
change, flipping a single file, and two headless full screen frames through `egui::Context::run_ui`
— on a video the ▶ button note is drawn, the arrow opens the next file, the former shot is not
left), `clippy --all-targets` — clean, `check.sh` — 39/0, `timeout 6 gui` (release) — code 124. The
owner checks the pixels and the gestures: a headless test sees the text and the file change, but not
the taste.

## M14d — the tag filter does not stay silent (2026-11-23)

State: the changes are in the working tree, not committed; a separate M14d commit before M15.

The owner picked "furniture" and got zero for every tag. CLIP and the index were intact: the DB had
`tag_show = 0.50` (the right edge of the old slider), and the strongest weight of the corpus is 0.32,
so no tag passed the threshold. The threshold in the DB was returned to 0.22. On the corpus
"furniture" gives 717 shots at 0.22 and 0 at 0.50; at least one tag above 0.22 exists for 2162 of
2229 files.

- The threshold slider stands next to the tag picker and in "Settings → Tags": 0–100% of the
  strongest weight in the index. 100% = 0.32, 50% ≈ 0.16, the threshold 0.22 (default) ≈ 70%. At
  100% at least one tag remains; for another model and archive the maximum is different — 100% is
  equated to it.
- An old threshold above the maximum becomes 100% when the index is read, and the status says:
  "the tag threshold 0.50 is above the strongest weight 0.32 — set to 100%".
- In the filter each tag has the number of shots ("furniture · 717", "mine: dacha · 12"): a zero is
  visible before the click. (The number 717 is at the raw threshold 0.22; after M15.2 "furniture"
  has 669 at the 70th percentile.)
- An empty tag filter explains the threshold and offers "Reset the filter" instead of a bare
  "nothing found".

Checks: `cargo test` — 101 passed (was 100; the new one: percentages of the strongest weight are
converted into a cosine and back), `clippy --all-targets` — clean, `check.sh` — 39/0. The pixels and
the gestures are up to the owner.

## M15 — tags that work on any archive (plan, 2026-11-23)

The owner opened `8.jpg` — a vertical render of a wardrobe — and saw "document" on top, below it
"screenshot", "interior" and only then "furniture 0.255". The analysis:

- the gap "document 0.276 / screenshot 0.271" — 0.005, less than the confidence threshold 0.01:
  there is no accent on "document", the list is simply sorted; the right answer is "not sure";
- the 224×224 crop is one of the causes: a vertical frame keeps white shelves without a top, a
  bottom and context, for CLIP that is a sheet/an interface;
- a repeated measurement in M15.1 showed that the crop is not the only cause: the whole frame
  removes "document" from the leaders, but "interior" comes forward, and "furniture" stays fourth;
- over the corpus: in 337 of 717 shots with "furniture" ≥ 0.22, document/screenshot is higher, and
  in all 337 furniture is second. This is not an accident, but a crop + an overstated baseline of
  the general prompts.

The decision: **do not tune the prompts to this archive**. The plan: an ensemble of frames (the
centre + the whole frame); the threshold — a percentile per tag (100% = the maximum of the chosen
tag); an explicit "not sure"; an editable dictionary of labels/prompts in the DB with a recompute
over the stored vectors; common prompt templates without words from this folder; a check on two
independent folders; a larger model — after M12. In detail, with tasks, criteria and open questions
— `plan/M15-tags.md`, the short criteria — `plan/BACKLOG.md` § M15.

The global-maximum threshold from this step was replaced by a percentile one in M15.2 (see below):
the filter is now 0–100% per tag, and `tag_show` again means only the confidence.

M14d checks: `cargo test` — 104 tests, 101 passed, 3 `#[ignore]`; `clippy --all-targets` — clean;
`check.sh` — 39/0; release built, a GUI smoke test with a separate DB — code 124.

## M15.1 — the frame ensemble (2026-11-23) ✅

The CLIP input is two frames per shot: a centre crop and the whole frame with margins (letterbox, the
margins are the mean colour). `derive::clip_inputs` decodes the preview once, `embed::embed_thumbs`
averages the two vectors and normalizes again; the DB still holds one vector. `photocat embed
--refresh` resets the vectors of the active model — otherwise the sha256 key considers the old
computation current.

Measurements on the corpus (2229 files, `--jobs 8 --batch 8`):

| Metric | Value |
|---|---|
| The time of `embed --refresh` | 176.6 s (79 ms/file) against 77.3 s — 2.3×, within 2.5×; 0 errors |
| "furniture" ≥0.22 | 717 → 1029 shots (+43%) — the tag is found more often |
| top-1 "document" | 266 → 248 files; "screenshot" 195 → 211, "interior" 264 → 264 |
| A confident tag (0.22 + a lead of 0.01) | 1284 → 1285 — no regression |
| The stability of top-1 | in 1263 of 1284 former confident ones (98.4%) the tag is the same |
| The size of the vectors | 4.35 MiB — unchanged, the DB holds one vector per file |

`8.jpg` with the whole frame: the centre — screenshot 0.278 / document 0.275 / interior 0.271 /
furniture 0.257; the whole frame — interior 0.274 / furniture 0.262 / screenshot 0.261 / document
0.257; the ensemble — interior 0.278 / screenshot 0.275 / document 0.272 / furniture 0.265. **The
criterion "furniture first" is not reached:** the crop removes "document" from the leaders, but
"interior" comes forward. This is not a reason to bring the old input back: "furniture" is found
more often, there are no fewer confident tags. The right next step is the percentile threshold
(M15.2), "not sure" (M15.3) and common prompts (M15.5), not tuning the prompts to `8.jpg`.

Checks: `cargo test` — 108 tests, 104 passed, 4 `#[ignore]` (+ the diagnostic test `8.jpg`);
`clippy --all-targets` — clean; `check.sh` — 39/0; the search "cake" on the updated vectors — 11 ms.

## M15.2 — a percentile threshold per tag (2026-11-23) ✅

The filter threshold is no longer a raw cosine and no longer a global maximum.
`settings.tag_show_pct` is a percentile 0–100 per tag: 100% — the strongest shot of this tag, 0% —
all of them, 70% — the top 30%. The distributions are built once when the tags are loaded
(`embed::tag_distributions`), in the interface each tag carries the number of shots at its own
threshold. The tag confidence (the card, OCR, `{tag}` in the showcase) stayed separate:
`settings.tag_show` = 0.22 and a lead of 0.01, the filter slider does not move it.

Migration of an old DB: if `tag_show_pct` is not there yet, `tag_show` returns to 0.22 (the old
slider had moved it away), the filter is set to 70%. A folder of fewer than 100 files — the
percentile is noisy, the raw threshold is used, and the interface says why.

Measurements on the corpus (2229 files, the DB 25 MB):

| Tag | 0% | 70% | 100% |
|---|---|---|---|
| furniture | 2229 shots, the threshold 0.167 | 669, 0.229 | 1, 0.298 |
| document | 2229, 0.184 | 669, 0.240 | 1, 0.327 |
| children | 2229, 0.190 | 669, 0.248 | 1, 0.280 |
| interior | 2229, 0.182 | 669, 0.239 | 1, 0.306 |

At 70% at least one tag passes for 2129 of 2229 files (with the old 0.22 it was 2162). At 100% any
tag has a shot — the scale no longer runs into emptiness, and each tag has its own maximum.

Checks: `cargo test` — 111 tests, 107 passed, 4 `#[ignore]` (the new ones: the percentile keeps the
top share and at least one shot, the distributions are sorted, the filter goes by its own tag and a
small folder takes the raw threshold, the migration of the old `tag_show`), `clippy --all-targets` —
clean, `check.sh` — 39/0, `timeout 6 gui` (release) — code 124.

## M15.3 — an explicit "not sure" in the card (2026-11-23) ✅

The card no longer passes the first weight off as an answer. If the first tag is below the threshold
0.22 or leads the second by less than 0.01, the line "tag: not sure — the first weights are close"
appears, no tag is highlighted, the top-3 with the weight and the percentile are visible ("document
0.27 · 98%"), the rest of the weights are under the expanding line "all tags (14)". A confident tag
has the line "tag: furniture" and an accent. The percentile is the share of shots with a lower weight
of this tag; on a folder of fewer than 100 files it is not shown, only the weight remains.

`8.jpg` on the updated vectors: document 0.271 / interior 0.270 / screenshot 0.267 / furniture 0.261
— the lead of the first over the second is 0.001, so the card writes "not sure", not "document".
There is no highlight; the search and the filter still work: "not sure" is about the label, not about
the search.

Checks: `cargo test` — 115 tests, 111 passed, 4 `#[ignore]` (the new ones: the card writes "not
sure" and does not show the fourth tag without expanding; a confident tag is highlighted; the weight
percentile counts the share of the weakest; close weights give `None`, a lead — the tag), `clippy
--all-targets` — clean, `check.sh` — 39/0, `timeout 6 gui` (release) — code 124.

## M9 — the GUI for comparing copies and the manifest (2026-11-23) ✅

`verify` and `manifest` no longer live only in the CLI. The left panel got a sixth view,
"Integrity": the fields "Folder A (the archive)", "Folder B (the copy)", "The manifest file", the
checkbox "Show all paths", the buttons "Compare the copies", "Write the manifest" and "Check against
the manifest". The screen is a form, not a grid: it does not need tiles and the preview cache, so it
is drawn before `self.items`/`self.textures` are taken and leaves the frame by itself.

- **One set of functions for the CLI and the GUI.** `crates/photocat-engine/src/verify/` gained `verify_report`,
  `check_report` and `manifest_report`: the CLI prints them through `print!`, the screen shows the
  same text (monospaced, in a scroll area) and puts it into the buffer of "Copy the report". `app.rs`
  does not build a report itself — the logic and the words are in one place.
- **Background and "Stop".** The pass runs in a separate thread, the progress is in the top bar
  ("Integrity: 120/2230") with the same "Stop" button as indexing; a second pass does not start
  while the first is running. A cancel writes the verdict "stopped: not everything was checked",
  not "matches".
- **The manifest only on a confirmation.** An existing file is not overwritten by the first click:
  "Write the manifest" turns into "Overwrite the manifest" with a "Cancel", and editing the field
  resets the confirmation and the old result. An incomplete manifest (a cancel/a read error) does
  not reach the disk.
- **The paths are checked before the start:** the same path in A and B, a non-existent folder, a
  manifest file that is a folder or a missing manifest — a red line with the reason and zero records
  on the disk.
- **Documents:** `docs/UI.md` (the screen, the states, the metrics, "six views"),
  `docs/ARCHITECTURE.md` § "Integrity", the layer map of `check.sh` (`app` may `verify`).

Checks: `cargo test` — 165 passed, 4 `#[ignore]` (the new ones: the screen shows the fields
and the three buttons; two identical paths — a refusal without a thread; the background comparison
returns the report through `mpsc`; an existing manifest waits for a confirmation
and stays intact; the result is visible as the verdict and the same report line; the `verify` reports
name the counters, the paths and the list truncation, and a cancel is not passed off as a write),
`clippy --all-targets` — clean, `check.sh` — 42/0, `cargo run -- gui --db /tmp/photocat-m9.db` (a
copy of the real DB, 2230 files) — code 124, no crashes. The CLI on a test folder: `verify` with
divergences — code 1 and the path lists, `manifest` — code 0 and the file, `verify --manifest` —
code 0.

Next in order: M10 — the check reminder, then M11 — a BK-tree for duplicates above 20 thousand photos,
M12 — an extensible catalogue of CLIP models.

Tails of M8/M9: symlinks and special files are not dereferenced and do not enter the comparison (the
showcase `--symlink` is a bad candidate for verify: two real copies must be compared). The same file
that got into two copies as a hardlink is still read twice — the inode acceleration was not done.
An interruption in the CLI is `Ctrl-C`; in the GUI — the "Stop" button (checked on
`Progress::cancel`). The folder walk phase does not listen to a cancel: on millions of files "Stop"
works only with the start of sha256. Non-UTF-8 names lose bytes in the manifest through
`to_string_lossy` (ADR 0014), so such names are better checked by `sha256sum` directly. The manifest
and the folders are text only: there is no system folder dialog on this screen (as in M9: without a
new dependency).

Tails after M7: an event is the heuristic "day + a GPS cell of ~1 km", the place names are
coordinates, because reverse geocoding is the network (ADR 0022). In the corpus only 7 shots have a
GPS, so events barely differ from days: the owner should check on an archive with geotags. The
showcase lives only in the CLI: there is no arranging in the GUI. The code does not delete an
unsuccessful showcase — the owner removes it himself.

Tails after M6: 617 groups on the corpus are almost all without names — the owner has to name his
people by eye; the threshold 0.45 is chosen on the corpus, but false merges of relatives are possible
and are split with the crossed-head button of a face tile. The detector takes a screen, a statue or a
picture on a wall for a face; there are few such "faces", they are visible in the common grid and
remain separate groups. The crops of replaced files stay in the `faces/` cache (the key is sha256): the code does not
delete files even in the cache, the size grows only when the contents are replaced.

Tails after M5c: the path is checked on saving, not before every run — if the program was removed
after the setup, `doctor` and the pass error status will show it. The tesseract language packs are
still installed by the OS package manager: the app does not download them (ADR 0019).

Tails after M5b: the "Stop" button stops indexing, CLIP, OCR and faces; a model download cannot be
interrupted yet — a separate small step if wanted.
Tails after M5: of 435 candidates 288 have no text — false hits of the CLIP heuristic (shots of
furniture, animals). The candidates could be narrowed by the screen aspect ratio, but that saves only
the time of a one-off pass; for now it is left as is. M4b still knows two compatible models and the
fixed 7 tags — extending the catalogue and own tags are separate tasks.

## M10 — the reminder to check the integrity (2026-11-23) ✅

The backup is checked by a due date, not "when I remembered". Done in `crates/photocat-data/src/db/`, `crates/photocat-ui/src/app.rs`,
`docs/`, `README.md`; the DB schema did not change (`settings` is key/value), the archive was not
touched.

- **The due date is data, not a timer.** `settings` holds `verify_root`, `verify_manifest`,
  `verify_interval_days` (30 by default, 0 — off), `verify_last_at` (RFC3339 UTC), `verify_last_ok`,
  `verify_last_report`. There is one calculation — `db::verify_due(&settings, now)`; `now` is passed
  explicitly, so "exactly due", "overdue", "too early" and "the clock went back" are checked without
  waiting. No manifest — we stay silent; an empty/broken date — "due"; a date in the future — not
  due.
- **The banner** "Time to check the archive" in the top bar: the manifest name, the date of the last
  pass and how many days overdue; the buttons "Check" and "Remind later". It starts nothing by
  itself: "Check" opens "Integrity" and starts the same background check against the manifest with
  progress and "Stop". "Remind later" — only until the next start, nothing is written to the DB.
- **The interval** is edited on the "Integrity" screen ("Remind me to check every [N] days") and is
  saved at once; the same place holds the date/the result of the last pass, the path of
  `verify-last.txt` and "Copy the last report".
- **The result.** A finished manifest or check writes the date, "ok" and the full report into the
  settings and into `<cache>/photocat/verify-last.txt`; into the archive folder — nothing. Writing a
  manifest sets the reference point: the archive has just been read in full. An error and a cancel
  of a pass do not touch the former successful report and date. The CLI `verify --manifest` for
  cron/systemd did not change, the app sets no system timers (an example is in the README).
- **Documents:** `docs/UI.md` (the banner, the reminder row, the states), `docs/ARCHITECTURE.md`
  § "The check reminder", ADR 0037, README (§ the schedule).

Checks: `cargo test` — 170 passed, 4 `#[ignore]` (the new ones: the due calculation in all six
cases, the settings roundtrip, the banner is visible and does not start a pass, "remind later" hides
it until a restart, a successful manifest and a check write the result and the file, a broken
manifest does not erase the former report); `clippy --all-targets` — clean; `enforce-architecture` —
42 checks, 0 violations. On a corpus of 2230 files (21.2 GiB): `manifest --out /tmp/…` — 8.9 s, 2230
rows, 196 789 B; `verify --manifest` — 10.0 s, 2230/2230 matched, code 0. The GUI on a copy of the
real DB with an overdue date under `timeout 6` — code 124, no crashes; the banner and "does not
start itself" are checked by a headless frame, because the owner sees it on the screen.

Tails of M10: "Remind later" acts until a restart — the insistence between starts is not
configurable; a check by cron does not update `verify_last_at` (the GUI does not know about it and
keeps reminding by its own date); the due date is recalculated at load, after a pass and when the
interval is edited, not at midnight — a session open for weeks will see the banner after "Refresh";
the banner has no progress of its own — it shows the common "Integrity" row.

## M11 — fast search of similar shots above 20 thousand photos (2026-11-23) ✅

The pairwise scan of dHash was O(n²): tolerable on 2230 files, on 20 thousand — hundreds of millions
of comparisons. Done in `crates/photocat-engine/src/dupes.rs`; the DB schema, indexing, CLIP, OCR, faces, the GUI and the
originals were not touched.

- **An index by bytes.** Above `INDEX_MIN = 20_000` hashes eight 8-bit buckets are built. If the
  Hamming distance is ≤ 7, at least one byte matches entirely (the pigeonhole principle); candidates
  from the eight buckets are deduplicated by a marker and checked by the full Hamming over `u64`
  before `union`. Below the threshold — the former scan, and for a radius of 8–64 — it too: the index
  has no guarantee there, and such thresholds glue almost everything.
- **A BK-tree was measured and rejected.** On 64-bit hashes at a radius of 6 almost all points lie at
  a distance of ~32, and the triangle inequality does not cut off the bulk: 20 thousand — 2.58 s,
  50 thousand — 17.2 s against the goal of 5 s. The decision and the numbers — ADR 0038; criterion 2
  in the BACKLOG was corrected so that the document does not lie.
- **The result is the same:** `find_groups_with(..., index_from)` gives the tests both paths on the
  same data; `union-find`, the frame advice, `plan_csv` and the CSV did not change; exact copies by
  `sha256` are still glued before the search of similar ones. There are no new dependencies.
- **Documents:** `docs/ARCHITECTURE.md` § "Duplicates: the block index" and § "Measurements",
  ADR 0038.

Checks: `cargo test` — 172 passed, 5 `#[ignore]` (the new ones: the index and the scan agree on an
empty set, one element, all identical, all far apart and random sets of 8/40/80/160 at `max_dist`
0–10; exact copies by sha256 are glued through the index; the synthetic measurement — ignored);
`clippy --all-targets` — clean; `enforce-architecture` — 42 checks, 0 violations. Release: the corpus
of 2230 files `dupes --max-dist 6` — 0.017–0.025 s, the same 103 groups, 238 files, 214.1 MiB;
synthetic 20 thousand — 0.082 s (the test RSS 27.1 MB), 50 thousand — 0.446 s (RSS 48.2 MB), which
fits into 5 s.

Tails of M11: the index is rebuilt on every `dupes` run and is not cached in the DB; at a radius of
8–64 the square remains (deliberately: such thresholds are not practical); eight buckets are a
compromise between the number of candidates and memory, other partitions were not measured.

## M12 — an extensible catalogue of CLIP models (2026-11-23) ✅

The dimension stopped being a constant, the catalogue became data, and the third model — SigLIP with
a different vector. Done in `crates/photocat-ml/src/embed/`, `crates/photocat-core/src/derive/`, `crates/photocat-data/src/db/`, `crates/photocat-ui/src/app.rs`,
`crates/photocat/src/main.rs`; schema 6 → 7, the old vectors and tags were preserved.

- **`ModelEntry` is data.** `dim`, `image_side`, `max_tokens`, `pad_token`, `norm`
  (mean/std/a filter), `frames`, the ONNX output names, the licence. `DIM` is gone: the dimension
  comes from the model and is checked against the ONNX metadata at load and against the actual
  output; an error names both numbers. `TextKind`: `Projected` (CLIP + dense), `Direct`
  (`text_embeds`), `Pooler` (SigLIP `pooler_output`).
- **SigLIP base 224** (`siglip-base-224-en`): 768 features, 203.5 MiB, Apache-2.0, three files with
  pinned URLs and sha256. Its own preprocessing: mean/std 0.5, bicubic, the whole frame into
  224×224 (one frame, without a centre crop), the text is padded to 64 tokens with `</s>`.
- **Schema 7:** `tags` got the key `(file_id,tag,source)`; the migration rebuilds the table, the data
  is preserved, the sha256-change trigger now removes the CLIP tags of all models. The vectors were
  already split by `(file_id,model)` — switching the model does not erase the others.
- **Search/tags/clusters** read only the active model; `retag` recomputes only its dictionary.
  The GUI and `models list` show the features, the licence, the size and the status; the 250 MiB
  limit holds SigLIP (203.5), the former 160 — does not.
- **Documents:** `docs/ARCHITECTURE.md` § "The model catalogue", `docs/UI.md` (the model settings and
  the switch), `README.md`, ADR 0039.

Checks: `cargo test` — 176 passed, 6 `#[ignore]` (the new ones: the catalogue with unique
ids/folders, two dimensions and sha256; a dimension error names the numbers; a download refusal
without consent; the 6→7 migration and the tags of two models on one file; the SigLIP test with real
weights — ignored); `clippy --all-targets` — clean; `enforce-architecture` — 42 checks, 0 violations.
On a corpus of 2227 files (2 in the trash): downloading SigLIP — 36.7 s, 203.5 MiB, sha256 matched;
`embed --refresh` — 418.2 s (0.188 s/file), 0 errors, the vectors 6.8 MiB, the DB 25.4 → 40.1 MB;
`embed --retag` — 2.4 s; a search — 35–40 ms; `clusters --k 30` — 1.5 s. The old CLIP vectors
(2229) and tags (31 206) are in place next to SigLIP (2227 / 31 178).

Tails of M12: SigLIP understands only English queries and has a low cosine scale — a confident tag
of 0.22 almost never fires, a percentile filter or a lower threshold is needed; calibration and a
multilingual model — M15.6. `tag_hidden` hides a label on a shot in all models. The download progress
cannot "Stop" (as before). `embed` skips files by sha256 without regard to `dim`: if the dimension
is changed under the same id, `--refresh` is needed.

## Open questions to the owner

1. ~~Names in the showcase: the original ones or from the date?~~ Decided in M7: the original ones by
   default, the choice is the owner's — `--name` with substitutions or `--rename` (the former
   format).
2. ~~The structure of the showcase: by days or by months?~~ Decided in M7: `--by day` (default),
   `--by month`, `--by event` — all three are available, none is imposed.
3. ~~Video: a dHash over the cover frame or a separate class?~~ Decided in M4: a dHash over the
   cover, videos in the common duplicate groups.
4. ~~The confident tag threshold~~ Moved into "Settings" (0.22 + a lead of 0.01 by default): the
   owner can pick it himself, looking at the cards.
5. ~~The word for M19~~ Decided by the owner (2026-11-23): **"Albums"**.
6. ~~Renaming an original~~ The owner withdrew the task (2026-11-23): the originals are not renamed,
   M21 is cancelled, §1 AGENTS.md stays as it was.
7. ~~The export: links or copies; flat or by days~~ Decided by the owner (2026-11-23): **copies of
   the files, the structure repeats the album tree**.
8. ~~Numbers on subalbum folders~~ Decided: **without numbers**, the order of subalbums on disk is
   alphabetical.
9. ~~The default name template~~ Decided: **`{n}_{orig}`**; the width of the number by the number of
   files.
10. ~~One shot twice in one album~~ Decided: **once** (in different albums — allowed).
11. ~~Downloading the weights without `curl`~~ Decided by the owner (2026-11-24): **the program
    downloads the data itself**. `ureq` + `rustls` inside the binary, `curl` removed altogether —
    ADR 0047, M24.2. The clean-install pass (M24.3) checks the download on a machine with nothing
    installed.

All decisions on M17–M20 are taken and closed; the M20 measurements are in § M20 and
`docs/ARCHITECTURE.md`.

## Known defects

- OCR: 288 of 435 candidates gave empty text — these are shots without captions (furniture, animals)
  where CLIP confidently put "document"/"screenshot", or photos without an EXIF camera. The empty
  string is stored, a repeated pass does not touch them.

- CLIP tags are approximate: 849 photos have the "not sure" tag — that is expected, not an indexing
  error.
- One photo of 1972 stayed without a preview, CLIP and faces (`P_20200724_154351.jpg` does not
  decode) — it is indexed, but does not take part in the passes; the error is visible in the counter
  (1), the face file is marked as "0 faces", so it is not scanned every time.
- The English models (`clip-vit-b32-en`, `siglip-base-224-en`) understand only English queries; the
  Russian tag labels remain, but the query "cake" is meaningless for them. The two multilingual
  models are 217.5 MiB (CLIP, the default) and 393.3 MiB (SigLIP 2, needs a 400 MiB limit); there is
  no compatible multilingual model under 100 MiB in the catalogue yet.
- Switching the model does not erase the old embeddings and tags: they are tied to `model` (and the
  calibration version to `source`), so the DB grows by ~4.4–6.9 MiB per model; the tags are shown only
  for the active model. Tags written before the M15.6 calibration of SigLIP are not shown until
  `embed --retag` — a state, not a mix.
- The owner needs to reindex the folder: the old DB does not know `duration_s` of videos (258 rows).
- Non-UTF-8 file names (Linux) are stored in the DB through `to_string_lossy` — see ADR 0014.
- `plan/M3-clusters.md` — a local report with archive paths, it does not get into git.
- CLIP tags on vertical/wide frames and renders: the "centre + the whole frame" ensemble removes
  "document" from the leaders, but "furniture" does not become first on `8.jpg` — the baseline of the
  general prompts is overstated even after the common templates of M15.5. The card honestly writes
  "not sure" (M15.3); a bigger model did not help either (M15.6: SigLIP 2 is worse on documents).
- After a schema update old DBs get an empty `sharpness` until a reindex; the duplicates panel warns
  about it.
- Faces: the threshold 0.45 is a compromise; relatives sometimes have a high cosine, so one group can
  contain two similar people. This is cured with the crossed-head button, not with an automatic
  threshold. The
  detector does not distinguish a face in a photo from a face on a screen/a statue. 21 faces of the
  corpus are smaller than 40 px — the embedding is weak, but such faces are not discarded if they
  passed the detection threshold of 0.5 and the minimum of 28 px.

## Checks

- `cargo test`: 155 tests, 151 passed, 4 require the model weights or the corpus (faces: the cosine
  components, NMS, similarity by 5 points, bilinear sampling,
  saving/splitting/naming and erasing faces on a sha256 change; paths to external programs:
  empty/an explicit path/a start error/the version flags;
  settings with paths survive a roundtrip; the schema of an old DB; decisions on duplicates; CLIP
  invalidation on a sha256 change;
  the sharpness advice; exact copies; the CSV plan; cosine; k-means; fitting a preview into a tile —
  portrait, panorama, square, zero size; the video duration; the ffprobe parsing with a 90/270
  rotation;
  the hidden tag disappears from the filter and is reset on a sha256 change; the settings survive a
  roundtrip;
  flipping months across the year boundary, the length of February, the first Monday of the calendar;
  drilling down the calendar year → month → week → day; skipping empty
  months while flipping and "Today" going to the nearest month with files;
  the comparison: different sizes are not hashed, an equal size is compared by sha256, only in A/B,
  a read error does not break the pass, a cancel does not write an incomplete manifest, escaping and
  parsing
  the manifest, a refusal on garbage, the roundtrip of the manifest and the check on the disk;
  the percentile keeps the top share and at least one shot, the tag distributions are sorted,
  the filter goes by its own tag, a small folder takes the raw threshold, the old `tag_show` migrates
  into a percentile; the card writes "not sure" with close weights and does not show the fourth tag
  without
  expanding, a confident tag is highlighted, the weight percentile counts the share of the weakest).
  Plus two `#[ignore]` tests: "the model on a real photo" and "CLIP and faces share one ONNX
  environment".
- A cancel and reading during a pass: `stats` and `search --text` during OCR — 11–15 ms (before the
  fix — 5 s and "database is locked"); the test "a cancel before the start does nothing";
  `OMP_THREAD_LIMIT=1` for tesseract. "Stop" buttons for indexing, CLIP, OCR and faces; "Resume
  (N)" — the remainder according to the plan.
- External programs: `photocat doctor` shows ffmpeg/ffprobe 9.0.2 and `/usr/bin/ffmpeg`
  (from PATH), tesseract 5.5.4, curl 8.23.0, the purpose and "without it" for each;
  `settings --ffmpeg /nonexistent/ffmpeg` refuses with code 2 and writes nothing,
  `settings --tesseract <path>` saves and doctor shows "set in the settings";
  `tesseract --list-langs` is parsed by a test.
- The showcase (`organize`): the depths `day`/`month`/`event`, the name template with all six
  substitutions, empty substitutions without `__`, the `-2` collisions, `--exclude-dup`, a refusal on
  an unknown substitution and on `--by foo` — 13 tests; on the corpus of 2230 files a dry run by days
  — 0.017 s and
  573 folders, by months — 76, by events — 576 (GPS in 7 shots); `--apply` — 2230 hardlinks
  in 0.065 s, the inode matches, 0 bytes; `--exclude-dup` on a copy of the DB with 135 marked —
  2095 included; the template with `{tag}` — 0.037 s, the tags are read only when it is there.
- The OCR pipeline: an FTS5 query and the excerpt highlighting, erasing
  the text on a sha256 change, the visible tags with weights, the selection of candidates by
  camera/tag, the parsing of
  `tesseract --list-langs`, the paths to the programs, `--all` without video);
  on the corpus: 435 candidates, `ocr --jobs 8` — 106.2 s, 434/435, a repeat — 0.0 s, `search --text`
  — 2–3 ms. `photocat doctor` sees tesseract 5.5.4 and the languages `rus, eng`.
- The album export (M20): 15 tests in `organize` (the tree, depth 3, the width of the number, the
  cleanup
  and the collisions of folder and file names, `{n}`/`{hash8}`, the trash and a long path, a copy is
  not a link,
  idempotency, `-2` on a taken name, a stale order without duplicates, an empty album,
  a missing file, a cancel, a refusal of an `--out` in the root) and a test of the GUI dialog. On the
  corpus: 500 files /
  2.4 GiB — a dry run 14 ms, `--apply` 2045 ms, a repeat 20 ms and "500 skipped"; 2230 files /
  21.2 GiB — 111 ms, a repeat 45 ms and "2230 skipped"; 5 copies — `sha256` matched, the inode
  differs.
- The layers: `check.sh` — 41 checks, 0 violations; `egui` only in `app.rs`; `organize` uses
  `derive::sha256_file` to compare the target; external processes
  are started only through `tools.rs`, `curl` — only in `embed.rs` and without sending data.
- The path from the settings is really used: a saved working link to ffmpeg → video indexing
  without errors; a link broken after saving → videos without a preview, `errors 1`, the rest of the
  pass
  continues; a restored link → `errors 0` again.
- Integrity (`verify`/`manifest`): on the corpus of 2230 files / 21.2 GiB `verify --jobs 8` of two
  reflink copies — 19.9 s, 2230/2230 matched; a copy with 1 changed, 1 appended, 1 deleted and
  1 extra file — 16.1 s, all four divergences found, code 1; `manifest` — 10.1 s, 2230
  rows, `sha256sum -c` reads the file; `verify --manifest` — 11.4 s, 2230/2230; on a changed copy
  — 8.9 s and "matched 2227, changed 2, missing in the folder 1, missing in the manifest 1". The
  codes 0/1/2 are checked.
- The CLI on the corpus: `embed`, `embed` again, `search` (cat/child/beach/cake/document),
  `clusters --k 30` — everything worked, 0 errors; `faces` — 1972/1972 shots in 630.2 s (1 error —
  the broken JPEG), 2498 faces,
  617 groups, 1 error (the known broken JPEG); `faces --list`, `--recluster`, `label`, `split` and
  `download --yes` are checked on a test DB: the name and the split survive a rebuild.
- Faces: the detection is checked by eye on 12 shots (the crops are aligned); the group 35/2990 of
  362 faces —
  the same child, the group 3070 of 252 faces — the same woman. `faces download --yes`
  on a clean folder — 182.4 MiB in 31.3 s, sha256 matched.
- GUI: `timeout 6 photocat gui` on the real DB (2498 faces) — the window is alive, the return code
  124, no crashes;
  "Settings" with the fields of the programs is checked by a headless build, the owner reviews the
  pixels.
  The owner has to look with his eyes at the calendar, "Settings", the download by consent and the
  "remove" button of a tag: the pixels are not covered by a headless check.
- Previews in the grid are no longer stretched into a square: the picture fits into a 150×150 tile
  keeping the proportions (`ui/image.rs::fit_rect`), the margins are filled with the background; the
  tooltip is limited to
  400 px on the long side and does not distort the frame either. Portrait shots from a phone no
  longer look squashed; panoramas are visible in full.

## M20 — exporting an album as copies on disk (2026-11-23)

The owner built a tree of albums (M19) and wants to get a real folder out of it. Done in
`crates/photocat-engine/src/organize/` (`plan_album`, `apply_export`), `crates/photocat-data/src/db/` (`album_subtree`,
`album_export_data`), `crates/photocat/src/main.rs` (`export`), `crates/photocat-ui/src/app.rs` (the "Export to disk…" dialog).
The DB schema did not change; no archive file is opened for writing.

- **CLI.** `photocat export --album N --out DIR [--name TEMPLATE] [--apply]`. Without `--apply` —
  only
  a plan tree, nothing on the disk, not even a folder. `--out` must exist and not lie inside
  `settings.roots`; otherwise code 2 and an explanation. Codes: 0 — a plan/success, 1 — there were
  copy errors.
- **The structure.** `--out/<album>/<subalbum>/…` one to one with the tree; the folders of subalbums
  without
  numbers (alphabetical on the disk, the tree order stays in the app); an empty album — an empty
  folder. The file names `{n}_{orig}`: the position number in its own album, 2 digits up to 99, 3 up
  to 999;
  `{date} {time} {camera} {tag} {orig} {ext} {hash8}` are available.
- **Copies only.** `std::fs::copy`, the inode differs, the contents match by `sha256`; there is no
  link mode in
  `export`. The name sanitizer is shared with the showcase; folder names additionally get
  `_` instead of forbidden symbols, an empty name → `album-<id>`, Windows device names — with `_`.
- **Collisions.** Equal names in an album are separated by the number; a name taken by other
  contents gets
  `-2` (not an overwrite); the same `sha256` — a skip; the same shot under an old number — "the order
  in the
  target is stale N". The cache "what was exported" lies in `<cache>/photocat/exports/`, not in
  `--out`; there are
  no service files in the target.
- **GUI.** The folder, the template, "Show the plan" with the tree and a summary, "Export N files" in
  the background,
  "Export: 173/500" and "Stop" in the top bar, the report and "Copy the report". An error (no
  folder,
  it is inside the archive, an unknown substitution) is visible before the start.
- **A limit, honestly:** reordering an album does not move the already exported files to new
  numbers — the app does not rename files in the target. It is cured by a manual re-export; the plan
  and the report
  say so directly.

**Measurements** (a copy of the real DB; the measurement target — `/tmp` and a separate folder in
the home directory):

| Corpus | Operation | Result |
|---|---|---|
| a tree of 3 levels, 500 files, 2.4 GiB | `export` (dry run) | 14 ms, 4 folders, 0 errors |
| the same 500 files | `export --apply` | 2045 ms, 500 copies, 2.4 GiB; the inode differs, `sha256` matched |
| the same target | a repeat of `--apply` | 20 ms, exported 0, skipped 500, files 500 |
| 2230 files, 21.2 GiB, one album | `export --apply` | 111 ms, 2230 copies, 0 errors (the FS gave `copy_file_range`) |
| the same target | a repeat of `--apply` | 45 ms, exported 0, skipped 2230 |

Checks: `cargo test` — 155 tests, 151 passed, 4 `#[ignore]` (16 new: the tree and the position
number,
the width of the number, the cleanup and the collisions of folder names, the file collisions, the
template with `{n}`/`{hash8}`,
the trash and a long path, a copy is not a link + idempotency, a taken name `-2`, a stale order
without duplicates, an empty album, a missing file, a cancel, a refusal of `--out` in the root, the
depth three, the dialog
in the GUI); `cargo clippy --all-targets` — clean; `check.sh` — 41 checks, 0 violations (for
`organize` `derive` is allowed, it needs `sha256_file`); `timeout 6 gui --db /tmp/pc-m20.db` —
code 124, no crashes. The owner reviews the pixels of the dialog and the gestures.

Tails: the export does not rename or delete in the target (deliberately, §1 AGENTS.md) — a stale
order is cured by a new export; the cache trusts the size and mtime of the file in the target (if the
contents were replaced keeping both, a repeat may skip the recount — the same price as in indexing);
NFD/NFC names on macOS are not normalized.

## M15.4 — a dictionary of tags and prompts in the DB (2026-11-23)

Labels and prompts stopped being code constants: the owner adds "Wardrobe", edits prompts,
disables extra tags and recomputes weights without running CLIP over the photos again. Done in
`crates/photocat-data/src/db/`
(schema 6, `tag_defs`, `TagDef`, select/write/replace, counters), `crates/photocat-ml/src/embed/`
(`DEFAULT_TAGS`, `ensure_tag_defs`, `Model::set_tag_defs`, JSON exchange), `crates/photocat-ui/src/app.rs`
(the editor in "Settings → Tags", the background button "Recompute tags"), `crates/photocat/src/main.rs`
(`photocat tags …`). `TAG_LABELS`/`PROMPTS_RU`/`PROMPTS_EN` are gone; `ocr.rs` and `organize.rs`
read the labels from `tags` and did not change.

- **The schema.** `tag_defs(model, tag_id, label, prompts, enabled, position, min_pct)`; `label`
  is unique inside a model, `prompts` — one line per template (since M15.5 — 2–3 templates,
  the tag weight is the best of them). `SCHEMA_VERSION` 5 → 6; an old DB catches up in place,
  `files`/`embeddings`/`tags`
  are not rewritten (checked on a copy of the real DB: 2230 files and 2229 vectors in place).
- **The default.** 14 common tags (`embed::DEFAULT_TAGS`), no "wardrobe"/"dresser"/"drawing";
  the seeding happens only if the model has nothing, edits are not overwritten by a repeated run
  (`settings.tag_defs_version`). "Restore the defaults" and `tags --reset` — an explicit rollback.
- **A recompute.** `embed --retag` / the button: one text tower over the stored `embeddings`,
  `replace_tags` for each file. 2229 files in 1.0–1.2 s; the photos are not decoded.
- **The filter.** The list of tags in the filter comes from the dictionary (the enabled ones in
  order) plus the old labels
  that are no longer in the dictionary. A tag's `min_pct` raises its percentile threshold above the
  common
  slider. A disabled tag is not counted and is not shown.
- **The exchange.** JSON without paths and photos: `tags --export FILE` / `--import FILE`, in the
  GUI — the fields and buttons;
  by default `<cache>/photocat/tags.json`. An import replaces the model's dictionary and asks for a
  recompute.

**Acceptance on a copy of the real DB** (`/tmp/photocat-m154.db`, 2230 files): `tags` seeded 14 tags;
`tags --add "Wardrobe" --prompt "a photo of a wardrobe" --prompt "a photo of a wardrobe with
shelves"`; `embed
--retag` — 2229/2229 in 1.0–1.2 s. "Wardrobe": the weights 0.187–0.292, top‑1 for 218 shots, at the
70th
percentile the threshold 0.2454 and 669 shots — as many as the other tags have. The edit survived
three separate runs; `--export` → `--reset` → `--import` returned 15 tags. Tests: the JSON roundtrip,
the seeding once without overwriting edits, the uniqueness of a label inside a model, the order and
the languages
of the prompts, the 5 → 6 migration. `cargo test` — 156 tests, 152 passed, 4 `#[ignore]`;
`clippy --all-targets` clean; `check.sh` — 41 checks, 0 violations; `timeout 6 gui --db
/tmp/photocat-m154.db` — code 124, no crashes.

**Left:** the prompts are still one per label — common templates (2–3 per label) and
the decision about "Drawing/scheme" — M15.5; a check on a second independent folder — M15.7 (done).
The owner reviews the pixels of the editor: a headless build does not show how it looks.

## M15.5 — common prompt templates (2026-11-23)

There was one prompt per label and it described the thing by enumeration ("a photo of furniture, a
wardrobe, a table,
a sofa"), which is why the general categories "document"/"screenshot" pulled foreign shots. Done
in `crates/photocat-ml/src/embed/`: each of the 14 default tags now has 2–3 common templates in two languages;
the tag weight is the **best** of the templates, not the average (the average blurs a guess if one
formulation worked). `DEFAULT_TAG_VERSION` = 2; so that the new set reaches an old DB, a
dictionary fingerprint (`settings.tag_defs_sig`) was added: the default is updated only when the
fingerprint matches,
the owner's edits and an import (version 0) are not touched. "Drawing/scheme" was not added to the
default —
it is a niche, not a common category; the owner adds it through the dictionary (M15.4).

**A "before/after" measurement on two independent folders** (the same CLIP ViT-B/32 multilingual,
the same embeddings, only the prompts changed):

| Folder | Confident | The same top-1 | "document" in top-3 | A false "document/screenshot" |
|---|---|---|---|---|
| the phone corpus, 2229 files | 1285 (57.6%) → 1242 (55.7%) | 1855 (83.2%) | 804 → 534 | on photos with a camera and no text 270/1655 (16.3%) → 225/1655 (13.6%); of 145 shots with recognized text 123 (84.8%) → 123 (84.8%) |
| "birthday", 110 files | 66 (60.0%) → 69 (62.7%) | 95 (86.4%) | 38 → 21 | "screenshot" in top-3 39 → 38 |

"Furniture" in top-3 grew 392 → 407, "interior" 849 → 905 — the common templates returned weight
to the object categories. `8.jpg`: document 0.274 / furniture 0.273 / interior 0.270 — "not sure"
(a lead of 0.001), that is, the card does not pass the first weight off as an answer. The average
over the templates lost to the maximum on all four metrics (confident 1175, false 245, documents
120/145) — that is why the maximum was chosen.

Checks: `cargo test` — 157 tests, 153 passed, 4 `#[ignore]` (a new test of the default update:
an untouched dictionary catches up with the version, an edit and an import — do not); `clippy`
clean; `check.sh` — 41/0;
`timeout 6 gui --db /tmp/m155-a-final.db` — code 124, no crashes. There is still no labelled sample
of ≥ 100
shots: the accuracy of top-1/top-3 on it — M15.7 (done); here the stability of top-1 was measured
and the behaviour on a weak label (there is recognized text / a photo with a camera and no text).

## M21 — language policy, Apache-2.0 license, UI language switch (2026-11-24)

The owner asked to take `LICENSE` and `NOTICE` from the sibling project, replace the name, keep the
Russian documentation as the second variant, continue the project in English (docs, commits) and let
the interface language be chosen in the settings. Communication with the owner stays Russian.

**License.** `LICENSE` is the Apache License 2.0 text (the copyright holder line is kept),
`NOTICE` names `photocat`; `Cargo.toml` declares `license = "Apache-2.0"`; `README.md` §License
points at both files. A new dependency must be Apache-2.0-compatible (AGENTS.md §1).

**Repository language.** `README.md` and `AGENTS.md` are English now; the Russian originals live next
to them as `README.ru.md` and `AGENTS.ru.md`, both linked from the English files. ADR 0040 records the
decision. The section "Continue in a new session" was removed from the README. The Russian
`docs/*.md` and `plan/*.md` stay in place until their English translation lands (`plan/I18N.md`,
M21.7–M21.9); this file switches to English from this entry on.

**Interface.** New L0 module `crates/photocat-core/src/i18n/`: `Lang` (`En` default, `Ru`), a Russian→English table and
`t(lang, "…")`. The language is `settings.lang` (`en`/`ru`), chosen in the new first tab of the
settings dialog "Interface" and saved immediately; `photocat settings --lang en|ru` does the same
from the CLI and `settings` prints it. The shell is translated: navigation, top bar, search mode,
progress rows, the archive-check banner and the whole settings dialog — 55 labels. Untranslated
screens fall back to Russian by design (`plan/I18N.md`).

**Checks.** `cargo test` — 182 passed, 6 `#[ignore]` (new: the English shell renders `All files`,
`Settings`, `LIBRARY`, `FILTER` headlessly; `settings.lang = ru` survives a reopen; the pair table
rejects empty, duplicate and non-Cyrillic keys); `cargo clippy --all-targets` clean;
`check.sh` — 44 checks, 0 violations (i18n registered as L0, allowed for `db`, `app`, `main`);
`timeout 6 ./target/release/photocat gui --db /tmp/photocat-m21.db` — exit code 124, no panic.

**Next.** `plan/I18N.md` lists the screens and documents in order; content panes (grid, card,
calendar, faces, trash, integrity, viewer) are M21.2–M21.5.

## M21.2 — the grid in English, language detected on the first launch (2026-11-24)

Owner's answers: choose the right default (English, detected from the system), no release exists so an
old DB may be re-indexed, history is not translated, CLI text follows the chosen language (M21.6), the
copyright holder stays, push.

**Language on the first launch.** `db::ensure_lang` looks at the locale — a set `LC_ALL` or
`LC_MESSAGES` decides on its own (`C`/`POSIX`/unknown → English), otherwise `LANGUAGE` and `LANG` —
stores the answer in `settings.lang`, and runs before the window opens (`app::run`) and before
`photocat settings` prints.
The owner's own choice in the dialog always wins because the row already exists.

**Grid (M21.2).** View title and counts (`4 files`, `Album “X”`, `3 groups · 1.2 GiB wasted`,
`5 people on 6 photos`), `Tiles`/`Sort`/`Flat`/`By months`, the sort menu labels with `now: …`,
month headers (`May 2024`, `No date`), the chips row (`path/date:`/`tag:`/`by relevance:`/`found 4 of
10`/`no filters`/`Select all (4)`/`Clear selection`/`2 selected · 40 B`), the empty state. Plural
forms live in `i18n::count` (Russian 1/2–4/5+, English 1/N); month names in `i18n::month_name`; sizes
in `db::human_in(lang, n)` (`КиБ`/`KiB`) while `db::human()` stays for CLI.

**Checks.** `cargo test` — 185 passed, 6 `#[ignore]` (new: locale parsing, plural counter, month
names; the grid tests now assert `May 2024`, `April 2024`, `No date`, `Select all (4)`, `2 selected ·
40 B`); `clippy --all-targets` clean; `check.sh` — 44 checks, 0 violations; `settings --lang en|ru`
and the first-launch detection checked on fresh DBs: `LANG=ru_RU.UTF-8` → `ru`; `LC_ALL=C` → `en`;
`LC_ALL=en_US.UTF-8 LANG=ru_RU.UTF-8` → `en`; `LANG=de_DE.UTF-8` and no locale at all → `en`.
`timeout 6 gui --db /tmp/m21g.db` — exit code 124, no panic.

**Next.** M21.3: file card and inspector (labels, date source, tags, OCR excerpt, decisions), then
M21.4 (duplicates, calendar, faces, trash, integrity) and M21.6 (CLI reports take `lang` in the
structs).

## M21.3 — the file card and the inspector in English (2026-11-24)

The owner asked for the next step of the interface translation: the right-panel inspector and the
file card are now fully translated, and the grid no longer has a Russian island beside it.

**What moved.** `details_panel` and `file_card` take `settings.lang` and pass it to `t()`. Translated:
the panel title `File details` and `Hide` with its hint; the empty state; the `▶ video` / `no preview`
placeholder; the `selected N · size` line; `Open full screen`, `To trash` and their hints; the status
messages after those actions; the metadata labels `Date`, `Camera`, `Size`; the date source
(`file name`, `file time`, `source not set`; `EXIF` stays a token); the `Albums` section with its
remove hint and status; `AI tags` with `tag: <name>`, `tag: not sure — the top weights are close`,
`all tags (N)`, `tag: not computed`, the `remove` button and the hidden-tag restore; `My tags` with
`none yet`, the input hint, `Add tag` and its statuses; `Text on the photo` with
`Recognize text`/`Recognize again`, the disabled-button note, `Show the full text` and hints.
Data stays as data: file names, paths, tag labels and OCR text are never translated; `GPS`/`SHA256`/
`EXIF` are tokens, not labels. `date_source(src, lang)` gained the language argument; `tag_row` does
the same for its `remove` button. Status strings are translated as a fixed part plus the dynamic
value, so the CLI screens that still speak Russian (M21.4) are untouched.

**Checks.** `cargo test` — 186 passed, 6 `#[ignore]` (new: `english_language_translates_the_file_card`
— a headless card frame with `File details`, `Date`, `Camera`, `Size`, `AI tags`, `My tags`, `Text on
the photo`, `Open full screen`, `To trash`, `tag: …`, `file name`, and no Russian card label left).
The three card tests that assert Russian now set `settings.lang = Ru` themselves, as the scope test
does. `cargo clippy --all-targets` clean; `check.sh` — 44 checks, 0 violations.

**Next.** M21.4: duplicates, calendar, faces, trash and integrity screens, their dialogs and statuses.

## M21.4a — the duplicates screen in English (2026-11-24)

The owner asked to continue the interface translation screen by screen: the duplicates view was the
next one after the file card. The panel of the view, the group cards and the labels painted on the
tiles no longer speak Russian under an English interface.

**What moved.** `dupes_controls` takes `settings.lang`: the header, the threshold line
(`Similarity threshold: 6 bits out of 64`), `Find groups` and its status
(`2 groups · 1.2 MiB wasted · 0.0 s`), the summary line, `Export the plan` / `Copy the list` with
their hints and their statuses, and the two explanatory paragraphs. The group card shows
`#1 — <reason> · 2 files · 1 KiB wasted` and `<decision|advice>: keep b.jpg — <advice>`. The tile
carries `spare`, `keep`, `no date`, `▶ video` and `no preview`: `Cells` got a `lang` field, so
`draw_cell` needs no extra argument and every view that draws tiles is covered at once. Sizes go
through `db::human_in(lang, n)`. Group reasons (`exact copies`, `similar`) and the advice text come
from the `dupes` module: they are data of the report and move with the CLI reports in M21.6.

**Checks.** `cargo test` — 187 passed, 6 `#[ignore]` (new:
`the_english_language_translates_the_duplicates_screen` — a headless duplicates frame with
`Duplicates & series`, `Find groups`, `Export the plan`, `Copy the list`, `#1 — … · 2 files`,
`Similarity threshold: 6 bits`, and no `Find groups`/`оставить`/`без даты` left in Russian);
`cargo clippy --all-targets` clean; `check.sh` — 44 checks, 0 violations.

**Next.** M21.4b: the calendar (scale tabs, month and weekday names in `i18n`, day headers,
navigation hints, the `no date` group).

## M21.4b — the calendar in English (2026-11-24)

The calendar was the second content screen: the scale tabs, the month grid and the day list spoke
Russian under an English interface, and month and weekday names lived in `app` as a Russian table.

**What moved.** The four scale tabs (`Year`, `Month`, `Week`, `Day`), `Today`, the
previous/next hints per scale, the month summary (`3 files this month, 1 KiB`), the empty-month and
empty-day notes, `Go to 2024-05`, the day headings and the `No date` collapsing group all go through
`t()`; sizes go through `db::human_in`. Month names now come from `i18n::month_name` instead of the
`MONTHS` table, and the new `i18n::weekday(lang, 0..6)` replaces the `WEEKDAYS` table for both the
weekday header row and the day/week titles — Monday first on both languages. Both old constants are
gone; a weekday index out of range gives Sunday instead of a panic. The `без даты` string stays in
the day map as a key only: keys are data, labels go through `t()`.

**Checks.** `cargo test` — 189 passed, 6 `#[ignore]` (new:
`the_english_language_translates_the_calendar` — a headless calendar frame with `Year`, `Month`,
`Week`, `Day`, `Today`, `May 2024`, `Mon`, `Sun`, `1 file this month`, and no `Год`/`Месяц`/`Пн`/
`Сегодня` left; plus `weekdays_in_both_languages` for the table); `cargo clippy --all-targets` clean;
`check.sh` — 44 checks, 0 violations.

**Next.** M21.4c: the faces screen (threshold, scan/recluster, the group list, face tiles with
`not him`/`pick`, the name and batch-assign fields).

## M21.4c — the faces screen in English (2026-11-24)

The faces view was the third screen. The panel, the group list and the face tiles now follow the
interface language.

**What moved.** The threshold line, the `face model not downloaded` note with `Face settings`, the
counters (`2 people on 1 photo, 1 group`, `no faces yet: 2 of 3 photos`), `Resume`/`Find faces` with
the remaining count, `Rebuild groups`, the group list (`All people · 2`, `no name · 1 photo`), the
selected-group block (`Person's name:`, `Save the name`, the pinning note), the batch fields
(`People picked: 0`, `name for the picked people`, `Name the picked people`, `Unpick`), the empty
states and the tile labels (`not him`, `pick`, `no frame`, `no date`). `draw_face_cell` gained a
`lang` argument — it is a free function and has no `Cells`-like struct; `draw_cell` already gets the
language from the `Cells` field added in M21.4a. The scan, cluster, label, split and batch-assign
statuses go through `t()`; the counters use `i18n::count`. Statuses printed from the module reports
(`faces::Stats::to_string()`) stay Russian until M21.6, when the reports themselves take `lang`.
A test helper `window_frame_at` was added: a taller headless frame, because the face-group list in
the left panel is otherwise clipped out of the drawn text and cannot be asserted on.

**Checks.** `cargo test` — 190 passed, 6 `#[ignore]` (new:
`the_english_language_translates_the_faces_screen` — a headless faces frame with `People`,
`Resume (2)`, `Rebuild groups`, `Groups`, `All people · 2`, `no name · 1 photo`, `Person's name:`,
`Save the name`, `Name the picked people`, `Unpick`, `not him`, `pick`, `no frame`, `no date`, and no
Russian face label left); `cargo clippy --all-targets` clean; `check.sh` — 44 checks, 0 violations.

**Next.** M21.4d: the trash (screen, confirm dialog, restore and empty statuses), then the
integrity screen. The left panel blocks (summary, model and tag filter, stats) and the settings
dialog panes are recorded as M21.4f: they still speak Russian and are visible on every screen.

## M21.4d — the trash in English (2026-11-24)

The app trash was the fourth screen: the note about the OS trash, the buttons, the marks on the
tiles and the confirmation dialog — the one place where a wrong word costs files.

**What moved.** The screen note, `The trash is empty.`, the count (`1 file · 1 B`), `Restore all`,
`Empty the trash (N)` with its hint, the tile marks `in trash` and `restore` (with the hint that the
file on disk was untouched), the statuses `restored from the trash: N`, `file restored from the
trash`, `file not restored`, `trash not emptied`, and the confirmation dialog: `Empty the trash?`,
`Moved to the OS trash: 1 file, 1 B.`, the irreversible note, `Move to the OS trash`, `Cancel`.
The Russian screen text had a doubled gap in the middle of the sentence (a broken literal) — it is a
single sentence again. Sizes go through `db::human_in`.

**Checks.** `cargo test` — 191 passed, 6 `#[ignore]` (new:
`the_english_language_translates_the_trash` — a headless trash frame with an open confirmation
dialog: `Restore all`, `Empty the trash (1)`, `in trash`, `restore`, `Empty the trash?`,
`Move to the OS trash`, `Cancel`, `1 file · `, and no Russian trash label left; the modal needs two
frames, as the viewer test does); `cargo clippy --all-targets` clean; `check.sh` — 44 checks,
0 violations.

**Next.** M21.4e: the integrity screen (three buttons, fields, verdict and report labels, statuses),
then M21.4f — the left panel blocks and the settings dialog panes, still Russian and visible on
every screen.

## M21.4e — the integrity screen in English (2026-11-24)

The last of the five content screens in `plan/I18N.md` M21.4. The screen that decides whether the
archive still matches the backup could not stay Russian while everything around it speaks English.

**What moved.** The title, the read-only note, the three fields (`Folder A (archive)`,
`Folder B (copy)`, `Manifest file`), `Show all paths`, the three buttons with their hints
(`Compare the copies`, `Write the manifest`, `Overwrite the manifest`, `Check against the manifest`),
the running note, the reminder row (`Remind me to check every N days`, `0 — do not remind`), the
last-pass line (`last pass: 2026-11-24 10:00 · matched`), the next-check line, the verdicts
(`the copies match`, `manifest written: 2 files (20 B) → …`, `the folder matches the manifest`, the
stopped and error forms with their counters), `Copy the report` / `Copy the last report` and every
plan error (`please give folder A (archive)`, `folder A and folder B are the same path; nothing to
compare`, `the manifest already exists: …`). `IntegrityJob::title`, `IntegrityOutcome::verdict` and
`IntegrityOutcome::status` now take `lang`; `integrity_plan` and `integrity_start` build their
messages on the same language. The report body is still the text `verify` prints for the CLI: it is
the CLI's output, and M21.6 gives those report functions a `lang` field — the test asserts both
(the labels are English, the report line is still Russian).

**Checks.** `cargo test` — 192 passed, 6 `#[ignore]` (new:
`the_english_language_translates_the_integrity_screen` — a headless integrity frame with a finished
verdict: `Integrity`, `Folder A (archive):`, `Folder B (copy):`, `Manifest file:`, `Show all paths`,
`Compare the copies`, `Write the manifest`, `Check against the manifest`, `Remind me to check every`,
`0 — do not remind`, `the copies match`, `Copy the report`, and no Russian label left; the four
integrity tests that assert Russian set `settings.lang = Ru` themselves, as the card tests do);
`cargo clippy --all-targets` clean; `check.sh` — 44 checks, 0 violations.

**Next.** M21.4f: the left panel blocks (`Сводка`, the model and tag filter, `все теги`) and the
settings dialog panes (model, indexing, tags, faces, storage, tools) — they are still Russian and
visible on every screen. After that M21.5 (viewer, player, folder picker, storage modal) and M21.6
(CLI reports).

## M21.4f — the left panel and the settings panes in English (2026-11-24)

The last M21.4 block: the two places that stay on screen whatever view is open. The left panel sits
next to every screen, and the settings dialog is one click from the top bar — leaving them Russian
while the screens around them speak English would have made the whole effort pointless.

**What moved.** The left panel: the model block (`AI model`, `Compute tags` with its hint, `with a
confident tag: 12`, the free-word-search note, the tag filter with `tag: …` / `mine: …` / `all tags`,
`Filter threshold`, the “no tag passes the threshold” note, `search: 3 files`), the text block
(`Text on the photo`, `with text: 146 of 435 photos`, `candidates: 146, left: 289`,
`Recognize documents (N)`, the tesseract-missing note and the long-pass hint) and the summary
(`Summary`, `Files:`, `Size:`, `No date:`, `No preview:`, `Videos without a cover:`).
The settings dialog: all six panes — model (state, `Check the model`, folder, download limit,
`Network consent` and the download/`Compute tags` buttons, the progress line), indexing
(`Indexing threads`, `Duplicate threshold`, `bits out of 64`), tags (both thresholds, the dictionary
editor with `Remove from the dictionary`, `Add to the dictionary`, `Recompute tags`, export/import and
`Restore the defaults`, plus every dictionary status), faces (threshold, consent, download/check,
progress), storage (`Index`, `DB`, `Cache`, `Models`, `People`, `Compute the used space`, the three
cleanup buttons and the “never writes into the archive” note) and external tools (the PATH note,
`empty — from PATH`, `without it: …`, `Check and save the programs` plus the tool states).
`tools::Tool::purpose`, `Tool::without` and `Tools::source` stay Russian in the module (they are also
`doctor` output) — the GUI wraps them in `t()`; M21.6 will give the CLI the same language. Sizes in
the touched panes go through `db::human_in`, so `KiB/MiB` follow the language. Labels with a number
inside the sentence (`files: 3/9`, `with text: N of M photos`, the dictionary export/import statuses)
are built per language, as M21.4c did; the tag labels, model titles, prompts and paths are data and
stay as they are.

**Checks.** `cargo test` — 194 passed, 6 `#[ignore]` (new:
`английский_язык_переводит_левую_панель` — a headless window frame: `AI model`, `model not
downloaded`, `Model settings`, `Text on the photo`, `candidates: 0, left: 0`, `Summary`, `Files:`,
`Size:`, `No date:`, `No preview:`, and no Russian label left — it needs two frames, because the
bottom summary panel takes its height from the previous frame; and
`английский_язык_переводит_разделы_настроек` — six headless pane frames: model, indexing, tags with
an empty dictionary, faces, storage and tools, including `dims`, `without it: …` and the translated
ffprobe description; the Russian list checks all panes at once); `cargo clippy --all-targets` clean;
`check.sh` — 44 checks, 0 violations; the release build and a 6 s `photocat gui` smoke test — no panic.

**Next.** M21.5: the full screen viewer and built-in player controls, the folder picker (`roots_modal`,
`picker_modal`) and the storage confirmation modal — the last Russian surfaces inside the window.
After that M21.6 gives the CLI reports a `lang` field.

## M21.5 — the full screen viewer, the player, the folder dialogs and the storage modal in English (2026-11-24)

The last Russian surfaces inside the window. After M21.4f the left panel and the settings spoke
English, but the full screen viewer, the player controls, the folder dialogs and the storage
confirmation still answered in Russian — the owner would have hit the half-translated state exactly
where the archive is looked at.

**What moved.** The viewer header (`Close`, the `1 of 3` counter through `i18n::position`, the
`no date` fallback). The playback row: the `previous file — ←` / `next file — →` hints, the play
button hints (`play the video — space` / `pause and resume — space`), `ffplay in its own window`,
`no device`, `Stop the video` with its hint. The slideshow row: `Slideshow` / `Stop the slideshow`
with the “walks the current list” hint, `interval:` and the `3 s` / `5 s` / `10 s` choices through
`i18n::seconds`. The zoom row: `zoom out`, `Fit`, `zoom in`, `zoom 100%`, `Text on the photo`,
`In the system viewer`. The frame itself: the poster overlay `video · press ▶ to play`, `the full
frame is loading…` and `loading the next frame…`; the OCR column with the “no text” note. Every
status the viewer can write: frame not decoded, file not found in the index, opening in the system
player, the built-in player falling back to `ffplay` and then to the system player, `ffplay: the
video is closed`, the video finished, the decoder lagging behind the sound.
The archive folders dialog (`Archive folders`, the note about indexing several folders, the empty
state, `Remove from the index` with its hint, `Add a folder…`, `Index all`, `Close`, the
removed/not-removed statuses), the folder picker (`Add a folder`, `Up`, `Add and index`, `Add
without indexing`, `Cancel`, `No subfolders.`, `cannot read …`, `folder added: …`) and the storage
confirmation (three titles, three texts, three buttons, `Cancel`, `index reset; index a folder now`,
`cache cleared: …`, `cleaning failed: …`) moved in one commit: the picker sits on top of the folders
dialog, and a translated picker over a Russian parent is a half-translated flow.

**Shape.** `viewer_modal`, `start_video_playback`, `poll_video`, `roots_modal`, `picker_modal` and
`storage_modal` read `self.settings.lang` once and pass it down; `draw_viewer_image` and
`paint_play_overlay` take `lang` as an argument, as `draw_face_cell` does since M21.4c. Two new
helpers keep numbers out of the sentence: `i18n::position(lang, i, n)` and `i18n::seconds(lang, n)`.
Dynamic fragments elsewhere are translated as parts (`format!("{}: {path}", t(lang, "folder added"))`).
File names, paths, dates, durations and the video frame stay as data.

**Checks.** `cargo test` — 198 passed, 6 `#[ignore]` (new:
`английский_язык_переводит_полный_экран` — a headless viewer frame for a photo and for a video:
`Close`, `Slideshow`, `Fit`, `interval:`, `3 s`, `Text on the photo`, `In the system viewer`,
`1 of 1`, `the full frame is loading…`, `press ▶ to play`, and no Russian label left;
`английский_язык_переводит_каталоги_и_выбор_папки` — two headless modal frames through the new
`modal_frame` helper: `Archive folders`, the empty state, `Add a folder…`, `Index all`, `Close`, then
`Add a folder`, `Up`, `Add and index`, `Add without indexing`, `Cancel`, `No subfolders.`;
`английский_язык_переводит_подтверждение_очистки` — all three storage confirmations with their
titles and buttons. The two viewer behaviour tests that assert the Russian `нажмите ▶` label now set
`settings.lang = Ru` themselves, as the integrity tests did; and a unit test for `i18n::position` /
`i18n::seconds`: `3 of 12` / `3 из 12`, `5 s` / `5 с`). `cargo clippy --all-targets` clean;
`check.sh` — 44 checks, 0 violations; release build and a 6 s `photocat gui` smoke test on a copy of
the real DB (30 MB, 2230 files, twice) — code 124, no panic.

**Next.** M21.6: the CLI reports get a `lang` field set from `settings.lang` so `index`, `stats`,
`dupes`, `organize`, `verify`, `embed`, `faces`, `ocr`, `doctor` and `settings` print English too —
no global language variable. Then M21.7 (`docs/`), M21.8 (`plan/`), M21.9 (`.pi/`) and M15.6/M15.7.

## M21.6 — the CLI reports in English (2026-11-24)

The last surface of M21: after the window spoke English, `index`, `stats`, `dupes`, `organize`,
`export`, `verify`, `manifest`, `embed`, `tags`, `faces`, `ocr`, `search`, `clusters`, `models`,
`settings`, `albums`, `doctor` and `--help` still answered in Russian. Now they print the language of
`settings.lang`, and the numbers stay numbers.

**How the language travels.** Report structs gained a `lang` field (`index::Stats`, `ocr::Stats`,
`faces::{Stats, ClusterStats, DownloadReport}`, `embed::{EmbedStats, RetagStats, DownloadReport}`,
`verify::{Report, CheckReport, ManifestStats}`, `organize::ExportReport`). The caller sets it before
printing: `main` from `language(&args)` (one `db::open` + `db::ensure_lang` per command), `app` from
`self.settings.lang` when a background pass returns. `Display` impls build the sentence with
`i18n::fill(lang, template, values)` — the translation owns the word order, the code only supplies
pre-formatted numbers. Sizes go through `db::human_in`, so `ГиБ`/`GiB` follow the language.

**Data versus words.** `dupes::Group` kept the reason and the advice as ready Russian strings, so a
group found before a language change would have stayed Russian. `Reason` (`Exact`/`Similar`) and
`Advice { same_content, parts: Vec<AdvicePart> }` now hold the facts, and `label(lang)` builds the
words at display time; the CSV plan and the screen use the same function. `--help` is one translated
block (`i18n::USAGE`), so the menu cannot drift between languages. `tools::Tool::purpose`/`without`
and `Tools::source` take `lang` — the GUI and `doctor` now call one function instead of the GUI
wrapping a Russian string in `t()`.

**Honest tail.** Runtime diagnostics from L1/L2 (`anyhow::bail!` inside `db`, `derive`, `embed`,
`faces`, `verify`, `organize`) still speak Russian: they are error text, not a report, and moving
them would mean threading `lang` through every fallible helper. Recorded in `plan/I18N.md`.

**Checks.** `cargo test` — 205 passed, 6 `#[ignore]` (was 198; new: `fill` substitutes values by
order and keeps `{}` when a value is missing; every translation keeps the same number of `{}` as the
original; a source scan proves every literal passed to `i18n::t`/`i18n::fill` in the reporting
modules exists in `PAIRS`; English `index`/`ocr`/`faces`/`embed`/`organize`/`tools` reports;
`dupes::Reason`/`Advice` on both languages; the three `verify` report bodies; the English `--help`
without a single Cyrillic letter). The four screens' English tests that already existed now assert
the English report body too, and the reminder test sets `settings.lang = Ru` because it checks the
Russian report file. `cargo clippy --all-targets` clean; `check.sh` — 52 checks, 0 violations
(`i18n` allowed for `tools` and the reporting L2 modules; the layer map in the script is the source
of truth).

**On the corpus** (copy of the real DB, 2230 files, release): `stats` prints 2230 files, 21.2 GiB,
258 videos, 3:19:46 — the same numbers in both languages, only the labels and units change;
`dupes --max-dist 6` — 103 groups, 238 files, 214.1 MiB, 0.023 s, the same groups as before the
change; `doctor`, `models list`, `tags --list`, `albums list`, `ocr --dry-run` (384 of 1970),
`faces --dry-run`, `organize` dry run (571 showcase folders), `export` dry run and
`verify`/`manifest` on temporary folders all print English with correct exit codes (1 on a
difference, as before). `timeout 6 ./target/release/photocat gui --db /tmp/m216.db` — exit code 124,
no panic.

**Next.** M21.7: translate `docs/ARCHITECTURE.md`, `docs/UI.md`, `docs/DECISIONS.md` and move the
Russian originals to `*.ru.md`. Then M21.8 (`plan/`) and M21.9 (`.pi/`), then M15.6/M15.7.

## M21.7a — the architecture document in English (2026-11-24)

`docs/ARCHITECTURE.md` now speaks English; the Russian original moved to `docs/ARCHITECTURE.ru.md`
with a link from both files (`README.md`/`README.ru.md` keep the same shape). The document is a
translation, not a rewrite: the layer table, the indexing flow, the SQL schema block, the video,
export, integrity, reminder, duplicate-index and model-catalogue sections, and all **89 measurement
rows** are the same, with dates and numbers untouched. Real paths and names stay as data
(`Фотографии с телефона`, `8.jpg`, `Дача 2024 → Май → Неделя 1`, the Russian search queries).

**Renamed headings.** «Замеры» → "Measurements", «Схема БД» → "DB schema", «Поток индексации» →
"Indexing flow", «Долгие проходы» → "Long passes", «Кросс-платформенность» → "Cross-platform".
`AGENTS.md` already cites § "Measurements", so the English heading is the one the constitution
expects. The Russian plan documents that point at these sections were retargeted to
`docs/ARCHITECTURE.ru.md` in the same change, so no link now leads to a heading that does not exist.
Units in the tables are `MB`/`MiB`/`GiB`, as in `README.md`; the one place where both spellings
matter (`stats` in two languages) keeps `ГиБ`/`GiB` as the observation.

**Checks.** Both files have 89 measurement rows and the same section count; no code was touched, so
`cargo test`/`clippy`/`check.sh` are unaffected by this commit.

**Next.** M21.7b: `docs/UI.md`.

## M21.7b — the interface document in English (2026-11-24)

`docs/UI.md` is now English; the Russian original is `docs/UI.ru.md`, and both files link to each
other. Everything that makes the document normative survived: the three rule blocks ("Rules that are
not up for debate", "Layout", "Interaction"), the "Findable in a second" table, the 27-row metrics
table, the screen table, the long state list, the keyboard table, the wording rules and the debt
list. The pointer to the normative sources (`.pi/skills/ui-design/references/*.md`) is unchanged.

**Labels quoting the UI.** The English variant quotes the labels the owner sees in English mode
(`Index`, `By months / Flat`, `LIBRARY`/`TOOLS`, `Keep`/`spare`, the integrity verdicts) and says at
the top of § Wording that the code keeps the Russian string as the translation key (`i18n::PAIRS`,
`plan/I18N.md`). Screen names are the view names (`Grid`, `Duplicates`, `Calendar`, `Faces`,
`Albums`, `Trash`, `Integrity`), so a section reads the same as the `View` enum.

**One stale item fixed in both variants.** The debt list claimed "there is no multi-selection of
tiles" — false since M18, which the same document describes. Item 9 now says what is actually
missing: decisions on duplicates are still made one tile at a time; the multi-selection works in the
grid, in albums and in the trash, and batch actions over duplicate groups are a separate task.

**Links.** Russian plan documents that cited `docs/UI.md` §Долг/§Взаимодействие were retargeted to
`docs/UI.ru.md`, so a Russian section name never points into the English file. Both UI files have the
same 67 table rows; no code was touched.

**Next.** M21.7c: `docs/DECISIONS.md`.

## M21.7c — the decisions log in English (2026-11-24)

`docs/DECISIONS.md` is now English; the Russian original is `docs/DECISIONS.ru.md`, both files link
to each other. All **40 ADRs** are there with the same ids, the same "forbids" lines, the same tables
(0001 frameworks, 0019 programs, 0031 player crates) and the same measurements (0027, 0030, 0034,
0035, 0036, 0038, 0039).

**Two things changed beyond translation.** 0009 ("Russian UI, English identifiers") carries a
"Superseded" note pointing at 0040: the window has been bilingual since M21, the identifiers stay
English and `db::human` is joined by `db::human_in(lang, n)` for the GUI — the note is in both
variants, because the old wording alone now contradicts `docs/UI.md`. Inside the Russian variant the
cross-references point at `docs/UI.ru.md` §Метрики and `docs/ARCHITECTURE.ru.md` §Замеры, so a Russian
section name never points into an English file; `AGENTS.ru.md` was retargeted the same way.

**Checks.** Both files have 40 `## NNNN.` headings, one `### ` subheading (0001), and the ADR ids
match one to one. `check.sh` greps `docs/DECISIONS.md` and `docs/ARCHITECTURE.md` for every Cargo
dependency; the English files keep every crate name (`rff-*`, `rusty_h264`, `cpal`, `ort`,
`turbojpeg`, `trash`), so the dependency check still finds its evidence. No code was touched.

**Next.** M21.8: `plan/STATUS.md`, `plan/BACKLOG.md` and the remaining `plan/*.md`; then M21.9
(`.pi/skills`, `.pi/prompts`), then M15.6/M15.7.

## M21.8a — the status log in English (2026-11-24)

`plan/STATUS.md` is English now; the Russian original is `plan/STATUS.ru.md`, both files link to each
other. All **43 sections** are there with the same dates, the same tables (the corpus measurements,
the player numbers, the tag percentiles, the M20 export) and the same numbers; the code references
(`crates/*/src/**/*.rs`, `settings.*`, `SCHEMA_VERSION`), the test names and the corpus path stay as data.

**What changed beyond translation.** Entries from M21 on were already written in English and are kept
verbatim in both variants (the Russian file says so in its header): the history above them was
translated by hand, entry by entry, in chronological order. References to the behaviour documents
were retargeted — `docs/UI.ru.md`/`docs/ARCHITECTURE.ru.md`/`docs/DECISIONS.ru.md` became
`docs/UI.md`/`docs/ARCHITECTURE.md`/`docs/DECISIONS.md`, because a Russian section name must not
point into an English file; `plan/STATUS.ru.md` keeps the Russian ones. Quotes («») became "…" and
the Russian labels that appear as evidence (the `сетка_группирует_по_месяцам_от_свежих` test, `КиБ`
against `KiB`, the LOOKING-FOR strings of a translated screen) stayed Russian: they are data.

**Not translated.** `plan/M3-clusters.md` — a local report with archive paths, it is in `.gitignore`
and is not documentation.

**Checks.** Both files have 43 `## ` sections and one `# `; the English file has 23 lines with
Cyrillic left and every one of them is a quoted string or a corpus path. `plan/I18N.md` moved the
M21.8 row from `todo` to done in three steps (`8a` STATUS, `8b` BACKLOG, `8c` the remaining
`plan/*.md`). No code was touched: `cargo test`, `clippy` and `check.sh` are unaffected.

**Next.** M21.8b: `plan/BACKLOG.md`.

## M21.8b — the backlog in English (2026-11-24)

`plan/BACKLOG.md` is English now; the Russian original is `plan/BACKLOG.ru.md`, both files link to
each other. All **26 task blocks** are there with the same ids, the same acceptance criteria and the
same measurements (indexing 64.9–69.3 s, 103 duplicate groups, 2498 faces in 630 s, the M20 export
2045 ms for 500 files, `dupes` 0.023 s after M21.6); the paths, the crate names, the CLI commands and
the corpus folder stay as data. The M21 block was already English and is kept verbatim in both
variants; references to the behaviour documents were retargeted from `docs/*.ru.md` to `docs/*.md`.
Two criteria said "the texts in Russian" (M9, M17) — they now say "the texts in English", because the
window has been bilingual since M21; the criteria themselves are unchanged.

**Checks.** Both files have 26 `## ` blocks and one `# `. `plan/I18N.md` moved M21.8b to done. No
code was touched.

**Next.** M21.8c: `plan/SESSION.md`, `plan/M15-tags.md`, `plan/M16-interface.md`,
`plan/M19-albums.md`.

## M21.8c — the plan documents in English (2026-11-24)

The remaining plan documents are English now, each with its Russian original next to it and a link
from both sides: `plan/SESSION.md` + `.ru.md` (the M13–M14c log), `plan/M15-tags.md` + `.ru.md`
(the tag diagnosis, the five done steps and the three left), `plan/M16-interface.md` + `.ru.md`
(the analysis that led to ADR 0033) and `plan/M19-albums.md` + `.ru.md` (the album schema and the
collision table of the export). All 7 `#`/`##`/`###` headings, all the tables (the `8.jpg` weights,
the collision table, the M19/M20 measurements) and every number are kept; the example album names
in the CLI snippets are English (`Dacha 2024`), while the corpus folder stays as it is on disk.

**Not translated.** `plan/M3-clusters.md` — a local report with archive paths; it is in `.gitignore`
and is data, not documentation.

**Cross-references.** Inside the Russian variants every reference to a plan document that has a
pair now points at the `*.ru.md` file — in `AGENTS.ru.md`, `docs/*.ru.md`, `README.ru.md` and the
Russian plan files themselves — so a Russian reader never lands in an English document. The English
files point at the English one, and `plan/M3-clusters.md` keeps its single name in both.

**Checks.** The heading trees of every pair match (`SESSION` 7/7, `M15-tags` 17/17,
`M16-interface` 8/8, `M19-albums` 15/15); the English files keep only the link line and the corpus
path in Cyrillic. `plan/I18N.md` closes the M21.8 row and the "Repository" bullet lists all the plan
pairs. No code was touched.

**Next.** M21.9: `.pi/skills/*` and `.pi/prompts/*`.

## M21.9 — the repository skills in English (2026-11-24)

The last Russian layer of the repository is English now. Eight documents: the four
`.pi/skills/*/SKILL.md` (`add-view`, `corpus-bench`, `enforce-architecture`, `ui-design`) and the
four normative references of `ui-design` (`verstka`, `vzaimodeystvie`, `nayti-za-sekundu`, `revu`).
Each has a Russian original next to it as `*.ru.md`, both files link to each other; the Russian
variants point at `docs/*.ru.md`, `plan/STATUS.ru.md`, `AGENTS.ru.md` and the Russian
`references/*.ru.md`, the English ones at the English documents. All headings, tables, numbers and
code references are kept (indexing 84.7 s, 103 duplicate groups / 238 files / 214.1 MiB, 2229
embeddings in 77.3 s, 435 OCR candidates, the 12 review checks, the 4 px grid and the 150+26 tile).

**The prompt and the scripts.** `.pi/prompts/next-task.md` was already English, so it has no pair;
only its line about an untranslated document now says "If `plan/I18N.md` marks a document as still
Russian, the Russian original is the source of truth." The two scripts — `check.sh` and `bench.sh` —
are code, not documentation: their comments and runtime messages (`ok`, `ERROR`, `WARNING`,
`RESULT: boundaries are in order (52 checks)`, `indexing time`, `clustering time`) are English now,
while the checks and thresholds are unchanged. `bash -n` passes on both; `check.sh` — 52/0.

**Made true by the translation (both variants).** The placement map says seven views, not "four";
the navigation rule lists `All files`, `Albums`, `Calendar`, `Faces`, `Duplicates`, `Integrity`,
`Trash`; the review's honest list dropped "multi-selection does not exist" (M18 added it) and keeps
the remaining five items; the interaction rules and the review rubric name the two real confirmations — "Empty the trash"
(the OS trash) and cleaning the cache/index — instead of "there are no confirmations". The
references still describe the interface of their last revision; the current behavior document is
`docs/UI.md`.

**Checks.** Heading trees match in every pair (`verstka` 9/9, `vzaimodeystvie` 12/12,
`nayti-za-sekundu` 9/9, `revu` 7/7; `ui-design` 8/8, `add-view` 7/7, `corpus-bench` 7/7,
`enforce-architecture` 12/12). The English markdown keeps Cyrillic only in the link line and in the
corpus path. No code was touched: `cargo test`, `clippy` and `check.sh` are unaffected.
`plan/I18N.md` closes the last row and records the skill pairs.

**Next.** M21 is done. The queue returns to M15.6 (a multilingual model and calibration) and M15.7
(a check on two folders).

## M15.6 — a multilingual model and the calibration of the tag weight (2026-11-24) ✅

M12 left the tail: "SigLIP understands only English and has a low cosine scale — a confident tag of
0.22 almost never fires". The task was a fourth model (SigLIP 2 multilingual) plus calibration of the
thresholds. Done in `crates/photocat-ml/src/embed/` (catalogue entry, `pad_left`, `score_calib`, `score_version`,
`tag_source`); `derive.rs`, `db.rs`, `app.rs` and the schema did not change, the originals were not
touched.

**What appeared.**

- **The fourth model.** `siglip2-base-224-multi`: SigLIP 2 base patch16-224
  (`onnx-community/siglip2-base-patch16-224-ONNX`, Apache-2.0), 768 features, 393.3 MiB (vision 90.2,
  text 270.3, tokenizer 32.8 — the text tower carries a 256k-token Gemma vocabulary), three files with
  pinned URLs and sha256, read through the existing `TextKind::Pooler`. The ONNX graph was checked
  first: `pixel_values → pooler_output` 768, `input_ids → pooler_output` 768, no attention mask.
- **The padding rule is data.** The SigLIP 2 tokenizer pads to 64 on the right with `<pad>` itself,
  and the pooler reads the last token — so every text collapsed into one vector (cosine "a dog"/"a
  cat" 0.976) and the tags stopped differing at all: 0 confident tags, "документ" on a photo of cats.
  `pad_left` strips that tail and pads on the left so the EOS stays last; with it the same four test
  frames (lake, car, desk, portrait) are matched correctly 4/4, whereas the right-padded variant gets
  0/4.
- **Calibration.** The threshold must mean the same thing on every model, so the stored tag weight is
  mapped by the model's own affine map `cos * scale + shift` into the CLIP scale; the coefficients
  put the median best tag (0.263) and the median lead (0.0118) of CLIP where they are: SigLIP 2
  `(1.42, 0.14)`, SigLIP 1 `(0.55, 0.23)`, CLIP identity. The percentile filter is untouched by it
  (a monotone map), and `tags.source` carries `@v2` for a calibrated model, so rows of an older
  calibration are never mixed in; `embed --retag` rewrites them in 2–4 s without reading a photo.
- **The old tail is fixed.** `siglip-base-224-en` had 0 % confident tags at 0.22; after the
  calibration it has 55.6 % — the same as CLIP — at the price of a lower document recall (53.5 %).
- **SigLIP 2 is opt-in.** The default model stays `clip-vit-b32-multilingual`: SigLIP 2 does not fit
  the 250 MiB limit (the owner raises it to 400), it is 2.7× slower per file, and it is worse on the
  document category. `models download` refuses it at 250 MiB naming both numbers; nothing is
  downloaded without a click.

**Measurements** (`/tmp` DB, release, the phone corpus 2229 files + "день рожденья" 111, 23.3 GiB;
the full table — `docs/ARCHITECTURE.md` § Measurements):

| Model | `embed` | best tag, median | lead, median | confident | documents with text caught | false "document" without text |
|---|---|---|---|---|---|---|
| CLIP ViT-B/32 multilingual | 147 s (0.063 s/file) | 0.263 | 0.0118 | 55.6 % | 85.9 % | 3.3 % |
| SigLIP 2 base 224 multilingual | 398.8 s (0.170 s/file) | 0.263 | 0.0118 | 55.3 % | 69.0 % | 9.7 % |
| SigLIP base 224 English | 404.5 s (0.173 s/file) | 0.262 | 0.0119 | 55.6 % | 53.5 % | 1.0 % |

The picture repeats in each folder separately (CLIP 55.4 % / 61.3 % confident, SigLIP 2 54.8 % /
64.0 %), so the calibration is a property of the model, not of a folder. Ground truth for the document
category is the OCR text (373 candidates, 142 with text, 68 218 characters, 83.1 s). Where both models
are confident (815 files) their labels agree in 629 cases (77.2 %). The vectors of four models cost
18.4 MiB and the DB 62.8 MB.

**Not done, deliberately.** A comparison with CLIP ViT-L/14 (over 500 MiB, over any sane limit); the
fp16 SigLIP 2 text tower (538.7 MiB) to separate int8 damage from the model itself — that question was
later closed by measurement (§ M15.6 tail below: int8 costs no quality). (The labelled check these
numbers were waiting for was done in M15.7 below.)

**Checks.** `cargo test` — 207 passed, 6 `#[ignore]` (new: the catalogue of four models with unique
ids/folders, sha256, licence and identity-only-for-CLIP calibration; the calibration puts both SigLIP
medians onto CLIP's; `tags.source` carries `@v2`; the padding test keeps the EOS last and reproduces
the right padding for CLIP); `cargo clippy --all-targets` — clean; `check.sh` — 52 checks, 0
violations; `embed --retag` on the bench DB reproduces the measured numbers; `models list` shows four
models with sizes, licences and the limit.

## M15.7 — a blind labelled check of the tags on two folders (2026-11-24) ✅

The tag work of M15.1–M15.6 was argued with proxies: the share of confident tags, the leading label
on `8.jpg`, the agreement of two models, OCR text as ground truth for documents. All of them can
rise while the tags get worse. This task replaced the proxies with a sample a human labelled, scored
by code, on two independent folders fixed before the labelling.

**What appeared.** A new L2 module `crates/photocat-ml/src/eval.rs` and the `photocat eval` command, no DB change, no
new dependency, no touching the archive:

```
photocat eval --folder DIR --out OUT [--sample 120]   # sample, labels.csv, guesses.csv, sheets
photocat eval --labels OUT/labels.csv                 # the numbers
```

- **The sample is reproducible and blind.** The folder's files (preview + tags, not in the trash)
  are sorted by `sha256` and every k-th is taken — content, not names or dates. `labels.csv` holds
  only `n,path,label`; the model's top-3 go to a separate `guesses.csv`, so nothing in the tile
  being labelled shows the prediction.
- **Contact sheets** (`sheet-NN.png`, 16 tiles of 320 px, the number burned in with a 3×5 bitmap
  font — no font dependency) are built from the previews already in the cache; re-running the export
  keeps the labels already filled in.
- **The labels** are dictionary ids (`furniture`, `children`, …), `other` (no dictionary label is
  the subject — an adult portrait, a household detail), `skip` (cannot judge), or two ids joined by
  `|` when both are equally fair for a boundary shot. Unknown ids stop the scoring with the list of
  valid ones.
- **The report** counts top-1/top-3 over the shots a dictionary label fits, the coverage itself, the
  accuracy of a *confident* tag (the same `tag_show` + `tag_margin` rule the card uses for
  "not sure"), the "confidently wrong on `other`" count, a per-tag table, and the furniture recall at
  the 100 %/70 % percentile filter.

**The numbers** (CLIP ViT-B/32 multilingual, the default; 120 shots per folder, 21.2 GiB + 49 MiB,
`/tmp` DBs, release, 2026-11-24). Folder A — `Фотографии с телефона` (2230 files, 1969 with tags);
folder B — `фото с Wats app от Лизы` (289 files):

| | A | B |
|---|---|---|
| labelled / `other` / skipped | 82 / 38 / 0 | 86 / 34 / 0 |
| dictionary covers | 68.3 % | 71.7 % (a second label allowed on 22 shots) |
| top-1 | 70 (85.4 %) | 71 (82.6 %) |
| top-3 | 80 (97.6 %) | 84 (97.7 %) |
| confident tag right | 55 of 69 (79.7 %) | 49 of 62 (79.0 %) |
| confidently wrong on `other` | 14 of 38 (36.8 %) | 13 of 34 (38.2 %) |
| furniture at 70 % / 100 % | 13 of 13 / 0 of 13 | — (no furniture in the sample) |
| `embed --refresh` | 126.1 s for 2231 files (56.5 ms/file) | 16.7 s for 289 (57.8 ms/file) |
| indexing | 84.7 s (the corpus-bench baseline of M4) | 1.8 s for 289 files |
| DB after CLIP | 30 MB (with OCR and faces) | 2.3 MB |

Renders and screenshots are in both samples: 3 documents + 1 screenshot on A, 2 documents + 3
screenshots on B, plus the watermarked furniture renders that make up most of A's furniture and
interior shots. The furniture percentile row at 100 % is a sanity check and reads 0 of 13 by
construction — the threshold is the single strongest shot of the whole index (0.306); at 70 %
(0.235) the filter shows 676 shots of 2229 and keeps all 13 labelled furniture shots.

**The honest costs.** A third of both samples is `other`: 14 common labels cannot name an adult
portrait or a household detail. On a third of those the model is not unsure but **confidently
wrong** — the card highlights a wrong label, which is exactly what the "not sure" rule (M15.3) was
meant to limit; the rule fires when the lead is small, not when the model is confidently off. The
per-tag table shows where the weight sits: "children" 29 of 32 on A and 42 of 45 on B, "animals" 19
of 19 on A, while "furniture" is 8 of 13 top-1 (12 of 13 top-3) — the renders are still the weak
spot from §3.

**Not done, deliberately.** The labels are one reviewer's reading of 320 px previews, so the owner's
re-read is the next honest step; the precision of the furniture filter needs a labelled top-N of the
tag (a sample chosen by the model's own weights is not random) and was not attempted.

**Checks.** `cargo test` — 216 passed, 6 `#[ignore]` (new: the sample stride is even and repeatable,
a path with a comma and a quote survives the CSV roundtrip, label parsing of `other`/`skip`/`a|b`,
the metrics of a synthetic set including the confident-wrong count and the per-tag table, an unknown
label stops with the list of valid ones, the percentile recall on a known distribution, the digit
printer stays inside the sheet); `cargo clippy --all-targets` — clean; `check.sh` — 52 checks, 0
violations; the same labels re-scored after `embed --refresh` reproduce the table.

**Next.** `plan/SESSION.md` — the queue: the owner's re-read of the labels; the fp16 tail of M15.6 is
closed (see below) and SigLIP 2 stays opt-in.

## M15.6 tail — the fp16 towers against int8 (2026-11-24) ✅

M15.6 left an honest doubt: SigLIP 2 caught 69.0 % of the shots with recognized text where CLIP caught
85.9 %, and `onnx-community` ships fp16 towers next to the int8 ones — part of the loss could have been
the 8-bit quantisation of the text tower. The question was answered by measurement, not by an opinion,
and the answer is no.

**How.** A bench copy of the model folder (`/tmp`, symlinks) and a temporary edit of the catalogue's
file list for the length of each run; no catalogue entry was added and no default changed. The same
2231 files, the same tag dictionary, the same `tag_show` 0.22 / `tag_margin` 0.01 rule, the same
calibration protocol as M15.6 (raw cosines inverted with the coefficients in force, medians mapped to
CLIP's 0.263 / 0.0118):

| towers (vision + text) | model | confident tags | documents with text caught | false “document” without text | `embed --refresh` |
|---|---|---|---|---|---|
| int8 + int8 (the catalogue entry) | 393.3 MiB | 55.2 % (1231) | 69.0 % (100/145) | 10.0 % (183/1828) | 510.0 s |
| int8 + fp16 text | 661.6 MiB | 55.8 % (1246) | 64.8 % (94/145) | 12.7 % (232/1828) | — (`--retag` 8.3 s) |
| fp16 + fp16 | 748.9 MiB | 55.4 % (1235) | 49.0 % (71/145) | 3.6 % (65/1828) | 528.7 s |

**The answer.** int8 costs no tag quality. The confident share is the same on all three variants; the
fp16 text tower alone is *worse* on documents (64.8 % against 69.0 %) and raises false “document”
labels (12.7 % against 10.0 %); the fully fp16 model keeps the share but trades document recall for
precision (49.0 % caught, 3.6 % false) — it is less document-biased, not better at finding documents.
The document weakness belongs to SigLIP 2 itself, not to the 8-bit files, so the M15.6 conclusion
stands: the default stays the multilingual CLIP and SigLIP 2 stays an opt-in entry.

The three calibrations come out as one would expect from a working map — `(1.4434, 0.1381)` for int8,
`(1.1803, 0.1528)` for int8 vision + fp16 text, `(0.7827, 0.1902)` for fp16 — and each puts the medians
on CLIP's; the catalogue's `(1.42, 0.14)` for int8 reproduces 55.2 % / 69.0 % / 10.0 % — M15.6 had
54.8 % confident on this folder, 69.0 % of the documents caught and 9.7 % false on the combined set.
The price of fp16 would
have been 1.9× the weights on disk and in RAM (748.9 against 393.3 MiB) and a slower model load for
no gain; a process-level `search` (model load + the sha256 of every weight file included) takes
2.8–5.1 s on every variant, the text encoding itself is milliseconds.

**What was tried and not kept.** ORT on CPU does run the fp16 graphs; the only code needed was a
15-line reader of an `f16` output tensor (`ort` feature `half` + `half::f16`). Since no variant won,
the reader, the dependency and the temporary catalogue data were reverted — the source tree is
unchanged by this task. The weights (Apache-2.0) were fetched by hand, outside the app and outside the
repository, into `/tmp`: `vision_model_fp16.onnx` 186 039 516 B, sha256
`a1959f7bd3993a607e48839f6d01e25b876fe76afda301b028b78eef68aabd95`; `text_model_fp16.onnx`
564 862 230 B, sha256 `711da56ada0a4aa11c7dd3320df741081a3cae4f0ae1b5e5c6d5b294738d0eb0`; both from
`onnx-community/siglip2-base-patch16-224-ONNX`. They are not in the catalogue, so `models list` still
shows four entries and nothing new is downloaded by the app.

**Checks.** The bench DB reproduces every number above (`/tmp/m156/bench.db`, a copy of the M15.7 DB);
`cargo test` — 216 passed, 6 `#[ignore]`; `cargo clippy --all-targets` — clean; `check.sh` — 52 checks,
0 violations, run after the revert. ADR 0043.

## M13d — panning the zoomed frame in the full screen (2026-11-24) ✅

The last item of the viewer debt: above 100 % the frame was centred and cropped, so a face in a
group photo or a line of a document could not be looked at. Now the frame moves under the cursor.

**What appeared.** `Viewer::pan` keeps the shift in screen points; `draw_viewer_image` takes it and
the frame size, applies the drag delta of the left button and clamps the result with the new
`clamp_pan`: the frame never leaves the area, and a side that is fitted stays centred even when the
other one is zoomed. The cursor is a hand (`Grab`, `Grabbing` while dragging); at 100 % there is
nothing to drag, so the hand does not appear. A new file (`viewer_step`) and "Fit" reset the shift,
so another snapshot does not open cropped. The hint "перетаскивание — сдвиг кадра" /
"drag to move the frame" is drawn next to the zoom percentage only above 100 % and goes through
`i18n::t`; a video frame keeps its click (start/pause) and is not panned. `draw_viewer_image` now
takes the area as one `Vec2` (seven arguments), so the clippy `too_many_arguments` warning stays
away.

**Checks.** `cargo test` — 219 passed, 6 `#[ignore]` (new: the clamp on a fitted, a doubled and a
one-axis-zoomed frame; a file change resets the shift; the hint appears only above 100 %);
`cargo clippy --all-targets` — clean; `check.sh` — 52 checks, 0 violations;
`timeout 6 ./target/release/photocat gui --db /tmp/photocat-m13d.db` — code 124, the window lived
to the timeout, no crash and no output in the log. `docs/UI.md` lost debt item 5 (the rest are
renumbered, the reference in the `ui-design` skill follows), and the metric row, the screen row and
the pointer table describe the drag.

**Not done, deliberately.** No wheel zoom, no double-click "fit ↔ 100 %", no panning of the video
frame: the video is fitted by design, and no gesture is promised that the code does not do.

## M22.3 — the left panel: the years and the tag chips (2026-11-25) ✅

`plan/M22-ui-spec.md` §5 question 9 decided the panel budget: the year list and the tag chips come in,
the folder tree and the storage quota do not. This change adds both and measures the budget.

**What appeared.** The years open the scrolling part of the panel, right under the pinned filter
block: a 20 px cell in two columns of three rows, mono 11 on the left and the count of files in mono
10 at the right edge, the picked year on the accent fill and in the accent text, and "All years" as
the first cell only while a year is picked — a way back, not a permanent row, and six cells are still
three rows, so the block never changes height. A single column of five years (130 px) pushed the
model block out of the default 840 px window, which is why the list is two columns wide. A click
writes the year into the date filter (the `query` field the filter block shows, so the owner sees
what happened) and drops a semantic search and the text snippets, because a year is a date and not
words; a second click on the picked year clears it. The block is drawn on the grid and the calendar
only: the duplicates, faces, trash and integrity screens have a context of their own and the date
filter does not drive them — drawing it there took room from the duplicates screen and pushed "Copy
the list" out of the panel, which an existing test caught. Counts come from `taken_at`, five rows at
most, and a year with zero files does not exist. The rows of the pinned "Summary" went from 26 to
16 px (`stat_row` is a pair of labels, while `horizontal` assumes an interactive row): four rows cost
48 px less, and that is the room the years took.
The tag menu of the model block became chips: the word with the count of snapshots after a middle
dot, 4 px apart, wrapping, idle `field` with `text_med`, picked — accent fill, accent 1 px border and
accent text. The width follows the text and never the state, so a click moves no chip
(`tag_chip`); the percent slider sits right under the row and the model block still warns "no tag
passes the threshold". Two new strings, "YEARS" and "All years", went through `i18n::PAIRS`.

**Measured** (a headless frame of the whole window, 1240×840, 2026-11-25): the scrolling part starts
at 560 px, the year block ends at 680 px and the pinned "Summary" starts at 692 px — every year is
seen without a scroll and stands 12 px above the summary; a picked year adds "All years" without
moving either.

**Found while looking at the result.** A tile caption wrapped a long file name onto a second line
inside a 22 px band, so the first line was painted over the preview: `draw_cell` laid the name out
with `layout`, which wraps, and clipped only the sides. `caption_name` now lays the name out as one
row with an ellipsis at the edge of the date (the rule `docs/UI.md` already stated), and
`a_long_caption_name_is_cut_to_one_line` holds one row and the width of the place for three names.
The owner's archive has such names by the dozen, so it was visible on the very first screen.

**Checks.** `cargo test` — 244 passed, 7 `#[ignore]` (new: `a_year_click_narrows_the_date_filter` —
counts, the five-row cap, the year written into the filter, the semantic search dropped, the way
back; `the_years_block_draws_the_newest_five_with_counts` — the rows and their counts are drawn, an
empty year and "All years" are not, "All years" appears once a year is picked;
`the_left_panel_fits_the_years_above_the_summary` — the place of every word in a frame at 840 px;
`the_tag_chips_do_not_jump_when_a_tag_is_picked` — two chip frames hold the same words in the same
places and the row keeps its size). and `a_long_caption_name_is_cut_to_one_line` — a caption name stays on
one row and inside its place). `cargo clippy --all-targets` — clean; `check.sh` — 55 checks, 0
violations; `cargo test --test source_language` — 3 passed. `docs/UI.md` § Layout, § Interaction, §
Metrics and § Screens carry the new rows.

**Not done, deliberately.** No folder tree and no storage quota in the panel (question 9), no
per-folder years, no year list on the screens whose context is not time.

## M22.2b — scrolling with a trackpad and the wheel (2026-11-24) ✅

The owner's remark after the main screen: on a trackpad the grid was heavy to scroll, and the wheel
was slow. Both were true and both had the same cause — nobody had ever set the profile: egui's default
wheel line is 40 px (50 notches to cross a month on a 2000-row grid), and on Linux and Windows winit
reports `MouseWheelSource::Unknown`, so a precision trackpad got no inertia at all and every swipe
died the moment the fingers lifted.

**What appeared.** One profile, in two places. `apply_theme` sets `line_scroll_speed = 280 px` — a
third of the 840 px default window per wheel notch — raises the scroll-to animation to 2400 pts/s over
0.10–0.30 s and puts `kinetic.decay_time` at 0.35 s, so the same numbers drive egui's own coasting on
macOS. `Scroll` (`crates/photocat-ui/src/app.rs`) does the trackpad half that egui cannot: it estimates the gesture
velocity from point deltas (smoothed over 50 ms), and once no gesture event has arrived for 80 ms it
keeps adding `v · dt` to `smooth_scroll_delta` with exponential decay until the remaining path is
under 6 px. A new touch, the opposite direction or a wheel notch drops the coast in the same frame, so
a direction change never jumps. Idle frames request nothing (`pump` returns `false`). The model
deltas on Wayland (physical pixels ÷ pixels-per-point) are one-to-one with the fingers, so only the
coast is added on top. A source-scan test forbids `wheel_scroll_multiplier` and per-view
`scroll_source`, so the grid, the left panel, the card and the dialogs move the same way.

**Measured** (a copy of the real DB, 2232 files, release, 2026-11-24). Trackpad flick of 1200 px/s
(6 frames × 20 px): the coast carries the grid 274 px in 81 frames (≈1.35 s) and stops on its own; a
wheel notch is 280 px (a third of the window), so a full-height screen is three notches. 160 headless
frames of continuous scrolling over the grid (80 wheel notches, then an 80-frame gesture with the
coast), 1240×840: p50 6.4–6.7 ms (149–157 fps), p95 6.6–6.9 ms (145–152 fps), p99 6.7–7.4 ms over
six runs — the 16.7 ms budget of 60 fps is never touched, and the preview decode (8 textures per
frame) is included. The full table row is in `docs/ARCHITECTURE.md` § Measurements.

**Checks.** `cargo test` — 233 passed, 7 `#[ignore]` (new: the wheel notch is a third of the window
and the profile is the same in both themes; a flick coasts 200–340 px and stops; a new gesture and a
wheel notch cancel the coast without a jump; Ctrl/Cmd + gesture is a zoom and never coasts; nothing is
requested in idle; no `ScrollArea` sets its own multiplier; an end-to-end frame test proves the grid
itself moves — with the injection removed it fails, and with the default 40 px notch it fails too, so
both halves are really checked; the `#[ignore]` `grid_scroll_measurement` (then `замер_прокрутки_сетки`) reproduces the frame numbers
from `PHOTOCAT_BENCH_DB`).
`cargo clippy --all-targets` clean; `check.sh` — 52 checks, 0 violations; `timeout 6
./target/release/photocat gui --db /tmp/m222b.db` — code 124, no panic. `docs/UI.md` § Interaction
carries the numbers.

**Not done, deliberately.** No smooth zoom with the wheel, no page-key scrolling, no per-region
speed: the profile is one for the window, as `docs/UI.md` requires.

## M22.2a — the list view scales with the size slider (2026-11-24) ✅

The owner's remark after the main screen: the slider must not disappear in the list view. Hiding it
made the panel header jump on every switch, and a list of 1976 rows has as much to scale as a grid.

**What changed.** The "Tiles" slider, its label and the three view buttons are now drawn in **every**
cell view — one block of constant height, so the right-hand group of the header never shifts; only
the tooltip follows the view (`tile_hint`: tile width / row height / list row size, three sentences
in `i18n::PAIRS`). `draw_list` takes its metrics from the same `settings.tile_size` and a single
clamp 100–260 px: the row is `24 + 0.16 × value` high (40 px at 100, 65.6 px at 260), the thumbnail
`row − 8` high in 4:3 (42.7×32 → 76.8×57.6), the name 12 → 14 px and the mono date · size 10 → 12 px
(`list_row_height`, `list_name_px`, `list_meta_px`). The two text lines are centred as one block, the
kind/duration rides the name's top line and the keep/restore button is centred, so nothing is clipped
at either end of the slider.

**Numbers (headless frames, release, 2026-11-24).** Two rows of `draw_list`: 90 px at 100 and
141 px at 260 — the 6 px frame cursor is constant, the difference is exactly 2 × 25.6. The header
frame draws "Плитки 200" in the tile, rows and list views. No corpus pass: the change touches layout
only, no decoding, no DB column and no file operation.

**Checks.** `cargo test` — 225 passed, 6 `#[ignore]` (new: the list scales with the slider, its
headless frame measures the row height, and the slider is visible in all three views); `cargo clippy --all-targets` — clean; `check.sh` — 52 checks, 0
violations; `timeout 6 ./target/release/photocat gui` — the window lived to the timeout, no panic.
`docs/UI.md` § Layout and § Metrics carry the new list row and the always-present slider.

**Not done, deliberately.** The slider's minimum and maximum stay 100–260 px (a larger thumbnail is a
separate decision on the corpus), the columns of the list are unchanged, and the trackpad/wheel
smoothing is M22.2b.

## M22.1/M22.2 — two themes and the main screen after the mock-up (2026-11-24) ✅

The owner brought a mock-up set made outside the repository: seven HTML screens, a dark and a light
design system, and the rule "for screens without a layout, build by the same rules". The digest is
`plan/M22-ui-spec.md`; the decision is ADR 0044.

**What appeared.** `ui/theme.rs::Theme` with two palettes (`DARK` — cool graphite `#0c0e12`/`#1a1c20`, amber
`#f59e0b`; `LIGHT` — slate `#f8fafc`/`#ffffff`, amber `#d97706`), `settings.theme` (`dark | light |
system`, key/value, `SCHEMA_VERSION` unchanged), `apply_theme` filling `egui::Visuals` from the tokens
and setting the mock-up's radii (4/6/8 px), the type scale 10/11/12/13/14/18 and the mono/caps
helpers; "Settings →
Interface" has "Interface theme". The main screen follows `photocat_1`: a 32 px top strip (brand,
search mode, query, Find/Reset, the archive state, Folders/Details/Settings) and a 28 px bottom strip
(the last fact, the counters and the selection in monospace); the folder field and "Index / Refresh"
move into the left panel above the navigation; navigation rows have a 2 px accent edge and the card
tone when active; the content panel is the canvas tone and its title is 18 px; a tile is an 8 px rounded card
with a 1 px frame and a 22 px caption band (the file name in mono 10 clipped against the date, the
date in `text_dim`); selection is a 2 px accent line plus a square check flag; video keeps the
`▶ M:SS` strip. Red (`danger`) appears only on "To trash".

**Checks.** `cargo test` — 222 passed, 6 `#[ignore]` (new: the palette switches, the radii are 4/6/8, the theme
survives a settings roundtrip, the proportion rows pack four 4:3 frames into 700 px at the target
height and keep a lonely panorama at it, an EXIF-rotated JPEG is stored and previewed in the displayed
orientation, the 7 → 8 migration keeps rows and clears only image previews); `cargo clippy --all-targets` — clean; `check.sh` — 52
checks, 0 violations; `timeout 8 ./target/debug/photocat gui` — the window lived to the timeout, no
panic and no output. No file operation, no network call and no schema change: `theme` is a settings
row like `lang`.

**Owner's review on the same day.** The mock-up's tile is back as the **main cell view**
(`settings.cell_style = tiles`): one width from the "Tiles" slider, the columns share the width, a 4:3
frame and a 22 px caption band, and the snapshot is *fitted inside whole* — no crop, no stretch. The
proportion rows became a **second view** (`rows`: the row height from the slider, the row fills the
width, the tile width follows the frame, no margins) and a **third, `list`**, was added: a 44 px row
with a 58×40 thumbnail, the name, the date and the size. All three share one entry point
(`draw_files`) and the same click/selection rules. The grid gap grew to the mock-up's **10 px**
(`gap-2.5`), month groups are separated by 24 px.

Previews now follow the **EXIF orientation** (ADR 0045): `analyze_image` decodes through
`load_oriented`, so a phone portrait is upright and `files.width/height` are the displayed dimensions;
the cached preview is overwritten when its own dimensions do not match the expected ones. On the
corpus this showed on `IMG_20240822_124033.jpg` (orientation 6): now 1792×3904 in the DB and a 147×320
preview (it was 3904×1792 and a sideways 320×147 before). Re-indexing 1972 images / 3.8 GiB took
252 s in the dev profile (release is about four times faster); 258 videos were skipped, one broken JPEG
(`P_20200724_154351.jpg`) is still reported as before. `SCHEMA_VERSION` 7 → 8 clears `files.thumb`
for images once, so an old DB cures itself on the next `index`; videos, tags and albums are untouched.

The radii came back: the rendered mock-up screens round their
controls, navigation rows and cards, so `apply_theme` now sets 4 / 6 / 8 px by role (the design-system
prose claimed 0 px; the screen wins, as with the palette), and the preview corners are cut to the card
radius. The answers to the disputed questions are recorded in `plan/M22-ui-spec.md` §5: amber stays,
no bundled fonts (the built-in families, the binary must not grow), previews keep the fit, favourites
become a later task, albums keep the nested tree, the selection stays in the chips row.

**Not done, deliberately.** Screens other than the main one keep the old visual details until their
task (M22.5–M22.11); bundled fonts, cropped 4:3 previews, a floating selection bar, favourites,
ratings, share/delete and the mock-up's non-existent EXIF, GPU, tray and update functions are refused
(§5 of the spec, with the recommendation to the owner).

## M23.6 — the corpus pass after the English conversion (2026-11-24) ✅

The point of the pass is not a pretty table: the conversion touched every module, so the archive has
to be walked again and every number compared with the baseline of 2026-11-22. A release build, a
`/tmp` DB, the real 2230 files from `Фотографии с телефона`, the archive read only.

**Numbers (all in `docs/ARCHITECTURE.md` § Measurements).** `index --jobs 16` 67.7 s, 1 error (the
known broken JPEG), DB 1.4 MB, 2229 previews 28.1 MiB; a repeated index 0.029 s. `stats` 2230 files,
21.2 GiB, 258 videos, 3:19:46, 1 without a dHash, 0 without a date. `dupes --max-dist 6` 0.023–0.026 s,
101 groups / 234 files / 210.3 MiB. `organize` dry runs 0.021–0.023 s, 573 / 76 / 576 folders. `embed`
CLIP multilingual 160.6 s (an unrelated build held the machine at load 9–14; the same operation took
126.1 s the day before), vectors 4.4 MiB, 31 206 tags; `search` 10–11 ms, `clusters` 0.9 s. `ocr` 357
candidates, 70.3 s, 356/357, 66 584 characters in 138 files; `search --text` 1 ms. DB with CLIP and OCR
16.0 MB. GUI: `timeout 6` opens on the new DB and lives to the timeout. Both languages print the same
numbers in the same order — only the labels and the units differ (`КиБ`/`KiB`).

**Finding 1 — the duplicates are 101, not 103.** The cause is not the translation but M22.2 (ADR 0045):
the dHash is now computed on the EXIF-oriented frame, and two pairs of portrait shots of one field
taken 4 s apart fall out at `max-dist 6` — their oriented 9×8 gradient grid samples near-flat bands and
the pairs drift by 14 and 7 bits instead of 5 and 3 on the sideways frame. Proven by index: the code
from before M22.2 (`51d6d78`) on a fresh index gives exactly 103 / 238 / 214.1 MiB with the same 2230
files. Nothing else moved. This is a recall loss for portrait bursts and is now in AGENTS § 8, the
baseline of the `corpus-bench` skill and the measurements table; fixing the 9×8 grid for portrait
frames is not part of M23.6.

**Finding 2 — a real regression, fixed.** `ocr --dry-run` proposed 203 candidates instead of 357: the
content branch of `wants_text` (a confident `document`/`screenshot` tag) never fired. M23.3 made the
default tag labels English, so the old hard-coded check `Some("документ" | "скриншот")` had to become
a dictionary lookup — and that lookup asked for `settings.model_id`, which stays empty until the owner
picks a model, so it returned nothing on every default DB. `db::text_tag_labels` now reads the labels
of the `document` and `screenshot` ids from every dictionary (`enabled` only), so a renamed tag in a
second model still counts and the OCR module needs neither the model nor its catalogue. The cost is
unchanged: the pass reads the labels, not the photos.

**Checks.** `cargo test` — 238 passed, 7 ignored (new: `text_tag_labels_come_from_every_dictionary` and
`a_confident_document_tag_counts_without_a_saved_model_choice`, the second fails on the old code);
`cargo test --test source_language` — 3 passed; `cargo clippy --all-targets` — clean; `check.sh` — 55
checks, 0 violations; `rust-analyzer diagnostics` — 0 errors; the OCR tests now carry the English
default labels as data. No file of the archive was touched: the index wrote to the cache and the DB.

**Not done, deliberately.** The dHash grid on portrait frames (a candidate for a later task, the
numbers are in the measurements table); the OCR text of the 154 newly proposed shots was computed here
but not yet reviewed by the owner — the card shows it as soon as the pass runs on his DB; the `--all`
path, the faces pass and the model downloads were not re-measured because M23 did not touch them.

## M24.1 — the model download is the binary's business (2026-11-24) ✅

The repository still carried `scripts/fetch-model.sh`, the manual fallback that curled four CLIP files
into `<cache>/photocat/models/clip-vit-b32/`. It was the last piece of the model path that was not the
application: bash, `sha256sum`, `du`, a Unix-only path — a cross-platform application has to be one
binary, and the same four files with the same sha256 already arrive through `models download` and the
"Download model" button, mirror (hf-mirror) and retry included.

**What changed.** The script is deleted. The two messages that pointed at it name the two real ways
instead: `embed::check_model_in` prints the folder and `photocat models download --id ID`, and the
`curl` row of the external-programs table says "the weights have to be copied into the models folder
by hand — a download needs curl" (both languages, `PAIRS` updated in the same commit). `README.md`
and `.ru.md` install the model with the command instead of the script; `AGENTS.md` § 4 and 5, ADR 0013
(network), ADR 0014 (cross-platform boundary) and the external-programs table in `docs/DECISIONS.md`
say the same thing; `plan/I18N.md` records that the script is gone.

**Why it is not a loss.** The script did nothing the binary cannot: same URLs, same pinned sha256,
same two towers. What the script *could* do and the binary cannot is work on a machine without `curl`
— but that machine also could not run the script, which called `curl` itself. So the honest fallback
is unchanged: copy the four files into `<models_dir>/<id>/` by hand. Whether to drop `curl` as well,
with an in-process HTTPS client, is the owner's open question (STATUS § Open questions, #11).

**Checks.** `cargo build --release` and `cargo test` — 238 passed, 7 ignored; `check.sh` — 55 checks, 0
violations (it fails on a `crates/` file that deletes files, and on a missing licence note — neither
applies); `rust-analyzer diagnostics` — 0 errors; a grep for `fetch-model` in the repository finds only
the dated M23.5 records, which stay as written.

**The clean-start smoke (the first step of M24.2).** An empty cache (`XDG_CACHE_HOME=$(mktemp -d)`, no
DB, no models, no settings) opens the window: `<cache>/photocat/photocat.db` appears (176 KiB with the
seeded 14-tag dictionary) together with `thumbs/`, `stats` says 0 files, `models list` says "not
downloaded" for all four, `ocr --dry-run` finds 0 of 0 candidates, no pass starts by itself. The smoke
found one defect: the GUI read the default English and stored nothing, while the CLI detected the
locale, so a fresh install would show two languages at once and never remember the first-launch guess.
`app::first_lang` now calls `db::ensure_lang` before the window opens, so `lang=ru` comes from the
locale and is written once, and the owner's later choice still wins — the numbers of the run are in
`docs/ARCHITECTURE.md` § Measurements.

**Not done, deliberately.** The rest of the clean-install pass — M24.3: a folder indexed with no model
at all, the consent download of 217.5 MiB, and the run with `ffmpeg`/`tesseract` cleared out.

## M24.2 — the binary downloads the weights itself (2026-11-24) ✅

The owner's answer to the open question of M24.1: "the program must be able to download data itself".
`curl` is gone — not called, not configured, not listed — and the downloader is now `ureq` 3.5 with
`rustls` and the bundled WebPKI roots, inside `crates/photocat-ml/src/embed/` (ADR 0047). One GET of a catalogue file
into the models folder: no second client, no request body, no header carrying anything about the
owner. The mirror (hf-mirror) and the three attempts stay, the sha256 check stays, the consent tick
stays.

**What was removed.** `Tool::Curl`, `settings.tool_curl`, the `--curl` flag of `settings`, the field
in "Settings → External programs", the `doctor` line and the "without it" hint; the "the weights have
to be copied by hand — a download needs curl" message; the `curl` row of the ADR 0019 table. The GUI
now draws one line per `tools::ALL`, and the array of states became `Vec` so removing a tool cannot
index out of bounds again (a test caught exactly that).

**How it behaves.** `http_get` streams the body to the file in 64 KiB chunks (a 400 MiB SigLIP 2 must
not sit in memory), prints a line every 16 MiB ("Model: text.onnx — 48.0 MiB of 61.5 MiB"), refuses a
body that ended earlier than `Content-Length` promised, retries three times with a short pause, and
falls back to the mirror. Timeouts: 20 s to connect, 30 minutes for the whole transfer.

**Measured (a temp DB, a temp models folder, real network).** `models download --id clip-vit-b32-en
--yes` — 148.6 MiB in 22.7 s, three files, sha256 matched (the check would have failed otherwise);
the same download through `curl` on 2026-11-22 was 18.8 s, so the difference is the network, not the
client. The binary grew 85.1 → 87.6 MB (`rustls` + `ring` + roots). `check.sh` §4 was rewritten for
the new rule and finds no violation; a second HTTP client, `ureq` outside `crates/photocat-ml/src/embed/` or a
`.post()` in the downloader is an error.

**Checks.** `cargo test` — 239 passed, 7 ignored; `cargo clippy --all-targets` clean;
`rust-analyzer diagnostics` 0 errors; `check.sh` 55 checks, 0 violations.

**Not done, deliberately.** Byte-level progress in the GUI progress bar (the row shows the message and
a tick per file); a "Stop" for a download in flight (the request cannot be cancelled mid-body yet —
the same limitation as before); the clean-install pass itself — M24.3.

## M22.0 — the mock-up set lives in the repository (2026-11-24) ✅

The owner moved his design set from `~/Documents/stitch_photocat_desktop_ui_specification` into
`docs/references/mockups/`: seven HTML screens (`photocat_1`, `_2`, `_12`, `_3`, `_4`, `_5`, `_6`),
four `screen.png` screenshots and two design-system files (`functional_precision_desktop`,
`functional_precision_light`), 2.7 MB in all. Until now the layout source sat on one machine and the
documents named it by an absolute home path — a path that means nothing on another machine and that
AGENTS §1 forbids in code and UI.

**What is in the folder.** A `README.md` (and `.ru.md`) that states the one thing a future session must
not get wrong: this is a **reference, not a build step** — nothing here is compiled, loaded, bundled
or shipped, and no webview enters the application (AGENTS §1). It also maps each folder to the screen
it shows and to the task that took it, and repeats `plan/M22-ui-spec.md` §5: a function the mock-up
shows and the spec refuses (autostart, GPU settings, backups, ratings, sharing, cloud sync) is not to
be built because "it is in the picture".

**What was fixed with it.** The absolute path is gone from `plan/M22-ui-spec.md`/`.ru.md` (both now
point at `docs/references/mockups/`), `plan/BACKLOG.md` M22 no longer says "outside the repository",
ADR 0044 says where the set went, and the `STATE` line names the folder. The mock-ups themselves are
committed as exported: they are the owner's design and are not edited to match the code — the
difference is recorded in the spec, not smoothed out of the picture.

**Checks.** `check.sh` — 55 checks, 0 violations (the HTML lives in `docs/`, no `crates/` module sees it);
`cargo test` unchanged at 239 passed; the folder is documentation, so nothing in the binary or the
schema moved.

## M22.4 — the month heading pinned while scrolling (2026-11-25) ✅

The owner's remark after M22.3 and the debt item 7 of `docs/UI.md`: in the grouped grid the month is
named only at the start of its group, so after a screen of scrolling there is no telling which month
the snapshots belong to. M22.4 pins that heading; it also closes the former M13e, which was folded
into it.

**How.** The grid loop records where every group heading landed (`MonthHead`: the top in window
coordinates, the height with its spacing, the key, the counts). After the single `ScrollArea` returns
its viewport, `draw_sticky_month` takes the last heading above the top edge, fills a band on the
canvas tone over the tiles — opaque, so nothing shows through the words — and draws the same row
through `month_labels`/`month_row`, shared with the group heading so the two cannot drift apart. The
row lives in a child UI that does not advance the grid's cursor, and it slides up by the overlap when
the next group's heading arrives (`y = min(top, next_top − height)`); before the group's own heading
has gone above the edge nothing is pinned. No nested `ScrollArea`; "Flat" and a semantic search have
no groups, so nothing is pinned there either.

**Checks.** Two headless tests. `the_month_heading_stays_pinned_while_its_group_is_on_screen` runs the
whole window at 1240×840 over two months of 25 snapshots with the wheel turned over the grid: after
one notch the top caption has moved yet exactly one "May 2024" is drawn at the y it had before the
scroll, and after four more notches "April 2024" stands there while "May 2024" is gone (with the pin
disabled the test fails, as it should).
`the_next_month_heading_pushes_the_pinned_one_out` draws the row alone with synthetic headings: on the
top edge when the next heading is far below, and exactly 6 px higher when it overlaps by 6 px.
`cargo test` 246 passed (244 + 2), `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors.

**Measured** (`docs/ARCHITECTURE.md` § Measurements). On the real DB (2232 files, release) the group
heading "октябрь 2026" is drawn at y 132 on the first screen and at y 132 after a wheel notch — pinned
at the top edge of the grid area; the owner's settings keep "Flat", so the bench switches to "By
months" itself. The 160-frame scrolling measurement of M22.2b repeated on the same DB: p50 6.9–7.0 ms
(142–148 fps), p95 8.9–9.6 ms, p99 11.2–13.7 ms, against p50 6.77 ms / p95 9.75 ms / p99 12.24 ms on
the stashed code before the change — one rect and one text row per frame are below the noise.

**Documents.** `docs/UI.md` § Layout and § Metrics describe the pinned row, debt item 7 is closed and
the list renumbered (the duplicated entry 8 became 7); `docs/UI.ru.md` and the honest list of the
`ui-design` skill (`revu.md`/`.ru.md`) follow; `plan/M22-ui-spec.md` §2.5, §3 and §6 M22.4 carry the
result and the numbers. No new interface strings, so `plan/I18N.md` does not change.

## M22.5 — the calendar after `photocat_2`/`photocat_12` (2026-11-25) ✅

The calendar was the last screen still painted in the pre-M22 way: `faint_bg_color` cells, `from_gray`
numbers, a 2 px blue selection stroke and a `gamma_multiply(0.25)` fill — colours that the token
palette replaced everywhere else in M22.1–M22.4. M22.5 brings the year, month, week and day layers to
the mock-ups' rules and builds the day list the month layer was missing.

**How.** `cal_cell` is the one way to paint a calendar cell: the card tone and a 1 px line while the
cell holds files, the `panel` tone while it is empty (the month stays a grid — the gaps of the archive
are seen, not searched for), the `accent_soft` fill and a 1 px accent frame while it is picked; it
returns the palette, so the number, the counter and the bar inside are drawn in the same tones.
`cal_bar` draws the volume share of the busiest month of the year or the busiest day of the month. The
**year layer** gets the mock-up's line — a caps "12 MONTHS OF 2024" with the facts of the year in mono
10 — and 4×3 cards of 92 px with a 6 px gap: the mono number and the month's name, the counter at the
right edge, a 16:10 cover of the month's first snapshot fitted whole, the volume bar and the size. The
**month layer** gets the caps weekday row and cells of 96 px: the day number in mono 11, the counter as
a badge (accent on `accent_soft`), up to three thumbnails and the bar, and the picked day is framed in
1 px of accent. The **day list** under the upper layers is the shared `draw_list` with
`Cells::time_only`: a row reads "18:27 · 1.6 MiB" instead of repeating the same date on every line
(`caption_date` also does it in a tile caption on the "Day" layer), under a heading "Wed, 01.05.2024"
at 14 px with the facts in mono (`day_heading`, `day_title`). An empty month now leads to the nearest
month with files — `nearest_file_month` had been dead code since M21.4b and points the button
"Go to April 2024" — and the arrows still skip empty months. The view's facts name the layer (a year, a
month, a week or a day) instead of always the same month.

**Checks.** Four headless tests. `the_year_layer_draws_twelve_months_with_counts_and_sizes` (the caps
line, the facts of the year, all twelve month names, ten empty zeros, the sizes of the months with
files); `the_picked_month_and_day_are_framed_in_the_accent` (a stroke scan of the frame: exactly one
1 px accent rect in the content area with a month picked and exactly one with a day picked, none with
nothing picked — that is how the old blue stroke would have failed); `the_day_strip_shows_the_time_name_and_size`
("09:10 · 2.0 KiB", "14:23 · 3.0 KiB", the names, the day heading, and no repeated "2024-05-01 09:10");
`an_empty_month_offers_the_nearest_month_with_files` (backwards first, then forwards). `cargo test`
250 passed (246 + 4), `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer
diagnostics .` 0 errors.

**Measured** (`docs/ARCHITECTURE.md` § Measurements, the real DB of 2232 files, release, headless
frames at 1240×840): the year layer p50 5.56 ms (180 fps), p95 and p99 5.65; the month layer p50
5.85–5.90 ms (169–171 fps), p95 6.26–7.39 ms — twelve covers, 31 day cells and the preview budget stay
inside the 16.7 ms of 60 fps. The whole year layer fits a 1240×840 window (December's card at y 442); a
month grid of five weeks is 510 px tall, so its day list sits below the fold and is reached by the same
scroll as the grid.

**Looked at.** Both layers were opened in the window on the owner's screen for a few seconds and
screenshotted: the 4×3 cards with the accent frame on the picked month, the caps weekday row, the
counter badges, the thumbnails and volume bars, and the day list under the month grid. The first look
found the empty cells invisible on the dark canvas, which is why an empty cell now keeps the panel
tone.

**Documents.** `docs/UI.md` § Metrics (the calendar cell and the new "Calendar day list" row), §
Screens, § States, and the stale paragraph claiming that colours come from `ui.visuals()` with a blue
`rgb(90,170,255)` accent — a defect left from M22.1, now the tokens only. `plan/M22-ui-spec.md` §3 and
§6 M22.5 carry the result and the numbers, `plan/BACKLOG.md` counts M22.5 as done,
`docs/references/mockups/README.md` marks `photocat_12` as built, and `plan/I18N.md` gets the new
labels. Still open, outside this task: `highlight_job` (the OCR match in the card and the search
snippet) still paints the old blue — it belongs to M22.9's pass over the screens without a mock-up
(closed there: the match takes the theme's accent).

## M22.6 — the albums' cards inside the tree (2026-11-25) ✅

The albums screen was the last one of the M22 set with the old look: the open album lost its name into
the heading of the grid and repeated it in the tree, the sub-albums were 96 px folder plates painted
from `ui.visuals()` with a `selected_fill` band and no preview at all. M22.6 gives the screen the
mock-up's card (spec §6 M22.6) and keeps the tree — the owner's answer to spec §5 q. 7.

**How.** The view heading stays "Albums" with the count of albums; the open album carries its own card
header — `album_header` draws the name at 14 px strong and "N files · M sub-albums · size" in mono 11
next to it, with " · N in the trash" when the app trash is not empty — and the action row follows it
unchanged ("+ Sub-album", "Rename", "Move to…", "Up / Down", "Delete the album"). "+ New album" is the
view's main action and carries the accent (`primary_button`, the mock-up's `+`). A sub-album is a card
(`draw_album_cell`, `album_card_size`): the width from the "Tiles" slider, a 16:10 `canvas` cover with
the sub-album's first snapshot fitted whole (`paint_thumb` with the shared texture cache and the decode
budget — no second loader), a folder mark when it has no snapshot, the name at 13 px cut with an
ellipsis and clipped to the card, "N files" on the left and the size on the right in mono 10, the card
tone, a 1 px `border`, the accent line under the cursor and a pointing hand. The sub-album count cannot
fit a 100 px card, so it lives in the tree and in the card's hint. The cards scale with the slider, so
`ui.available_height() − 220` (never less than one card row, never more than two, plus the 10 px gap)
bounds a scroll area: the album's snapshots keep 220 px and are never pushed off the window. The album
chip stays in the chips row — there is no floating selection bar — and "Album order" keeps its place in
the Sort menu.

**Checks.** Three headless tests: `the_album_card_follows_the_tiles_slider` (100 → 105 px,
260 → 205 px, the 16:10 cover inside); `the_album_card_draws_at_the_model_height` (the same numbers on
the real drawing code, as M22.2a did for the list); `the_open_album_gets_a_card_header` ("Albums" and
"2 albums" in the heading, the name printed once, "3 files · 1 sub-album · 2.0 MiB" next to it, "May",
"12 files" and "2.0 MiB" on the card) and `many_sub_albums_keep_the_grid_visible` (twelve cards at
260 px: the snapshot names are still drawn — without the cap the grid was pushed out, which the test
reproduces). `cargo test` 254 passed (250 + 4), `cargo clippy --all-targets` clean, `check.sh` 55
checks, `rust-analyzer diagnostics .` 0 errors.

**Measured** (`docs/ARCHITECTURE.md` § Measurements, a copy of the real DB of 2232 files, release,
1240×840 headless frames): the Albums view with eight sub-album cards over real previews — p50
6.94–7.51 ms (133–144 fps), p95 7.18–7.99 ms over four runs; the cards end above the grid and three
snapshot tiles are drawn under them. `docs/UI.md` § Metrics and § Screens follow (the "Album header" and
"Sub-album card" rows), `plan/M22-ui-spec.md` §3 and §6 M22.6 carry the result, `plan/BACKLOG.md`
counts M22.6 as done and `plan/I18N.md` gets the one new label.

## M22.8 — the settings dialog and the mock-up's icons (2026-11-25) ✅

Two things in one change, because the owner asked for both: the settings dialog after `photocat_4`
(spec §6 M22.8) and the icons of the mock-up on every button of the window. The dialog had its panes
but no mock-up look; the window had no icons at all, only the five player signs drawn by `paint_icon`.

**The section list.** Above the list a caps 10 px line "SETTINGS SECTIONS"; each section is a 28 px row
with a 14 px icon (`SettingsTab::icon` — `settings`, `psychology`, `folder_supervised`, `label`,
`face`, `inventory_2`, `terminal` of the mock-up), the 13 px label and a mono 10 value at the right
edge. The value is the state before a click, as the mock-up's "ViT-B/32" and "4.8 GB": the interface
language, the model's dimensions, the files in the index, the enabled tags, the face threshold, the
programs found. The active row sits on the `accent_soft` fill with a **2 px accent edge** on the left
(the mock-up's 3 px bar rounded down to the line of our layout) and its value in the accent. The value
is dropped when `10 + 14 + 6 + label + 8 + value + 8` does not fit the 200 px list, so the widest
Russian label ("Индексация и дубли") never collides with its counter. The pane title stays 16 px over a
1 px rule, the fields stay 520 px, and the groups the mock-up shows but photocat does not have
(autostart, tray, GPU, update checks, metadata backup) are not added — spec §5 q. 5 holds.

**The icons.** `Icon` went from 5 variants to 62 and `paint_icon` from 110 lines to ~600 of geometry:
the Material Symbols of the mock-up by name, drawn with lines, closed paths, circles, blocks and
arrowheads in an `s` box (14 px in a button, 12 px in a compact one, a 1.5 px stroke — not 1.0, which
the calendar check reads as a selection frame). A 62-cell contact sheet was rendered from the shapes
(as SVG, then PNG) and looked at twice: the first pass showed a gear that reads as a sun at 14 px, so
`Settings` became the mock-up's `tune` (three rails with a knob), and the face had no visible eyes;
both were fixed before the sweep. One widget replaced four builders: `WordButton` with `Normal`,
`Primary`, `Danger` and `picked` roles, a 20 px compact variant for a strip switch and a 20 px small
one for a dense row. It keeps the geometry of `egui::Button` (26 px, 10 px padding, 4 px radius, the
style's interact tones) and adds the icon 6 px before the word; the icon takes the colour of the word,
so both themes and the disabled state need no second drawing. 97 call sites moved: the top strip, the
left panel (the folder block, seven navigation rows with icons and the year/tag blocks untouched), the
content header (three cell views, "By months / Flat"), the duplicates, faces, trash and integrity
panes, the albums action row, the calendar ("Today", the chevron arrows), the folder list and the
picker (folder glyphs on the rows), the storage, export and album dialogs, the settings panes, the
inspector, the full-screen header, tools and playback row, and the face naming row. Four kinds of
20 px target keep their word alone — the per-tile actions placed into a fixed rect (`keep`,
`restore`, `pick`, `not him`), the "×" of a filter chip, the album tree's collapse triangle and the
"×" of an album row — and menus ("Sort", the model and language pickers) keep words: an egui menu
button takes text or a texture, and a texture is the second pipeline ADR 0048 refuses.

**Checks.** Six new tests, all headless. `every_icon_paints_inside_its_box` paints all 62 glyphs and
asserts a shape inside the 14 px box; `the_icon_inventory_covers_the_enum` reads the enum out of the
source and compares it with the list, so a new glyph cannot stay untested;
`a_word_button_draws_the_icon_before_the_word` (the word is drawn, the icon is left of it and inside
the button); `the_settings_sections_are_caps_with_icons_and_an_accent_edge` (the caps line, four
section labels, exactly one 2 × 28 px accent fill in the dialog — the modal fades in, so the hue is
compared and not the alpha); `the_settings_section_list_holds_both_languages` (all seven labels inside
the 200 px list under both languages); `every_button_of_the_window_has_an_icon` scans the 16 000 lines
of `crates/photocat-ui/src/app.rs` for `ui.button(`, `.small_button(`, `egui::Button::new(`, `primary_button(` and
`danger_button(` and fails on any hit outside the four documented exceptions. The seventh covers the
regression the icons caused: `the_content_controls_keep_their_own_row` draws the whole window at
1240×840 and checks that the five controls are one row below the title, that no control runs over the
title or past x 900 into the details panel, and that the size slider stays in the heading row.
`cargo test` 268 passed (261 + 7), `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors.

**Measured** (`docs/ARCHITECTURE.md` § Measurements, the real DB of 2232 files, release, 1240×840
headless frames): the settings dialog p50 6.94 ms (Interface), 6.94 (AI model), 6.90 (Indexing),
8.01 (Tags — the dictionary list is the heaviest pane), 6.89 (People), 7.06 (Storage), 6.92 (External
programs), p95 ≤ 8.13 ms; the section list's caps line stands at y 168. The M22.2b grid pass repeats
after the icons over four runs: p50 6.73–6.84 ms (146–149 fps), p95 ≤ 7.18 ms against 6.4–6.7 ms
before — below the noise of a 160-frame run (one run with a busy machine gave p95 8.50 ms).

**Documents.** `docs/UI.md` § Layout gets the icons paragraph (the set, the size, the colour, the four
exceptions, the player) and loses the old "player exception"; § Metrics gets "Action button" and
"Icon" rows, the new look of the navigation item, of the settings dialog and of its section list, and
the two rows of the content panel; § Screens follows. `docs/DECISIONS.md` ADR 0048 records the decision and what we would do without it (the
same sentence as the fonts: nothing is bundled). `plan/M22-ui-spec.md` §5 q. 11 gets the owner's answer,
§3 and §6 M22.8 the result; `plan/I18N.md` gets the one new label ("Settings sections"); this file and
`plan/BACKLOG.md` count M22.8 as done.

## M22.9 — the screens without a mock-up (2026-11-25) ✅

The four screens the mock-up set has no layout for — duplicates, faces, trash, integrity — were the
last ones built by hand: the duplicates' groups were egui `Frame::group` boxes on a tone that only
happened to match the tiles, `draw_face_cell` still painted the old blue `rgb(90,170,255)` on a picked
face and a selected file and kept grey 190/150 captions in a proportional font, the trash's empty
button was the accent one, and the integrity form began at the raw edge of the central panel. Spec
§6 M22.9 asks for the same parts as the main screen: the header, the mono numbers, one accent, red
only on the OS-trash path, and no local colour.

**How.** A new `card_block` draws a group of content as a card of the palette — the `card` tone, a
1 px `border`, an 8 px radius, 8 px inside — and the duplicate screen uses it per group: "#N" in mono
11 `text_dim`, the reason at 13 px strong, the facts "N files · X spare" in mono 11 at the right edge,
the advice at 11 px, the tiles on the card tone (`cells.bg` is `theme(ui).card` there now, so the
previews' corner cuts cannot drift from the card). The face tile keeps its metrics 150×150 + 26: the
`card` tone with the 8 px radius instead of a 3 px one on `extreme_bg_color`, the caption in mono 10
(the date `text_med` on the left, the detection score `text_dim` on the right — the caption band of a
file tile), and both the picked face and the selected file carry the 2 px accent. The group's name
became a 14 px subheading with the facts in mono 11, and "Photos with everyone together" dropped from
18 px to 14 px, so the 18 px view title stays alone. The trash's counter reads in mono 11 and "Empty
the trash" moved from `primary` to `danger` — the one word of the window that changes the disk, and
the only place red is allowed. The integrity screen became the content panel's form (canvas tone, a
12/6 margin, so the title stands where the grid's title stands): facts in mono 12, the three path
fields in the numeric family, "Compare the copies" the only accent fill. `highlight_job` — the OCR
match in the card and the search snippet, a defect left from M22.5 — lost the same old blue and takes
the theme's accent.

**Checks.** Four headless frame tests, one per screen, each checking the labels the screen had and the
tokens it now uses; a shared helper walks every drawn word with its font and colour (resolving the
galley's unset colour through the shape's fallback and override) plus every fill and stroke, and fails
on a colour outside the palette; the grey-235/210 of text on a dimmed photograph stays the documented
exception. The duplicates test asserts the group's card fill across the content panel and that no
`danger` appears on the screen; the faces test the mono 10 caption and the 2 px accent frame; the trash
that "Empty the trash (1)" is `danger` and "Restore all" is not; the integrity that its title sits at
the content panel's margin and that the form holds exactly one accent fill. `cargo test` 272 passed
(268 + 4), `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0
errors, `cargo test --test source_language` 3 passed.

**Measured** (`docs/ARCHITECTURE.md` § Measurements, the real DB of 2232 files, 52 duplicate groups
and 2498 faces, release, 1240×840 headless frames, 40 frames per screen): duplicates p50 5.61–5.71 ms
(175–178 fps), p95 ≤ 7.21; faces p50 8.07–8.49 ms (118–124 fps), p95 ≤ 10.63 (the heaviest — every face
tile decodes its crop inside the 8-per-frame budget); trash p50 5.08–5.13 ms (195–197 fps), p95 ≤ 6.96;
integrity p50 4.77 ms (210 fps), p95 ≤ 7.29.

**Documents.** `docs/UI.md` § Layout gets the paragraph on the screens without a mock-up and loses the
stale "radii over 4 px" line that contradicted the 4/6/8 scale; § Metrics gets rows for the face
tile's caption, a duplicate group and the trash, and the integrity row now names the form's frame and
the numeric path fields; § Screens follows. `plan/M22-ui-spec.md` §3 marks the four screens as built,
§6 M22.9 carries the result and the numbers; `docs/ARCHITECTURE.md` § Measurements gets the row; this
file and `plan/BACKLOG.md` count M22.9 as done.

## M22.10 — dialogs and reports (2026-11-25) ✅

Spec §6 M22.10 asks for one look for the dialogs the mock-up set has no layout for: the card tone, a
1 px border, the 8 px radius, mono numbers, one accent button, and report bodies in mono 11 with a
copy button. Every dialog of the window was a `Frame::popup` — egui's frame for a *menu*: the
`menu_corner_radius` of 6 px, the `menu_margin` of 6 px, and the 16 px titles the settings dialog took
along were outside the type scale (10/11/12/13/14/18).

**How.** One `dialog_frame(ctx)` gives a modal the card — the `card` tone, a 1 px `border`, the 8 px
radius, 16 px inside — and every modal uses it: the folder list, the picker, the three storage
confirmations, the album dialog, the export dialog, the trash confirmation and the settings dialog
(whose content keeps its 760×620 and now sits 16 px inside the card). A dialog's title is a 14 px
subheading — the settings pane's heading too, so the whole window lives on the scale.

A number inside a translated sentence cannot be moved into the numeric family (the translation owns
the word order), so the three dialogs that had numbers grew a facts row of their own, exactly like the
album header of M22.6: the folder list counts the indexed files of each root ("2 files", mono 11
`text_med`), the trash confirmation reads "1 file · 18.4 MiB" above the sentence "Will be moved to the
OS trash." and the album delete shows the names, then "2 albums · 2 files", then the hint that the
rows go and the files stay. The export's progress ("export: 3/8") and its report body are mono 11; the
report moved into its own scroll area, as the integrity report already was. The folder counts live in
`App::root_counts`, refreshed when the index or the folder list changes: counting 2232 paths per frame
cost 0.84 ms, and the dialog is open for minutes.

Each of the five action dialogs has exactly one accent button: "Export N files" was `WordButton::new`
and is `WordButton::primary` now, next to "Index all", "Add and index", the cleaning confirmation and
the album's confirm. The trash confirmation is the one dialog whose button moves files: it wears
`WordButton::danger` and no accent (M22.9). Along the way the last two English words of the Russian
window — "Close" and "Copy the report" in the export dialog — went through `t()`; both were in the
table already, the call was missing.

**Checks.** `every_dialog_is_a_card_with_one_accent_button` walks all seven dialogs after the fade-in
(a modal's palette arrives with a multiplied alpha while it animates, so the frame helper runs the
clock): the card frame is found by the tone, the 1 px `border` and the 8 px radius together, the five
action dialogs hold exactly one accent button, the settings dialog none (every change is saved at
once) and the trash confirmation none but a `danger` line; no 16 px word is left, and every drawn
word, fill and line is a token of the palette.
`the_dialogs_put_their_numbers_in_the_numeric_family` holds "2 files", "2 albums · 2 files",
"1 file · 1 B", "export: 3/8" and the report body in mono 11; `the_export_dialog_speaks_the_chosen_language`
fails on the old code with "Close" in the Russian window. `cargo test` 275 passed (272 + 3), `cargo
clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors,
`cargo test --test source_language` 3 passed.

**Measured** (`docs/ARCHITECTURE.md` § Measurements, a copy of the real DB of 2232 files with an album
of 500 files so that the export dialog draws a 500-line plan, release, 1240×840 headless frames, 16
frames per dialog after four warm-up frames): folder list p50 0.03 ms, p95 0.04; picker p50 0.08 ms;
storage 0.02 ms; album delete 0.02 ms; export p50 0.18 ms, p95 0.32; trash 0.02 ms; settings p50
0.06 ms, p95 0.08. The folder list cost 0.84 ms per frame before its counters were cached.

**Documents.** `docs/UI.md` § Layout gets "a dialog is a card" (the frame, the 14 px title, one accent
button, the facts row, the report body); `plan/M22-ui-spec.md` §2.4 names the dialog frame and §6
M22.10 carries the result; `docs/ARCHITECTURE.md` § Measurements gets the row; this file and
`plan/BACKLOG.md` count M22.10 as done.

## M22.11 — the light theme pass (2026-11-25) ✅

Spec §6 M22.11 asks for the pass that was never done after the palettes arrived in M22.1: every screen
looked at in both themes, body text and dim hints above the AA floor, an untinted preview ground, and
dark still the default. The pass found two genuine failures — both in the palette, none in a screen
(no screen wrote a colour of its own in either theme, which is what §6 M22.10's and M22.9's checks
had already bought).

**The light accent.** The light palette took the drawn mock-up's amber `#d97706`; on the light slate it
reads 2.91:1 on the panel, 3.19:1 on the card and 2.86:1 on the selection fill. That tone colours the
active navigation row, a picked chip, a picked year and the confident tag — body text at 11–13 px — and
it also fills a primary button whose word is white on it (3.19:1). The same light `DESIGN.md` names
`amber-focus: #b45309`; that tone reads 4.58 / 5.02 / 4.51:1, and white on it 5.02:1. The light accent
is `#b45309` now, `accent_hover` `#92400e` (white on it 7.09:1). The active row of the left panel moved
from the `field` tone (4.07:1 under the light accent) to the `card` tone with a 2 px accent edge —
the tone spec §2.5 always named and the mark the settings section list already carried — so the whole
navigation reads the same in both themes.

**The danger word.** "Empty the trash" and "To trash" are body text too: the dark red `#ef4444` read
4.34:1 on the card, the light `#dc2626` 4.41:1 on the panel. They are `#f45c5c` (5.07:1 on the card,
5.31 on the panel, 6.01 on the canvas) and the light design system's error `#ba1a1a` (5.90–6.46:1).
`danger` still means only the path to the OS trash, and still no more than one such word per screen.

**The neutral ground.** The light `canvas` was already the cool `canvas-base` `#f8fafc`, not the warm
Material `background` `#fff8f5` of the same file (ADR 0044 chose that deliberately). The pass makes it
a rule with a test rather than a note: every ground token keeps `r ≤ g ≤ b`, and a tile's frame is
painted in `canvas`, so the letterbox around a photograph is the neutral ground and the only warm tone
on screen is `accent_soft`, which always means "selected".

**Checks.** `both_themes_pass_the_contrast_ratio` computes the WCAG 2.1 luminance ratio over the pairs
the screens actually paint: `text`/`text_med` ≥ 4.5 and `text_dim` ≥ 3.0 on `canvas`/`panel`/`card`/
`field`; the accent ≥ 4.5 on canvas, panel, card and the selection fill; the danger word ≥ 4.5 on its
three grounds; `on_accent` ≥ 4.5 on the idle and hovered accent fill. The dark selection fill is
composited (egui keeps colours premultiplied: amber 15 % over the card), which is 4.59:1 under the
accent. `the_light_ground_is_neutral_and_the_tile_frame_is_the_canvas` holds the ground and the frame
in both themes; a fresh install opens dark (`db::Settings::default`). `every_screen_paints_only_the_
tokens_of_its_theme` renders the grid, all four calendar layers, the albums and the full screen in
both palettes and fails on a word, fill or line off the palette; the four screens without a mock-up
and all seven dialogs check both themes in their own tests (`assert_palette` and `dialog_parts` now
take the theme from the app, the dialog helper applies it itself).

**Measured** (WCAG 2.1, both palettes, the numbers also in `docs/ARCHITECTURE.md` § Measurements):
`text` 14.97/13.22/12.64 dark and 17.06/16.30/17.85 light on canvas/panel/card; `text_med`
8.32/7.35/7.03 and 7.24/6.92/7.58; `text_dim` 4.88/4.31/4.12 and 4.55/4.34/4.76; the accent on the
panel/card/selection 7.94/7.60/4.59 dark and 4.58/5.02/4.51 light; the danger word 5.31/5.07 dark and
5.90/6.46 light on panel/card; `on_accent` 8.66 idle and 5.84 hovered in dark, 5.02 and 7.09 in light.
`cargo test` 278 passed, `cargo test --test source_language` 3 passed, `cargo clippy --all-targets`
clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors. On the real DB of 2232 files
the four screens without a mock-up cost the same in the light palette as in the dark one (p50
duplicates 5.93 vs 5.72 ms, faces 8.46 vs 8.41, trash 5.25 vs 5.23, integrity 4.88 vs 4.90, 40 frames
each), and no word, fill or line fell off either palette on real previews, tags and faces.

**Documents.** `docs/UI.md` § Layout gets the contrast rule with its numbers, the "looked at in both
themes" rule, the neutral-ground rule and the navigation row in the metrics table;
`plan/M22-ui-spec.md` §2.1 carries the new token values and §6 M22.11 the result;
`docs/DECISIONS.md` ADR 0044 gets the revision paragraph (the palette change and the test that now
guards it); `docs/ARCHITECTURE.md` § Measurements gets the row; this file and `plan/BACKLOG.md` count
M22.11 and the M22 block as done.

## M22.12 — the right panel keeps its width (2026-11-25) ✅

The owner's review after M22.11: the inspector's card came out of its 280 px panel. The first letters
of "Сведения о файле", "Дата", "Камера", "Размер" and the other captions were cut on the left, the
preview and "Добавить тег" ran over the window's right edge, and the bottom status line stayed in
English inside a Russian window.

**The cause of the shift.** The row of an own tag was a fixed 150 px field plus the word button —
13 px wider than the card. egui widened the right panel to fit the row, the panel's stored size kept
the wider frame, the panel grew past the window edge and the central panel painted its canvas over
the panel's left margin: the whole card was shifted right and clipped on both sides. The wider left
border looked like a broken layout, not like a too-wide row, which is why it survived the mock-up
pass unseen.

**The fix.** The field takes what the button leaves (240 px reserved for it in the card, never below
60 px), so it shrinks with the panel and the button always ends inside the card; the row keeps its
26 px height in both languages. The load path also builds the first status line from the settings it
has just read (`settings.lang`), not from the previous frame's language: a fresh Russian window now
opens with "в индексе 2232 файла, 21.2 ГиБ" instead of "2232 files in the index".

**Checks.** `the_file_card_fits_the_right_panel` draws the whole window at 1240×840 with one file
selected in Russian and asserts three things: the own-tag button stays inside the panel, the panel
title stands on the panel's left edge (not shifted), and no painted frame leaves the window. On the
old code it fails with a frame at x 1253.5 in a 1240 px window — the 13.5 px that were visible on the
owner's screen. Two test helpers are new: `collect_text_rects` (a galley may be anchored by its right
edge in a right-to-left row, so the recorded position is not always the top-left) and
`collect_rect_bounds`/`window_rects_at`, which collect every painted rectangle.

**Measured** (`docs/ARCHITECTURE.md` § Measurements, the real DB of 2232 files, headless frames):
the farthest painted edge is 1240.0 in a 1240 px window and 1691.0 in a 1691 px one — nothing is
painted outside the window in either; on the old code the card's frame reached 1253.5 at 1240. The
same frame keeps the field and the button on one line. `cargo test` 279 passed,
`cargo test --test source_language` 3 passed, `cargo clippy --all-targets` clean, `check.sh` 55
checks, `rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Layout gets the rule (a row never widens its panel; a long field takes
what the button leaves) and § Metrics the own-tag row; `plan/M22-ui-spec.md` §6 M22.12 carries the
result; `docs/ARCHITECTURE.md` § Measurements the row; this file and `plan/BACKLOG.md` count M22.12.

## M22.13 — every action button carries an icon (2026-11-25) ✅

The owner's question after the layout pass: "all icons placed?" The answer was no. The source guard
`every_button_of_the_window_has_an_icon` looked for the literal `ui.button(`, and a button chained as
`ui\n.button(…)` slipped past it: six action buttons were still word-only — "Check now" and "Remind
me later" in the integrity banner, "Open full screen" and "Show the full text" in the file card,
"restore hidden tags (N)" and "Go to <month> <year>" in the calendar.

**Done.** Each is a `WordButton` now: `Verified` and `Close` in the banner, `FitScreen` and
`TextFields` in the card, `Restore` for the hidden tags and `CalendarToday` for the empty month. The
last plain menu of the window, "Sort", became a `WordButton` with the mock-up's `sort` glyph (three
rails) that opens the same list through `Popup::menu`; the current order is still shown inside the
list, so no behaviour changed. The guard now also fails on a chained `.button(`, on
`egui::Button::new(` (any path) and on `ui.menu_button(`. The icon set grew to 64 glyphs.

**What keeps words, by design.** A `ComboBox` is a select, not a button — the language, the model,
the theme and the album parent stay words, exactly as the mock-up draws them as `<select>`. The
calendar layer switch and the slideshow interval are segments and values; the four per-tile targets,
the "×" of a chip and of an album row and the album-tree triangle live in 20 px rects; the calendar's
prev/next chevrons are icon-only in the mock-up too and carry hints.

**Checks.** `every_button_of_the_window_has_an_icon` fails on the pre-M22.13 code with the six
offenders and passes now; `the_icon_inventory_covers_the_enum` passes with the new `Sort` glyph.
`cargo test` 279 passed, `cargo test --test source_language` 3 passed, `cargo clippy --all-targets`
clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors. On the screen the "Sort" control
shows its glyph before the word and "Open full screen" its fullscreen frame.

**Documents.** `docs/UI.md` § Layout gets the `ComboBox`/menu rule and the new guard in § "Where a
button keeps its word alone"; ADR 0048 gets the revision paragraph; `plan/M22-ui-spec.md` §6 M22.13
carries the result; this file and `plan/BACKLOG.md` count M22.13.

## M22.14 — the tile card and the file card after `photocat_1` (2026-11-26) ✅

The owner after M22.13: "the right panel does not match the mock-up; in tile mode you again made the
photographs full size, but they must be fitted into the tile".

**Symptoms.** The grid drew the whole tile — the well of the preview and the caption strip — on two
tones: `canvas` and `panel`. `canvas` is the tone of the grid itself, so a photo that did not fill
the 4:3 frame had an invisible letterbox and no visible card: the snapshot floated on the canvas at
full size with a caption under it. The right panel was a plain list of label-value rows: no preview
card, no identity row with the size, no grouped shooting parameters, no chips.

**Done.** `draw_cell` fills the card body with `card` and the preview well with `field` (the
mock-up's `surface-container-highest`); the fitted preview is unchanged. `file_card` is rebuilt after
`photocat_1`: `round_preview` cuts all four corners for a card, the preview gets an 8 px radius and a
1 px `border` and a video a duration badge; the name is mono 12 in the accent with the size at the
right edge and the path in mono 10; the shooting parameters live in a `card_block` with caps labels
("Shooting params", "Date and time", "Resolution", "Location") and the checksum under a hairline;
albums and tags are `card_chip`s with a count in a `caps_row`, the confident tag in the accent, the
weight and the percentile in the hint, "all tags (N)" for the unsure case; own tags are chips too;
"Text on the photo" carries the engine name at the right. The header gains the info glyph.

**A defect found on the way.** `card_block` set its content to `available − 16` and forgot the 1 px
line painted on both sides: every block was 2 px wider than its column, and inside the 280 px right
panel that widened the panel and pushed a frame past the window — the very failure M22.12 banned.
The line is counted now; no other screen changes its look, only by 2 px.

**Checks.** `the_file_card_fits_the_right_panel` (M22.12) fails on the old `card_block` with a frame
at x 1242 in a 1240 px window and passes now; the palette test is renamed to
`the_light_ground_is_neutral_and_the_tile_well_is_the_field` and looks for `field` wells. `cargo
test` 279 passed, `cargo test --test source_language` 3 passed, `cargo clippy --all-targets` clean,
`check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors. On the screen at 1240×840 the tiles are
cards with the photo inside and the file card shows the mock-up's blocks.

**Documents.** `docs/UI.md` § Layout and § Metrics (the tile well), the file-card row of § Screens;
`plan/M22-ui-spec.md` §2.4, §2.5 and §6 M22.14; `plan/I18N.md` (the new labels); this file and
`plan/BACKLOG.md` count M22.14.

## M22.15 — the tile preview fills the frame (2026-11-26) ✅

The owner after M22.14: "in tile mode the photograph is shown in its own proportions and fitted
into the tile square. The photograph must fill the whole tile, as it used to be".

**Symptom.** Every tile carried the letterbox of `fit_rect`: a portrait stood in the middle of the
4:3 frame with two `field` strips at its sides, so the tile read as a small photo on a plate rather
than as a filled cell of the grid.

**Done.** `cover_rect` scales the preview by the larger of the two ratios and centres it, so the
snapshot covers the 4:3 frame edge to edge; the sides that do not fit are cut evenly (a portrait
above and below, a panorama at the sides), the proportions are kept and nothing is stretched. The
painter clips the picture to the frame. Only the grid tile fills: `draw_cell` takes a `ThumbFit`
(the tile view passes `Filling`, the proportion rows `Whole`), and the calendar, the series strip,
the album cover and the file card keep `paint_thumb`'s fit — a preview is never cropped where the
whole shot matters. The cell-view tooltip now says "a 4:3 frame, the snapshot fills it, the sides
are cut" instead of promising a fitted whole snapshot.

**Checks.** `a_portrait_covers_the_tile_and_keeps_its_proportions`,
`a_panorama_covers_the_tile_by_height`, `a_square_covers_the_whole_tile` and
`a_zero_size_does_not_break_the_cover` pin the maths; `the_tile_draws_the_preview_over_the_whole_frame`
draws a real 160×320 preview into a 200×150 frame and reads the mesh back: 200×400, the top above and
the bottom below the frame, no margin. The scroll measurement of 2026-11-24 repeats on the real DB of
2232 files, six runs: p50 6.55–6.64 ms (151–153 fps), p95 6.72–7.19 ms — the clip rect and the
larger source area cost nothing measurable. `cargo test` 284 passed, `cargo test --test
source_language` 3 passed, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors; the window lives through `timeout 6`.

**Documents.** `docs/UI.md` § Layout, § Metrics and the tile rule; `plan/M22-ui-spec.md` §2.4,
§2.5, §5 q. 4, §6 M22.15 and §7; `docs/ARCHITECTURE.md` § Measurements; this file and
`plan/BACKLOG.md` count M22.15.

## M22.16 — the right panel after `photocat_12` (2026-11-26) ✅

The owner after M22.15: "make the layout of the right panel after the mock-up" (`photocat_12`).

**Symptoms.** The panel never owned its 280 px: egui's default side-panel frame keeps an 8 px margin
on each side, so the 1 px line painted by `panel_edge` stood 9 px inside the panel — a strip of panel
tone between the line and the grid — and the file card lived on 263 px. The header was two loose
rows in the top corner of the scroll area with a word button "Hide", the preview and the blocks
touched the panel's lines from edge to edge, and the own-tag field, the album chips and the location
row were farther from `photocat_12` than from it.

**Done.** The right panel now takes `Frame::NONE` with the panel tone: the line stands on its left
edge and the whole width is the content's. The mock-up's header is a 44 px band on the `card` tone
with a 1 px line under it — the info glyph, "File details" at 12 px strong and the mock-up's "×" as
a 22 px icon button 12 px from the right edge, with the hint "free up room for the grid and
calendar"; the worded way back is still "Details"/"Hide details" in the top bar, so an icon is never
the only path (docs/UI.md § Layout). The card is drawn inside 12 px of air (`PANEL_PAD`) on every
side — the mock-up's `p-3.5` — so the preview and every block share one column, and the full-screen
inspector keeps the same air. The details the window can carry came with it: the corner badge of the
preview shows the format of a still ("JPG", "HEIC") next to the video's "▶ M:SS"; the location row
gets the mock-up's pin (a new `Icon::Location`); an album chip gets the folder glyph before the name;
the own-tag row becomes one framed field with the mock-up's "`#`" and the "Add tag" button inside it,
still never wider than the card (M22.12); the card's two actions take the 20 px button so "Open full
screen" and "To trash" stay on one row in both languages. Refused: the round icon-only actions over
the preview (the words stay), the album "+ Add" chip (a flow of its own — adding a file to an album
from the card), the exposure badges and the RAW badge (not indexed, `plan/M22-ui-spec.md` §5 q. 5),
the place name (a geocoder; the network is for models only), the 320 px panel width (the owner's
280 px from M22.12) and the `rounded-full` tag pills (the 4/6/8 radius scale).

**Measured** (`docs/ARCHITECTURE.md` § Measurements, the real DB of 2232 files, 1240×840 headless
frames): the header band is 279×44 px at y 31–75, the "×" 22×22 px at x 1206–1228, the file card
255 px wide at x 973–1228 — 12 px of air on both sides — and no rectangle or word of the panel leaves
the window in either language; the Russian action row of the card is one line now (it used to wrap
over 255 px). `cargo test` 285 passed (one new test), `cargo test --test source_language` 3 passed,
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Layout (the right panel, the "×" in the list of targets that keep their
word alone), § Metrics (the right panel, the preview in the card, the own-tag row) and the file-card
row of § Screens; `plan/M22-ui-spec.md` §2.5, §3 and §6 M22.16; `docs/references/mockups/README.md`;
`plan/I18N.md`; `docs/ARCHITECTURE.md` § Measurements; this file and `plan/BACKLOG.md` count M22.16.

## M22.17 — the word of a chip acts, the "×" removes (2026-11-26) ✅

The owner after M22.16: the tag cloud of the card highlights one tag as "chosen", yet a click on any
other tag deletes it from the photo; a click on a tag must not delete anything — removal has the "×"
of the chip; and the highlight must mean the tags the photos are filtered by. Either a click does
something meaningful (a search of the shared photos) or nothing at all, and then nothing is
highlighted.

**Symptom.** `card_chip` was one 20 px target: the word "tag 30% ×" was painted as a single galley
and every click on the box hid the tag from the photo (`db::hide_tag`). The accent marked the
*confident* tag, so the chip that looked "chosen" was not the chip the grid was filtered by; the
albums chips worked the same way — a click anywhere removed the photo from the album.

**Done.** A chip is now two targets in one box, `ui/widgets.rs::ChipClick` (`None`, `Body`, `Remove`): the "×"
owns the glyph, the 4 px gap before it and 2 px around it — 16 px of the chip's right edge — turns
`danger` under the pointer and carries the removal hint, while the word carries the action hint. A
click on the word of a tag chip sets `tag_filter` (the same filter as the left panel's tag chips), a
second click on the highlighted chip clears it, and the accent marks exactly that filter; the
confident tag keeps its place in the caps row ("CLIP 84%") and in the line "tag: <name>". The word of
an album chip opens the album in the "Albums" view (the path of a click in the tree); only the "×"
removes the photo from it. My tags follow the same rule: the word filters, the "×" removes the own
tag. The left panel already worked this way and is untouched.

**Checks.** `the_word_of_a_card_chip_acts_and_the_cross_removes` clicks the chip at 8 px of its left
edge (`Body`) and at 8 px of its right edge (`Remove`); `a_click_on_a_tag_in_the_card_filters_the_photos`
clicks a tag in the whole window frame: the filter becomes `beach`, the two tags of the photo stay, a
second click clears the filter; `the_word_of_an_album_chip_opens_the_album_and_the_cross_removes_the_row`
checks the album word (the view becomes "Albums", the album is picked) and the "×" (the view stays, the
rows of the file are reloaded). `cargo test` 288 passed, `cargo test --test source_language` 3
passed, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0
errors; the window lives through `timeout 6`.

**Documents.** `docs/UI.md` § Interaction (the chips of the file card), § Metrics (the card chip) and
§ Findable in a second (a filter by a tag seen on a photo); `plan/M22-ui-spec.md` §2.5 and §6 M22.17;
`plan/I18N.md` (three labels); this file and `plan/BACKLOG.md` count M22.17.

## M22.18 — the own-tag field gets its room back (2026-11-26) ✅

The owner after M22.17: the "add tag" field is short and the button is far too big — drop the word
and keep only the "+".

**Symptom.** The own-tag row reserved 140 px for a word button ("Add tag", 118 px in Russian) inside
a 237 px framed row: the field got `available − 140 − 16` = 81 px, less than the 164 px hint of the
field, and the button outweighed the input it serves.

**Done.** The button is an icon-only 22 px square (`icon_button` with the `add` glyph, the word
`Add tag` as its hint) inside the framed row; the field takes `available − 16 − 22 − 8` — about
190 px of the 255 px card in either language, and the Russian hint fits whole. The reserve is
counted, so the row still never widens the panel (M22.12), and the field never falls below 40 px.
The owner's second look at the same row ("the input is short and sticks to the upper edge of the
shared field") found the cause: egui styles a text edit as a button — `min_size.y` is the 26 px of
`interact_size` and the text is aligned `LEFT_TOP`, so inside the 22 px row the input sat at the top
and read as short and crooked. The row now sets `interact_size.y = 22` and centres the text
(`TextEdit::align(LEFT_CENTER)`): "`#`", the tag and the "+" are one 22 px line, the row is 28 px
(the mock-up's `h-7`).
`docs/UI.md` § Layout names the "+" among the targets that keep no word, next to the panel's "×":
the owner's request outranks the general rule, and the "`#`", the hint and the "My tags" heading say
what the square does.

**Checks.** `the_own_tag_row_keeps_a_wide_field_and_a_bare_plus`: the word "Добавить тег" is not
drawn, the hint of the field is whole, the "+" is a 22×22 rect at least 150 px after the text and
inside the window, and the vertical centres of the "#", the hint and the "+" agree within 1 px; the
test fails on the 140 px reserve (103 px to the button) and on the theme's top-aligned text (3.5 px
off) and passes now.
`the_file_card_keeps_the_mock_ups_band_and_air` still keeps the "+" inside the card's 12 px air;
`the_file_card_fits_the_right_panel` now looks for the field's hint (the row has no word button any
more). `cargo test` 289 passed, `cargo test --test source_language` 3 passed, `cargo clippy
--all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors; the window lives
through `timeout 6`.

**Documents.** `docs/UI.md` § Layout (the "+" in the list of targets that keep no word), § Metrics
(the own-tag row) and the file-card row of § Screens; `plan/M22-ui-spec.md` §2.5 and §6 M22.18; this
file and `plan/BACKLOG.md` count M22.18.

M22.19 is the owner's next look at the window: "the top part does not match the mock-up, and other
elements either". A frame at 1440×875 beside the rendered `photocat_1` named the differences: the
strip was eight word buttons without a mark, the content had three rows where the mock-up has one,
the selection sat in the chip row, and the footer repeated the "Details" word that the icon toggle
now carries. The strip now follows the mock-up group by group: the photo-library mark and "photocat",
one search field in the middle (mode switch, query, "Search", "×") at most 576 px and centred on
measured widths, and on the right the "Tiles" pill (a compact slider, the value in the hint), the
state pill (a dot and "Synced"/"Syncing", the counters in the hint), the lit details toggle and
"Settings". "Folders (N)" became the bare "+" of the "Catalog" heading; the facts moved into the
state hint and the footer. The content is one 44 px ribbon — title 18 px and facts 12 px mono on the
left, the cell views, "By months / Flat" and "Sort" on the right behind 1 × 16 px dividers — and the
chip row appears only while a filter is on. The selection is the mock-up's floating pill at the
bottom edge of the grid: a dot, "N selected · size" in mono 11 in the accent, "Select all (M)" and
"Clear selection", drawn in a child ui at a fixed rect after the scroll area (an `egui::Area` was
refused: its first frame is a sizing pass that paints nothing). The footer is a dot, the last fact
and the counters on the left, the selected file "name · frame · size" on the right; the five years
went from two columns of three rows to three of two, so the fifth year no longer falls under the
pinned summary at 840 px. Refused: the "Filter" menu, the per-month "Select all", the 224/320 px
panels and the storage bar (the reasons are in §6 of the spec).
**Measured.** At 1440×875: the mark at x 12–112, the search frame at 273–860, the "Tiles" pill at
1030–1150, the toggle and "Settings" to the right edge; the ribbon is one row, y 85–129; with two
files picked the bar sits at y 751–783 and the chip row is not drawn. `cargo test` 290,
`cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors. A stray `git checkout crates/photocat-ui/src/app.rs` during the pass wiped the
uncommitted M22.16–M22.18 work; it was replayed from that pass's session log — the 289 tests of
M22.18 passed again — and M22.19 was then re-applied on top.

**Documents.** `docs/UI.md` § Layout, § Metrics (the top strip, the ribbon, the years, the selection
and the footer) and the Grid row of § Screens; `plan/M22-ui-spec.md` §2.4, §2.5, §3 and §6 M22.19;
this file and `plan/BACKLOG.md` count M22.19.

M22.26 is the owner's look at the "People" screen. Four things were wrong: the face tiles carried two
worded buttons where the owner asked for icons (an empty tick circle for "pick", a crossed head for
"not him"), the group list sat in the left panel while the right panel showed the file card that this
screen does not need, the group rows had no picture of the person, and the ribbon's "Tile / Rows /
List" switch did nothing because `draw_face_cell` never reads `CellStyle`. The tile now has two round
24 px targets drawn over a dark scrim so they read on any crop: the tick circle fills with the accent
and shows the tick once the face is picked, the crossed head is drawn only inside one group — in "All
people" there is nothing to split off — and both carry their translated hint instead of a word
(`tile_icon_target`, `Icon::Pick`, `Icon::NotHim`). The right panel of the screen is the group list now
(`faces_panel`): the same 44 px header band as the details panel, the face glyph and "Groups" but no
"×" — the list is content, not a toggle — then one scroll with "All people · N" and a row per group:
the "together" tick, the best face of the group as its icon (`face_avatar`, the same texture cache the
tiles use, the face glyph while a crop is missing) and the name with its photo count. The list left
the left panel, which keeps the threshold, the pass, "Rebuild groups" and the together search; below
1200 px the list falls back into the left panel the way the file card does. The details toggle of the
top strip is not drawn on this screen and the ribbon keeps no cell-view switch there. `cargo test`
310, `cargo test --test source_language` 3, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors; the window lives through `timeout 6`. On a copy of the real DB
(2232 files, 2498 faces in 617 groups) the screen costs p50 10.27 ms / p95 12.16 ms in the dark palette
and 9.61 / 11.08 ms in the light one — up from the 8.07–8.49 ms of M22.9, which is the price of the
617-row list with a face icon on every row, still inside the 16.7 ms of a 60 fps frame. The new test
`the_faces_screen_keeps_its_list_in_the_right_panel` checks that "Groups" and "All people · 2" are
drawn at x ≥ 960 of a 1240 px window and that "Tile", "Rows", "List" and "Details" are not drawn on
the screen at all; the two existing screen tests lost the "not him"/"pick"/"picked" words and now
check that those words are gone.

**Documents.** `docs/UI.md` § Layout (the ribbon, the right panel, the one-scroll rule), § Metrics
(the face tile), § Screens (the People row), the false-merge bullet and the wording list; `plan/I18N.md`
(the face tile labels are hints now); `docs/ARCHITECTURE.md` § Measurements (the M22.26 row);
`plan/M22-ui-spec.md` §6 M22.26; this file and `plan/BACKLOG.md` count M22.26.

M22.27 is the owner's word about the trash: the "restore" button on a trashed tile should be an icon.
The tile and the list row now carry the same round 24 px target a face tile has — the dark scrim, the
accent on hover, the restore glyph (`tile_icon_target`, now shared with M22.26, and the thin
`restore_icon` wrapper) — and the word moved into the hint, translated: "Restore: back into the usual
views — the file was untouched on disk". The rest of the screen did not change: "Restore all" keeps
its word, "Empty the trash (N)" keeps the one `danger` border, and a click on the target no longer
selects the row or the tile as well. The name row of the list gained the room the 70 px word took:
`right` is 40 px in the trash instead of 96. `cargo test` 310, `cargo test --test source_language` 3,
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors; the
window lives through `timeout 6`. The trash tests now check that the word "restore" is not drawn on
the screen at all, and the button guard lost its exception for it.

**Documents.** `docs/UI.md` § Layout (the word-only targets), § Metrics (the Trash row),
§ Screens (the Trash row) and the wording list; `plan/I18N.md` (the trash hint); `plan/M22-ui-spec.md`
§6 M22.27; this file and `plan/BACKLOG.md` count M22.27.

M22.28 is the owner's look at the full screen: no visible close target, the face boxes always on, and
a face told nothing about its other photos. The header now ends with the mock-up's 22 px "×" right of
the position counter (`Icon::Close`, the hint "close the full screen — Esc"); "Back to the grid" stays
as the worded way back. The boxes became a tool: "Show faces" in the tools row with the face
silhouette, off by default, disabled with the hint "no faces found in this file" while the model found
none. Every box is a click target now — `paint_face_chips` returns the pressed face id and
`db::FaceBox` grew `id` and `cluster_id` — and a click opens the 280 px right column: the same 44 px
band with the face glyph, the name of the group and a "×", the count "N photos", then every photo of
that face, oldest first (`App::face_focus_for`), as 64×48 rows with name, date and size; the frame on
screen carries a 1.5 px accent. A click on a row opens that photo in place (or rebuilds the viewer
when the current walk does not hold it), a click on the empty part of the frame or the panel's "×"
closes it, and paging closes it too — another file is another face. An ungrouped face lists only the
frame and says "This face is not in a group yet." `cargo test` 311, `cargo test --test source_language`
3, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors;
the window lives through `timeout 6`. The old test `the_full_screen_marks_the_faces_over_the_frame`
became `the_full_screen_hides_the_face_boxes_until_asked` (off by default, the word turns them on,
the turn keeps them); `a_picked_face_lists_its_photos_in_the_right_panel` checks the chronological
list of a group, the panel texts and the ungrouped case.

**Documents.** `docs/UI.md` § Screens (the full-screen rows, the new face panel), § Interaction (the
two new ways into faces) and the counter list; `plan/I18N.md` (the viewer strings of M22.28);
`plan/M22-ui-spec.md` §6 M22.28; this file and `plan/BACKLOG.md` count M22.28.

M22.29 is the owner's look at an album cover: the mosaic of previews must not show a photo at its own
size with margins around it — the previews should fill their cell. The mosaic kept `paint_thumb`'s
fitted whole preview (M22.21, M22.15's rule), so a 16:10 cover of 4:3 photos left a band inside every
cell at once. `paint_cover_mosaic` now paints through `paint_thumb_as(..., ThumbFit::Filling)`: the
preview covers its cell edge to edge and the sides that do not fit are cut evenly — the centring crop
of the grid tile (`cover_rect`), no stretch and no margins, the `canvas` showing only through the 2 px
seams. The crop would square the corners of the well, so the mosaic ends with
`round_preview(ui, rect, RADIUS_CTRL, bg, true)` — `bg` is the tone under the well, `card` on an album
card, `canvas` in the list row — and both looks share the one call. Refused: a square cover, a "cover
crop" setting, more than four cells; the fitted whole preview stays everywhere else — the calendar,
the series strip and the file card. `cargo test` 311, `cargo test --test source_language` 3,
`cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors; the
window lives through `timeout 6`.
`the_album_cover_paints_four_previews` also checks that each of the four painted rectangles covers
its cell, so the margins cannot come back unnoticed.

**Documents.** `docs/UI.md` § Interaction (the Albums bullet) and § Metrics (the album card and the
album list row); `plan/M22-ui-spec.md` §6 M22.29 and §7; this file and `plan/BACKLOG.md` count M22.29.

## M25.1 — the tag filter accumulates (2026-11-26)

The owner's first task of the M25 review: the tag filter must accumulate, and a reset stands where the
filter is set instead of a permanent "all tags" cell. Done in `crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; the DB
schema, the archive and the originals are untouched.

- **The set.** `App::tag_filter: Option<String>` became `tag_filters: Vec<String>`, kept sorted and
  without duplicates (`tag_picked`, `toggle_tag`, `clear_tag_filters`). `filtered()` demands every
  picked tag above that tag's own threshold (AND); a word that exists both as a CLIP tag and as an own
  tag still matches both. `PickScope.tag` became `Vec<String>`, so a change of the set drops the
  selection with the same reason in the status.
- **One rule in every cloud.** The panel chips, the AI tags and the own tags of the file card and the
  chips row above the grid all add on the first click and remove on the second. The card chips say
  "add this tag to the filter" / "remove this tag from the filter"; the panel and the chips row carry
  one chip per tag.
- **The reset.** The "all tags" chip is gone. The cloud sits under a caps "Tags" heading whose right
  edge carries a bare 20 px `Icon::Close` target ("reset the tag filter"), drawn only while at least
  one tag is picked — the folder block's "+" pattern (`tags_heading`). Each "×" of the chips row
  removes exactly its own tag, "Reset" clears them all.
- **The numbers.** A chip still counts the photos that carry this tag alone above its threshold, not
  the size of the intersection — "this click shows N photos" stays true and the row does not move on
  a click. The "all tags" percentile left with the chip: `App::top_scores`, `embed::max_score` and
  `embed::top_score_distribution` are removed, and the empty grid names one tag as before or says
  that no photo carries all the picked tags.

Checks: `the_panel_tag_cloud_accumulates_the_filter` (a click adds, a second click removes, the grid
keeps only the photo with both tags, the two "×" of the chips row and "Reset"),
`the_reset_beside_the_tags_heading_clears_the_filter` (no 20 px target while the filter is empty, a
press clears the set), the extended `a_click_on_a_tag_in_the_card_filters_the_photos` (the second tag
joins the filter, the second click removes one) and the updated
`the_tag_chips_do_not_jump_when_a_tag_is_picked` (the same chips in the same places, no "all tags");
`cargo test` 313 passed + 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors. A headless 1240×840 frame draws both chips and the chips row
in the test.

**Documents.** `docs/UI.md` § Interaction (the card chips and the left panel), the grid row of
§ Screens and § Metrics; `plan/M22-ui-spec.md` §6 M22.17; `plan/I18N.md`; this file and
`plan/BACKLOG.md` count M25.1 done and M25.2 next.

## M25.2 — the year cloud: five chips, a "…" for the older years (2026-11-26)

The owner's second task: the years must stay short and dense, the "…" must be a filter and not an
expander, and "All years" must stay. Done in `crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; the DB schema, the
archive and the originals are untouched.

- **The filter is its own.** `App::year_filter: Option<YearPick>` (`YearPick::Year` /
  `YearPick::Older(bound)`) is matched against the prefix of `taken_at`; `set_year` replaced
  `pick_year`, so the year no longer writes into the path/date field — a typed word survives a click
  (the M25.3 half of the split is done here). `PickScope.year` follows, and a change of the pick
  drops the selection with "the year filter changed".
- **The cloud.** `year_counts` returns every year of the index; the block takes the five newest as
  18 px chips (`cloud_chip`/`year_chip`, the tag chip's geometry with `YEARS_CHIP_H`) and, only when
  older years exist, a sixth "…" chip that filters exactly those years (`YearPick::Older`, the
  oldest year of the cloud as the boundary). No number is drawn in a chip: the hint says
  "2019 · 1 234 files" through `i18n::count`, and the "…" hint adds "older than 2020 · N files ·
  2004–2019" (`years_range`). "All years" is drawn only while a pick is on and clears either kind;
  a second click on the picked chip clears it.
- **The chips row.** "year: 2019 ×" or "older than 2020 ×" (`FilterClear.year`), each "×" clears the
  year only and leaves the path word and the tags alone.

Measured on the corpus (2232 files, 10 years, a 1240×840 headless frame, release): the "YEARS"
heading at y 593, the first chip at 618.5, the "…" at 648.5, the cloud ends at 666.5 and the pinned
"Summary" starts at 692 — every chip is seen without a scroll, and the cloud is 13.5 px shorter than
M22.3's 680 px year block. The measurement is repeatable:
`PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db cargo test --release -- --ignored
panel_years_measurement --nocapture`.

Checks: `the_years_cloud_keeps_five_and_filters_the_older_ones` (five chips and "…", no 2019/2004 in
the cloud, no number inside a chip, the "…" narrows the grid to 2004–2019, the chips row names the
pick, a second click clears it, "All years" is drawn only while a pick is on and clears it), the
reworked `a_year_click_narrows_the_date_filter` (every year counted, the year is its own filter, a
typed path word survives the click) and the updated
`the_years_block_draws_the_newest_five_with_counts` / `the_left_panel_fits_the_years_above_the_summary`;
`cargo test` 314 passed + 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Interaction (the left panel), the "One year" row of § Findable, the
grid row of § Screens and the "Year chip" row of § Metrics; `plan/M22-ui-spec.md` §6 M22.3
(superseded in part); `plan/I18N.md`; this file and `plan/BACKLOG.md` count M25.2 done and M25.3 next.

## M25.3 — the path/date field explains itself (2026-11-26)

The owner's third task: know what the field compares before typing into it, and let the year stop
living in it. The split itself landed with M25.2 (`set_year` writes `App::year_filter`, not `query`,
and the chips row draws the word and the year as two chips with two "×"); this task adds the words.
Done in `crates/photocat-ui/src/app.rs`, `crates/photocat-core/src/i18n/` and `docs/UI.md`; no schema, no archive, no originals.

- **The tooltip.** `PATH_DATE_HINT` — one constant used by the field and by the test — says the typed
  text is a case-insensitive part of the file path or of the ISO date, with the two examples
  "2024-05" and "vacation", and that a search by what is on the photo lives in the top bar under
  "Semantic / By text". The hint `2024-05, vacation` stays; the label stays "Search by path or date".
- **The document.** `docs/UI.md` gained a § Filters subsection: the field is literal, the year cloud
  is its own filter, and the content search is another field.

Check: `the_path_word_and_the_year_are_two_filters_with_two_crosses` — with "vacation" typed and
2024 picked only `vacation-c.jpg` passes, both chips are drawn ("path/date: vacation ×", "year: 2024
×"), each "×" removes exactly its own filter, and the tooltip is in `PAIRS` and reads in Russian.
`cargo test` 315 passed + 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Filters and the "Filter by path/date" row of § Findable; `plan/I18N.md`;
this file and `plan/BACKLOG.md` count M25.3 done and M25.4 next.

## M25.4 — "No date" and "No preview" are filters (2026-11-26)

The owner's fourth task: the two numbers of the summary become two filters, and the preview count
stops lying after a cache cleanup. Done in `crates/photocat-ui/src/app.rs`, `crates/photocat-data/src/storage.rs`, `crates/photocat-engine/src/index.rs` and
`crates/photocat-core/src/i18n/`; no schema change (`SCHEMA_VERSION` is not bumped), no archive, no originals.

- **Two chips.** Under the kind row, "No date · N" and "No preview · N" — the 20 px chip of a tag
  (`toggle_chip`), the picked one on the accent, dimmed and dead at zero (`Sense::hover` and
  `text_dim`). Their counts are over the whole index, never over the current filter.
- **Honest "no preview".** A file passes when `files.thumb IS NULL` **or** the preview it names is
  not on disk: `App::previews_missing` is filled by `refresh_missing_previews` once per `reload`,
  so the filter does not stat the cache on every frame. The hint names the four causes (HEIC/AVIF,
  a broken file, a video without a cover, cleared previews) and the way back (index the folder
  again).
- **The filters narrow together.** `filtered()` applies both on top of the rest; the chips row
  draws "no date ×" / "no preview ×" and each "×" removes only its own; `PickScope` carries both
  fields, so a change drops the selection with "the no-date and no-preview filters changed".
- **A cleared cache heals.** `storage::clear_thumbs(db_path)` now calls `forget_thumbs`, which runs
  `UPDATE files SET thumb = NULL`: `index::can_skip` asks that column, so the next pass reads the
  file again and rebuilds the preview — the `docs/ARCHITECTURE.md` § Indexing flow promise is true
  now instead of "until a re-index".
- **The summary stops repeating them.** "No date:" and "No preview:" left `stats_block`; their
  numbers are the chips now, and the old "No preview:" counted `thumb IS NULL` only, which would
  have drifted from the honest chip. The rest of the summary goes in M25.5.

Tests: `the_no_date_and_no_preview_chips_filter_the_grid` (the counts over the whole index — one
file without a date, two without a preview, one of them a preview missing from the disk —, a click
narrows, both together leave only the file with neither, each "×" of the chips row removes its own,
a chip at zero does nothing) and `a_cleared_preview_makes_the_file_processed_again`
(`forget_thumbs` then `can_skip`). `cargo test` 317 passed + 3 guard tests, `cargo clippy
--all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors.

The two chips cost the pinned part 28 px. The panel budget test (`the_left_panel_fits_the_years_
above_the_summary`) still holds, but at the 840 px minimum the last control of the duplicates block
needs a scroll, so the duplicates translation test now draws a 1240×1000 frame; M25.5 gives the
panel 40 px back.

**Documents.** `docs/UI.md` § Filters (the two chips and the four causes), § States (the chips row),
§ Metrics (the filter toggle chip); `docs/ARCHITECTURE.md` § Indexing flow and the `thumb` column;
`plan/I18N.md`; this file and `plan/BACKLOG.md` count M25.4 done and M25.5 next.

## M25.5 — the summary leaves the left panel (2026-11-26)

The owner's fifth task: no doubled numbers and no block that only repeats the status bar. Done in
`crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; no schema, no archive, no originals.

- **The block is gone** with both of its callers: the pinned `Panel::bottom("left-stats")` of a wide
  window and the copy after the file card in a narrow one. `stats_block` is deleted; `stat_row`
  stays for the storage pane.
- **The numbers.** Files and size were already in the status bar; "no date" and "no preview" are the
  M25.4 chips now, computed over the whole index; "videos without a cover" and the line "press
  “Index” — ffmpeg will create the covers" moved into the "No preview" hint, as the task asked.
  Nothing is printed twice.
- **The strings leave the table:** `Summary`, `Files:`, `Size:`, `No date:`, `No preview:`, `Videos
  without a cover:` and the ffmpeg line are removed from `PAIRS` — a dead key is a label nobody can
  see.

Measured on the corpus (2232 files, 10 years, 1240×840 headless frame, release):
`panel_years_measurement` now prints the years heading at y 629, the first chip at 654.5, the "…"
at 684.5, the cloud ends at 702.5, the model block starts at 717 and the bottom strip at 812. The
40 px the summary took went to the scrolling part: before M25.5 the model block at 717 would have
sat under the pinned summary at 692. One honest tail: the tag cloud inside the model block is still
about 13 px below the strip at 840 px — M25.6 makes the cloud the first block of the scroll, and
its acceptance asks for exactly that, so the cloud enters the frame there.

Checks: `the_left_panel_fits_the_years_and_the_model_block` (no "Summary"/"Files:"/… in either
language, every year chip above the strip, the model block below the cloud and on screen, "All
years" on the same row after a pick), the updated `english_translates_the_left_panel` (no summary
lines, the two chips instead); `cargo test` 317 passed + 3 guard tests, `cargo clippy --all-targets`
clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Layout (the left panel), § Findable (the panel budget), § Metrics
(the "Summary row" removed), § Screens (the grid, the narrow window); `plan/I18N.md`; this file and
`plan/BACKLOG.md` count M25.5 done and M25.6 next.

## M25.6 — the threshold is pinned, the cloud opens the scroll (2026-11-26)

The owner's sixth task: the threshold must not scroll away from the chips it cuts, and the left
panel must stop being a second settings screen. Done in `crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; no schema,
no archive, no originals.

- **The pinned block.** `threshold_block` draws "Filter threshold", the 0–100% slider (its
  percentage inside the `custom_formatter`), the "few tags (N files) — the percentile is noisy"
  note and "no tag passes the threshold — lower the slider", in the pinned part of the panel under
  the two "missing" chips and directly above the scroll. The tooltip keeps the percentile
  explanation and adds that the cloud below counts the photos that pass the cut, tag by tag.
- **The cloud opens the scroll.** The `Tags` heading with its reset and the chips come first, then
  the years cloud, then the view context, then the model and text blocks. M22.3's "the years open
  the scroll" is undone on purpose; the slider and its chips never leave each other.
- **No second settings screen.** `model_block` keeps the model state, "Compute tags", the
  confident-tag line and the free-search line; the cloud, the threshold and the "Model settings"
  button left it. The model's path, size limit and choice live only in "Settings → AI model".

Tests: `the_left_panel_pins_the_threshold_above_the_tag_cloud` (at 840 px the threshold and the
"Tags" heading are on screen, the cloud below the slider, no "Model settings" in either language,
no "Summary"), `the_threshold_stays_put_while_the_tag_cloud_scrolls` (24 frames with a wheel notch
over the panel: the threshold keeps its y, the years under the cloud move up), and a `fake_model_dir`
helper so the cloud tests do not depend on the machine's cache; the years tests point the models
folder at a never-downloaded one. `cargo test` 318 passed + 3 guard tests, `cargo clippy
--all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors.

Measured on the corpus with `panel_years_measurement`: at 1240×840 the pinned threshold is at
y 621 and the "Tags" heading at 685.5, with the years and the model block below the strip (812); at
the owner's 1240×1021 the "Years" heading lands at 941 and the strip at 993. The cloud-first order
costs the years their old place at the top, which is the price of the task's own order; the owner's
window still shows the cloud and the years without a scroll.

**Documents.** `docs/UI.md` § Layout (the left panel), § Findable (the threshold row, the models
row), § Interaction (the cloud and the threshold), § Metrics (the grid description), § States (the
model not downloaded); `plan/I18N.md`; this file and `plan/BACKLOG.md` count M25.6 done and M25.7
next.

## M25.7 — the two archive buttons explain themselves (2026-11-26)

The owner's seventh task: "Start indexing" and "Refresh" must say what they do before a click.
Done in `crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; no schema, no archive, no originals.

- **`INDEX_HINT`.** The "Start indexing" tooltip walks the folders and reads only new and changed
  files — the path, the size and the modification time decide (`index::can_skip`), computes the
  hash, the date, the dimensions, the sharpness and a 320 px preview, gives a video its cover
  through `ffmpeg`, writes to the cache only (the database and the previews), never to the archive,
  and can be stopped and resumed.
- **`REFRESH_HINT`.** The "Refresh" tooltip re-reads the database into the window (`App::reload`),
  reads no file, indexes nothing and changes nothing; it is for a change made by the CLI or in
  another window.
- **One source.** Both strings are consts used by the button and by the test, so the wording cannot
  drift from the test unnoticed; both go through `t()`.

Test: `the_two_archive_buttons_carry_their_hints` — both hints are in `PAIRS`, read in Russian, and
still name the skip rule ("the path, the size and the modification time"), the untouched archive
("never the archive") and the read-free refresh ("reads no file"). `cargo test` 319 passed + 3
guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `cargo test --test
source_language` 3, `rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Layout (the left panel's catalog block) and the "Folder, Index,
Refresh" row of § Findable; `plan/I18N.md`; this file and `plan/BACKLOG.md` count M25.7 done and
M25.8 next.

## M25.8 — the state word moves into the status bar (2026-11-26)

The owner's eighth task: "Synced" looked like a synchronisation feature. Done in `crates/photocat-ui/src/app.rs` and
`crates/photocat-core/src/i18n/`; no schema, no archive, no originals.

- **The pill is gone.** `top_bar` no longer reserves or draws the state pill; `SEARCH_MAX_W` grew
  from the mock-up's 576 to 646 px — the English pill's measured ~70 px (its 28 px box plus the
  8 px gap) went to the search field, which stays centred between the mark and the tools.
- **The status bar carries the state.** `App::running_passes` names the seven passes with the same
  strings `pass_rows` prints — `Indexing`, `People`, `Trash`, `Export`, `Integrity` through `t()`,
  `CLIP` and `OCR` as names — and `state_word` returns that name, `{} passes` for two or more, or
  `None`, in which case the bar keeps the last status message exactly as before. The dot and the
  word carry `PASS_HINT`, which lists all seven and says their progress rows and "Stop" are in the
  top strip under the search field.
- **Dead code leaves.** `busy` and `sync_word` are gone with the pill, and `Synced`/`Syncing` left
  `PAIRS`.

Tests: `the_status_bar_names_the_running_pass` (no pill in the first frame; a channel on `rx` →
"Indexing"; a second on `ocr_rx` → "2 passes"; both closed → the last message), and
`the_search_field_took_the_room_of_the_state_pill` (a 646 px well frame in the strip, no state
pill), plus the updated `english_translates_the_window_shell`. `cargo test` 321 passed + 3 guard
tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `cargo test --test source_language`
3, `rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Layout (the top strip), § Metrics (the top strip), § Wording (the top
strip and the new status-bar line); `plan/I18N.md`; this file and `plan/BACKLOG.md` count M25.8 done
and M25.9 next.

## M25.9 — the location row: the coordinates, and the place-name question (2026-11-26)

The owner's ninth task: the card shows what the photo itself knows about its place, and the missing
half is named instead of faked. Done in `crates/photocat-ui/src/app.rs`, `crates/photocat-core/src/i18n/` and `docs/DECISIONS.md`; no
schema, no archive, no originals, no network.

- **The row.** "Location" keeps the two EXIF coordinates to five decimals and gains a 20 px copy
  target (the hint "copy the coordinates"); a press copies "55.75580, 37.61730" to the clipboard and
  says "coordinates copied" in the status bar. A file without GPS shows no row at all.
- **The hint.** `LOCATION_HINT` says EXIF carries the coordinates only, that a place name needs a
  reverse geocoder, that the network is forbidden by §1 of `AGENTS.md`, and that an offline data set
  is a dependency and an ADR.
- **The open question.** ADR 0049 records the three options for the owner: no place name (today),
  an offline data set (size, licence, coverage — country, region or city), or a lookup by an explicit
  click that sends the coordinates and therefore needs a change of the §1 rule. No map link and no
  network call in this task.

Test: `the_location_row_shows_and_copies_the_coordinates` (a photo with GPS draws "LOCATION", the
five decimals and a copy target that sets the status and issues the copy; the same photo without GPS
draws no row). `cargo test` 322 passed + 3 guard tests, `cargo clippy --all-targets` clean,
`check.sh` 55 checks, `rust-analyzer diagnostics .` 0 errors.

**Documents.** `docs/UI.md` § Interaction (the location row) and the file card row of § Screens;
`docs/DECISIONS.md` ADR 0049; `plan/I18N.md`; this file and `plan/BACKLOG.md` count M25.9 done and
M25.10 next.

## M25.10 — the calendar's years and months layers (2026-11-26)

The owner's tenth task: "Year" must show years, "Month" the twelve months of the picked year. Done in
`crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; no schema, no archive, no originals.

- **The years layer.** The "Year" tab draws one card per year of the archive, newest first, in rows
  of four: the year, its counter, a 16:10 cover of the year's first snapshot fitted whole, a volume
  bar against the fullest year and the size, under the caps line "THE YEARS OF THE ARCHIVE" with the
  number of years · files · size. A click picks a year, a double click opens its months.
- **The months layer.** The twelve month cards that "Year" drew before moved to "Month" — counters,
  covers, volume, sizes, the "12 MONTHS OF <year>" line and the facts of the year — and the month's
  day grid left with them (the week and day layers keep their old code until M25.11). Both layers
  paint their cards through `paint_arch_card`, so they cannot drift apart.
- **Navigation and facts.** The ribbon facts name the layer ("the years of the archive", "2024");
  the arrows step by the layer's own unit — a year inside the archive's range (`year_bounds`), a
  month with files; "Today" sets today's year and month and lands on the months layer.
- **Two repairs.** `i18n::count` gained the `year` noun; and `tag_counts` now computes one threshold
  per label instead of twice per frame — the pinned threshold of M25.6 and the cloud both call it, and
  the calendar measurement caught the double cost (8.82 ms before, 4.63 after).

Tests: `the_years_layer_draws_the_archive_years_and_drills_on_a_double_click` (three years newest
first, a click picks, a double click opens the months), the reworked
`the_month_layer_draws_twelve_months_with_counts_and_sizes`,
`the_picked_month_and_day_are_framed_in_the_accent` (a year card, a month card, a day cell),
`an_empty_year_offers_the_nearest_month_with_files` and `english_translates_the_calendar`. `cargo
test` 323 passed + 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors.

Measured on the corpus (2232 files, 10 years 2016–2026, 1240×840 headless frames, release): the years
layer p50 4.63 ms (216 fps), p95 4.91; the months layer p50 4.69 ms (213 fps), p95 5.17; the oldest
card at y 436, so every card fits the window; the grid scroll re-measured in the same pass p50
5.72 ms (175 fps), p95 6.14 — against M22.5's 5.56 / 5.85 and M22.2b's 6.4–6.7, so the M25 panel
rework costs the frame nothing once the double threshold is gone.

**Documents.** `docs/UI.md` § Interaction (the calendar), § Screens (the calendar), § Metrics (the
calendar cell), § States (an empty year); `docs/ARCHITECTURE.md` § Measurements; `plan/I18N.md`; this
file and `plan/BACKLOG.md` count M25.10 done and M25.11 next.

## M25.11 — the calendar's week and day layers (2026-11-26)

The owner's eleventh task: "Week" must show the weeks of the month, "Day" the seven days of the
week. Done in `crates/photocat-ui/src/app.rs` and `crates/photocat-core/src/i18n/`; no schema, no archive, no originals.

- **The weeks layer.** `weeks_of_month` returns the Mondays of the 4–6 weeks that touch the picked
  month (the first may start in the previous month); each tile carries `week_range` ("12–18 May",
  "29 Apr – 5 May" across months), the counter, the size, the first snapshot as the cover and a
  volume bar against the fullest week, painted through the same `paint_arch_card` as the year and
  month cards. A click picks the week, a double click opens its days.
- **The days layer.** Seven tiles Monday–Sunday of the picked week — the weekday, the date, the
  counter, up to three thumbnails and the volume bar. A click (or a double click, which ends the
  drill-down) puts that day's photos into the list below; the old `draw_cell` day grid is gone, and
  the day strip is now drawn under every layer.
- **Facts and navigation.** The ribbon facts name the layer ("May 2024", "12–18 May"); the arrows
  step by a week and by a day, and "Today" keeps the layer it is on.

Tests: `the_week_tiles_cover_the_month_exactly_once` (May 2024 five weeks, February 2024 five,
January 2023 six; every day of the month lies in exactly one tile) and
`the_day_layer_shows_the_week_and_opens_a_day_below` (Mon…Sun and 29.04/01.05/05.05, a click on the
1st puts its two photos below), plus the week/day parts of `english_translates_the_calendar`.
`cargo test` 325 passed + 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`rust-analyzer diagnostics .` 0 errors.

Measured on the corpus (2232 files, 1240×840 headless frames, release): the weeks layer p50 4.44 ms
(225 fps), p95 4.58; the days layer p50 4.61 ms (217 fps), p95 4.74. All four calendar layers now
cost the same 4.4–4.6 ms.

**Documents.** `docs/UI.md` § Interaction (the calendar), § Screens (the calendar), § Metrics (the
calendar cell); `docs/ARCHITECTURE.md` § Measurements; `plan/I18N.md`; this file and
`plan/BACKLOG.md` count M25.11 done and M25.12 next.

## M25.12 — the photos of the period obey the cell view (2026-11-26)

The owner's twelfth task: the "Tile / Rows / List" switch must work on the calendar, on the photos
under the period. Done in `crates/photocat-ui/src/app.rs`; no schema, no archive, no originals.

- **The period block.** Under the tiles of every layer stands exactly the files of the picked period,
  drawn by `draw_files` with `cells.cell_style` — the ribbon's cell view: the year's files on the
  years layer, the month's on the months layer, the week's on the weeks layer, the day's on the days
  layer. Above them a heading in the words of a month heading ("2024", "May 2024", "12–18 May",
  "Wed, 01.05.2024") with "· N files, size". Only the day layer keeps the time in the caption
  instead of the repeated date.
- **The fixed strip is gone.** `day_strip` and the day-only `draw_cell` grid left; "No date" stays a
  collapsible group at the bottom of every layer; the calendar keeps its one `ScrollArea`, so the
  photos scroll together with the tiles. An empty period says "No files in this period.".

Tests: `the_calendar_photos_are_exactly_the_periods` (four layers × two cell views: the drawn names
are exactly the period's files, and the list draws "date · size" where the tile caption does not) and
the reworked `the_day_layer_shows_the_photos_of_the_day_in_the_cell_view` (the day in the list with
the time, the same files in the tile view, an empty day says so). `cargo test` 326 passed + 3 guard
tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .` 0
errors.

Measured on the corpus with the photos under the tiles (2232 files, 1240×840, release):
years p50 4.62 ms (216 fps), p95 5.46; months 4.83 (207 fps); weeks 4.66 (214 fps); days 13.66 ms
(73 fps), p95 14.82 — the day layer is the heaviest because its period can hold a whole busy day of
tiles, and it still stays inside the 16.7 ms of a 60 fps frame; the year layer, the acceptance's
case, costs 4.62 ms with all of the year's files below it.

**Documents.** `docs/UI.md` § Interaction (the calendar), § Screens (the calendar photos of the
period), § Metrics, § States (the drill-down); `docs/ARCHITECTURE.md` § Measurements; `plan/I18N.md`;
this file and `plan/BACKLOG.md` count M25.12 done and M25.13 next.

## M25.13 — "Text on the photo" moves where OCR is expected (2026-11-26)

The owner's last task of the M25 review: the left panel stops carrying a feature used once a month.
Done in `crates/photocat-ui/src/app.rs`, `crates/photocat-core/src/i18n/` and `docs/UI.md`; no schema, no archive, no originals.

- **The panel loses the block.** `ocr_block` is gone from the left panel; the scroll now goes tag
  cloud → years → model block → (the file card in a narrow window).
- **A new pane.** `SettingsTab::Text` ("Text on photos", the eighth tab, the text-fields icon) holds
  the candidate rule, the `tesseract` row (path, version, "without it"), "Check and save the
  programs", the recognized counts and "Recognize documents (N)" / "Resume (N)" / "Stop", with one
  honest line when tesseract does not start. `tesseract` left "External tools", which keeps
  `ffmpeg`/`ffprobe`; both panes share `App::tool_row`.
- **The card button stays**, and the OCR progress row with its Stop is untouched.
- **"By text" points at the pane** when nothing is recognized: `no recognized text yet — run it in
  Settings → Text on photos`.

Tests: the new pane is checked in `english_translates_the_settings_panes` (its labels, the honest
line, `tesseract` no longer in the external tools) and `english_translates_the_left_panel` now lists
"Recognize documents" among the words that must not be in the panel. `cargo test` 326 passed + 3
guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks, `rust-analyzer diagnostics .`
0 errors. The pass is the same `start_ocr(None)` call; it was not run on the owner's archive from
this session (that would write OCR rows to his DB), so the "357 candidates from the pane" is the
unchanged candidate query, and the corpus pass stays the owner's check.

**Documents.** `docs/UI.md` § Layout (the left panel), § Screens (the settings dialog), § States (no
tesseract); `plan/I18N.md`; this file and `plan/BACKLOG.md` close the M25 review.

## M24.4 — the Windows release and the folder picker on a Windows disk (2026-11-26)

The owner asked for a portable Windows build and then reported what a build cannot fix: in the
folder picker he could not reach another disk — it offered only `C:` — and the dialog felt foreign on
Windows. Done in `crates/photocat-ui/src/app.rs`, `crates/photocat-data/src/db/`, `Cargo.toml` and the documents; nothing touches the
archive or the schema.

- **The build.** `x86_64-pc-windows-msvc`, linked on the Linux machine with `cargo xwin`, `clang-cl`
  and `lld-link` against the xwin CRT/SDK. ONNX Runtime is statically linked into the 58 MB exe;
  `DirectML.dll` and the four VC++ runtime DLLs travel in the folder. `tokenizers` is taken without
  `esaxx_fast`: its C++ object forces `/MT` while ONNX Runtime is `/MD`, and the linker refuses the
  mix — the pure-Rust suffix array is used instead (ADR 0050).
- **The portable folder.** `/home/alx/rdp-share/photocat`: the exe, the DLLs, a Russian
  `ПРОЧТИ-МЕНЯ.txt`, `photocat.cmd` and `photocat-gl.cmd` (the OpenGL fallback). The launcher sets
  `PHOTOCAT_CACHE` to `data\`, a new override in `db::cache_dir`, so the database, previews, faces
  and models stay next to the binary; the GUI also frees its console (`FreeConsole`) once it starts.
- **The picker.** An editable "path to a folder" field with "Go" (Enter works), and on Windows a row
  of drive buttons from `GetLogicalDrives`. The parent of a drive root is `None`, so before this a
  Windows user was locked to the one disk the picker opened on; "not a folder" is said in the dialog
  instead of failing silently. The built-in picker stays — no system dialog and no new dependency.

The first build of the picker had a defect the owner saw at once: the dialog asked for
"available width − 90" and, because a modal sizes itself to its content, it grew by its own padding
on every frame — with the mouse moving, an endless widening. The field and the dialog now have fixed
widths (560 / 440), the list fills its column and the rows wrap; a source guard
(`the_folder_picker_never_uses_the_available_width`) fails if `available_width` comes back into the
picker.

Checks: `cargo test` 329 passed + 3 guard tests (including
`the_folder_picker_lists_folders_and_navigates`, `the_folder_picker_keeps_its_width_while_the_mouse_moves`
and the source guard), `cargo clippy --all-targets` clean, `check.sh` 55
checks, `cargo test --test source_language` 3. The exe under Wine: `--help`, `doctor`, `settings`,
`index` of three images (3/3, 0 errors), `stats`, and the GUI with `WGPU_BACKEND=gl` — D3D12 shader
compilation is a Wine limitation, not a Windows one; the portable launcher wrote `data\photocat.db`.

**Documents.** `docs/DECISIONS.md` ADR 0050; `docs/ARCHITECTURE.md` § Cross-platform; `docs/UI.md`
§ Screens (the folder picker); `plan/I18N.md`; this file and `plan/BACKLOG.md` § M24.4.

## M26.12 (part 1) — the Lumix MJPEG video plays in the built-in player (2026-11-26)

The owner's reason was exact: `photocat.exe play "D:\...\P1050016.MOV" --decode-only` printed
`no decoder for Jpeg: no decoder found for codec mjpeg`. The file is a Panasonic Lumix Motion JPEG
in a QuickTime container with PCM sound (`sowt`); the rff family shipped an MJPEG codec
(`rff-codec-jpeg`) and a PCM one (`rff-codec-pcm`), but neither was a dependency.

- **Dependencies.** `rff-codec-jpeg` and `rff-codec-pcm` (both Apache-2.0) are registered in
  `player::codec_registry`; ADR 0031 has the rows and what we would do without them (the Lumix
  videos go to the external player, the sound is lost).
- **The PTS fallback.** The MJPEG decoder is a still-picture decoder and returns frames without a
  PTS; `video_loop` now takes the packet's PTS when the frame has none — otherwise every frame
  would land at 0 s. Harmless for H.264/HEVC, which carry their own.
- **Checked.** A generated MJPEG/`yuvj420p` MOV with PCM `sowt` (the Lumix layout): Linux 90 frames
  in 2.97 s (30.3 fps), 27.8 fps with sound; the Windows exe under Wine 90 frames in 2.99 s
  (30.1 fps), the last PTS 2.97 s; `the_registry_holds_the_codecs_of_the_archive` holds H.264, HEVC,
  AAC, JPEG and PCM. The Windows release is rebuilt (59 MB) and copied to the shared folder.
- **Still open in M26.12:** the automatic `ffplay`/system-player launch must go — the viewer will
  name the reason and offer the external player only behind an explicit button. The owner's Lumix
  files no longer take that path, because the built-in player opens them now.

**Documents.** `docs/DECISIONS.md` ADR 0031; `docs/ARCHITECTURE.md` § the player's codecs; `AGENTS.md`
§8; `plan/BACKLOG.md` § M26.12.

## M26.12 (part 2) — the built-in player is the only player; an external one is a press (2026-11-26)

The automatic `ffplay`/system-player launch is gone. On `Player::open`'s error `start_video_playback`
starts nothing: it keeps the reason in `App::video_error` and the viewer's frame area becomes a card
on the `card` tone — a warning glyph and "The built-in player cannot open this video" at 14 px, the
file name in mono 11, the reason (the container or codec from the real error) and three worded
actions: "Copy the reason", "Play with ffplay in a separate window" (offered only when
`tools::find_ffplay` finds a sibling of `ffmpeg` or one in `PATH`) and "Open in the system player",
each with the hint "the video leaves the app — a separate window". ▶ in the playback bar retries the
built-in player. A new `Icon::Warning` glyph joins the set (the inventory test holds it).

Tests: `a_refused_video_explains_itself_and_starts_nothing` (a video row with a missing file: the
error is remembered, `video_child` is `None`, the reason is the real one and the card's three words
are drawn) and `ffplay_is_found_next_to_ffmpeg`; the registry test from part 1 still holds. All
of `cargo test` 332 passed + 3 guard tests, `cargo clippy --all-targets` clean, `check.sh` 55 checks,
`cargo test --test source_language` 3. The Windows release is rebuilt and copied to the share; under
Wine the error path starts no process and the Lumix MJPEG still plays at 30.1 fps.

**Documents.** `docs/UI.md` § Screens (the refusal card), `docs/ARCHITECTURE.md` § Video playback,
`AGENTS.md` §8, `plan/I18N.md`, `plan/BACKLOG.md` § M26.12.

## M26.14 — the settings of the People screen live on its page (2026-11-27)

The owner's message: "в левой панели находятся настройки для определения лиц. Перенести на страницу с
лицами". M26.5 had moved the whole "People" pane of the settings dialog into the left panel; the panel
is the map of the application, and the page that owns the faces owns their settings.

The block now opens the People page (`FaceSettings::draw`, `FaceSettingsPress`): the state line
`buffalo_l · 182.4 MiB · in place / not downloaded` with "Check the face model" on the same row, the
licence at 10 px, the consent and "Download the face model" with `face files: N/M` and one "Stop"
(only while the weights are missing or coming), the three thresholds in one wrapping row, one line of
counters and the "Find faces (N)" / "Rebuild groups" row. The three sliders stand side by side — 132 px
each, their words above — instead of stacked, so the page gives the crops the height the panel used to
take. The left panel keeps the group list of a narrow window only (`face_groups_block`); a wide window
keeps it in the right panel, and the "all together" switch moved to the content, next to the tiles it
changes.

The block is drawn inside the content panel, where `cells` already borrows `self.textures`, so it
borrows the three numbers and the consent rather than the whole `App` and reports the press; the frame
applies it after the borrows are released. A wrapped row of two bare labels overlapped at 900×700
(egui wraps a `Label` inside `horizontal_wrapped` back to the row start), so the counters are one line:
`the_layout_survives_a_narrow_window` caught it before the commit.

Tests: `the_people_screen_owns_its_face_model_settings` now asserts every setting's x ≥ 260 px (the
M26.5 code fails it), and `the_faces_screen_keeps_its_list_in_the_right_panel` adds a 900×1400 frame
where "Groups" and "All people · 2" sit in the left panel while the merge threshold stays on the page.
`cargo test` 360 passed + `cargo test --test source_language` 3, `cargo clippy --all-targets` clean,
`check.sh` 55 checks. No archive file, no DB row and no schema version changed.

**Documents.** `docs/UI.md` § Screens (Faces) and § Interaction, `plan/I18N.md`, `plan/BACKLOG.md`
§ M26.14, `.pi/skills/ui-design/references/nayti-za-sekundu.md` §2 (the placement map, both languages).

## M26.15 — a changelog, and the rule that keeps it (2026-11-27)

The owner's message: "запиши в правило вести CHANGELOG.md и создай его". The repository had a plan
log (`plan/STATUS.md`, 4000+ lines by milestones), a backlog, a decisions log and 158 commit
messages — and no single file a person opens to read what changed and when.

`CHANGELOG.md` follows Keep a Changelog: `## [Unreleased]` on top, then
`## [0.1.0] — the first line of development, 2026-11-22 … 2026-11-27 (not released yet)` with four
groups — 24 `Added`, 7 `Changed`, 5 `Fixed`, one `Removed` — and every bullet ending in the milestone
that made it (M1 … M26.14). The lines are short by design: the numbers, the measurements and the
acceptance stay in this file, and the changelog says so in its header. `CHANGELOG.ru.md` is the second
variant, both link to each other, and `README.md` / `README.ru.md` point at the pair.

The habit is in the constitution, not in a comment: `AGENTS.md` §6 and `AGENTS.ru.md` §6 carry the
rule as their second bullet — a commit that changes what the owner sees, what a command does or what
appears on disk adds one line under `[Unreleased]` in both files, in the same commit, with the
milestone in brackets; a release takes the section, gives it a version and a date, bumps `version` in
`Cargo.toml` and starts an empty one; a changelog that lies is a defect.

No code changed: `cargo test` 360 passed + `cargo test --test source_language` 3, `cargo clippy
--all-targets` clean, `check.sh` 55 checks.

**Documents.** `CHANGELOG.md` + `CHANGELOG.ru.md`, `AGENTS.md` + `AGENTS.ru.md` §6, `README.md` +
`README.ru.md`, `plan/I18N.md` (the bilingual list), `plan/BACKLOG.md` § M26.15.

## M26.16 — the People page keeps its thresholds behind one switch (2026-11-27)

The owner's message with the screenshot of 2026-11-27: "верхняя часть вкладки лиц занимает много
места. Сделай вёрстку компактнее. Когда выбрана группа лиц, которая определена, то не понятно, как
влияют все эти регулировки. Я покрутил и не увидел."

The page now opens with the model line and "Check the face model", the licence at 10 px, one line of
counters and one row of actions — "Find faces (N)" / "Resume (N)", "Rebuild groups" and the "Tuning"
switch that carries `0.45 / 0.50 / 0.03`. The switch opens three 26 px rows (`tuning_row`: a 200 px
label, a 150 px slider and its number; the row folds in a narrow window), one sentence naming what the values do **not** do ("These
values decide the next pass — not the group on screen") and the count of the matching step.

The count is the real step in dry-run mode (`faces::plan_named`) in a thread, started when the block
opens and after a value is released, never per frame: "At 0.50 / 0.03: 0 of 1517 free faces would
join a named person (74 close but ambiguous, 1443 farther)". A stale count names its own values, so
the sentence cannot lie about the fields. "Look for the named people" runs the step alone (no
rebuild) and writes the proposals of M26.17.

Measured on a 1240×840 headless frame: the open group's name field stands at **y 255.5** with the
thresholds closed and at 379.5 with them open — the three sliders cost 124 px only while the switch
is pressed, and the switch itself carries the values. The count costs 82 ms of wall clock at 0.40 on
a copy of the real DB.

Checks: `cargo test` 362 passed (two new: the compact page with the thresholds closed and open, and
the quarantine flow), `clippy --all-targets` clean, `source_language` 3, `check.sh` 55.

**Documents.** `docs/UI.md` (the Faces row, the states, the interaction map, the wording, two metric
rows), `docs/ARCHITECTURE.md` (the measurement), `plan/I18N.md`, `plan/BACKLOG.md` § M26.16,
`CHANGELOG.md` + `CHANGELOG.ru.md`.

## M26.17 — an automatic face match waits in a quarantine (2026-11-27)

The owner's message: "Есть группа лиц Ника. Там присутствуют фотографии человека Федя… Может ли
система автоматически переопределить и найти тут всех Федь?.. Если да, то такой автопределитель
надо сделать так, что бы не сразу помещал в существующую группу, потому что может ошибиться, а
помещал в карантин для подтверждения."

Schema 10 adds `face_matches(face_id PRIMARY KEY, cluster_id, score, created_at)`; a face an older
version placed automatically is pinned and loses `match_score` on the upgrade (0 such rows on the
real DB). `faces::match_named` still reads the named groups and the free faces, still applies the
closeness and the lead, but it **writes proposals** (`db::replace_face_matches`) and moves nothing.
A proposal never feeds the reference set, so a step cannot cascade through its own guesses. The
report now says "proposed N faces to M named people — they wait in quarantine".

The People screen's group list gained "Quarantine · N" as its first row (always there, zero is a
number too) and the page a sub-list: the title and "N proposals · M people", one sentence that
nothing has joined, "Confirm all (N)", and the proposed crops with the person and the cosine on a
dark plate (`Lisa 0.62`) — the tick at the top left confirms, the crossed head at the top right turns
down. A confirmation calls `db::confirm_face_matches` (joins the named group with `manual=1`, so a
rebuild keeps it), a refusal `db::reject_face_matches` (stays where it is, `manual=1`, so the next
step does not offer it again); both delete the proposal. Proposals are cleaned when a face, a file or
a group goes away, when the owner or the clustering moves a face, and by the storage clean-ups.
"Detach the auto-matched", its dialog and the `auto` mark are gone: nothing joins by itself, so there
is nothing to undo.

CLI parity: `faces --quarantine` (id → person cosine path), `faces confirm --id N|--all`,
`faces reject --id N|--all`; `faces --dry-run` now says "would propose …".

Measured on a copy of the real DB (2234 files, 2498 faces, 621 groups, 6 named people): at the
default 0.50 nothing is proposed (the closest free face is 0.448); at 0.40 the plan proposes **23
faces to 5 named people** in 82 ms, 1 left for a small lead and 1493 farther; `faces --recluster`
rewrites the same 23 proposals in 0.545 s and moves no face; confirming one joins and pins it, and
the next dry run offers 22.

Checks: `cargo test` 362 passed (the db quarantine test, the upgrade test, the faces proposal test,
the People-screen flow), `clippy --all-targets` clean, `source_language` 3, `check.sh` 55.

**Documents.** `docs/ARCHITECTURE.md` (the schema, the face flow, the measurement),
`docs/DECISIONS.md` + `.ru.md` (ADR 0051), `docs/UI.md`, `plan/I18N.md`, `plan/BACKLOG.md` § M26.17,
`CHANGELOG.md` + `CHANGELOG.ru.md`.

## M26.18 — the settings of the duplicates screen live on its page (2026-11-27)

The owner's message: "настройки для дублей перенести из левой колонки на страницу дублей."

The threshold, "Find groups", the summary and the plan export left the left panel for the top of the
page that owns the groups — the rule M26.14 set for the faces, applied to the second screen that
carried its own drawer. The block is `DupesSettings::draw`: the sentence "Similarity threshold: 6
bits out of 64" with its 0–16 slider under it (the value is saved on release, not on every frame of
a drag), one wrapping row of actions — the accent "Find groups", "Export the plan" and "Copy the
list", both plan actions live only while there are groups — the summary "N in the groups, M marked
spare, X will be freed", the two hints of the screen and, while photos have no sharpness, the note
that indexing would compute it. The block is drawn inside the content panel where the rows and the
groups are already taken out of `App` (the tiles hold their textures), so it borrows `&mut
max_dist` and a counted `dupes::Summary` and reports a `DupesPress`; the frame saves the threshold,
runs `dupes::find_groups`, writes `plan.csv` or copies the CSV after the borrows are released. The
empty page now says "No groups yet: press “Find groups” above." instead of "on the left".

Measured headless at 1240×840: the threshold line opens the page at 110 px, the actions row at
172.5, the summary at 199, the two hints at 218 and 250, the sharpness note at 269 and the first
group's "#1" at 311.5 px — the settings take ~200 px above the cards and every line wraps. On the
empty state the page says where the action is; both languages draw the same block.

Checks: `cargo test` 363 passed (one new: `the_duplicates_screen_owns_its_settings` — every setting
stands right of `LEFT_W` and the group follows the block, with the two y numbers pinned),
`clippy --all-targets` clean, `source_language` 3, `check.sh` 55, `rust-analyzer diagnostics` no
errors. Nothing on disk, in the schema or in the archive changed.

**Documents.** `docs/UI.md` (the Duplicates row, the interaction map, the page-header metric),
`plan/I18N.md`, `plan/BACKLOG.md` § M26.18, `CHANGELOG.md` + `CHANGELOG.ru.md`.

## M26.19 — the mark: the logo in `assets/` and the window icon (2026-11-27)

The owner handed in two files: `~/Pictures/photocat.webp` (the mark — a cat head built from a stack
of photo frames, an aperture for the eye) and `~/Pictures/photocat-lookup.webp` (the lockup with the
word `photocat`). Both arrived as 1024×1024 and 1184×296 bitmaps; the first one is a JPEG under a
`webp` name, so nothing is assumed about the container and the files are re-encoded once, by hand,
before they enter the repository.

`assets/` now holds the three files the repository needs: `photocat-1024.png` (the mark as the owner
made it), `photocat-lockup.png` (the lockup, used by both READMEs) and `photocat-256.png` (the square
the window gets). `app::window_icon` decodes the 256 px one from `include_bytes!` — 45 927 B in the
source tree, +46 KiB in a 90 MB binary — and `run` passes it to `ViewportBuilder::with_icon` only when
it decodes, so a missing asset costs the icon, not the window. `image` was already here for the
previews: no dependency, no build step, no network.

Measured: `the_window_icon_is_the_embedded_logo` (a square 256×256 RGBA, 262 144 bytes) passes,
`cargo build --release` 25.6 s after the change, `timeout 6 ./target/release/photocat gui` lives to
the timeout with no output. At 32 px the mark still reads as ears plus a frame; the baked outer glow
of the 1024 px file is what gets muddy there, so a flat, transparent small variant is the one thing
this task does not deliver.

Wayland does not take a window icon from the client at all — there the icon is whatever the
compositor finds in the `.desktop` file. The PNG for that file is now in the tree, and packaging it is
a separate task (there is no installer in the repository yet).

**Documents.** `docs/DECISIONS.md` + `.ru.md` (ADR 0052: the mark is an asset, the interface icons
stay drawn geometry, ADR 0048 unchanged), `README.md` + `.ru.md` (the lockup on top), `NOTICE`,
`plan/BACKLOG.md` § M26.19, `CHANGELOG.md` + `CHANGELOG.ru.md`.

## M26.20 — the logo in the top bar, and the "keep" target that follows its word (2026-11-27)

The owner's message: "я не увидел в приложении иконки. В левом верхнем углу старый логотип. Замени на
новый, но надо решить, как в светлой теме будет. На странице дублей в режиме списка справа кнопки с
поплывшими надписями. Исправь."

**The mark.** The left of the top bar drew `Icon::PhotoLibrary`, a 20 px glyph of the interface set —
the "old logo" the owner saw. It is replaced by the logo itself: `assets/photocat-mark-24.png`, the
flat cut-out of the mark at the exact size the top bar uses, embedded with `include_bytes!` and made
into one texture with `App::mark_texture`. The texture is forced to white and painted with
`Image::tint(theme.accent)`, so the **light theme answers itself**: the same file is `#f59e0b` on the
dark palette and `#b45309` on the light one, exactly the accent the drawn icons use — no second asset,
no second drawing of the logo in code, and a third theme would need no file at all. The alpha of the
24 px file was boosted (`α^0.70`) because a 20 px stroke of the 1024 px original is half a pixel here;
at 24 px the ears, the frame and the aperture all read on `#1a1c20` and on `#f1f5f9`.
`BRAND_MARK` is 24 and `BRAND_GAP` 6, so `brand_w` grew from 20 to 30 px; the search field is capped at
`SEARCH_MAX_W` (646 px) and does not move.

**The floating labels.** "поплывшие" was literal: in the list view of the duplicates page the "keep"
target was a hard-coded 70×20 px box, and the Russian "оставить" needs more than its 62 px of inner
width, so the caption wrapped onto two lines (45.6×30 px of text inside a 20 px button) — and the
digits of the row (`320×240`, `▶ 1:23`) were drawn 8 px from the right edge, i.e. **on top of** the
button that started at 78 px. Two fixes, one rule: `keep_width` measures the word
(`text_width + 20`, never below 70) and `keep_button` places a box of that width with
`TextWrapMode::Extend`; the right rail of a row — the digits, then the button or the 24 px restore
target — is computed from one `tail` width, so the digits stop 12 px short of the button and the name's
clip stops 12 px before both. The same helper now draws the tile's "keep" target (`draw_cell` had the
same fixed 74 px box).

Measured headless: "keep" 28×15 in a 70×20 box (English, unchanged), "оставить" 53×15 in a 73×20 box
before it was 45.6×30 in a 70×20 box; the row's digits end at the button's left edge minus 12 px.
`cargo test` 366 passed (two new: `the_keep_target_fits_its_word_and_keeps_the_digits_clear` in both
languages and both cell views, and `the_top_bar_carries_the_logo_in_the_accent_of_the_theme` reading the
tint back off the shape in both palettes) + `source_language` 3, `clippy --all-targets` clean,
`check.sh` 55, `rust-analyzer diagnostics` no errors, `timeout 6 ./target/release/photocat gui` 124.

**Documents.** `docs/UI.md` + `.ru.md` (the top strip: the logo, the two accents, `BRAND_MARK`),
`assets/README.md` (the 24 px row and why it is tinted), `plan/BACKLOG.md` § M26.20,
`CHANGELOG.md` + `CHANGELOG.ru.md`, `docs/DECISIONS.md` ADR 0052 (the flat set and the tint).

## M26.21 — the mark is SVG with theme variables; the rasters are rendered from it (2026-11-27)

The owner redrew the logo as SVG: `~/Pictures/photocat.svg` (the mark, 32×32 units) and
`~/Pictures/photocat_lockup.svg` (the lockup, a 512 square with a band). Both were wrapped into the
repository — the paths verbatim, nothing redrawn — as `assets/photocat-mark.svg` and
`assets/photocat-lockup.svg`, with three changes of substance.

**The colours are variables.** `photocat-mark`, `photocat-paper`, `photocat-word`, `photocat-band`,
defaulted to the window's `DARK` palette and redefined under `@media (prefers-color-scheme: light)`
with `LIGHT`'s values (`#b45309` ink on `#f1f5f9` ground). A browser follows the system theme by
itself; the renderers here do not read `var()`, so `assets/render.sh` substitutes the palette after
dropping `<style>` and then rasterises.

**The cut-outs are holes.** In the owner's file the frame's inner field and the lens are dark shapes
painted over the ink, which only works on the dark plate. Both moved into a `<mask>`, so
`photocat-paper: transparent` gives a real cut-out. Without the mask the first 24 px render was a
solid blob — the check that caught it was looking at the PNG, not at the numbers.

**One source, eight rasters.** `assets/render.sh` (needs `rsvg-convert` or `resvg`) writes
`photocat-mark-48.png` (white ink, `0.25`-unit stroke — a 1.2-unit line is 0.9 px at the 24 logical px
the strip draws it in), `photocat-icon-{32,64,128,256}.png` (amber on the plate, for the window icon
and `hicolor`), `photocat-1024.png` (a store page, a press kit) and the two lockups at 800×230. The old
rasters are gone: the plate-and-glow 1024 file and the cut-outs cut out of it by hand in M26.19 are
replaced by renders of the same drawing.

The lockup's `viewBox` is cropped to the ink (the 512 square was mostly air): `64 192 376 108`, which
is what the 800×230 renders measure. The README picks a lockup per theme with
`<picture>` + `prefers-color-scheme`, so one file reads well on GitHub's dark and light pages.

Measured: `assets/render.sh` 1.4 s for all eight files, sizes 0.5–76 KiB (the 1024 px copy is the
largest); `cargo test` 366 passed + `source_language` 3, `clippy --all-targets` clean, `check.sh` 55,
`rust-analyzer diagnostics` no errors; the screenshot of the running window shows the new mark in the
top strip.

**Documents.** `assets/README.md` (rewritten: variables, palette, sizes, the render command, the naming
of the lockup), `docs/DECISIONS.md` + `.ru.md` ADR 0052 (SVG as the source, PNGs committed, no SVG
parser in the binary), `docs/UI.md` + `.ru.md` (the strip's file), `README.md` + `.ru.md` (`<picture>`),
`plan/BACKLOG.md` § M26.21, `CHANGELOG.md` + `CHANGELOG.ru.md`.

## M26.22 — the new lockup: cleaned, and framed at the size it is shown (2026-11-27)

The owner redrew the lockup and put it in `assets/photocat-lockup2.svg` (an Inkscape export, 12.0 KiB).
Three things were wrong with it, and one with the frame around it.

**The export overrode its own variables.** Every element carried `style="fill:#000000"` (17 of them):
an inline style beats the `fill` attribute, so the file rendered as a black silhouette — the first
attempt looked like a blob on a band. The styles are gone; the groups and the variables decide.

**The band was from the previous crop.** It still had `width="376" height="108"` while the viewBox was
838×230, so the strip ended in the middle of the word. It is 800×220 now, the whole canvas.

**The ink was in the tool's amber** (`#e08607`) in the `<style>` defaults — now the palette's
`#f59e0b`, with `#b45309` for the light theme.

**The frame.** The owner's complaint: "На github картинка 800 шириной, а основное поле 838 от чего
картинка сдвинут влево." The drawing was framed 838×230 with 33.5 of air on the left and 46.1 on the
right, and the README shows the PNG at 800 — a downscale of a frame that was already off-centre. The
viewBox is now `76.7 196.15 800 220`: **the canvas is the size GitHub shows it at**, and the ink
(758.4×182.3 — measured, not guessed) sits with equal air, 20.8 to each side and 18.85 above and
below. Nothing was cropped: the transforms are the owner's to the digit, only the frame moved.
`render.sh` passes the width alone for the lockup, so a width and a height that disagree with the
viewBox can never stretch it again (that was a trap in the script, not in the file).

Cleaning: the new file is 9.9 KiB of readable XML against the 12.0 KiB export — no Inkscape or Sodipodi
namespaces, no `namedview`, no `metadata`, no unused ids, one comment block explaining the variables
and the frame. The mask, the mark and the eight word paths are the owner's.

Measured: both renders 800×220, air 21/20 left and right and 19/18 above and below at that size;
`render.sh` 1.4 s for all eight files; `cargo test` 366 passed + `source_language` 3,
`clippy --all-targets` clean, `check.sh` 55, `rust-analyzer diagnostics` no errors.

**Documents.** `assets/README.md` (the lockup row: 800×220, the measured ink, the width-only rule),
`plan/BACKLOG.md` § M26.22, `CHANGELOG.md` + `CHANGELOG.ru.md`.

## M28.1 — deploys for Linux, Windows and macOS (2026-11-29)

A release is a tag again. `git tag v0.1.0 && git push origin v0.1.0` runs
`.github/workflows/release.yml` and puts five artifacts on the GitHub release, with `SHA256SUMS.txt`:
a `.deb` for Ubuntu, Debian and Linux Mint, an Arch Linux package, a portable Linux folder, a Windows
zip and a macOS `.dmg`. `packaging/` holds the recipes, `docs/PACKAGING.md` is the description for a
person, ADR 0053 is the decision.

**The floor is not ours to choose.** The first attempt built the Linux release in `ubuntu:22.04` to
keep glibc 2.35 and reach Ubuntu 22.04, Linux Mint 21 and Debian 12. It did not link:
`__isoc23_strtol`, `__isoc23_strtoull` and `__isoc23_strtoll` (glibc 2.38) and
`std::__cxx11::basic_string<…>::_M_replace_cold` (GCC 13's libstdc++) are undefined there, because
the prebuilt ONNX Runtime that `ort` downloads is compiled against a newer toolchain. The oldest base
that links it at all is **Ubuntu 24.04** (glibc 2.39, GCC 13), and its glibc is therefore the floor:
Ubuntu 24.04+, Debian 13+, Linux Mint 22+. Measuring it took one full container build per attempt;
the failed run's linker output is the evidence, and ADR 0053 records it so nobody re-discovers it.

**libjpeg-turbo comes from source.** The `turbojpeg` crate asks for 3.0 or newer; Ubuntu 22.04 ships
2.1.2 and 24.04 ships 2.1.5 (3.x arrives with 25.04). `packaging/linux/install-deps.sh` pins 3.2.1 by
sha256 and links it **statically** — measured: `ldd` of the release binary lists `libasound`,
`libstdc++`, `libgcc_s`, `libm`, `libc` and no `libturbojpeg`, so the `.deb` depends on
`libc6 (>= 2.39), libasound2t64 | libasound2, hicolor-icon-theme` and nothing else.

**No OpenSSL anywhere in the build.** `ort`'s default features bring `native-tls`, so its build
script needed OpenSSL headers on every machine (`openssl-sys` in the tree, and a clean box without
them could not build at all). `Cargo.toml` takes `ort` with `default-features = false` and
`tls-rustls` — the same choice the program made for itself in ADR 0047. `cargo tree -i openssl-sys`
now finds nothing; the lock lost 15 crates (`openssl`, `native-tls`, `security-framework`,
`schannel`, …).

**Measured on the release build (Ubuntu 24.04 container, 2026-11-29).** `cargo build --release`
3 m 02 s from an empty target directory; the binary 72 465 152 B (69.1 MiB) after `strip`; the `.deb`
19 615 556 B (18.7 MiB), installed size 70 832 KiB; the `.tar.gz` 27 950 467 B (26.7 MiB). The Arch
package, built by `makepkg` from a git tag inside `archlinux:base-devel`, is 25 736 930 B (24.5 MiB)
and 66.83 MiB installed, its binary 70 031 472 B — `strip` with `!debug` in the PKGBUILD, so no
`-debug` package and no debug sections. The `.deb`
was installed into a clean `ubuntu:24.04` and started: `photocat --help` and `doctor` answer, and
`apt` pulled only `libasound2t64` and `hicolor-icon-theme` with it. The binary asks for `GLIBC_2.39`
at most and `GLIBCXX_3.4.31`, which is exactly what the `libc6 (>= 2.39)` line claims.

**What each package carries.** `/usr/bin/photocat`, `/usr/share/applications/photocat.desktop` (the
entry M26.22 was waiting for: the icon now comes from the desktop entry instead of the client),
`/usr/share/icons/hicolor/{32,64,128,256}/apps/photocat.png`, and the licence: `copyright` +
`NOTICE` + `changelog.gz` in the `.deb`, `LICENSE` + `NOTICE` in `/usr/share/licenses/photocat/` in
the Arch package. Windows keeps the portable folder of ADR 0050 (`photocat.cmd` with `PHOTOCAT_CACHE`
in `data\`, `photocat-gl.cmd`, the VC++ runtime DLLs, `DirectML.dll`, a readme in both languages) and
macOS gets a real `photocat.app` with an `.icns` rendered from `assets/photocat-1024.png`, an ad-hoc
signature, a `.dmg` and a `.tar.gz`.

**macOS is Apple Silicon only.** `ort` ships a prebuilt ONNX Runtime for `aarch64-apple-darwin` and
none for `x86_64-apple-darwin` (its `dist.tsv` has no such row), so an Intel Mac would need ONNX
Runtime from source or `ort`'s `load-dynamic` with a `libonnxruntime.dylib` installed by hand. No
Intel build exists rather than one that cannot run the ML passes; the reason is in the doc.

**The pipeline ran end to end (2026-11-29).** `workflow_dispatch` on `main` (run 46233592107)
built the three artifact sets green — Arch is skipped without a tag and the publish job by design:
Linux 47 495 811 B of artifacts (the `.deb` 19 615 556 B and the `.tar.gz` 27 950 467 B, the `.deb`
installed inside the container and started), Windows 33 307 056 B (the zip: `photocat.exe`
62 779 904 B, `DirectML.dll` 18 527 776 B, the four VC++ runtime DLLs, both launchers and both
readmes) and macOS 71 592 452 B (`.dmg` 26 386 600 B and `.tar.gz` 46 395 987 B holding
`photocat.app` with `dev.ruchej.photocat`, version `0.1.0`, an arm64 Mach-O and a 300 004 B
`.icns`, plus the plain binary and the licences). The run found three defects, all fixed in the next
commit: `dpkg-deb --contents | head` killed the packer with a closed pipe, the Windows smoke test
ran PowerShell syntax under `bash`, and `macos-14` is retired ("the configuration is not
supported"), so the runner is `macos-15`, still arm64.

**CI is green on a fresh machine (2026-11-29).** The first three runs were red for reasons worth
keeping: `cargo fmt --check` never passed on this crate (the step is gone), `ort`'s `native-tls`
wanted OpenSSL headers, Ubuntu 24.04's libjpeg-turbo is 2.1.5, and every job that runs
`cargo test` links the whole dependency tree — ALSA and TurboJPEG included. Four headless layout
tests also only passed on the owner's laptop: an integrity test read a report from a cache folder
that did not exist (the report is now written after creating it — the real defect a fresh machine
would hit), the People page test drew a different header depending on whether the 182 MiB face model
was downloaded, and the years test clicked the left panel's "2023" chip instead of the card. The
suite now passes with an empty `PATH` and an empty cache: 366 + 3 tests, `clippy -D warnings` clean,
`check.sh` 55 checks.

**Files.** `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `packaging/linux/`
(`install-deps.sh`, `make-deb.sh`, `build-in-docker.sh`, `photocat.desktop`, `README.txt`),
`packaging/arch/PKGBUILD`, `packaging/macos/` (`Info.plist`, `make-app.sh`), `packaging/windows/`
(`photocat.cmd`, `photocat-gl.cmd`, `README.txt`, `README.ru.txt`), `Cargo.toml` (the `ort`
features), `Cargo.lock`, `.gitignore`, `AGENTS.md` (§5), `docs/PACKAGING.md` + `.ru.md`, ADR 0053 +
the amendment of 0050, `docs/_config.yml`, `CHANGELOG.md` + `.ru.md`.

**Not doing.** Code signing and notarization (no certificate), an auto-updater, Flatpak/Snap,
AppImage, an Intel macOS build, an AUR submission, and a Debian 12 / Ubuntu 22.04 build (it needs an
ONNX Runtime built against their toolchain — a follow-up, not a flag).

## M28.3 — AUR and the channel (2026-11-29)

The Arch package can now reach AUR, and a release says so in the channel. `packaging/arch/PKGBUILD`
is the file AUR carries — the source is the release tarball of the tag with its real `sha256`, and
`RUSTFLAGS` remaps `$srcdir` so the package stops referring to the build folder (`namcap`'s one
warning). `release-pkgbuild.sh VERSION OUTDIR` writes the version and the checksum for a tag, and the
release workflow builds the Arch package from that generated file, so CI and AUR build one recipe.
`push-to-aur.sh VERSION [--dry-run]` clones `ssh://aur@aur.archlinux.org/photocat.git`, commits the
PKGBUILD with its `.SRCINFO` and pushes; the name `photocat` was free on 2026-11-29, and AUR is fed
by that command rather than by CI because it needs the owner's key (ADR 0054).

**Measured.** The generated PKGBUILD built inside `archlinux:base-devel` from the tag tarball with
the checksum verified (25 733 440 B package, installed with `pacman -U`, `photocat --help` answers);
`makepkg --printsrcinfo` gave the `.SRCINFO` AUR expects — `pkgbase = photocat`, `pkgver = 0.1.0`,
`sha256sums = ed7d33aa…719ab1`.

**The channel.** The `Release` workflow gained an `announce` job after the publish step: it fills
`@VERSION@` and `@URL@` into `packaging/telegram/message.ru.md` (English source: `message.md`), sends
it as plain text (Telegram's MarkdownV2 needs 18 escaped characters and one stray dot in a version
number would break the send) and is driven by two secrets. Without them it prints one line and posts
nothing, so a fork releases normally. The post names the version and the release link and nothing
else — no paths, no counts, no statistics of the archive.

**Not verified.** The Telegram step cannot be run without `TELEGRAM_BOT_TOKEN` and
`TELEGRAM_CHAT_ID`; it is written to fail loudly and to do nothing when they are missing. The AUR
push needs an account and an SSH key that the owner has to register once.

**Files.** `packaging/arch/{PKGBUILD,release-pkgbuild.sh,push-to-aur.sh}`,
`packaging/telegram/{message.md,message.ru.md}`, `.github/workflows/release.yml`,
`docs/PACKAGING.md` + `.ru.md`, ADR 0054, `CHANGELOG.md` + `.ru.md`, `plan/BACKLOG.md` § M28.3.

## M34 — the version, the release check and the identity of the build (2026-12-01)

**What was asked.** A release has one number in one place; the installed program can tell the owner
that a newer release exists, shows what changed and opens the file for this system, because
installation is manual on every platform; the window says who wrote the program and under what
licence; and the Windows exe is a real Windows program with a mark and a version instead of a
nameless blank sheet (the owner, 2026-11-30).

**One number (M34.1, M34.2, ADR 0068).** `Cargo.toml`'s workspace `version` is the source;
`crates/photocat-core/build.rs` freezes it with the build date and the short commit into
`PHOTOCAT_VERSION` / `PHOTOCAT_BUILD_DATE` / `PHOTOCAT_COMMIT`, and `core::version` is the only
module that names them. `photocat --version` prints `photocat 0.1.0`; `photocat --version --json`
prints `{"version":"0.1.0","asset":"linux-x86_64.tar.gz","date":"2026-12-01"}` on one line, where
`asset` is the file ending this build takes from a release (`windows-x86_64.zip`, `.dmg`,
`linux-x86_64.tar.gz` — a `cfg!` choice, never a stored flag). `doctor` opens with
`photocat 0.1.0`, then `built 2026-12-01 · commit e949b8c8 · release asset: linux-x86_64.tar.gz`.
`check.sh` compares `Cargo.toml`, the newest `## [X.Y.Z]` heading of both changelogs, a `GITHUB_REF`
tag and any literal version in a packaging template, and fails on a workflow that never prints the
built binary's version; all three release jobs and CI print it now.

**The check (M34.3, ADR 0067).** One fixed GET of `…/releases/latest` with the headers GitHub asks
for, `If-None-Match` from the stored `ETag`, a 5 s ceiling and one attempt; `304` is “no news”, a
`403`/`429`/`404`/broken body/offline is a silent failure and the next interval tries again. The
question is asked once in “Settings → General”, and nothing is requested before the answer; `never`
builds no transport at all, `manual` only looks on the press. `photocat --check-updates` runs the
same check headlessly. **Measured:** 263 / 285 / 295 ms for a `200` on a fresh DB and 249 / 274 / 284
ms for a `304` — the TLS handshake and the `db::open` dominate, so “no news” saves the rate limit and
not the time; the answer of the real v0.1.0 release is **15 464 B** in seven assets; the daily default
is **365 requests a year**.

**A defect the milestone found.** GitHub answers `304` with `Content-Encoding: gzip` and an empty
body, and the decoder reported “gzip decompression failed: unexpected end of file”. The status is
decided before the body is believed now: a `304` is no news whatever the body did, and a `200` whose
body stopped half-way is not a release.

**The cards (M34.4, M34.5, M34.8).** A newer release is one chip in the status bar (“Update 0.2.0”)
— the release is parsed once when the rows are reloaded (`App::available_update`), so a frame
measures one word and makes no connection — and one card: the notes as plain lines (at most 20,
Markdown marks dropped, no links inside the text), the file for this system with its size, “also in
the release: …” for the `.deb` and the Arch package, one sentence about the last step of an install
on this system, and one accent press that hands the URL to the browser (`xdg-open`/`open`/`cmd /C
start`). Nothing is written, verified or installed by the app. “Settings → General” is the new first
section: the version, the update mode and an “About” card — the mark in the accent, the name, the
version and the build date, the commit and the schema, the author and the copyright from `NOTICE`,
the Apache-2.0 text embedded in the binary in a 90 px scrolling block, the database, the cache, the
models folder and the running binary with their sizes, and “Copy the diagnostics” — a plain-text
report that names no folder of the archive (a test asserts it). **Measured:** the card's one walk is
**38.8 ms** for **9 250 cache files** (4.2 µs a file, the 1.2 GiB models folder included), once per
opening; the licence block and the notes scroll inside the card, and the card fits 1240×840, 900×700
and 700×600 in both languages.

**Windows (M34.6).** `assets/photocat.ico` holds 16, 32, 48, 64, 128 and 256 px built by
`assets/render.sh` from the same drawing (the new `make_ico` packs the PNGs into the ICO container —
no second rasteriser), and `crates/photocat/build.rs` writes a resource script with the icon and a
`VERSIONINFO` from `Cargo.toml` into `OUT_DIR` and compiles it through `embed-resource` (MIT, a
build-time dependency for the Windows target only; the Linux build does not call it). The release
workflow checks the built exe with `llvm-readobj --coff-resources` and `--version`. The `.deb` now
installs the 16 and 48 px icons too. **Not verified here:** the resource embedding itself needs a
Windows target (`rc.exe`/`llvm-rc`); the Linux build compiles the script to a no-op, and the first
tag with this change is where the CI step proves it.

**The checks (M34.7).** `crates/photocat/tests/update.rs` covers five answers behind a fake
transport (newer, same, older, malformed, `304`), the asset of every build and the page when a
release has no file for one, the interval rules (`never`/`manual` make no request, a day is one
check, a clock turned back does not loop), the shape of the request (one fixed path, no query, the
four headers, the `User-Agent` carrying the version), and silence on `403`/`429`/`404`/`500`/timeout.
`terms/update.rs` holds 49 strings in both languages. `cargo test` 205 UI + 63 core + the
integration suites green, `clippy --all-targets` clean, `check.sh` **52 checks** green, the source
language guard unchanged (the new area is in `RUSSIAN_DATA`).

**Two tasks closed instead of kept open (owner, 2026-12-01).** **M32.4**'s remainder — the order of
the walk and the batch size on a slow medium — is dropped: there are no HDD measurements to plan or
judge it with, and an unmeasured tuning is a guess (§7 of `AGENTS.md`); the lever that matters, how
many files are read at once, already follows the measured medium. **M33.3** — the separate
memory-mapped vector file — was the conditional half of M33 and M33.2 was enough: f16 with the page
packing took the vector store down 47.4 % with the gate unchanged, and a second store would add a
file to keep in step with the rows. Both are marked closed in `plan/BACKLOG.md`.

**Files.** `crates/photocat-core/{build.rs,src/version.rs,src/update.rs,src/open.rs}`,
`crates/photocat-data/src/db/{settings/mod.rs,schema.rs}`, `crates/photocat-cli/src/{version.rs,update.rs,doctor.rs,lib.rs}`,
`crates/photocat/src/{main.rs,build.rs}`, `crates/photocat-ui/src/{app.rs,model.rs,window.rs,actions/{update,init,library,pump,mod}.rs,screens/{about,update,mod}.rs,screens/settings/{general,mod}.rs,shell/status_bar.rs,tests/update.rs}`,
`crates/photocat-core/src/i18n/{table.rs,terms/{mod.rs,update.rs}}`, `crates/photocat/tests/update.rs`,
`assets/{render.sh,photocat.ico,photocat-icon-{16,48}.png}`, `Cargo.toml`/`Cargo.lock`,
`packaging/linux/make-deb.sh`, `.github/workflows/{ci,release}.yml`,
`.pi/skills/enforce-architecture/scripts/check.sh`, `docs/{DECISIONS,ARCHITECTURE,UI}.md`,
`plan/{STATUS,BACKLOG,I18N}.md`, `CHANGELOG.md` + `CHANGELOG.ru.md`.
