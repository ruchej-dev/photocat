---
description: "Refresh the screenshots and the text of docs/SCREENSHOTS.md for both languages"
argument-hint: "[screens the owner named — empty refreshes every picture]"
---

Refresh the documentation pictures of photocat and the text that describes them. The pictures are
taken by the window itself, so this task is mostly a review, not a photo session.

Order, do not reorder:

1. `bash docs/screenshots.sh --check` — the state before the change: which pictures exist, which
   links are broken, whether the generated block of `docs/SCREENSHOTS.md` is the one the files
   produce. Fix nothing yet.
2. `bash docs/screenshots.sh` — the pass over the demo catalogue (`$PHOTOCAT_DEMO_CACHE`,
   `~/.cache/photocat-demo` by default). It prints one line
   per picture it **wrote** and the status line of that frame, then `pictures: N changed, M
   unchanged`, then the refreshed block of the document. A `stale` line means the pass no longer
   takes that screen: delete the file **and** its section by hand — the script deletes nothing.
3. If the demo cache is gone, `bash docs/screenshots.sh --prepare DIR` builds it from a folder of
   the demo photos, which the owner names — the script has no path of its own (`index`, `embed`,
   `ocr`, `faces`). The albums, the tag thresholds and the seven face names are
   made by hand once — the commands are in `docs/SCREENSHOTS.md` § "The demo catalogue". Do not
   invent identities: the names are labels for the pictures.
4. Look at every changed picture, in both languages (`docs/screenshots/en/…`, `docs/screenshots/ru/…`).
   A changed picture usually means one of two things: the interface really changed (the text of the
   section is wrong now), or the state the setup builds is wrong (the picture shows an empty grid, a
   dialog cut in half, a Russian label running over an English one). The second is a defect of
   `crates/photocat-ui/src/shots.rs`, not of the picture — fix the setup and run again.
5. Update the text of `docs/SCREENSHOTS.md` **minimally**: the sentence that describes what the
   picture shows, the name of a screen or a control that moved, a number that the picture states.
   This is the only step that needs judgement — the script cannot read a screenshot. Do not rewrite
   the document for style, do not add screenshots of new screens to the document on your own: the
   list of screens is the pass's table, and a new screen there is a task of its own (`.pi/skills/
   add-view`, then a `Shot` entry, then a section).
6. `bash docs/screenshots.sh --check` — green, and `bash docs/screenshots.sh --text` if step 5 changed
   the files (the block carries their sizes).
7. `cargo test -p photocat-ui shots`, `cargo clippy --all-targets` and
   `bash .pi/skills/enforce-architecture/scripts/check.sh` if `shots.rs` or the script changed.
8. Changelog: a picture that only shows a change made in the same milestone adds nothing; a new
   screen, a renamed control or a picture that proves a **new** behaviour gets one line under
   `## [Unreleased]` in `CHANGELOG.md` and `CHANGELOG.ru.md`. `plan/STATUS.md` keeps the numbers
   (§ "Where we are" of the milestone, and §Measurements in `docs/ARCHITECTURE.md` when the pass
   itself got slower or faster).

One commit: `Update the screenshots of both languages` and, if the text changed, say what moved in
the body. Never commit a picture of the owner's archive: the pass only reads the demo catalogue, and
a picture with a family photo in it is an accident, not a result.

At the end of the answer: which pictures changed and why, which sentences of the document changed,
what `--check` says, and whether a screen of the window has no picture at all.
