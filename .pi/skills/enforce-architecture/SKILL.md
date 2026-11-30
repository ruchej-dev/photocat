---
name: enforce-architecture
description: "Check photocat's layer boundaries: a crate depends only on the crates below it, the core does not know about egui, and no code deletes or renames files. Use when moving code, adding a dependency, before a commit and at the end of any task that touches `crates/` or `Cargo.toml`."
license: MIT
compatibility: pi
metadata:
  audience: agents
  workflow: architecture
---

# Keeping photocat's architecture

The layer map is not a wish: a crate depends only on the crates below it, the GUI contains no logic,
and archive files are untouchable. This skill is the procedure for checking the boundaries before a
task is called done.

## When to apply

- Adding, moving or deleting code across a module boundary.
- A new dependency in `Cargo.toml`.
- Reviewing a change or closing a task that touched `crates/`.

## Sources of truth

| Document | What it contains |
|---|---|
| `AGENTS.md` §1, §3 | The prohibitions and the crate map |
| `docs/ARCHITECTURE.md` | Layers, the data flow, the DB schema |
| `docs/DECISIONS.md` 0055, 0008, 0005 | The crates, why the boundary exists, why files must not be deleted |
| `.pi/skills/enforce-architecture/scripts/check.sh` | The machine check |

When these four disagree — fix them all in one change. A violation is not "fixed" by weakening the
rule: either the code, or a proposal to the owner.

## The automatic check

```bash
bash .pi/skills/enforce-architecture/scripts/check.sh          # the fast check
bash .pi/skills/enforce-architecture/scripts/check.sh --build  # + cargo check
```

What is checked:

1. The crate graph (ADR 0055): `cargo tree -e normal -p <crate>` reaches only the crates below it —
   `core` ← `data` ← `engine`/`ml` ← `ui`/`cli` ← `photocat`. The compiler refuses an upward `use`;
   the check states the edge the manifest could add by accident.
2. The heavy dependency trees live in one crate: `egui`/`eframe` only in `photocat-ui`, `ort`/
   `tokenizers` only in `photocat-ml`, `rff-*`/`cpal` only in `photocat-player`, `ureq` only in
   `photocat-ml`.
3. There is no `fs::remove_file`, `fs::remove_dir`, `fs::remove_dir_all`, `fs::rename` in the
   production sources of `crates/` — archive originals are untouchable (ADR 0005). The single
   exception there is `crates/photocat-data/src/storage.rs`, which cleans `<cache>/photocat/` only.
   An integration test (`crates/*/tests/*.rs`) may clear the tree it made under the OS temp dir;
   a unit-test module inside a production file is still production code for this rule.
4. The network is only for model weights: one HTTP client (`ureq`, ADR 0047), used only in
   `crates/photocat-ml/src/embed/download.rs`, GET requests only — no second client and no data
   leaving the machine (ADR 0015).
5. Every dependency is mentioned in `docs/DECISIONS.md` (a warning, not an error).
6. The code speaks English (AGENTS.md §6): no Cyrillic identifier in `crates/`, and
   `cargo test --test source_language` passes — the converted modules hold no Russian comment or
   string, and the `PENDING` list has no stale entry.
7. The module budget (ADR 0055): production code ≤ 700 lines per file, an `impl` block ≤ 800, a
   function ≤ 200; `scripts/budget.awk` counts and `BUDGET_EXEMPT` holds today's offenders.

## The module budget

A module owns one screen or one pass. The budget is what stops the next 28 000-line file from
appearing one screen at a time:

| What | Limit |
|---|---|
| production lines in a file | 700 |
| lines in an `impl` block | 800 |
| lines in a function | 200 |

`budget.awk` strips comments and string literals, counts braces, and ignores the
`#[cfg(test)] mod tests` block: the budget is about what a reader has to hold in mind, not about the
tests. It can be run on one file:

```bash
awk -v file=crates/photocat-ui/src/screens/grid.rs \
  -f .pi/skills/enforce-architecture/scripts/budget.awk \
  crates/photocat-ui/src/screens/grid.rs
# crates/photocat-ui/src/screens/grid.rs	file	-	282
```

