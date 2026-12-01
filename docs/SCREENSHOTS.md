# Screenshots

Every screen of the window, in English and in Russian. The layout rules behind them are in
[UI.md](UI.md); every action shown here has a command-line counterpart in [README.md](../README.md).

<!-- shots:begin -->
14 screens in 2 languages: 28 pictures, 1600×966, 5.2 MiB.

They are taken by `photocat gui --shots` itself — the window draws the screen, waits until
nothing is pending and saves the frame — so a picture is a state of the code and not a moment of a
desktop: `bash docs/screenshots.sh` takes them again after a change of the interface, and
`--check` proves that this document links every file that exists and no other.
<!-- shots:end -->

The screens are taken on a **demo catalogue**: 94 stock photos (Pexels) indexed into a cache of its
own, with five demo albums and seven demo names for the face groups (Anna, Maria, Vera, Olga,
Dmitry, Sofia, Ilya). The names are labels for the screenshots, not real identities. The shooting
dates were spread over 2016–2026 (demo EXIF), so the calendar shows an archive of eleven years.
Every path a picture shows is the demo cache or the demo photo folder — the grey text in an empty
field is the application's own example. The owner's archive is never opened by the pass
(§ [The demo catalogue](#the-demo-catalogue)).

## Contents

- [Main screen](#main-screen)
- [Search](#search)
- [Tag filter](#tag-filter)
- [Full-screen viewer](#full-screen-viewer)
- [People](#people)
- [Albums](#albums)
- [Calendar](#calendar)
- [Duplicates & series](#duplicates--series)
- [Trash](#trash)
- [Integrity](#integrity)
- [Settings](#settings)
- [The demo catalogue](#the-demo-catalogue)
- [How the pictures are made](#how-the-pictures-are-made)

## Main screen

![All files: the month grid after indexing](screenshots/en/main-grid.jpg)

*In Russian: [the same screen](screenshots/ru/main-grid.jpg).*

The archive after indexing. The grid is grouped by month and answers "what is in the archive" before
anything is clicked: the previews, the number of files and the volume of each month. The left panel
holds the working catalog, the library (all files, albums, calendar, people), the tools (duplicates,
integrity, trash), the path/date field, the type switches, the tag threshold and the tag cloud, the
years of the archive and the model with its pass. Three cell views — tiles, rows and a list — share
one size slider (UI.md § "The ribbon").

The right panel is the file card of the selected photo: the preview, the path, **Open full screen**
and **To trash**, the shooting parameters, the sha256, the albums it belongs to, the CLIP tags with
their weights (a tag is a filter: a click adds it to the grid filter) and the owner's own tags. The
bar at the bottom edge is the selection: how many are picked, their size, **Add to an album…**,
**Select all** and **Clear selection**.

## Search

![Semantic search for "beach"](screenshots/en/search.jpg)

*In Russian: [the same screen](screenshots/ru/search.jpg) — the same field, the query «пляж».*

**Semantic** finds by meaning, not by file name: the query goes through the text tower of the CLIP
model, the photos through the image tower, and only the vectors are compared. The results are
ordered by relevance and the chip above the grid says so; **Reset** returns to the archive order.
The same field searches the recognized text with **By text** (the `ocr` pass). The status bar names
the pass and its time.

Searching never sends anything anywhere: the query and the vectors stay on the machine.

## Tag filter

![The grid filtered by the "children" tag](screenshots/en/tag-filter.jpg)

*In Russian: [the same screen](screenshots/ru/tag-filter.jpg).*

A click on a tag in the left panel filters the grid. Tags accumulate (the intersection: every picked
tag has to pass), each chip has its own **×**, and the threshold slider above the cloud is a
percentile of the archive — with few tagged files it says so honestly. The same filter exists in the
CLI: `photocat tags` edits the dictionary, `embed --retag` recomputes the tags from stored vectors
without touching the photos.

## Full-screen viewer

![The viewer with face boxes and the series of the day](screenshots/en/viewer-faces.jpg)

*In Russian: [the same screen](screenshots/ru/viewer-faces.jpg).*

One photo, the whole window. The header names the file, its date, size and resolution and the
position in the set; the tools row zooms, fits, turns to 1:1, rotates, runs OCR on the visible
frame, draws the detected faces with their confidence, switches to the system full screen and opens
the inspector. The bar under the photo is one order for a photo and a video — previous, play or
pause, stop, next — with the interval of 3, 5 or 10 seconds for the slideshow and **In the system
viewer**. The series strip under it is the same day: the previous and next frame are one click or
one arrow key away. Codecs outside the player's scope are refused with the reason; nothing is
started without an explicit press.

## People

![A named group in People](screenshots/en/people.jpg)

*In Russian: [the same screen](screenshots/ru/people.jpg).*

SCRFD finds the faces, ArcFace embeds them, and the vectors are clustered. A group is a person once
the owner names it; the name is stored in the DB and survives a rebuild. A wrong merge is split with
the crossed-head target on the tile, the ticked strangers leave in one press, and the matching
sliders live behind **Tuning**. An automatic match to an already named person is only a proposal: it
waits in the **Quarantine** until the owner confirms it (M26.17). Faces are processed locally; the
model weighs 182.4 MiB and is downloaded only with consent.

## Albums

![The album tree at the root](screenshots/en/albums.jpg)

*In Russian: [the same screen](screenshots/ru/albums.jpg).*

An album is a tree and an order, and only DB rows: nothing on disk moves. The cards at the root show
the name, the number of files, sub-albums and volume; the cover is a mosaic of up to four of the
album's first photos. The control row filters the albums, sorts them and switches between cards and
a list.

![Inside an album: the tree, the sub-album and the photos](screenshots/en/album.jpg)

*In Russian: [the same screen](screenshots/ru/album.jpg).*

Inside an album the tree stays on screen and every row is one click target. A sub-album is a card
with its own mosaic. The photos below keep the album order, **File up** / **File down** move them,
**In the album / All files** switches the grid, and **Export to disk…** writes real copies
(structure and order as in the album) only after the explicit `--apply`; the archive itself is
never touched.

## Calendar

![The years layer of the calendar](screenshots/en/calendar.jpg)

*In Russian: [the same screen](screenshots/ru/calendar.jpg).*

The top layer of the calendar: every year of the archive with the number of files, the volume and a
preview of one of its days. The layers below are the twelve months of a year, the weeks of a month
and the days of a week; the photos of the period stand under the tiles, so a day can be opened
without losing the overview. An empty month is an honest zero.

## Duplicates & series

![One exact-copy group found at the threshold](screenshots/en/duplicates.jpg)

*In Russian: [the same screen](screenshots/ru/duplicates.jpg).*

The threshold is a Hamming distance over the 64-bit dHash. **Find groups** compares the hashes and
builds the groups; **keep** marks the frame that stays, the rest are marked spare — the decision is
stored in the DB and exported as a CSV plan, no file is deleted. Exact copies are recognized by
sha256 and labelled separately, because for them there is no reason to choose. The screen says how
many files are in the groups, how much a spare marking would free, and that the plan is a report to
review, not a deletion.

## Trash

![Three files in the app trash](screenshots/en/trash.jpg)

*In Russian: [the same screen](screenshots/ru/trash.jpg).*

The app trash is a mark in the DB: the files are untouched on disk, hidden from the ordinary views,
and **Restore** brings them back. **Empty the trash** is the one action that changes the disk — it
moves the files to the OS trash, and only after a confirmation. There is no permanent deletion in
photocat. The header counts the files and their volume.

## Integrity

![The result of a check against a sha256 manifest](screenshots/en/integrity.jpg)

*In Russian: [the same screen](screenshots/ru/integrity.jpg).*

**Compare copies** compares two folders: size first, sha256 only for equal sizes. **Write the
manifest** makes a `sha256sum`-format snapshot, and **Check against the manifest** verifies a folder
against it. All three are read-only for the archive; the report is written to the cache and can be
copied. The last pass and the next reminder are on the same screen.

## Settings

![Settings → Interface](screenshots/en/settings-interface.jpg)

*In Russian: [the same screen](screenshots/ru/settings-interface.jpg).*

The interface language and theme are chosen here; a change is saved immediately. The theme changes
neither files nor the database. The other sections hold the model, indexing and duplicates, the tag
dictionary, storage, text on photos and the external programs.

![Settings → Model: the catalogue, the download consent and the limit](screenshots/en/settings-model.jpg)

*In Russian: [the same screen](screenshots/ru/settings-model.jpg).*

The model catalogue names the size, the licence and the state of every model. **Downloaded ·
verified just now** means the sha256 of every file matched the catalogue — one press checks the CLIP
tower and the face model in one thread and names each set. A download happens only with the consent
tick box and within the size limit; the binary fetches the weights itself over HTTPS and the offline
mode keeps working. Uploading anything is impossible: the app only downloads.

![Settings → Storage](screenshots/en/settings-storage.jpg)

*In Russian: [the same screen](screenshots/ru/settings-storage.jpg).*

Storage shows the size of the DB, the cache, the models and the faces, and the free pages inside the
database. **Compact the database** runs SQLite `VACUUM`; **Clear previews** and **Clear face crops**
delete only the cache, never the archive; **Forget the index** removes DB rows only. The
confirmation names what is deleted and what is not.

## The demo catalogue

The pictures come from a cache of their own, never from the owner's archive:

| What | Where |
|---|---|
| The demo cache | `$PHOTOCAT_DEMO_CACHE`, `~/.cache/photocat-demo` by default: `photocat/photocat.db` |
| The demo photos | the folder given to `docs/screenshots.sh --prepare DIR`: 94 photos of Pexels |
| The working folder | `$PHOTOCAT_DEMO_CACHE/work`: a copy of the DB and hardlinks of `thumbs/` and `faces/` |

`docs/screenshots.sh --prepare DIR` builds a cache from scratch: `index`, `embed`, `ocr` and
`faces` over the photos in DIR. The script names no folder of its own — the demo photos are stock
pictures, and where they lie is the caller's business. The albums, the tag thresholds and the names
of the face groups are the owner's judgement and are made once, by hand, with the commands of
[README.md](../README.md): `albums new --name …`, `albums add`, `faces label --id N --name …`,
`settings --face-threshold …`. A cache that already has them is used as it is; the pass only reads
it.

## How the pictures are made

The window takes its own pictures: `photocat gui --shots DIR` walks the screens of
`crates/photocat-ui/src/shots.rs` — one setup per screen, the language written into the settings
before the window opens — draws frames until the previews, the model and the background passes have
settled, and saves the frame as a JPEG of 1600×966 (`ViewportCommand::Screenshot`). There is no
screen grabber, no click automation, no compositor and no network in the pass: a picture is drawn
by the code and the demo catalogue alone, and a review of a changed picture is a review of the
interface.

```bash
docs/screenshots.sh            # the pictures, then the block above
docs/screenshots.sh --shots    # the pictures only
docs/screenshots.sh --text     # the generated block only
docs/screenshots.sh --check    # write nothing: do the pictures, the document and the files agree?
docs/screenshots.sh --prepare DIR  # the demo cache from a folder of stock photos
```

`--check` fails when a picture is missing a language, when a link of the documents points into
`screenshots/` without a file behind it, when a picture is shown by no document, and when the block
above says something the files do not. A screen that the interface lost is reported as *stale* and
is never deleted by the script: the document is the decision.

Two runs of one commit give the same pictures byte for byte, with one exception: the status bar of
the search names the time the pass took, so `en/search.jpg` and its Russian twin differ in that
corner. Every other file is written by the state of the code and the demo catalogue alone — the
pointer never hovers anything in a picture, and the clock is not in it.
