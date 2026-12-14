# Changelog

*Русская версия: [CHANGELOG.ru.md](CHANGELOG.ru.md).*

All notable changes to photocat. The format follows [Keep a Changelog](https://keepachangelog.com/1.1.0/),
the versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

**How this file is kept** (`AGENTS.md` §6). Every commit that changes what the owner sees, what a
command does or what appears on disk adds one line under `## [Unreleased]` in the same commit — a
short phrase, not a story — and updates `CHANGELOG.ru.md` with the same line. The milestone in
brackets (`[M26.14]`) points at the entry in `plan/STATUS.md`, where the numbers, the measurements and
the acceptance live: the changelog is the history a person reads, the status log is the record a
maintainer needs. A release takes the `[Unreleased]` section, gives it a version and a date, bumps
`version` in `Cargo.toml` and starts a new empty `[Unreleased]`.

## [Unreleased]

### Added

- The README and the project page name the support link — “На чашку кофе” — right under the
  introduction, and say that it buys nothing: the code, the packages and the models stay free.

### Changed

- The release binary is 57.6 MiB instead of 91.0: one `cargo build --release` now writes the linked
  and stripped file itself, and the image crate carries only the formats the indexer reads [M43.1].

## [0.3.0] — 2026-12-03

### Added

- `man photocat` is installed with the `.deb` and the Arch package, and the portable Linux and
  macOS archives carry the same `photocat.1`: every subcommand, the options, the files, the
  environment, examples and the one promise that the archive is only read [M42.1].
- The window has a help card in English and in Russian — "Getting started", the views, the search
  and filters, tags and the model, people, albums, integrity, the keys and the two network uses —
  and an eleven-step tour that points at the controls themselves, changes the view for each step and
  gives the view back when it ends [M41.1].
- `photocat index --diag` says why a run was slow: the readers against the budget and who chose them,
  the medium streamed and scattered, the seconds inside `ffprobe`, inside the cover frame and in
  reading the cover back, the cost per container, the ten slowest files and the failures with their
  text — kept in the run's row, so the Reports screen keeps it too [M40.1].
- `photocat index --readers N` (or `PHOTOCAT_READERS`) overrides the readers the measured medium
  chose, and `photocat doctor --probe` measures every folder's medium now instead of printing the
  stored number [M40.1].
- The Telegram announcement of a release names what changed: up to six short lines cut from the
  version's section of the changelog — the lead of each bullet, at most two per group — with the
  full list a link away [M38.1].

### Changed

- The notes of a GitHub release are the section of `CHANGELOG.md` that the version tool wrote for
  it, not GitHub's list of pull requests — this repository commits to `main` without them, so the
  first 0.2.0 release went out with an empty body while its changelog told the whole story; a version
  with no section fails the publish instead of shipping empty notes [M38.1].

### Fixed

- The publish job of a release checks out the tree before reading `CHANGELOG.md`: without it the
  0.3.0 run built every artifact and then failed with `awk: cannot open CHANGELOG.md`, so the tag
  was moved onto the fix and the release was built again [M42.1].
- The Arch package declares `hicolor-icon-theme` and names `ffmpeg` and `tesseract` as optional
  dependencies: `namcap` found the icon theme missing, and the optional programs were not named in
  the package metadata at all [M42.1].
- `packaging/version.sh release --push` pushes the branch with the tag; the tag alone left the
  release commit on the machine that cut it — the usage and `docs/PACKAGING.md` promised both, and
  the 0.2.0 release needed a separate `git push origin main` [M38.1].

## [0.2.0] — 2026-12-01

### Added

- The screenshots of the documentation are taken by the window itself: `photocat gui --shots DIR`
  walks every documented screen in English and in Russian, waits until the previews, the model and
  the passes have settled and saves the frame; `docs/screenshots.sh` drives the pass over the demo
  catalogue, refreshes the block of `docs/SCREENSHOTS.md` and checks that the document and the files
  agree — no screen grabber, no click automation, no network, no LLM [M39.1].
- A right click on a tile or a row copies the path or the name and shows the file in the system
  file manager — selected on macOS and Windows, and on Linux through the desktop's
  `FileManager1.ShowItems` or a manager with a `--select` verb; a manager without one (PCManFM)
  gets its folder opened, never the file in an image viewer; the large preview with the path on hover became a setting, off by default [M38.2].
- The full-screen viewer has a system full-screen mode — a word in the tools row and F11; a photo
  and a video share one playback row: ⏮ ▶/⏸ ■ ⏭, the volume next to the transport, the seek bar or
  the slideshow interval, and "In the system viewer" for both [M38.2].
- Versioning has its own tool with an automatic next number: `packaging/version.sh release` picks
  minor when `[Unreleased]` has `Added` and patch otherwise, moves the number in `Cargo.toml` and
  `Cargo.lock`, turns `[Unreleased]` into `[X.Y.Z] — DATE` in both changelogs, commits those four
  files and makes the annotated tag; `bump [X.Y.Z|auto]`, `tag` and `check` stay separate, and
  `check.sh` asks `check` [M38.1].
- The version lives in `Cargo.toml` and nowhere else: `photocat --version` prints it, `--version
  --json` prints `{version, asset, date}` for a script, `doctor` adds the build date, the commit and
  the release file this system takes, and the Windows exe carries the mark and a `VERSIONINFO`
  built from the same number [M34.1, M34.2, M34.6].
- The app can tell that a newer release exists: one request to GitHub's `releases/latest`, made only
  after the owner's one-time answer, cached with its `ETag` (a `304` is “no news” and costs no rate
  limit), silent on any failure, and `photocat --check-updates` prints the answer for a script
  [M34.3].