`check.sh` compares the result with `BUDGET_EXEMPT` (section 7) and fails on four things: an item over
the budget that is not in the list; an item that grew past its recorded count; an entry whose item is
now under the budget (remove the entry, do not keep it); an entry whose item no longer exists (a
rename or a move — update the entry). When a move shrinks a file, lower its number in the same
change: the list only shrinks.

## A manual checklist by crate

### `photocat-core` (L0)
- Allowed: `image`, `image_hasher`, `kamadak-exif`, `sha2`, `chrono`, `serde_json`, `anyhow`, and
  `turbojpeg` on Linux only.
- Forbidden: `rusqlite`, `egui`, `rayon`, `walkdir` — reading one file is not their job.
- Check: functions take a `&Path` and return values; they do not write to the DB.

### `photocat-data` (L1)
- Allowed: L0, `rusqlite`, `chrono`, `serde_json`, `trash`, `walkdir`, `anyhow`, `std`.
- Forbidden: image decoding, `egui`, a background pass.
- Check: the schema changes only through `CREATE TABLE IF NOT EXISTS` / `ALTER TABLE`, no data is
  lost; `human()` is the only size formatter.

### `photocat-engine` (L2)
- Allowed: L0, L1, `rayon` and `walkdir` in `index` and `verify`.
- Forbidden: `egui`, `eframe`, reading GUI settings.
- Check: `organize` without `--apply` creates nothing; `dupes` does not write to the DB; `verify`
  and `manifest` only read the archive, `manifest` writes the single file given by an explicit
  `--out`, and only in full (an incomplete snapshot is not created).

### `photocat-ml` (L2)
- Allowed: L0, L1, `ort`, `tokenizers`, `image`, `rayon`, `serde_json`; `ureq` only in
  `crates/photocat-ml/src/embed/download.rs`.
- Forbidden: `egui`, `eframe`, an HTTP client anywhere else, sending anything about the archive.
- Check: the weights come only from the consented download or a local folder; `eval` reads the
  CLIP tags rather than re-running the model.

### `photocat-player` (L2)
- Allowed: `rff-format-*`, `rff-codec-*`, `cpal`, `rayon`, `std`, and `photocat-core` if it ever
  needs a translated word.
- Forbidden: `egui`/`eframe`, `rusqlite`, `photocat_data`, starting external programs (`tools`).
- Check: the player only reads a file, writes nothing into the archive; `play` is dispatched from
  `main.rs` to `player::cli`, the only CLI entry, and it has no graphics.

### `photocat-cli` (L3)
- Allowed: every crate below, `anyhow`, `chrono`, `rusqlite` (the report takes a connection).
- Forbidden: `egui`/`eframe`, decoding on a path that should be a pass, a GUI type.
- Check: one file per subcommand; the shared progress line, spinner and short version are
  `report.rs`; the words go through `i18n::t`/`fill`.

### `photocat-ui` (L3)
- Allowed: everything below + `eframe`/`egui`.
- Forbidden: SQL strings, decoding full-size images on the UI thread, logic that cannot be checked
  without a screen.
- Check: logic is moved into `photocat-engine`/`photocat-ml`/`photocat-data`; the window keeps
  fetching and drawing.

## Signs that the boundary is already broken

- `conn.execute(` or a `SELECT …` string appeared in `photocat-ui`.
- `image::open` appeared in `dupes.rs`.
- A new file passed 700 lines, or a function passed 200.
- `photocat-core` learned about `rusqlite`, or `photocat-data` about `egui`.
- `organize` learned to delete "the excess" instead of reporting.
- `verify` or `manifest` write into the archive folder without an explicit `--out` or delete files.
- A new dependency without a row in `docs/DECISIONS.md`.

## Bottom line

A task is not closed if `check.sh` is red. The report of the check is one line in `plan/STATUS.md`
("boundaries: ok", or exactly what is left).
