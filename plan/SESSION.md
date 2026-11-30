# SESSION — M29: a pass stops owning the window

> Entry point: `plan/STATUS.md` (`STATE:` line) and `plan/BACKLOG.md` § M29. The M13–M14c log that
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

## Next: M29.6 — an interrupted run leaves a mark

`settings.index_run` holds the started time, the root and the count; it is cleared on a normal end
and on `Stop`. A window opened on a stale mark shows one line — “the last pass was interrupted after
N files” — and offers the same run again; no pass starts by itself. The mark survives a `kill -9`,
and the test of M29.1 is the test of this one.