- A newer release is one discreet chip in the status bar (“Update 0.2.0”); its card shows what's new
  as plain lines, the file for this system and one accent press that opens it in the browser —
  nothing is downloaded, verified or installed by the app, and the card names the last step
  [M34.4, M34.5].
- “Settings → General” holds the version, the update check and an “About” card with the mark, the
  author, the copyright, the Apache-2.0 text, the files the app keeps and a press that copies the
  diagnostics without a single path of the archive [M34.8].
- Two tasks are closed rather than kept open: the rest of the per-medium profile (the order of the
  walk and the batch size on a spinning disk) waits for numbers the owner has no HDD to give, and
  the separate vector file was not needed after f16 and the page packing [M32.4, M33.3].

- `stats --tables` shows where the bytes of the database file lie: every table and index with its
  pages, its bytes and its share of the file, plus the page size and the auto-vacuum mode, so the
  split is read without `sqlite3` [M33.6].
- The size and the quality of a preview are settings: the long side is "Auto" (320 px × the screen
  scale), 256, 320, 480 or 640 px and the quality 60–90; "Settings → Storage" shows both with an
  estimate of the cache this profile would take for the index, measured on twenty photos, and
  "Clear the previews" removes this profile or every one [M33.1].
- The Arch package can be published to AUR with one command, and it builds from the release tarball
  with its checksum: `packaging/arch/push-to-aur.sh VERSION` [M28.3].
- The link preview of a release post is the project's own card: the post names the site, whose
  `og:image` is the 1280×640 social preview served from the site itself, because GitHub's release
  page carries GitHub's own generated card [M28.3].
- The release announces itself in the project's Telegram channel: one job of the `Release` workflow,
  a plain-text message with the version and the links to the release, the releases, the changelog and
  the site, and nothing about the archive; the release body carries a hidden marker, so a release is
  announced once, and `dry_run` shows the text without sending it [M28.3].
- An index run that dies with the process no longer looks like a healthy one: the run leaves a mark
  — the folder, the start time and the count — and a window opened after it shows one line, “the last
  pass was interrupted after N files”, with one button that runs the same pass over the same folder
  again and a “×” that drops the note; no pass starts by itself [M29.6].
- `photocat doctor` opens with the machine itself: the cores, the RAM, the RAM available now and the
  80 % default budget the passes may take; the numbers come from one module on Linux, Windows and
  macOS, with no new dependency [M30.1].
- Every pass takes its threads and its memory from one budget: 80 % of the cores and of the RAM
  available now, lowered by the settings, and one decoded photo is reserved before it is decoded, so
  a worker that does not fit waits and says so instead of pushing the machine into swap; `index`,
  `embed`, `ocr` and `faces` follow it, and on Linux a container's cgroup limit is what the machine
  reports [M30.2].

### Changed

