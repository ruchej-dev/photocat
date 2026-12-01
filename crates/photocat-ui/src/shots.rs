//! The screenshot pass (M39.1): the pictures of `docs/SCREENSHOTS.md`, drawn by the real window.
//!
//! `photocat gui --shots DIR` walks every documented screen twice — English, then Russian — puts
//! the window into the state the screen shows, waits until the previews, the model and the
//! background passes have settled, and writes `DIR/<lang>/<name>.jpg`. The pictures are taken by
//! the window itself (`ViewportCommand::Screenshot`): no screen grabber, no compositor, no click
//! automation, so the pass is the same on every desktop.
//!
//! Three rules hold this file together:
//!
//! * **No network.** The release check is marked as done before the first frame, and a shot never
//!   presses a button that downloads anything (ADR 0067).
//! * **A demo catalogue only.** The pass opens the database it is given — `docs/screenshots.sh`
//!   hands it a copy of a prepared demo cache — and runs the indexing pass over the demo photo
//!   folder for the previews of the documented profile. It never looks at the owner's archive.
//! * **A picture is a state, not a moment.** `SHOTS` lists a setup per screen; the runner draws
//!   frames until nothing is pending, then asks for the picture. The pointer hovers nothing, the
//!   clock is not in it and the profile of the previews is pinned, so the same commit gives the
//!   same picture on any machine — the one exception is the run time a search prints in the status
//!   bar, which is the real pass.

use crate::app::{App, CalScale, SettingsTab, View};
use crate::screens::integrity::IntegrityOutcome;
use photocat_core::i18n::{self, t, Lang};
use photocat_data::db;
use photocat_engine::{dupes, index, verify};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Instant;

/// The size of every picture, in points of a 1:1 screen: the width the four-column grid and the
/// two side panels were designed for (docs/UI.md § Layout). A screen with another scale is
/// resampled down to this size, so the documentation never depends on the machine that took it.
pub(crate) const SHOT_W: f32 = 1600.0;
pub(crate) const SHOT_H: f32 = 966.0;

/// How many frames a screen gets before the picture is taken at the earliest, at the latest when
/// nothing settles, and how many frames in a row without a new preview mean "settled".
const MIN_FRAMES: u32 = 6;
const MAX_FRAMES: u32 = 1200;
const QUIET_FRAMES: u32 = 4;

/// The quality of the JPEG files: the pictures of the documentation, not of a print.
const JPEG_QUALITY: u8 = 88;

/// One documented screen: the file name under `docs/screenshots/<lang>/` and what the window has
/// to show. A function pointer rather than a closure, so the table is checked by the compiler.
struct Shot {
    name: &'static str,
    setup: fn(&mut App, Lang),
}

/// Every screen of `docs/SCREENSHOTS.md` in the order the document shows them. The order of the
/// languages is the document's too: English first, Russian second.
const SHOTS: &[Shot] = &[
    Shot { name: "main-grid", setup: setup_main_grid },
    Shot { name: "search", setup: setup_search },
    Shot { name: "tag-filter", setup: setup_tag_filter },
    Shot { name: "viewer-faces", setup: setup_viewer },
    Shot { name: "people", setup: setup_people },
    Shot { name: "albums", setup: setup_albums },
    Shot { name: "album", setup: setup_album },
    Shot { name: "calendar", setup: setup_calendar },
    Shot { name: "duplicates", setup: setup_dupes },
    Shot { name: "trash", setup: setup_trash },
    Shot { name: "integrity", setup: setup_integrity },
    Shot { name: "settings-interface", setup: setup_settings_interface },
    Shot { name: "settings-model", setup: setup_settings_model },
    Shot { name: "settings-storage", setup: setup_settings_storage },
];

/// One picture on its way from the window to the file: the frame that asked for it is painted
/// first, so the picture is of the frame the state settled in.
pub(crate) struct Shooter {
    db_path: PathBuf,
    out: PathBuf,
    /// Every picture in order: the index into `SHOTS` and the language of the window.
    plan: Vec<(usize, Lang)>,
    at: usize,
    app: App,
    frames: u32,
    quiet: u32,
    seen: usize,
    /// The picture was asked for and the answer has not come back yet.
    waiting: bool,
    asked_at: Instant,
    rx: mpsc::Receiver<Arc<egui::ColorImage>>,
    tx: mpsc::Sender<Arc<egui::ColorImage>>,
    started: Instant,
    /// `(file, the status line of that frame)`: what the pass wrote and what the window said.
    saved: Vec<(String, String)>,
    failed: Vec<String>,
}

