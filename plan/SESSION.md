# SESSION — M31: the pass report (M29 and M31.1 logged below, newest at the end)

> Entry point: `plan/STATUS.md` (`STATE:` line) and `plan/BACKLOG.md` § M31. The M13–M14c log that
> used to stand here is kept in `plan/STATUS.md` § M13 / § M13b / § M13c.

## M29.1 — the index commits in batches (done 2026-11-30)

**Goal.** The database is writable between batches, and a crash costs a batch, never the run.

**The defect it fixed.** The writer thread opened one transaction for the whole run
(`crates/photocat-engine/src/index.rs`), so a name saved from the window waited `busy_timeout` (2 s) and
failed with `database is locked`; after `kill -9` the whole run was lost.

**What was done.**

1. `index::Batch { rows: 500, every: 1 s }` — the writer commits on whichever comes first and once
   more when the pool drops its sender. `PHOTOCAT_INDEX_BATCH_HZ` overrides the rate (a measurement
   hook, the same style as `PHOTOCAT_BENCH_DB`).
2. `HAND_OVER` — 250 ms of free lock after every batch. Without it a commit frees the lock for
   microseconds only (the next queued row takes it back) and a second connection waits out the whole
   batch: SQLite's busy handler retries at most every 100 ms.
3. `PRAGMA busy_timeout` 2000 → 5000 in `db/schema.rs`.
4. Tests: three unit tests on the writer in `index.rs`; `crates/photocat/tests/index_batches.rs` — a
   real `photocat index`, `SIGKILL` mid-run, `integrity_check`, and the next run skipping the kept
   rows — plus its `#[ignore]`d measurement twin (`PHOTOCAT_BENCH_CORPUS`).
5. The archive guard of `check.sh` names its subject: the production sources. An integration test may
   clear the tree it made under the OS temp dir.

**Measured (corpus, 2 230 files / 21.2 GiB, a fresh cache per run, release).**

| Run | Wall time | Longest wait of a second connection |
|---|---|---|
| one transaction (the code before M29.1) | 57.1 s | every write refused after `busy_timeout` |
| 1 batch a second (the default) | 56.6 s | 1.04 s |
| 10 a second | 55.7 s | 0.11 s |
| 100 a second | 58.3 s | 0.02 s |

No write was refused at 1, 10 or 100 batches a second (841 / 1 457 / 1 719 writes). The cost of the
highest rate against the single transaction is **+2.1 %**.

## Checks (M29.1)

- [x] `cargo test` — 374 passed, 0 failed, 19 ignored
- [x] `cargo clippy --all-targets` — clean
- [x] `cargo test --test source_language` — 3 checks
- [x] `bash .pi/skills/enforce-architecture/scripts/check.sh` — 47 checks, 0 violations
- [x] `rust-analyzer diagnostics .` — 0 errors
- [x] numbers on the corpus, in `plan/STATUS.md` and `docs/ARCHITECTURE.md`

## M29.2, M29.3 and M29.4 (done 2026-11-30)

These three are logged in `plan/STATUS.md` § “Where we are” with their numbers: the status bar's two
slots and the danger tone (M29.2), the face-group name saved on a thread with the spinner on the
button (M29.3), and the four actions a run disables with the reason in their hint (M29.4).

## M29.5 — a crash never leaves a half-file (done 2026-11-30)

Logged in full in `plan/STATUS.md` § “Where we are” and `plan/BACKLOG.md` § M29.5. In one line:
`photocat_core::atomic` writes everything into `<name>.part` and renames it into place, the next pass
sweeps the leftovers, `files.thumb` is a promise the file keeps (`index::preview_ok`), and two
integration tests freeze a run mid-copy with `SIGSTOP` and kill it. Index cost measured at nothing
(62.8 / 65.7 s before, 59.6 / 60.8 s after); the `fsync` of the first version cost 8–14 % and was
dropped for the cache.

## M29.6 — an interrupted run leaves a mark (done 2026-11-30)