- The system full screen of the viewer is honest: the frame itself is the screen — no window frame,
  no dialog frame and no air around it, no header, no tools row and no series strip — and the
  transport lies over the bottom edge on a plate, gone after 2.5 s without a moving pointer or a key
  [M39.2].
- A new database is built with 8 KiB pages and incremental auto-vacuum, and “Compact” in
  “Settings → Storage” converts an older file once — it says so next to the size — while a file that
  already has the layout only gives its free pages back, without a rebuild: the corpus database went
  from 30.8 MB to 7.9 MB, and the same rows take 8.3 % less room [M33.6].
- A file row stores the hash as 32 bytes instead of a 64-character string, the kind and the date
  source as one-byte codes and the camera as a dictionary id, and the preview path is derived from
  the hash and the profile: the four derived tables keep no copy of the hash and the corpus database
  after "Compact" is 8.7 MB instead of 9.1 MB [M33.5].
- A tag row is four numbers instead of two strings: the tags and their sources live in two
  dictionaries, so the corpus database is 9.1 MB after "Compact" instead of 14.4 MB (a tag row
  206 → 22 bytes) and the tags, the filter and the search see exactly the same thing [M33.4].
- The vectors of CLIP and of faces are stored as f16 instead of f32: half the bytes a vector, and
  after "Compact" the corpus database is 47 % smaller (14.4 MB instead of 27.3 MB), because two
  vectors now share the page one used to fill; the tags, the search and the face groups do not move
  [M33.2].
- A preview lives in a profile of the cache — `thumbs/320-q75/…` — named by the size and the
  quality, so a change starts a new set of previews beside the old one instead of rewriting them;
  the next index renders it, and the old folder stays until it is cleared [M33.1].
- The development documentation is English only: the Russian variants of `AGENTS.md`, the backlog,
  the status log, the architecture, the decisions, the UI, the packaging and the screen list, the
  mock-up notes and the four skills are gone, and `AGENTS.md` §6 says so; Russian stays where the
  owner reads it — the interface, the help, the messages, the release notes and the package texts.
- The module budget: `check.sh` counts production lines per file, per `impl` block and per function,
  `BUDGET_EXEMPT` lists today's 25 offenders and only shrinks, and `docs/ARCHITECTURE.md`
  § “Modules and crates” holds the crate table, the module tree and the numbers the refactor starts
  from [M27.1].
- `main.rs` keeps only the parsing and the dispatch: each subcommand lives in its own file under
  `crates/photocat-cli/src/`, and the shared progress line and spinner in `cli/report.rs`; the words and the exit
  codes of every command are unchanged [M27.2].
- The database module is a folder by subject: `db/schema.rs` is the only place the DDL and `init`
  live, and a query is found by its table; no command, word or byte on disk changed [M27.3].
- The language table is a folder by screen area: `i18n/lang.rs` keeps the mechanism, `i18n/table.rs`
  the ordered areas and `i18n/terms/` the words; every translation is unchanged [M27.4].
- The date arrange pass is a folder: `organize/plan.rs` builds the dry-run plan, `organize/apply.rs`
  creates the links or copies and `organize/export.rs` copies an album; the plan is unchanged [M27.5].
- The comparison and the manifest are a folder: `verify/compare.rs` holds the two-copy check and
  `verify/manifest.rs` the `sha256sum` snapshot; the reports are unchanged [M27.5].
- The built-in player is a folder: `player/demux.rs`, `player/decode.rs`, `player/audio.rs` and
  `player/present.rs`; the frames and the timing are unchanged [M27.5].
- The CLIP side is a folder: `embed/model.rs`, `embed/download.rs`, `embed/tags.rs`,
  `embed/search.rs` and `embed/kmeans.rs`; the tags, the search and the clusters are unchanged
  [M27.5].
- Faces are a folder: `faces/detect.rs`, `faces/align.rs`, `faces/embed.rs`, `faces/clusters.rs`
  and `faces/matches.rs`; the groups and the matches are unchanged [M27.5].
- The interface is a folder: the palette (`ui/theme.rs`), the text helpers (`ui/text.rs`), the drawn
  icons (`ui/icon/`), the buttons (`ui/buttons.rs`), the preview fitting (`ui/image.rs`), the
  widgets (`ui/widgets.rs`) and the frame metrics (`ui/frame.rs`) leave `app.rs` for `crates/photocat-ui/src/`; the
  window is identical [M27.6].