impl Shooter {
    pub(crate) fn new(db_path: PathBuf, out: PathBuf) -> anyhow::Result<Self> {
        // The pictures come from the state the window can show: the previews of the documented
        // profile are rendered first, by the same pass the app runs (`prepare`).
        prepare(&db_path);
        let mut plan = Vec::new();
        for lang in Lang::ALL {
            for (i, _) in SHOTS.iter().enumerate() {
                plan.push((i, lang));
            }
        }
        let (tx, rx) = mpsc::channel();
        let app = build(&db_path, plan[0])?;
        Ok(Self {
            db_path,
            out,
            plan,
            at: 0,
            app,
            frames: 0,
            quiet: 0,
            seen: usize::MAX,
            waiting: false,
            asked_at: Instant::now(),
            rx,
            tx,
            started: Instant::now(),
            saved: Vec::new(),
            failed: Vec::new(),
        })
    }

    /// The previews and the full-screen frames that are in memory: a number that stops growing
    /// when the thumbnails of the screen have been decoded.
    fn seen(&self) -> usize {
        self.app.textures.len()
            + self.app.face_textures.len()
            + self.app.photo_cache.len()
            + usize::from(self.app.viewer_tex.is_some())
    }

    /// Nothing that reports into the frame is still running: the pass may take the picture.
    fn idle(&self) -> bool {
        let a = &self.app;
        a.rx.is_none()
            && a.search_rx.is_none()
            && a.retag_rx.is_none()
            && a.embed_rx.is_none()
            && a.ocr_rx.is_none()
            && a.face_rx.is_none()
            && a.face_name_rx.is_none()
            && a.face_plan_rx.is_none()
            && a.download_rx.is_none()
            && a.face_download_rx.is_none()
            && a.model_check_rx.is_none()
            && a.trash_rx.is_none()
            && a.export_rx.is_none()
            && a.integrity_rx.is_none()
            && a.photo_rx.is_none()
            && a.photo_jobs.is_empty()
            && a.photo_loading.is_empty()
            && a.update_rx.is_none()
            && a.tool_search_rx.is_none()
            && a.compact_rx.is_none()
            && a.preview_estimate_rx.is_none()
    }

    fn settled(&self) -> bool {
        self.frames >= MAX_FRAMES
            || (self.frames >= MIN_FRAMES && self.idle() && self.quiet >= QUIET_FRAMES)
    }

    /// Write the picture of the screen that was on it.
    fn save(&mut self, image: &egui::ColorImage) {
        let (index, lang) = self.plan[self.at];
        let name = SHOTS[index].name;
        let file = self
            .out
            .join(lang.code())
            .join(format!("{name}.jpg"));
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match write_jpeg(image).and_then(|bytes| {
            std::fs::write(&file, bytes)
                .map_err(|e| anyhow::anyhow!("cannot write {}: {e}", file.display()))
        }) {
            Ok(()) => self
                .saved
                .push((format!("{}/{name}.jpg", lang.code()), self.app.status.clone())),
            Err(e) => self.failed.push(format!("{}/{name}.jpg: {e}", lang.code())),
        }
    }