Logged in `plan/STATUS.md` § “Where we are” and `plan/BACKLOG.md` § M29.6. In one line: the run
writes `settings.index_run` (`{ started, root, count }`), the writer moves the count inside the batch
transaction, the end of the run — complete, stopped or failed — clears it, and the top strip shows
one line with “Index again” and a “×”. On the corpus a `SIGKILL` 12 s in left 384 rows and a mark
counting 384; the next run finished with 1 846 indexed + 384 unchanged and no mark; the index time
stayed at 61.8–67.7 s (59.6–65.7 s before). A second window on the same DB while a run goes sees the
mark of that run — only the run itself knows it is alive.

## M31.4 — the sizes in “Storage” stop being stale (done 2026-11-30)

Taken first from § M31 because it is the one task of the milestone that touches no schema: § M31.1
needs `runs` and a schema bump, this one is a cache with a wrong lifetime.

**The defect.** “Settings → Storage” kept the used space in `App::storage_usage` until the owner
pressed “Compute the used space” again, so after a pass it showed sizes of an earlier minute — and
“Database:” (a number from that press) sat over “Database file:” (a number of this frame), which is
why the two rows of the same file could name 63.7 and 380.5 MiB.

**What was done.** `storage::usage` takes `db_bytes` — the number `db::db_space` gave — instead of
reading the file a second time, so the two rows cannot disagree by construction. `settings_storage`
measures the file's facts and the four folder walks on the frame that opens the section; the button
and the `Calculate` icon it used left the pane, the table and the icon set. `App::reload()` — the end
of every pass, a cleaning, another catalogue — drops both cached values, and the compaction pump
restores its own `after` after the reload, so the pane needs no second read.

**Measured** (this machine's corpus cache, 5 111 files: 2 556 previews, 2 506 face crops, 24 model
files; release, `settings_measurement`): **13.0 ms** a visit and **2.5 µs a file**, both database rows
**30 793 728 B**, 2.6 MiB of free pages. On the owner's archive ≈46 000 previews and ~50 000 face
crops resolve to 0.2–0.3 s once per opening.

**Checks.** `cargo test` **424 passed, 0 failed, 23 ignored** (+1: the pane measures with no press,
the two rows are equal, the end of a compaction empties `storage_usage` and keeps its own `after`);
clippy clean; `source_language` 3; `check.sh` 47 checks / 0 violations — the first run failed §3
because the new test deleted its temporary database, and the test now leaves it like its neighbours;
`rust-analyzer diagnostics .` 0 errors.

## M31.1 — the `runs` table (done 2026-11-30)

Logged in full in `plan/STATUS.md` § “Where we are” and `plan/BACKLOG.md` § M31.1. In one line:
schema 12 adds `runs`, `db/runs.rs` inserts the row as `interrupted` before the pass works and
writes the truth when it ends (the index inside the writer's last commit, an error as `failed`
through `Drop`), all eleven kinds are wired, and the table keeps the last 200 rows. On the corpus
`index` took 63.0 / 68.9 s with the row in place; a `SIGKILL` leaves `interrupted`.

## M31.2 — the “Pass reports” window (done 2026-11-30)

Logged in full in `plan/STATUS.md` § “Where we are” and `plan/BACKLOG.md` § M31.2. In one line:
`ui/screens/reports.rs` reads the last 50 runs once and draws a six-column table under one scroll —
the opened row's line, counters, report and phases stand directly under it — with “Copy as text”,
“Copy as CSV”, the status-bar word — always there, “Ready” next to a message too — and “Settings →
Storage” as the two ways in; and `Run::progress_in`
moves the row of a running index inside the batch it already commits, so a killed run says
“371/2230 · interrupted · 1859 left” instead of four zeros. Window 0.12 ms a frame with 50 rows;
`index` 63.2 / 65.4 s; `cargo test` 436 passed, 24 ignored.

## Next: M31.3 — the end of a pass says the summary

The status line shows the report line of the pass that just ended (“indexed 45 941 files in 24 min
12 s, 112 MB/s, 3 errors”), a click on it opens the row of that run in the reports window of M31.2,
and the errors are a number with a way in — a click filters the report to the files that failed. The
sentence must be the CLI's own, byte for byte, and that is the measurement of the task.