- The shell of the window is a folder: the top strip, the left panel, the content ribbon, the status
  line and the selection bar live in `ui/shell/`; the window is identical [M27.6].
- The grid and the cells are a folder: the three cell views live in `ui/screens/grid.rs`, the file
  and face tiles in `ui/screens/cards.rs` and the album cards in `ui/screens/album_cards.rs`; the
  window is identical [M27.6].
- The inspector is a file: the right panel and the file card (the preview, the shooting
  parameters, the albums and the text) live in `ui/screens/inspector.rs`, the tag blocks of the
  card in `ui/screens/card_tags.rs`; the window is identical [M27.6].
- The viewer is a folder: the full screen — the steps, the series, the photo queue, the player,
  the header, the tools, the playback bar, the drawing and the face panel — lives in
  `ui/screens/viewer.rs`, `viewer_media.rs`, `viewer_parts.rs`, `viewer_frame.rs` and
  `viewer_face_panel.rs`; the window is identical [M27.6].
- The "Integrity" screen is a file: the form, the reminder and the report live in
  `ui/screens/integrity.rs` and `ui/screens/integrity_report.rs`; the window is identical [M27.6].
- The "Trash" screen is a file: the tiles, the emptying confirmation and the move to the OS trash
  live in `ui/screens/trash.rs`; the window is identical [M27.6].
- The "Duplicates & series" screen is a file: the threshold, the pass, the plan and the groups live
  in `ui/screens/dupes.rs`; the window is identical [M27.6].
- The "People" screen is two files: the settings block in `ui/screens/faces.rs`, the quarantine,
  the "all together" search and the face tiles in `ui/screens/people.rs`; the window is identical
  [M27.6].
- The "Albums" screen is two files: the control row, the breadcrumb and the photos in
  `ui/screens/albums.rs`, the tree and the album header in `ui/screens/album_tree.rs`; the window
  is identical [M27.6].
- The "Calendar" screen is two files: the state, the heading, the helpers and the photos of the
  period in `ui/screens/calendar.rs`, the four layers in `ui/screens/calendar_layers.rs`; the
  window is identical [M27.6].
- The album dialogs are a file: the album name and parent, the "add photos to an album" chooser and
  the export plan live in `ui/screens/album_dialogs.rs`; the window is identical [M27.6].
- The settings dialog is a folder: the modal, the seven panes, the storage confirmations and the
  limited-feature dialog live in `ui/screens/settings/` (`mod.rs`, `model.rs`, `tags.rs`,
  `storage.rs`, `programs.rs`); the window is identical [M27.6].
- The folder list and the built-in picker are a file: `ui/screens/folders.rs`; the 374-line
  `roots_modal` is the rows, the footer and the presses applied; the window is identical [M27.6].
- The frame is a folder too: the prologue of a frame and the fourteen pumps of the background
  passes are `ui/actions/` (`mod.rs`, `pump.rs`), the chrome of the window — the top strip, the
  status line, the panels, the dialogs and the "Integrity" form — is `ui/window.rs`; the window is
  identical, and `ui` itself is the last function over the budget [M27.6].
- The content of a frame is a folder: `ui/content/mod.rs` takes the rows and the groups out of
  `App`, draws the ribbon, the view of the moment and the selection bar, and `ui/content/press.rs`
  applies what was pressed after the borrows are released; `impl eframe::App` is a 16-line
  router and `app.rs` is 2 816 production lines, from 3 581 [M27.6].
- The last helpers of `impl App` are files too: the rows and the filters (`ui/actions/library.rs`),
  the albums (`albums.rs`), the selection (`selection.rs`), the passes (`passes.rs`), the faces
  (`face_actions.rs`) and the construction (`init.rs`); `app.rs` keeps the struct and the tests and
  is 1 003 production lines [M27.6].
- The vocabulary of the window is `ui/model.rs`, the month heading is
  `ui/screens/month_heading.rs` and the `WordButton` widget lives with its type in `ui/buttons.rs`;
  `app.rs` is 492 production lines and under the 700-line budget, and the tests are `ui/tests/` —
  the harness in `mod.rs` and one file per screen, so `app.rs` is 456 lines [M27.6].
