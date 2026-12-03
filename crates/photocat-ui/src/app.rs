//! A GUI on egui: the preview grid, duplicate groups, the timeline, starting an index pass.

use photocat_data::db::{self, FileRow, Progress};
use photocat_engine::dupes::Group;
use photocat_ml::embed;
use photocat_ml::faces;
use photocat_core::i18n::{self, t};
use photocat_engine::index;
use photocat_engine::organize;
use photocat_player::player;
use photocat_data::storage;
use photocat_core::tools::{self};
use crate::frame::*;
use crate::shots::{self, SHOT_H, SHOT_W};
pub(crate) use crate::screens::cards::caption_name;
pub(super) use crate::screens::albums::{AlbumAction, AlbumDialog};
pub(crate) use crate::screens::calendar::CalScale;
pub(super) use crate::screens::integrity::{
    IntegrityJob, IntegrityOutcome, IntegrityReply,
};
#[cfg(test)]
pub(super) use crate::screens::integrity::IntegrityPlan;
use crate::theme::*;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

// The vocabulary of the window, the month heading and the `WordButton` widget live in their own
// files (M27.6 step 6g); `app.rs` re-exports them, so no call site or test changed.
pub(super) use crate::model::*;
pub(super) use crate::screens::month_heading::{
    MonthHead, draw_sticky_month, month_groups, month_header,
};

/// The source of the shooting date: Latin in the DB, in the interface language on the screen.
pub(super) fn date_source(src: &str, lang: i18n::Lang) -> &'static str {
    match src {
        "exif" => "EXIF",
        "filename" => t(lang, "file name"),
        "mtime" => t(lang, "file time"),
        _ => t(lang, "source not set"),
    }
}

/// The file name on one line: the full path lives in the card, not in the status bar.
pub(super) fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

/// The width a dialog may ask for (M26.6): its design width, but never more than the window leaves
/// once the 24 px margins of the modal and the padding of its card (16 px and a 1 px line on each
/// side) are taken. A dialog is never wider than the window.
pub(super) fn dialog_width(ctx: &egui::Context, want: f32) -> f32 {
    (ctx.content_rect().width() - DIALOG_MARGIN - DIALOG_FRAME_PAD).min(want)
}

/// The same for the height: a short window shrinks the dialog's body, which scrolls.
pub(super) fn dialog_height(ctx: &egui::Context, want: f32) -> f32 {
    (ctx.content_rect().height() - DIALOG_MARGIN - DIALOG_FRAME_PAD).min(want)
}

/// The language of a window that is about to open. On the very first launch it comes from the system
/// locale and is stored once (`db::ensure_lang`), so the window, the CLI reports and the owner's
/// later choice always agree — before M24.2 the GUI read the default English and stored nothing,
/// while the CLI detected the locale, so a fresh install showed two languages at once.
pub(super) fn first_lang(db_path: &Path) -> i18n::Lang {
    db::open(db_path)
        .map(|c| {
            let _ = db::ensure_lang(&c);
            db::load_settings(&c).lang
        })
        .unwrap_or_default()
}