## M33.1 — the preview is a profile (done 2026-12-01)

**Goal.** The `320` buried in `index.rs` becomes two settings — the long side and the JPEG quality —
and the pair names a folder of the cache, so a change starts a new set of previews instead of
rewriting pictures the rows still point at. The owner asked for the cache to shrink without losing
a thing (`plan/BACKLOG.md` § M33); this task is the lever that makes the size a measured choice.

**What was done.**

1. `derive::Profile { side, quality }` with `name()` (`320-q75`) and `rel(key)`
   (`320-q75/<2>/<key>.jpg`); one `encode_jpeg` for the cache and for the estimate; one
   `preview_bytes` that measures without writing. `analyze_bytes`/`analyze_image`/`analyze_video`
   take the profile; the video cover's ffmpeg quality follows it too.
2. `Settings::{preview_size, preview_quality, ui_scale}` — `Auto` = 320 × the screen scale, which the
   window writes like the renderer's name, so a CLI pass renders for the same screen. `preview_ok`
   requires the profile prefix, so the next pass re-renders every file once into the new folder and
   leaves the old one byte-for-byte.
3. `storage::clear_thumbs_profile` beside `clear_thumbs`; the one "Clear the previews…" confirmation
   names this profile and offers "Clear every preview…" as its second button.
4. `storage::preview_estimate(db_path, profile, 20)` renders twenty photos of the catalogue in memory
   and projects the average over the rows that have a preview. The "Previews" block of
   "Settings → Storage" runs it on a background thread when the pane opens.
5. The budget split `db/settings.rs` into `db/settings/{mod,enums}.rs` and the Storage pane into four
   functions — the file and the function were both over their limit with the block in.

**Measured (corpus, release).** 320-q75 **11 735 B** a preview → **514 MiB** for 45 941 files;
320-q70 10 773 B → 472 MiB; 256-q75 8 133 B → 356 MiB; 480-q75 22 752 B → 997 MiB. What the disk
got: 27 099 956 B / 2 229 = 12 158 B at 320-q75 and 17 162 275 / 2 229 = 7 700 B at 256-q70 — the
estimate is within 2–4 %. A profile change re-rendered 2 230 files in **28.2 s** (photos 5.8 s,
videos 22.1 s) with the old folder untouched; a repeated pass with the same profile skipped 2 229
files in **0.5 s**; a cold 320-q75 pass 32.7 s. Lossless WebP 68 752 B against JPEG's 11 190 B.

**Left.** M33.2 was next in the milestone and is done below; the milestone moves to the tag rows.

## M33.2 — the vectors are stored as f16 (done 2026-12-01)

**Goal.** The database, not the preview cache this time. A 512-number vector took 2 048 B in
`embeddings.vec` and in `faces.embedding`; M33 put the target at ≤150 MiB for 45 941 files, and the
plan named the real defect itself: a 2 KiB BLOB in a 4 KiB page is half a page of air.

**What was done.**