- The program is a workspace: `crates/photocat-{core,data,engine,ml,player,ui,cli}` and the binary
  `crates/photocat`, so a module that names a crate above it no longer compiles; `cargo build
  --release` still makes one `photocat`, and no command, word or byte on disk changed [M27.7].
- The metadata module is a folder by subject: `derive/hash.rs`, `derive/exif.rs`,
  `derive/preview.rs`, `derive/video.rs`, `derive/text.rs` and `derive/vision.rs`; the hashes, the
  dates, the previews, the probes and the OCR and CLIP inputs are unchanged [M27.8].
- The album export is a folder by step: `export/plan.rs` builds the plan, `export/names.rs` names
  the copies, `export/apply.rs` copies them with the cache in `export/cache.rs`, and `export/cli.rs`
  is the command; the plan and the copies are unchanged [M27.8].
- The drawn icons are a folder: `icon/brush.rs` holds the primitives, and `icon/shell.rs`,
  `icon/views.rs`, `icon/files.rs` and `icon/player.rs` the geometry of their groups; every glyph is
  unchanged [M27.8].
- Reading the index is two functions — `load_index` returns a `Loaded` and `apply_loaded` puts it
  into the window — so no function is over the budget; the window is identical [M27.8].
- The module budget has no exceptions: the last four files and functions were split, `BUDGET_EXEMPT`
  is empty, and `docs/ARCHITECTURE.md` § Measurements records the closing numbers [M27.8].
- Saving the name of a face group no longer stalls the window: the write and the matching step run
  on a thread, the "Save the name" button turns into a spinning arc until the answer is on the
  status bar, and the answer re-reads only the labels and the proposals instead of the whole index
  [M29.3].
- An action a pass makes impossible is no longer a dead button: “Compact the database…”,
  “Clear the previews…”, “Clear the face crops…” and “Rebuild groups” are disabled while a pass
  writes the same data, and the hint names the pass, what is left of it and the way out (“or press
  Stop”); everything else stays live during a run [M29.4].
- The status bar keeps the last message next to the running pass instead of hiding it: a failed
  action stands in the danger tone until the owner acts or drops it with its "×", and the end of a
  pass no longer erases it; a long message is cut to one line with the whole text in its hint
  [M29.2].
- Every file the app creates — a preview, a video cover, a face crop, a showcase or export copy — is
  written beside its target as `<name>.part` and renamed into place, so a crash or a power cut leaves
  whole files instead of half-written ones; the next pass clears the leftovers and rebuilds a preview
  that is gone [M29.5].
- The sizes in “Settings → Storage” are measured when the pane opens and thrown away by the end of a
  pass: no press, and “Database” and “Database file” no longer name two different numbers for the
  same file [M31.4].
- A “Pass reports” window shows the last fifty runs of every pass — date, files, size, time and how
  it ended, with a killed or stopped run in the accent and the number of files it left — and one
  click opens the whole line of a run with the folder, the counters, the report line and the phases;
  the table can be copied as text or as CSV. It opens from the pass word in the status bar and from
  “Settings → Storage”, and a running index now moves its row with every batch, so a run killed with
  the process says how far it got [M31.2].
- A photo is read once during indexing: the sha256, the decoded frame and the EXIF facts come from
  the same bytes instead of three reads of the same file, and a file too large to hold keeps the
  old streaming path and is counted in the report [M32.1].
- An index run measures the folder it is about to walk — 16 MiB read, two seconds at most — and
  takes as many readers as that medium can feed (all of the budget on a fast disk, a quarter on a
  middling one, two on a slow one); the number and the readers are shown by the pass, in its history
  and by `doctor`, and the reading is reused for a week [M32.3].
- Indexing decodes a JPEG at a fraction of its pixels, which is all a 320 px preview, the dHash and
  the sharpness need: on the corpus the photos went from 45–47 s to 5.3–5.5 s and a whole index run
  from 52.6 s to 12.7 s, the duplicate groups re-measured to 99 / 231 against 101 / 234; the hashes
  of an older catalogue are recomputed once, with one line in the report saying so [M32.5].
- Indexing reads the photos first and the videos second, so the grid is complete while the videos
  are still being read: the rows of the photo phase are committed before the video phase starts,
  each phase has its own counters in the progress line (“Photos 1/2 · 1 972/1 972”), and the report
  and the pass history name each phase with its own bytes and seconds [M32.2].