/// The mark of the window (M26.19): the cat-aperture logo from `assets/`, 256 px and flat — the
/// strokes alone on transparency, without the plate and the glow of the 1024 px original, so a light
/// desktop sees the mark and not a dark tile around it. A compositor asks for one size and stretches
/// it, so one square is enough; a PNG decoder is already here for the previews, and a missing or
/// broken asset costs the icon, not the window.
pub(super) fn window_icon() -> Option<egui::IconData> {
    const PNG: &[u8] = include_bytes!("../../../assets/photocat-icon-256.png");
    let img = image::load_from_memory_with_format(PNG, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

pub fn run(explicit: Option<PathBuf>, shots: Option<PathBuf>) -> Result<()> {
    // The binary is a console program, because the CLI needs its console; the window does not, and
    // on Windows the console window would sit next to it (ADR 0050).
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn FreeConsole() -> i32;
        }
        // A failure only means there was no console to free.
        unsafe {
            FreeConsole();
        }
    }
    let db_path = db::resolve_db(explicit.as_deref())?;
    // The previews folder belongs to the cache from the first launch: the owner's clean install has
    // `<cache>/photocat/photocat.db` and `thumbs/` before anything is indexed (M24.3), and the
    // storage pane counts the folder instead of a missing path.
    let _ = std::fs::create_dir_all(db::cache_dir().join("thumbs"));
    let lang = first_lang(&db_path);
    // The screenshot pass (`gui --shots`) opens one fixed window and takes it out of the layout
    // work of the owner's screen: the documentation has one size (M39.1, `shots`).
    let (size, min) = match &shots {
        Some(_) => ([SHOT_W, SHOT_H], [SHOT_W, SHOT_H]),
        None => ([1240.0, 840.0], [700.0, 600.0]),
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(size)
        // The smallest window the layout is checked in (M26.6): below it the left panel turns
        // into one scroll and the ribbon into two rows, and nothing else can be said about it.
        .with_min_inner_size(min)
        .with_title(t(lang, "photocat — a media archive cataloguer"));
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let opts = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "photocat",
        opts,
        Box::new(move |cc| {
            // One style for the whole GUI (docs/UI.md § Layout) together with the scrolling profile.
            style(&cc.egui_ctx);
            if let Some(out) = shots {
                // The documentation's pictures: the same window, driven screen by screen.
                return Ok(Box::new(shots::Shooter::new(db_path.clone(), out)?));
            }
            let mut app = App::new(db_path.clone());
            // What draws the window, written down once (M37.4): a remote session falls back to a
            // software rasterizer, and `doctor` has to be able to say so.
            app.note_renderer(renderer_name(cc));
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// The backend, the device type and the device name of the window, as the renderer reports them.
/// A remote session or a machine without a driver answers `Cpu` (WARP on Windows), which is the
/// one line that explains a slow video that decodes fast (M37.4).
fn renderer_name(cc: &eframe::CreationContext<'_>) -> String {
    let Some(rs) = cc.wgpu_render_state.as_ref() else {
        return "glow (OpenGL)".to_string();
    };
    let info = rs.adapter.get_info();
    format!(
        "{:?} · {:?} · {}",
        info.backend, info.device_type, info.name
    )
}

/// What the folder picker is for (M36.2). `AddRoot` connects a catalog, `ExportTarget` fills the
/// album export's folder and nothing else — it must never add a catalog by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum FolderPick {
    #[default]
    AddRoot,
    ExportTarget,
}

pub(super) struct App {
    pub(super) db_path: PathBuf,
    pub(super) thumbs_dir: PathBuf,
    pub(super) items: Vec<FileRow>,
    /// Files in the app trash: untouched on disk, hidden from the ordinary views.
    pub(super) trash_items: Vec<FileRow>,
    /// Albums (M19): the tree, the open node and its files in album order.
    pub(super) albums: Vec<db::AlbumNode>,
    pub(super) album_selected: Option<i64>,
    pub(super) album_expanded: BTreeSet<i64>,
    pub(super) album_files: Vec<i64>,
    pub(super) album_set: HashSet<i64>,
    pub(super) album_trashed: usize,
    /// "All files" inside the "Albums" view: a temporary look to gather photos and press
    /// "Add selected". It is not saved as a setting.
    pub(super) album_browse_all: bool,
    pub(super) album_dialog: Option<AlbumDialog>,
    pub(super) album_name_input: String,
    pub(super) album_move_parent: i64,
    pub(super) album_delete_text: String,
    /// The numbers of the delete confirmation: the albums and the file rows in mono 11 (M22.10).
    pub(super) album_delete_facts: String,
    /// The albums of the selected file for the card: a cache for one file.
    pub(super) file_albums: Vec<(i64, String)>,
    pub(super) file_albums_for: Option<i64>,
    /// The filter of the album cards (M22.20): a substring of the album name. Not saved.
    pub(super) album_filter: String,
    /// The "add photos to an album" dialog (M22.20): from the file card or from the selection.
    pub(super) album_pick: Option<AlbumPick>,
    /// Exporting an album to disk (M20): the dialog, the plan tree and the background pass.
    pub(super) export_open: bool,
    pub(super) export_album: Option<i64>,
    pub(super) export_out: String,
    pub(super) export_name: String,
    pub(super) export_error: String,
    pub(super) export_plan: Option<organize::ExportPlan>,
    /// For which album, folder and template the plan was built: editing a field makes it stale.
    pub(super) export_plan_for: Option<(i64, String, String)>,
    pub(super) export_report: Option<organize::ExportReport>,
    pub(super) export_progress: Option<Arc<Progress>>,
    pub(super) export_rx: Option<mpsc::Receiver<organize::ExportReport>>,
    /// Integrity (M9): two folders, a manifest file and the result of the last pass.
    /// The background passes are the same as in the CLI (`verify`), plus "Stop" and progress in the top bar.
    pub(super) integrity_a: String,
    pub(super) integrity_b: String,
    pub(super) integrity_manifest: String,
    pub(super) integrity_show_all: bool,
    pub(super) integrity_result: Option<IntegrityOutcome>,
    pub(super) integrity_error: String,
    pub(super) integrity_progress: Option<Arc<Progress>>,
    pub(super) integrity_rx: Option<mpsc::Receiver<IntegrityReply>>,
    /// The manifest file exists already: overwriting only after a second press.
    pub(super) integrity_overwrite: bool,
    /// The reminder to check (M10): the term is counted from `settings`, the banner starts nothing
    /// by itself. "Remind me later" is a decision for this session.
    pub(super) verify_due: db::VerifyDue,
    pub(super) verify_banner_hidden: bool,
    /// The mark of an index run that died with the process (M29.6): read on `reload`, shown as one
    /// line in the top strip and cleared by the press that runs the same pass again or dismisses it.
    /// It starts nothing by itself.
    pub(super) interrupted: Option<db::RunMark>,
    pub(super) textures: HashMap<i64, egui::TextureHandle>,
    pub(super) missing: HashSet<i64>,
    pub(super) selected: Option<i64>,
    /// The logo of the top bar (M26.20): the embedded 24 px mark as a texture, made once and then
    /// tinted with the accent of the theme. `None` only if the asset is broken.
    pub(super) mark_tex: Option<egui::TextureHandle>,
    /// The multi-select of tiles (M18): the marked files. In memory only — empty after a restart.
    pub(super) picked: BTreeSet<i64>,
    /// The anchor of Shift+click: the file the range is counted from in `App::ordered`.
    pub(super) pick_anchor: Option<i64>,
    /// The set of files the selection was made in: a change of the view, filter, search or order
    /// clears it with a reason in the status bar.
    pub(super) pick_scope: PickScope,
    pub(super) view: View,
    pub(super) groups: Vec<Group>,
    pub(super) max_dist: u32,
    /// The catalog scope of the window (M26.7): the one root every view shows, or `None` for the
    /// whole visible index. It lives in memory like the other view filters and is never saved.
    pub(super) catalog_scope: Option<String>,
    /// What each catalog holds in the visible index: `(root, files, bytes)`. Read on `reload`,
    /// before the scope filter, so the pill and the menu can name every catalog.
    pub(super) catalog_facts: Vec<(String, usize, i64)>,
    /// The whole visible index, the sum the "All catalogs" row and the pill stand on.
    pub(super) catalog_visible: (usize, i64),
    /// The root the "Folders" dialog was opened for from the catalog menu (M26.7): it is marked
    /// in the list and "Index this catalog" acts on it.
    pub(super) roots_focus: Option<String>,
    /// The catalog whose "forget the analysis" confirmation is open (M26.9): the second press in
    /// the folder list, never an automatic deletion.
    pub(super) forget_root: Option<String>,
    pub(super) query: String,
    pub(super) kind_filter: KindFilter,
    /// The year filter (M25.2): independent of the path/date field, so a typed word survives a
    /// click on a year. `None` means "all years".
    pub(super) year_filter: Option<YearPick>,
    /// The two "missing" filters of the left panel (M25.4): only files without a date, only files
    /// whose preview is missing.
    pub(super) only_no_date: bool,
    pub(super) only_no_preview: bool,
    /// The files whose `thumb` path is recorded but whose preview is not on disk — read once per
    /// `reload`, so the filter does not stat the cache on every frame (M25.4).
    pub(super) previews_missing: HashSet<i64>,
    pub(super) progress: Option<Arc<Progress>>,
    pub(super) rx: Option<mpsc::Receiver<Result<index::Stats>>>,
    /// CLIP tags: file_id → [(tag, weight)] descending.
    pub(super) tags: HashMap<i64, Vec<(String, f32)>>,
    /// The tag dictionary of the active model: labels, prompts, order (M15.4).
    pub(super) tag_defs: Vec<db::TagDef>,
    /// An edit of the dictionary is not recomputed yet: the "Recompute the tags" button is highlighted.
    pub(super) tag_dict_dirty: bool,
    /// A new label and prompts in the dictionary editor.
    pub(super) tag_new_label: String,
    pub(super) tag_new_prompts: String,
    /// The path for exporting and importing the JSON dictionary; empty means a file in the cache.
    pub(super) tag_json_path: String,
    /// Recomputing the tags over stored vectors (without running CLIP over the photos again).
    pub(super) retag_rx: Option<mpsc::Receiver<Result<embed::RetagStats>>>,
    /// The weight distribution of every tag (descending): the percentile threshold of the filter
    /// is computed from it, without sorting on every frame.
    pub(super) tag_dists: HashMap<String, Vec<f32>>,
    /// The owner's own tags: file_id → labels.
    pub(super) user_tags: HashMap<i64, Vec<String>>,
    pub(super) user_tag_input: String,
    /// The picked tags (M25.1): a file passes only when it carries every one of them above its
    /// own threshold. Sorted and without duplicates; empty means no tag filter.
    pub(super) tag_filters: Vec<String>,
    pub(super) semantic_query: String,
    /// The results of the semantic search in descending similarity.
    pub(super) semantic_hits: Option<Vec<i64>>,
    /// The model is loaded after the first search; later queries go without a pause.
    pub(super) ml_model: Option<embed::Model>,
    pub(super) search_rx: Option<mpsc::Receiver<SearchReply>>,
    pub(super) embed_progress: Option<Arc<Progress>>,
    pub(super) embed_rx: Option<mpsc::Receiver<EmbedReply>>,
    /// The application settings (model, path, limits, thresholds).
    pub(super) settings: db::Settings,
    /// The editable path to the models: applied by a button, not on every character.
    pub(super) models_dir_input: String,
    /// Consent to download the weights (ADR 0015).
    pub(super) download_consent: bool,
    pub(super) download_progress: Option<Arc<Progress>>,
    pub(super) download_rx: Option<mpsc::Receiver<Result<embed::DownloadReport>>>,
    /// The one check of every downloaded weight set (M35.2): the background thread's answer and the
    /// per-model lines the pane draws under the state. The moment of a good answer lives in the
    /// settings, so the line says how old it is after a restart as well.
    pub(super) model_check_rx: Option<mpsc::Receiver<photocat_ml::check::CheckReport>>,
    pub(super) model_check: Option<photocat_ml::check::CheckReport>,
    /// The calendar: the selected month and day.
    pub(super) cal_year: i32,
    pub(super) cal_month: u32,
    pub(super) cal_day: Option<String>,
    /// How many tags the owner hid on a file (for "restore").
    pub(super) hidden_tags: HashMap<i64, usize>,
    /// The text of a photo: loaded for the selected file and cached.
    pub(super) ocr_text: HashMap<i64, String>,
    /// The fragments of the found text with «» markers (for highlighting in the card).
    pub(super) ocr_snippets: HashMap<i64, String>,
    /// Search the text on the photos (FTS5) instead of the meaning (CLIP).
    pub(super) search_ocr: bool,
    pub(super) ocr_files: i64,
    pub(super) ocr_chars: i64,
    /// Faces: the groups, the faces of the selected group and the progress of a pass.
    pub(super) face_clusters: Vec<db::FaceCluster>,
    pub(super) face_views: Vec<db::FaceView>,
    /// The faces the matching step proposed for a named person (M26.17): they wait here until the
    /// owner confirms or turns them down; no membership has changed yet.
    pub(super) face_proposals: Vec<db::FaceProposal>,
    /// The quarantine sub-list of the People screen is open (M26.17).
    pub(super) face_quarantine: bool,
    /// The thresholds of the People page are open (M26.16): a state of the screen, not a setting.
    pub(super) face_tuning_open: bool,
    /// The count of what the matching sliders would propose, computed off the UI thread with the
    /// values it was started with (M26.16).
    pub(super) face_plan: Option<faces::MatchReport>,
    pub(super) face_plan_at: Option<(f32, f32)>,
    pub(super) face_plan_rx: Option<mpsc::Receiver<Result<faces::MatchReport>>>,
    pub(super) face_textures: HashMap<i64, egui::TextureHandle>,
    pub(super) face_missing: HashSet<i64>,
    pub(super) face_selected_cluster: Option<i64>,
    pub(super) face_label_input: String,
    pub(super) face_images: usize,
    /// Photos whose catalog has the face pass off (M26.9).
    pub(super) face_skipped: usize,
    pub(super) face_todo: usize,
    pub(super) face_faces: i64,
    pub(super) face_photos: i64,
    pub(super) face_progress: Option<Arc<Progress>>,
    pub(super) face_rx: Option<mpsc::Receiver<FaceReply>>,
    /// The name of a face group is being saved (M29.3): `faces::label` and the matching step run
    /// off the frame, and the button that sent it spins until this answers.
    pub(super) face_name_rx: Option<mpsc::Receiver<FaceNameReply>>,
    pub(super) face_download_consent: bool,
    pub(super) face_download_progress: Option<Arc<Progress>>,
    pub(super) face_download_rx: Option<mpsc::Receiver<Result<faces::DownloadReport>>>,
    /// How many photos a batch OCR pass would take by the heuristic (a plan, not a run).
    pub(super) ocr_candidates: usize,
    /// Candidates whose catalog has text off (M26.9).
    pub(super) ocr_skipped: usize,
    /// Of them — those without text yet; "Continue" shows exactly the remainder.
    pub(super) ocr_remaining: usize,
    pub(super) ocr_progress: Option<Arc<Progress>>,
    pub(super) ocr_rx: Option<mpsc::Receiver<OcrReply>>,
    /// The tesseract version (the path from the settings or PATH): `None` means OCR is unavailable, the button is dimmed.
    pub(super) tesseract: Option<String>,
    /// The editable paths to the programs: applied by a button after a test launch.
    pub(super) tools_input: tools::Tools,
    /// The verified state of the programs (a version or an error) — they are not started on every frame.
    /// One line per program of `tools::ALL`: the version, the file found, the source.
    pub(super) tool_states: Vec<String>,
    /// The programs that do not start (M26.2): the status bar carries a warning mark while this is
    /// not empty, and its dialog names each one with what is lost and how to install it.
    pub(super) tools_missing: Vec<tools::Tool>,
    /// The info dialog of that warning mark (M26.2). It closes by itself when every program starts.
    pub(super) limited_open: bool,
    /// "Find the programs" (M26.3) runs off the UI thread: every candidate is started to learn its
    /// version. The button is disabled while the receiver is here, and the last report stays.
    pub(super) tool_search_rx: Option<mpsc::Receiver<tools::Search>>,
    pub(super) tool_search: Option<tools::Search>,
    /// The "Settings" dialog: whether it is open and which section is shown.
    pub(super) settings_open: bool,
    pub(super) settings_tab: SettingsTab,
    /// The right details panel: it can be closed to free room for the calendar and the grid.
    pub(super) details_open: bool,
    /// The tile and calendar size; kept in the settings.
    pub(super) tile_size: f32,
    /// The full-screen viewer and the loading of a large frame in the background.
    pub(super) viewer: Option<Viewer>,
    pub(super) viewer_tex: Option<(i64, egui::TextureHandle)>,
    /// The faces of the frame in the full screen, read from the DB once per file (M22.7).
    pub(super) viewer_faces: Option<(i64, Vec<db::FaceBox>)>,
    /// A pre-decoded frame of the selected file: the full screen opens without waiting.
    pub(super) photo_cache: HashMap<i64, (usize, usize, Vec<u8>)>,
    pub(super) photo_loading: HashSet<i64>,
    pub(super) photo_jobs: VecDeque<i64>,
    pub(super) photo_rx: Option<mpsc::Receiver<PhotoReply>>,
    /// The built-in player: video and sound in the application window (ADR 0030).
    pub(super) video: Option<player::Player>,
    /// The player frame as a texture; refreshed from `poll_video`.
    pub(super) video_tex: Option<egui::TextureHandle>,
    /// The fallback: an external ffplay when the built-in player refused.
    pub(super) video_child: Option<std::process::Child>,
    /// The built-in player refused this file and nothing was started: the viewer explains why.
    pub(super) video_error: Option<VideoError>,
    /// The "the decoder cannot keep up" message is shown once per file.
    pub(super) video_lag_shown: bool,
    /// The video is over: the full-screen viewer moves to the next file.
    pub(super) video_ended: bool,
    pub(super) video_id: Option<i64>,
    /// The calendar: the gradation and the Monday of the selected week.
    pub(super) cal_scale: CalScale,
    pub(super) cal_week: chrono::NaiveDate,
    /// The faces selected for a batch naming.
    pub(super) face_picked: HashSet<i64>,
    pub(super) face_group_input: String,
    /// The groups marked for the "all together in one photo" search.
    pub(super) face_picked_clusters: HashSet<i64>,
    pub(super) face_together: bool,
    /// The confirmation of emptying the trash: without it nothing goes to the system trash.
    pub(super) trash_confirm: bool,
    pub(super) trash_progress: Option<Arc<Progress>>,
    pub(super) trash_rx: Option<mpsc::Receiver<TrashReply>>,
    /// Folders and the built-in folder picker (without depending on the system dialog).
    pub(super) roots: Vec<String>,
    /// How many indexed files lie in each root: the folder list says where the archive is. Counted
    /// when the index or the folder list changes, not on every frame of the dialog (M22.10).
    pub(super) root_counts: BTreeMap<String, usize>,
    pub(super) roots_open: bool,
    /// The “Pass reports” window (M31.2): the last runs of every pass, read once when the window
    /// opens so a frame costs no query, and the row whose whole line and phases are shown under
    /// the table.
    pub(super) reports_open: bool,
    pub(super) reports_runs: Vec<db::runs::RunRow>,
    pub(super) reports_selected: Option<i64>,
    /// What the one folder picker is opened for: a catalog folder (M24.4) or the folder an album
    /// is exported into (M36.2). The picker is one component with two endings, not two dialogs.
    pub(super) picker_role: FolderPick,
    pub(super) picker_open: bool,
    pub(super) picker_current: PathBuf,
    /// The path typed or pasted into the picker; "Go" or Enter opens it (M24.4: on Windows the
    /// drive list is not a folder, so a path has to be reachable without one).
    pub(super) picker_path_input: String,
    pub(super) picker_entries: Vec<PathBuf>,
    pub(super) picker_error: String,
    /// The used space is counted on a button press, not on every frame.
    pub(super) storage_usage: Option<storage::Usage>,
    /// What the chosen preview profile would cost for this index (M33.1): measured on twenty
    /// photos in a background thread while "Storage" is open, and thrown away with the rows.
    pub(super) preview_estimate: Option<storage::PreviewEstimate>,
    pub(super) preview_estimate_rx: Option<mpsc::Receiver<storage::PreviewEstimate>>,
    pub(super) storage_confirm: Option<StorageAction>,
    /// The free pages inside the database file (M26.8): read once when "Storage" is opened and
    /// after a cleanup or a compaction. `None` means it has not been read for this visit.
    pub(super) db_space: Option<db::DbSpace>,
    pub(super) compact_progress: Option<Arc<Progress>>,
    pub(super) compact_rx: Option<mpsc::Receiver<Result<db::Compaction>>>,
    /// The last message of the status bar and, when it reports a failed action, that same text
    /// (M29.2). Holding the text rather than a flag makes the tone go away by itself as soon as
    /// another message replaces it, so not one success path has to remember to clear it.
    pub(super) status_error: Option<String>,
    pub(super) status: String,
    /// The update check (M34.3): the “What's new” card of a newer release, whether this session
    /// already looked (a start looks once) and the reply of the background request.
    pub(super) update_open: bool,
    pub(super) update_started: bool,
    pub(super) update_rx: Option<mpsc::Receiver<photocat_core::update::Reply>>,
    /// The newer release the last answer named, parsed once when the rows are read (M34.4): the
    /// status bar and the settings section read this field, never the JSON.
    pub(super) available_update: Option<photocat_core::update::Release>,
    /// The “About” card (M34.8) and the sizes it measured when it opened.
    pub(super) about_open: bool,
    pub(super) about_facts: Option<AboutFacts>,
    /// The help card and the tour of the key functions (M41): the section on screen, the running
    /// tour and the rects the widgets recorded while this frame was drawn.
    pub(super) help_open: bool,
    pub(super) help_topic: HelpTopic,
    pub(super) tour: Option<Tour>,
    pub(super) tour_rects: Vec<(TourAnchor, egui::Rect)>,
    /// The theme allowed for the last frame: the palette is rebuilt only when it changes
    /// (a setting or the OS theme), not on every frame.
    pub(super) theme_key: Option<egui::Theme>,
    /// Scrolling with the wheel and the touchpad: the speed, the coast, the pause (M22.2b).
    pub(super) scroll: Scroll,
}

/// A weight percentile over a descending distribution: the share of photos with a lower weight.
/// The strongest photo of a tag is 100 (after rounding), the weakest 0.
pub(super) fn score_percentile(sorted_desc: &[f32], score: f32) -> Option<u32> {
    if sorted_desc.is_empty() {
        return None;
    }
    let below = sorted_desc.iter().filter(|s| **s < score).count();
    Some((below as f64 * 100.0 / sorted_desc.len() as f64).round() as u32)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        // The theme, the coasting scroll and the selection: everything the frame draws relies on
        // them being settled (M22, M22.2b, M18). Then the passes that ended since the last frame.
        self.begin_frame(ctx);
        self.pump_passes(ctx);

        if self.draw_window_chrome(ui) {
            self.tour_overlay(ctx);
            return;
        }
        // The content of the frame: the ribbon, the view of the moment and the presses it drew.
        self.content(ui);
        // The tour is painted last and above everything: it points at the controls of the frame
        // that has just been drawn (M41).
        self.tour_overlay(ctx);
    }
}

/// The frame tests record every interactive target of a screen (M26.6); a widget that moved to
/// `ui::icon` or `ui::widgets` still reports through this one door.
#[cfg(test)]
pub(crate) fn note_target(text: &str, rect: egui::Rect, enabled: bool) {
    super::tests::note_target(text, rect, enabled);
}