1. `db/vectors.rs` is new: `f16_blob`, `decode(blob, dtype)`, `f32_from_blob`, `f16_from_blob` and
   the conversion — `f32_to_f16` rounds to nearest and ties to even, `f16_to_f32` is exact. It is
   ours because `f16` is still unstable on stable Rust (issue #116909) and a crate for forty lines
   would be a dependency with an ADR of its own (ADR 0063).
2. Schema 13: `embeddings` and `faces` gain a `dtype` column; a fresh database defaults it to `f16`,
   an old one gets it as `f32` (`ensure_column`), and the migration rewrites those rows once.
   `shrink_vectors` runs both tables in one transaction, a thousand rows at a time in rowid order —
   the BLOB and its `dtype` in the same `UPDATE`, so a row never claims a form it does not hold.
3. `db::load_embeddings` and `db::load_faces` decode by the row's own `dtype`; `db::save_embedding`
   and `db::save_faces_for_file` write `f16`. The ML crates did not change a line: search, k-means,
   retag, the face clusters, the matches and `eval` all read through those two functions.
4. Four tests in `db/tests.rs`: all 65 536 f16 bit patterns read back exactly, a normalized
   512-dim vector keeps its direction, an embedding and a face row take a kilobyte, and a schema-12
   store is rewritten once with its values intact.

**Measured (corpus, release).** A row 2 048 → 1 024 B: `embeddings` 4 573 184 → 2 286 592 B,
`faces` 5 115 904 → 2 557 952 B. The file after a `VACUUM` 27 299 840 → 14 356 480 B (−47.4 %);
of the 12.9 MB, 4.8 MB is the payload and 8.1 MB the page packing. The migration 30 / 35 / 37 ms for
4 731 vectors, the next open 5–8 ms with no write. The gate: `eval --labels a-phone` identical
(top-1 85.4 %, top-3 97.6 %, confident 79.7 %, furniture 13/13 at the 70 % percentile), `faces
--list` identical line for line, `search "торт"` the same three files at the same 8 ms.

**Left.** M33.3 (the vectors leave the database) is conditional on M33.2 not being enough, and it
was enough; M33.4 followed (below), and M33.5 is the row of a file.

## M33.4 — a tag row is four numbers (done 2026-12-01)

**Goal.** The plan named the defect itself: `tag` and `source` repeated 643 000 times. The
measurement found the bigger half — the row's three b-trees repeated them again.

**What was done.**

1. Schema 14: `tags(file_id, tag_id, source_id, score)`, `WITHOUT ROWID`, key
   `(source_id, file_id, tag_id)`; two dictionaries, `tag_names(id, tag UNIQUE)` and
   `tag_sources(id, source UNIQUE)`. `db::replace_tags` writes an id on first sight and never
   reuses or deletes one, so a row and its word cannot drift; `tag_defs.tag_id` (the slug) stays
   the owner's stable name of a tag through a rename of its label.
2. `tag_ids` rebuilds the text table in one transaction — the new table beside the old, the rows
   joined through the dictionaries, then the swap — so an interrupted upgrade leaves the text
   table whole. The CLIP trigger is dropped and recreated around it, because it named the `source`
   column; it now deletes through `tag_sources`.
3. Not one ML/UI line changed: `load_tags`, `load_visible_tags`, `tag_file_counts`, `tagged_files`
   and `replace_tags` keep their signatures and do the join inside the DB crate. `tag_hidden` stays
   keyed on the word the owner saw.
4. **The plan's `idx_tag` did not survive the measurement.** On a `WITHOUT ROWID` table a secondary
   index repeats the key columns: it cost 19.1 B a row and was used by nothing but a scan of a
   690 KB table. It is gone (ADR 0064), and the backlog's hint is corrected in place.
3 tests in `db/tests.rs`: the row is four numbers and the ids are stable across passes and sources,
a schema-13 text table is rewritten once with its weights and its trigger, and a renamed label keeps
the definition's id.

**Measured (corpus, release).** 31 262 rows: the text table with `sqlite_autoindex_tags_1`,
`idx_tag_source` and `idx_tag` 6 447 104 B (206.2 B a row) → the integer table 679 936 B
(21.75 B a row, 9.5×); the file after `VACUUM` 14 356 480 → 9 109 504 B; the migration ~18 ms; every
`(file, label, weight, source)` triple identical; `eval --labels` 85.4 / 97.6 / 79.7 %; `search
"торт"` the same files at 8 ms; `ocr --dry-run` 33 ms without the index against 38 ms with it.

**Left.** M33.5 — a `files` row — is the last fat row of the milestone; M33.7 collects the numbers.

## M35.1 — the People page loses the “Check the face model” button (done 2026-12-02)

**Goal.** No control that repeats an automatic check; the page says where the check happens.

**What was done.**

1. The button and `FaceSettingsPress::Check` are gone from `crates/photocat-ui/src/screens/faces.rs`,
   and the branch in `crates/photocat-ui/src/content/press.rs` with it. The state line grew the
   clause the button answered for: `buffalo_l · 182.4 MiB · in place · checked at the start of every
   pass` — still one 11 px line, so the group on screen stays at 223 px.
2. Three dictionary entries left (`Check the face model`, `the face model is checked: sha256 matched`,
   `the face model is not ready`), one entered (`checked at the start of every pass`), both languages.
3. The check itself did not move: `faces::check_model` still runs in front of `FaceModel::load` in
   every pass. `crates/photocat/tests/face_weights.rs` proves both halves of the refusal — a 1 KiB
   weight file is “is damaged (det.onnx) … sha256 …”, a missing one names `faces download --yes`.
   It lives with the integration tests because the archive guard lets a test under `crates/*/tests/`
   build and clear its own temp tree.
4. A window test names the new clause in both languages and fails if the button comes back.

**Measured (this machine, release).** The removed press: `check_model` over 191 307 687 B,
**108–111 ms** on the frame thread (three warm runs 111.2 / 110.1 / 109.9 ms; 136.2 ms on the first,
cold read). The page now: the worst frame of the People
screen with the real weights in place **8.91 ms** (39 frames in 0.19 s during a name save).

**Checks.** `cargo test` 484 passed / 0 failed / 27 ignored; clippy clean; `source_language` 3;
`check.sh` 52 checks / 0 violations; `rust-analyzer diagnostics .` 0 errors.

**Left.** M35.2 — one “Check the model” in Settings → Models for both weight sets, in the background,
with the time of the last verification and the way out for a damaged file.

## M35.2 — one check for both weight sets, in the background (done 2026-12-02)

**Goal.** One press verifies every downloaded model, off the frame, and says when it was checked.

**What was done.**

1. `crates/photocat-ml/src/check.rs` (new L2 module): `check_all(&settings)` hashes the active CLIP
   model (`embed::check_model_in`) and `buffalo_l` (`faces::check_model`) in one thread and answers a
   `CheckReport { sets: Vec<SetReport>, seconds }`, each set with a title, its bytes and
   `SetOutcome::{Verified, Absent, Failed(text)}`. An absent set is skipped, not failed — the face
   model is optional; a failure keeps the text the pass itself prints.
2. Both check messages grew the command that repairs a damaged file
   (`photocat models download --id …`, `photocat faces download --yes`), so the pane and the status
   bar always name the way out.
3. Settings → AI model: the state line reads “Downloaded · 217.5 MiB · verified 2 min ago”, or
   “… · never checked yet” before the first press — the old “Downloaded · verified” claimed a check
   nobody had made. The one button spins with `WordButton::pending`, `App::start_model_check` spawns
   the thread and `pump_model_check` reads the answer; one 11 px line per model lands under the state
   (a failure in `danger`), one sentence in the status bar.
4. `settings.model_checked_at` (epoch seconds of `db::now()`) keeps the moment across a restart, and
   the new `db::ago_in` words it (“just now”, “2 min ago”, “3 h ago”, “2 d ago”). The moment is
   stamped only when every set that is on disk matched.
5. Eight dictionary entries in, two out (`Downloaded · verified`, `the model {} is verified: …`).
   Tests: a window test presses the button with both sets in a temp folder (spinner in flight, the
   damaged line with its command, then a good report stamps the moment and draws two lines), a unit
   test for an empty models folder, `crates/photocat/tests/model_check.rs` for both refusals, and the
   ignored measurement.

**Measured (this machine, release, the real weights 399 936 000 B).** The check **0.238 / 0.238 /
0.241 s** warm, a second pass the same. The frame during it over the corpus catalogue, 1240×840:
42–46 frames, the worst **5.61 / 5.76 / 7.36 ms** (9.34 ms on the first, colder run). What it
replaced blocked the frame for **137 / 138 / 141 ms** over the CLIP set alone.

**Checks.** `cargo test` 487 passed / 0 failed / 29 ignored; clippy clean; `source_language` 3;
`check.sh` 52 checks / 0 violations; `rust-analyzer diagnostics .` 0 errors.

**Left.** Nothing in the queue M29–M35. M37.4b waits for the owner's Windows numbers, M28.2 for his
call on the glibc floor, and the man page of ADR 0053 is still missing from the package.