### Fixed
- The Windows exe carries its icon and its version block again: the resource script held the path
  of the mark unescaped, so `rc.exe` read the Actions workspace `D:\a\…` as a control character and
  the Windows build of the first 0.2.0 release failed with `file not found: \?\D:…` — the path is
  written with every backslash doubled and without the verbatim prefix now [M34.6].
- The word search wrote its time into the status bar with five decimals ("746.91174 ms"); whole
  milliseconds now [M39.1].
- The built-in player opens AVI and MPEG-TS videos, draws 4:2:2 and RGB frames (MJPEG from pocket
  cameras showed a black window), and refuses a frame format it cannot draw by name instead of
  showing nothing [M37.1–M37.3]
- Videos of old cameras and phones play with their sound (8-bit PCM in AVI, G.711 in a `.MOV`), at
  their own speed (an AVI had no timestamps and went by in a second) and with a 20 ms sound buffer
  instead of a ten-second one [M37.5]
- `photocat play` reports what a frame costs in the decoder and in the conversion, `doctor` names the
  window's renderer, and the window draws a video at the file's own rate (a 60 fps clip is no longer
  shown at 30) [M37.4a]
- Paths have one spelling: no `\\?\` in the file card, the viewer or a report, and on Windows the
  folder switch and the per-catalog passes work again (a stored path could not be compared with the
  folder you picked) [M36.1]
- The album export asks for a folder with a “Choose the folder…” button instead of a Linux example
  in an empty field [M36.2]
- Saving a name, a tag or a decision on a duplicate during indexing no longer fails with “database
  is locked”: the index commits in batches and gives the lock back within a second, and a power cut
  now costs the batch being written instead of the whole run [M29.1].

### Removed

- The “Check the face model” button on the People page: every face pass verifies the weights by
  sha256 before it loads them, so the button only froze the window for 0.1 s over the same 182 MiB —
  the model line says “· checked at the start of every pass” instead [M35.1].

### Changed

- “Check the model” in Settings → AI model verifies every downloaded weight set — the CLIP tower and
  the face model — in the background instead of freezing the window for 0.14 s over 218 MiB: 400 MiB
  of sha256 in 0.24 s, one line per model with its size and verdict, “verified 2 min ago” on the state
  line, and a damaged file names itself and the `models download`/`faces download` command that
  repairs it [M35.2].

## [0.1.0] — the first release, 2026-11-29

### Added

- Folder indexing: `walkdir` traversal in parallel, `sha256`, a 64-bit dHash, the EXIF date, GPS and
  camera, and a 320 px preview in the cache — nothing is written into the archive folder [M1].
- Videos are indexed with a cover frame, a dHash, a duration and a resolution through `ffmpeg` and
  `ffprobe`; both are optional and every other feature works without them [M4].
- Exact and near duplicates: `sha256` for the exact, dHash with a Hamming threshold (6 of 64 by
  default) for the similar, the "keep" / "spare" decisions in the DB and a CSV plan to review [M2, M5].
- The date showcase: a dry-run plan by default and, only with `--apply`, hardlinks, copies or symlinks
  laid out by date [M3].
- Albums as a tree with a dense file order, in the DB only, and an export of an album as numbered
  copies on disk (`{n}_{orig}`, dry run first) [M19, M20].
- A native egui window: the preview grid with month headings, the calendar, duplicates, albums,
  people, the trash, integrity and the settings dialog [M13, M16, M17, M22].
- Multiple selection of tiles with `Shift`-click and a floating selection bar [M18].
- A full-screen viewer with zoom, panning, flipping and the series of the day [M13c, M13d, M22.7].
- A built-in video player — H.264, HEVC Main, AAC, MJPEG and PCM sound, three threads, no external
  program; a codec outside the scope is refused with the reason and an external player is offered
  only by an explicit press [M14, M26.12].
- CLIP tags and semantic search, local after one consented download: a model catalogue (two CLIP
  ViT-B/32, SigLIP base 224, SigLIP 2 base 224 multilingual), a tag dictionary per model in the DB,
  a percentile threshold per tag and an explicit "not sure" state [M7, M12, M15, M15.4, M15.6].
- A labelled check (`eval`) of the tags: a reproducible sample, `labels.csv`, contact sheets and the
  top-1 / top-3 and confident-tag accuracy [M15.7].
- Text recognition with `tesseract` (optional) and a search by the recognized text [M8].
- People: SCRFD and ArcFace detection and embeddings, face groups, names that pin a group, splitting a
  face off, splitting the picked strangers at once, and the automatic match of a free face to an
  already named person under a closeness and a lead over the next person [M6, M26.10, M26.11].
- Integrity: comparing two copies of the archive, a `sha256sum` manifest, checking a folder against
  it, a GUI screen and a reminder that never starts the check by itself [M9, M10].
- Similar-shot search that stays fast above 20 thousand photos [M11].
- The app trash: a file is marked in the DB and stays untouched on disk; "Empty the trash" moves it
  to the OS trash after a confirmation, and a tile can be restored with one round target [M22.27].
- The interface speaks English and Russian: the English source goes through `i18n::t`, the Russian
  text lives in the `PAIRS` table, the language is chosen in Settings and detected from the system
  locale on the first launch; CLI reports follow the same setting [M21, M23].
- Two themes — dark, light and "follow the system" — from one token palette, with the contrast held
  by a test; the light accent is `#b45309` [M22.1, M22.11].