    /// The next screen: a fresh window, so nothing of the previous one leaks into the picture.
    fn advance(&mut self, ctx: &egui::Context) {
        self.waiting = false;
        while self.at < self.plan.len() {
            self.at += 1;
            if self.at >= self.plan.len() {
                break;
            }
            match build(&self.db_path, self.plan[self.at]) {
                Ok(app) => {
                    self.app = app;
                    break;
                }
                Err(e) => {
                    let (index, lang) = self.plan[self.at];
                    self.failed
                        .push(format!("{}/{}.jpg: {e}", lang.code(), SHOTS[index].name));
                }
            }
        }
        self.frames = 0;
        self.quiet = 0;
        self.seen = usize::MAX;
        if self.at >= self.plan.len() {
            self.report();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The one line per picture the script prints: the file and the status line of its frame —
    /// what a review of a changed picture starts from.
    fn report(&self) {
        for (file, status) in &self.saved {
            if status.is_empty() {
                println!("{file}");
            } else {
                println!("{file}\t{status}");
            }
        }
        for line in &self.failed {
            eprintln!("{line}");
        }
        println!(
            "{} pictures in {:.1} s",
            self.saved.len(),
            self.started.elapsed().as_secs_f32()
        );
    }
}

impl eframe::App for Shooter {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // The picture of the frame that asked for it: write it, then set up the next screen.
        if let Ok(image) = self.rx.try_recv() {
            self.save(&image);
            self.advance(&ctx);
        }
        if self.at >= self.plan.len() {
            return;
        }
        // A window that never answers (a lost command, a hidden surface) must not hang the pass.
        if self.waiting && self.asked_at.elapsed().as_secs_f32() > 30.0 {
            let (index, lang) = self.plan[self.at];
            self.failed.push(format!(
                "{}/{}.jpg: no answer to the screenshot",
                lang.code(),
                SHOTS[index].name
            ));
            self.advance(&ctx);
            return;
        }
        <App as eframe::App>::ui(&mut self.app, ui, frame);
        // The window opens under the owner's cursor, and a hover is a tooltip in the picture (the
        // album card's note, the tile's name). The pass says the pointer left the window every
        // frame, so a screen is drawn as it looks with nobody hovering anything.
        if !self.waiting {
            ctx.input_mut(|i| i.pointer = egui::PointerState::default());
        }
        self.frames += 1;
        let seen = self.seen();
        if seen == self.seen {
            self.quiet += 1;
        } else {
            self.quiet = 0;
            self.seen = seen;
        }
        if self.waiting {
            ctx.request_repaint();
            return;
        }
        if self.settled() {
            let tx = self.tx.clone();
            ctx.request_screenshot(move |image| {
                // The answer is read on the next frame: the receiver lives in `Shooter`.
                let _ = tx.send(image);
            });
            self.waiting = true;
            self.asked_at = Instant::now();
        }
        // The pass moves by frames, not by events: the thumbnails, the model and every pass answer
        // from their own threads, and a window without input would not wake up by itself.
        ctx.request_repaint();
    }
}

/// A window for one screen: the language is a row of the settings, so it is written before the
/// window opens — every string of the first frame is already translated.
fn build(db_path: &Path, shot: (usize, Lang)) -> anyhow::Result<App> {
    let (index, lang) = shot;
    {
        let conn = db::open(db_path)?;
        let mut settings = db::load_settings(&conn);
        settings.lang = lang;
        // One theme for the documentation: the dark one, as in the mock-ups (docs/UI.md).
        settings.theme = db::ThemeMode::Dark;
        // One look for every screen: the pass sets the order and the layout itself, and a screen
        // never inherits what the previous one (an open album, a sorted grid) left behind.
        settings.grid_sort = db::GridSort::DateDesc;
        settings.grid_layout = db::GridLayout::Months;
        db::save_settings(&conn, &settings)?;
    }
    let mut app = App::new(db_path.to_path_buf());
    // No network during the pass: the release check of this session has already "happened".
    app.update_started = true;
    (SHOTS[index].setup)(&mut app, lang);
    Ok(app)
}

/// The previews of the documented profile, rendered by the indexing pass into the cache the pass
/// was handed: the pictures are taken with 320 px previews, whatever the screen of the machine
/// that takes them would ask for (`Auto` is 320 × the screen scale, M33.1). A cache that already
/// has them costs one walk — every file is skipped as unchanged.
fn prepare(db_path: &Path) {
    let Ok(conn) = db::open(db_path) else {
        return;
    };
    let mut settings = db::load_settings(&conn);
    settings.preview_size = db::PreviewSize::Px320;
    settings.ui_scale = 1.0;
    if db::save_settings(&conn, &settings).is_err() {
        return;
    }
    let rows = db::load_all(&conn).unwrap_or_default();
    drop(conn);
    let Some(root) = rows
        .first()
        .and_then(|r| Path::new(&r.path).parent().map(Path::to_path_buf))
    else {
        return;
    };
    let jobs = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(2, 8);
    match index::run(
        &root,
        jobs,
        db_path,
        settings.preview_profile(),
        &settings.tools,
        settings.lang,
        None,
    ) {
        Ok(stats) => println!("previews: {stats}"),
        Err(e) => eprintln!("previews: {e:#}"),
    }
}

// — the screens ——————————————————————————————————————————————————————————————
//
// A setup sets the state a click would have produced. Nothing here writes to the archive; the
// album and the settings rows it touches live in the copy of the demo database the pass was
// handed.

/// The archive after indexing: the month grid, the file card of one photo on the right, three
/// tiles picked — the selection bar at the bottom edge is part of the screen.
fn setup_main_grid(app: &mut App, _lang: Lang) {
    app.view = View::Grid;
    app.details_open = true;
    let order = app.ordered(&app.filtered());
    let ids: Vec<i64> = order.iter().map(|&i| app.items[i].id).collect();
    // A photo of the first row: the card and the grid then tell the same story.
    app.selected = order
        .iter()
        .map(|&i| app.items[i].id)
        .find(|id| {
            app.items
                .iter()
                .any(|r| r.id == *id && r.kind == "image" && r.thumb.is_some())
        });
    // Three photos of the same row, the way a Shift+click leaves them: the bar counts them.
    app.picked = ids.iter().skip(1).take(3).copied().collect();
    app.pick_anchor = ids.first().copied();
}

/// Semantic search: the query goes through the text tower of the loaded model, and the grid takes
/// the order of the hits.
fn setup_search(app: &mut App, lang: Lang) {
    app.view = View::Grid;
    // A word of the demo archive in the language of the window: the multilingual tower answers
    // both, and the picture shows the field filled the way the owner would fill it.
    app.semantic_query = t(lang, "beach").to_string();
    app.start_search();
}

/// The tag filter: one tag of the cloud, its threshold and the grid of what carries it.
fn setup_tag_filter(app: &mut App, _lang: Lang) {
    app.view = View::Grid;
    app.details_open = true;
    // A tag every dictionary has, so the shot does not depend on the owner's edits (M15.4).
    app.tag_filters = vec!["children".to_string()];
    let order = app.ordered(&app.filtered());
    app.selected = order.first().map(|&i| app.items[i].id);
}

/// The full-screen viewer on the photo with the most faces, with the boxes and the day's series.
fn setup_viewer(app: &mut App, _lang: Lang) {
    let mut per_file: HashMap<i64, usize> = HashMap::new();
    for v in &app.face_views {
        *per_file.entry(v.file_id).or_insert(0) += 1;
    }
    let id = per_file
        .iter()
        .max_by_key(|(_, n)| **n)
        .map(|(id, _)| *id)
        .or_else(|| app.items.iter().find(|r| r.kind == "image").map(|r| r.id));
    if let Some(id) = id {
        app.open_viewer(id);
        if let Some(v) = app.viewer.as_mut() {
            v.show_faces = true;
        }
    }
}

/// People: the biggest named group, its faces and the panel of the group.
fn setup_people(app: &mut App, _lang: Lang) {
    app.view = View::Faces;
    app.face_selected_cluster = app
        .face_clusters
        .iter()
        .filter(|c| !c.label.is_empty())
        .max_by_key(|c| c.faces)
        .map(|c| c.id);
}

/// The root of the album tree: the cards of the albums the demo catalogue has.
fn setup_albums(app: &mut App, _lang: Lang) {
    app.view = View::Albums;
    app.album_selected = None;
}

/// Inside an album: the tree, the card of the sub-album and the photos in album order.
fn setup_album(app: &mut App, _lang: Lang) {
    app.view = View::Albums;
    // The album the documentation describes: one with a sub-album, so the tree has something to
    // show; the root of the demo has exactly one of them.
    let id = app
        .albums
        .iter()
        .find(|a| app.albums.iter().any(|b| b.parent_id == a.id))
        .map(|a| a.id);
    if let Some(id) = id {
        app.album_open(id);
    }
}

/// The years of the archive: the top layer of the calendar.
fn setup_calendar(app: &mut App, _lang: Lang) {
    app.view = View::Calendar;
    app.cal_scale = CalScale::Year;
}

/// The duplicate groups of the demo archive at the current threshold.
fn setup_dupes(app: &mut App, _lang: Lang) {
    app.view = View::Dupes;
    app.groups = dupes::find_groups(&app.items, app.max_dist);
}

/// The app trash: the files of the demo catalogue that are marked, untouched on disk.
fn setup_trash(app: &mut App, _lang: Lang) {
    app.view = View::Trash;
}

/// Integrity: a check of the demo folder against a `sha256sum` manifest. The manifest is written
/// once per working folder — the same command the screen offers — and the check is the real pass.
fn setup_integrity(app: &mut App, lang: Lang) {
    app.view = View::Integrity;
    let Some(root) = app
        .items
        .first()
        .and_then(|r| Path::new(&r.path).parent().map(Path::to_path_buf))
    else {
        return;
    };
    // Next to the database, so the pass leaves nothing behind in the demo folder.
    let Some(file) = app.db_path.parent().map(|d| d.join("demo.sha256")) else {
        return;
    };
    if !file.is_file() && verify::manifest(&root, Some(&file), 8, lang, None, None).is_err() {
        return;
    }
    let report = match verify::check_manifest(&root, &file, 8, lang, None, None) {
        Ok(report) => report,
        Err(e) => {
            app.fail(i18n::fill(lang, "the check failed: {}", &[e.to_string()]));
            return;
        }
    };
    app.integrity_a = root.display().to_string();
    app.integrity_manifest = file.display().to_string();
    app.integrity_result = Some(IntegrityOutcome::Check { root, file, report });
}

/// Settings → Interface: the language, the theme and the two switches.
fn setup_settings_interface(app: &mut App, _lang: Lang) {
    app.settings_open = true;
    app.settings_tab = SettingsTab::Interface;
}

/// Settings → Model: the catalogue, the state of the active tower and the check of the weights.
fn setup_settings_model(app: &mut App, _lang: Lang) {
    app.settings_open = true;
    app.settings_tab = SettingsTab::Model;
    // The line under the model says when the weights were last verified: the shot asks for the
    // check, and the pass waits for it like it waits for a preview.
    app.start_model_check();
}

/// Settings → Storage: the measured sizes of the cache, the DB and the models.
fn setup_settings_storage(app: &mut App, _lang: Lang) {
    app.settings_open = true;
    app.settings_tab = SettingsTab::Storage;
}

/// The picture as a JPEG at the fixed size: the framebuffer of a 2× screen comes back twice as
/// large, and the documentation keeps one size.
fn write_jpeg(image: &egui::ColorImage) -> anyhow::Result<Vec<u8>> {
    let (w, h) = (image.size[0], image.size[1]);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for p in &image.pixels {
        rgba.extend_from_slice(&p.to_array());
    }
    let buf = image::RgbaImage::from_raw(w as u32, h as u32, rgba)
        .ok_or_else(|| anyhow::anyhow!("the framebuffer is not {w}×{h} RGBA"))?;
    let (want_w, want_h) = (SHOT_W as u32, SHOT_H as u32);
    let buf = if (w as u32, h as u32) == (want_w, want_h) {
        buf
    } else {
        image::imageops::resize(&buf, want_w, want_h, image::imageops::FilterType::Triangle)
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&buf)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names are the file names of the documentation: a rename of a screen has to be a
    /// rename of the document too, and the script compares the two lists.
    #[test]
    fn every_shot_has_a_distinct_name() {
        let names: Vec<&str> = SHOTS.iter().map(|s| s.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "a name is used twice: {names:?}");
        for n in &names {
            assert!(
                n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "“{n}” is not a documentation file name"
            );
        }
    }

    /// The plan covers both languages of every screen: the documentation shows each of them twice.
    #[test]
    fn both_languages_are_planned() {
        let mut plan = Vec::new();
        for lang in Lang::ALL {
            for (i, _) in SHOTS.iter().enumerate() {
                plan.push((i, lang));
            }
        }
        assert_eq!(plan.len(), SHOTS.len() * Lang::ALL.len());
        assert_eq!(plan[0].1, Lang::En);
        assert_eq!(plan[SHOTS.len()].1, Lang::Ru);
    }

    /// The picture is a JPEG of exactly the documented size, whatever the framebuffer was.
    #[test]
    fn a_picture_is_resampled_to_the_documented_size() {
        let img = egui::ColorImage::filled([800, 483], egui::Color32::from_rgb(10, 20, 30));
        let bytes = write_jpeg(&img).expect("the picture is encoded");
        let decoded = image::load_from_memory(&bytes).expect("a JPEG comes back");
        assert_eq!(decoded.width(), SHOT_W as u32);
        assert_eq!(decoded.height(), SHOT_H as u32);
    }
}