- The calendar in four layers: years, months, weeks and days, each with the photos of the period
  under its tiles [M22.5, M25.10, M25.11, M25.12].
- A Windows build: an MSVC cross-build from Linux, the VC++ runtime and DirectML in the folder, and a
  folder picker with drive buttons for a Windows disk [M24.4].
- "Find the programs": one press looks for `ffmpeg`, `ffprobe` and `tesseract` in `PATH` and the
  standard places of the system, writes only a program that starts and says what each one is for
  [M26.3].
- A warning mark for a limited feature with an OS-specific install command to copy — nothing is
  installed and no browser is opened [M26.2].
- Catalogs: several roots, each switchable off without losing its rows, each choosing which expensive
  passes run over it (faces, CLIP tags, text) and a confirmed "forget" of derived rows only
  [M26.1, M26.9]. The working catalog is one pill with its menu [M26.7].
- "Compact" for the database file: SQLite's `VACUUM` behind Settings → Storage, with the file's size
  and free share before the press [M26.8].
- This changelog, and the rule that keeps it — `AGENTS.md` §6, `plan/I18N.md` [M26.15].
- The People page keeps its thresholds behind one “Tuning” switch that shows the values and counts
  what the matching sliders would propose before a pass runs [M26.16].
- Automatic face matches wait in a quarantine until the owner confirms them: “Quarantine · N” in the
  group list, “Confirm all”, and `faces --quarantine` / `confirm` / `reject` [M26.17].
- The mark: the cat-aperture logo and its lockup in `assets/`, and the window carries the icon — the
  256 px mark on its plate, embedded in the binary, with 32/64/128 px files for packaging [M26.19].
- The mark and the lockup as SVG with the colours in CSS variables (`photocat-mark`,
  `photocat-paper`, `photocat-word`, `photocat-band`), rendered into every PNG by `assets/render.sh`,
  and the README picks the lockup that matches the reader's theme [M26.21].
- The lockup is the owner's new layout: the app's own mark beside the word, 800×220 — the size the
  README shows it at — with the ink framed by equal air and no cropping [M26.22].
- Screenshots of every screen, in English and Russian, and the gallery in `docs/SCREENSHOTS.md`
  and `docs/SCREENSHOTS.md`.
- The social preview, 1280×640: the lockup on its plate as `assets/photocat-social.svg`, rendered by
  `assets/render.sh` into the PNG that GitHub's *Settings → General → Social preview* takes — the
  card a link to the repository unfolds into in Telegram, Slack, Discord, Reddit and X.
- A landing page for GitHub Pages: `docs/index.md` and `docs/index.ru.md` are the only two files of
  `docs/` that carry front matter, so they are the only ones Jekyll renders; they say what the
  project is in the words people search for and link every document by its GitHub URL instead of
  publishing a second copy that would drift (`docs/_config.yml`).
- The site is pointed at from both sides: `homepage` in `Cargo.toml`, the repository's Website field
  and the line under the title of both READMEs; `docs/_config.yml` gives it a sitemap and puts the
  social preview into `og:image`.
- Releases for Linux, Windows and macOS: `git tag v0.1.0` builds a `.deb` for Ubuntu, Debian and
  Linux Mint, an Arch Linux package, a portable Linux folder, a Windows zip and a macOS `.dmg`, and
  attaches them with `SHA256SUMS.txt` to the GitHub release — `docs/PACKAGING.md` [M28.1].
- A desktop entry and the four icon sizes in the Linux packages, so the program has a place in the
  menu and an icon in the dock [M28.1].
- Every pass leaves one row in the catalogue's new `runs` table — what ran, over what, how many
  files and bytes, how long, where the time went and how it ended; the last 200 runs are kept, and
  a run killed with the process is marked as interrupted instead of disappearing [M31.1].

### Changed

- Every screen rebuilt after the owner's mock-ups (`docs/references/mockups/`, `plan/M22-ui-spec.md`):
  one card frame, one accent button per screen, an icon on every action button, mono numbers [M22.x].
- The People screen: the group list moved into the right panel with the best face of each group as its
  icon [M22.26], and its settings — the model, the licence, the consent and the download, the three
  thresholds and the two passes — left the settings dialog for the screen [M26.5] and then the left
  panel for the top of its own page [M26.14].
- The left panel became the map of the application: the summary moved into the status bar [M25.5], the
  tag threshold is pinned above the cloud [M25.6], the years are a cloud of chips [M25.2] and "No
  date" / "No preview" are filters of their own [M25.4]. The tag filter accumulates over several tags
  [M25.1].
- "Text on photos" left the left panel for Settings → Text on photos, with the `tesseract` path and
  its version [M25.13].
- The settings dialog keeps one size in every section: no row widens the pane, the body scrolls, the
  scroll offset belongs to the section [M26.13].
- A layout that survives a narrow window: the ribbon is measured before it is drawn and wraps, below
  670 px the whole left panel scrolls, every dialog clamps to the window and scrolls its body [M26.6].
- The model weights are downloaded by the binary itself over HTTPS (`ureq` + `rustls`), with consent
  and a `sha256` check, so a machine with nothing installed can fetch a model [M24.1, M24.2].
- The top bar carries the logo itself, painted in the accent of the theme — `#b45309` on the
  light palette — instead of the drawn photo-library glyph [M26.20].
- An automatic match no longer joins a named group by itself: the step proposes a face, and a
  confirmation or a refusal is the owner's decision [M26.17].
- The duplicate settings left the left panel for the page that owns the groups: the threshold,
  “Find groups”, the summary and the plan stand above the cards [M26.18].
- The READMEs and the crate metadata name the project the way people search for it: a photocatalog,
  a photo catalogue, a photo organizer, with the search words in a section of their own.

### Fixed

- The dHash is computed on the EXIF-oriented frame, so two false duplicate groups of portrait shots
  are gone (103 → 101 groups on the corpus) [M22.2].
- The OCR heuristic proposed 203 candidates instead of 357 while no CLIP model had ever been picked:
  the tag branch looked the dictionary up by an empty model id [M23.6].
- The Windows top strip grew to 42 px after a background pass had shown its progress row; it is
  32 logical px at every scale now [M26.4].
- The settings dialog widened from 794 to 966 px in "Tags", where the dictionary's action row asked
  for 716 px inside a 520 px column [M26.13].
- The tile preview fills its 4:3 frame with a centring crop instead of a letterbox, and the long file
  name is cut to the room the size leaves, so the right panel keeps its 280 px and the grid no longer
  jumps when a photo is selected [M22.15, M22.25].
- A finished integrity pass writes its report on a machine where the cache folder does not exist
  yet: the folder is created before the file instead of the report being lost [M10].
- The “keep” target of a duplicate follows its word in both languages, so “оставить” stays on
  one line, and the digits at the right of a list row no longer run under it [M26.20].
- The Trash screen's header counts the files in the trash instead of showing “0 files, 0 B”.
- The duplicates header and the status bar count groups with the right plural: “1 group”
  instead of “1 groups”.

### Removed

- `scripts/fetch-model.sh`: the model download is the binary's business, and an application that runs
  on Windows ships no shell script [M24.1].
- “Detach the auto-matched” and the `auto` mark: nothing joins a group by itself any more [M26.17].
