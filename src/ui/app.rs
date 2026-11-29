//! A GUI on egui: the preview grid, duplicate groups, the timeline, starting an index pass.

use crate::db::{self, FileRow, Progress};
use crate::derive;
use crate::dupes::{self, Group};
use crate::embed;
use crate::faces;
use crate::i18n::{self, t, Lang};
use crate::index;
use crate::ocr;
use crate::organize;
use crate::player;
use crate::recycle;
use crate::storage;
use crate::tools::{self, Tool};
use crate::verify;
use crate::ui::buttons::*;
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::image::*;
use crate::ui::screens::album_cards::{
    album_card_size, album_cards_of, album_row_height, album_sort_label, draw_album_cards,
};
pub(crate) use crate::ui::screens::cards::caption_name;
use crate::ui::screens::cards::{draw_face_cell, FaceCells, FaceTile};
use crate::ui::screens::grid::draw_files;
use crate::ui::shell::chips::{shorten, FilterClear};
use crate::ui::shell::ribbon::{ribbon, RibbonState};
use crate::ui::shell::selection::selection_bar;
use crate::ui::text::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;
#[cfg(test)]
use crate::ui::screens::album_cards::{album_date, cover_cells, draw_album_cell, paint_cover_mosaic};
#[cfg(test)]
use crate::ui::screens::cards::draw_cell;
#[cfg(test)]
use crate::ui::screens::grid::{
    draw_list, frame_aspect, list_meta_px, list_name_px, list_row_height, row_fit,
};
#[cfg(test)]
use crate::ui::shell::catalog::catalog_name;
use anyhow::{Context, Result};
use chrono::Datelike;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

pub(super) type SearchReply = Result<(embed::Model, Vec<(i64, f32)>, f32)>;
pub(super) type EmbedReply = Result<(embed::EmbedStats, embed::RetagStats)>;
pub(super) type OcrReply = Result<ocr::Stats>;
pub(super) type TrashReply = Result<recycle::Report>;
pub(super) type PhotoReply = (i64, Result<(usize, usize, Vec<u8>)>);
pub(super) type IntegrityReply = (IntegrityJob, Result<IntegrityOutcome>);

pub(super) enum FaceReply {
    Scan(Result<faces::Stats>),
    Cluster(Result<faces::ClusterStats>),
    /// Only the matching step (M26.17): the proposals for the named people, no rebuild.
    Match(Result<faces::MatchReport>),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum View {
    Grid,
    Albums,
    Dupes,
    Calendar,
    Faces,
    Trash,
    Integrity,
}

/// What the "Integrity" screen does: compare two copies, snapshot a folder, or check a
/// folder against a snapshot. Three buttons — three background passes over the same CLI functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum IntegrityJob {
    Verify,
    Manifest,
    Check,
}

impl IntegrityJob {
    fn title(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                IntegrityJob::Verify => "comparing copies",
                IntegrityJob::Manifest => "writing the manifest",
                IntegrityJob::Check => "checking against the manifest",
            },
        )
    }
}

/// The finished result of a pass: it keeps both the report and the paths it was made for.
pub(super) enum IntegrityOutcome {
    Verify {
        a: PathBuf,
        b: PathBuf,
        report: verify::Report,
    },
    Manifest {
        root: PathBuf,
        out: PathBuf,
        stats: verify::ManifestStats,
    },
    Check {
        root: PathBuf,
        file: PathBuf,
        report: verify::CheckReport,
    },
}

impl IntegrityOutcome {
    fn job(&self) -> IntegrityJob {
        match self {
            IntegrityOutcome::Verify { .. } => IntegrityJob::Verify,
            IntegrityOutcome::Manifest { .. } => IntegrityJob::Manifest,
            IntegrityOutcome::Check { .. } => IntegrityJob::Check,
        }
    }

    /// The pass was stopped by "Stop": some files were not checked, and that is not "matched".
    fn cancelled(&self) -> bool {
        match self {
            IntegrityOutcome::Verify { report, .. } => report.cancelled,
            IntegrityOutcome::Manifest { stats, .. } => stats.cancelled,
            IntegrityOutcome::Check { report, .. } => report.cancelled,
        }
    }

    /// Everything matched or the file was written. A cancel and a read error are not success.
    fn identical(&self) -> bool {
        match self {
            IntegrityOutcome::Verify { report, .. } => report.identical(),
            IntegrityOutcome::Manifest { stats, .. } => stats.written,
            IntegrityOutcome::Check { report, .. } => report.identical(),
        }
    }

    /// One line of verdict for the screen: in words, without guesses.
    fn verdict(&self, lang: i18n::Lang) -> String {
        match self {
            IntegrityOutcome::Verify { report, .. } => {
                if report.cancelled {
                    t(lang, "comparison stopped: not everything was checked").into()
                } else if report.identical() {
                    t(lang, "the copies match").into()
                } else {
                    i18n::fill(
                        lang,
                        "differences found: only in A {}, only in B {}, size {}, content {}, errors {}",
                        &[
                            report.only_a.len().to_string(),
                            report.only_b.len().to_string(),
                            report.size_diff.len().to_string(),
                            report.content_diff.len().to_string(),
                            report.errors().to_string(),
                        ],
                    )
                }
            }
            IntegrityOutcome::Manifest { stats, out, .. } => {
                if stats.written {
                    i18n::fill(
                        lang,
                        "manifest written: {} ({}) → {}",
                        &[
                            i18n::count(lang, stats.files, "file"),
                            db::human_in(lang, stats.bytes as i64),
                            out.display().to_string(),
                        ],
                    )
                } else if stats.cancelled {
                    t(lang, "manifest not written: the pass was stopped").into()
                } else {
                    i18n::fill(
                        lang,
                        "{}: {} {}",
                        &[
                            t(lang, "manifest not written").to_string(),
                            t(lang, "errors").to_string(),
                            stats.errors.to_string(),
                        ],
                    )
                }
            }
            IntegrityOutcome::Check { report, .. } => {
                if report.cancelled {
                    t(lang, "check stopped: not everything was checked").into()
                } else if report.identical() {
                    t(lang, "the folder matches the manifest").into()
                } else {
                    i18n::fill(
                        lang,
                        "the folder differs from the manifest: changed {}, missing in the folder {}, missing in the manifest {}, errors {}",
                        &[
                            report.changed.len().to_string(),
                            report.missing.len().to_string(),
                            report.extra.len().to_string(),
                            report.errors().to_string(),
                        ],
                    )
                }
            }
        }
    }

    /// The report text — the same `verify` functions the CLI prints.
    fn report(&self, all: bool) -> String {
        match self {
            IntegrityOutcome::Verify { a, b, report } => verify::verify_report(a, b, report, all),
            IntegrityOutcome::Manifest { root, out, stats } => {
                verify::manifest_report(root, Some(out), stats)
            }
            IntegrityOutcome::Check { root, file, report } => {
                verify::check_report(file, root, report, all)
            }
        }
    }

    fn status(&self, lang: i18n::Lang) -> String {
        let verdict = self.verdict(lang);
        let seconds = format!("{:.1}", self.seconds());
        match self {
            IntegrityOutcome::Verify { report, .. } => i18n::fill(
                lang,
                "{}; A {}, B {}; {} s",
                &[
                    verdict,
                    report.files_a.to_string(),
                    report.files_b.to_string(),
                    seconds,
                ],
            ),
            IntegrityOutcome::Manifest { .. } => {
                i18n::fill(lang, "{}, {} s", &[verdict, seconds])
            }
            IntegrityOutcome::Check { report, .. } => i18n::fill(
                lang,
                "{}; {} same; {} s",
                &[verdict, report.same.to_string(), seconds],
            ),
        }
    }

    /// The duration of the pass, whatever it was.
    fn seconds(&self) -> f64 {
        match self {
            IntegrityOutcome::Verify { report, .. } => report.seconds,
            IntegrityOutcome::Manifest { stats, .. } => stats.seconds,
            IntegrityOutcome::Check { report, .. } => report.seconds,
        }
    }

}

/// What exactly to start after the fields are checked: the folders are parsed into `PathBuf`.
pub(super) enum IntegrityPlan {
    Verify(PathBuf, PathBuf),
    Manifest(PathBuf, PathBuf),
    Check(PathBuf, PathBuf),
}

/// The format in the grid: everything, photos only, video only (M16). One notion of "filter"
/// lives in the "Filter" section of the left panel and is repeated by a chip above the grid.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum KindFilter {
    All,
    Images,
    Videos,
}

impl KindFilter {
    pub(crate) fn label(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                KindFilter::All => "All",
                KindFilter::Images => "Photos",
                KindFilter::Videos => "Videos",
            },
        )
    }

    /// The caption of the chip above the grid; `None` means no filter.
    pub(crate) fn chip(self, lang: i18n::Lang) -> Option<&'static str> {
        match self {
            KindFilter::All => None,
            KindFilter::Images => Some(t(lang, "photos only")),
            KindFilter::Videos => Some(t(lang, "videos only")),
        }
    }
}

/// What is cleaned in "Storage": the preview cache, the face crops, the index rows, or the free
/// pages of the database file itself (M26.8).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum StorageAction {
    Thumbs,
    Faces,
    Index,
    Compact,
}

/// The calendar gradation: year, month, week and day. A double click goes one layer down,
/// the tabs left of the heading go back up (docs/UI.md).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum CalScale {
    Year,
    Month,
    Week,
    Day,
}

impl CalScale {
    /// The layer below on a double click: year → month → week → day; there is nothing below a day.
    fn deeper(self) -> Option<CalScale> {
        match self {
            CalScale::Year => Some(CalScale::Month),
            CalScale::Month => Some(CalScale::Week),
            CalScale::Week => Some(CalScale::Day),
            CalScale::Day => None,
        }
    }
}

/// The textures for the full screen: the current frame, the thumbnail and the previous sharp frame.
pub(super) struct ViewerTextures<'a> {
    pub(super) full: Option<&'a (i64, egui::TextureHandle)>,
    pub(super) preview: Option<&'a egui::TextureHandle>,
    pub(super) stale: Option<&'a egui::TextureHandle>,
    /// A frame of the built-in player: while it exists it matters more than the still photo.
    pub(super) video: Option<&'a egui::TextureHandle>,
    /// Video on pause: the frame is there, but the centre needs a ▶ button.
    pub(super) paused: bool,
}

/// What the full screen draws this frame: the frame itself, the turn of the view and the faces
/// over it (M22.7).
pub(super) struct ViewerFrame<'a> {
    pub(super) textures: ViewerTextures<'a>,
    /// The turn of the view by 90° steps: 0, 90, 180 or 270 degrees clockwise.
    pub(super) rot: u8,
    /// The faces of the file; empty until the face model has seen it.
    pub(super) faces: &'a [db::FaceBox],
}

/// The full-screen viewer: one photo over the whole grid, with a slideshow and text.
pub(super) struct Viewer {
    pub(super) ids: Vec<i64>,
    pub(super) idx: usize,
    pub(super) zoom: f32,
    /// The offset of the zoomed frame from the centre, in screen points. On a file change and
    /// at the "fit" scale it is zero, the frame is centred (docs/UI.md).
    pub(super) pan: egui::Vec2,
    /// The view turned by 90° steps (M22.7): only the view turns, the file on disk is unchanged.
    pub(super) rotation: u8,
    /// The file card next to the frame: off by default, the frame gets the whole width.
    pub(super) inspector: bool,
    /// The boxes of the found faces are drawn only on demand: the "Show faces" tool (M22.28).
    pub(super) show_faces: bool,
    /// The face picked in the frame: its photos are listed in the right panel. `None` — the
    /// panel is closed, and a click on the empty part of the frame closes it (M22.28).
    pub(super) face_focus: Option<FaceFocus>,
    /// The day of the current file and its neighbours: the series strip under the frame. Computed
    /// on a file change, not every frame — it walks the whole list (M22.7).
    pub(super) day: Option<String>,
    pub(super) series: Vec<StripItem>,
    pub(super) show_text: bool,
    pub(super) slideshow: bool,
    pub(super) interval_s: u64,
    pub(super) last_advance: std::time::Instant,
}

/// The face picked in the full screen (M22.28): its group and every photo that carries it. The
/// list is built once, on the click, and ordered by date — the panel is the story of one face.
#[derive(Clone)]
pub(super) struct FaceFocus {
    /// The name of the group; empty while the group has no name.
    pub(super) label: String,
    /// `None` while the face is not grouped yet: only the frame on screen is listed.
    pub(super) cluster_id: Option<i64>,
    pub(super) file_ids: Vec<i64>,
}

/// A neighbour in the series strip of the full screen: where it sits in the viewer order, the
/// file itself and its position inside its day (M22.7).
#[derive(Clone)]
pub(super) struct StripItem {
    pub(super) idx: usize,
    pub(super) id: i64,
    pub(super) thumb: Option<String>,
    pub(super) video: bool,
    pub(super) pos: usize,
}

/// A section of the "Settings" dialog: rare settings do not take the screen from the grid.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SettingsTab {
    Interface,
    Model,
    Index,
    Tags,
    Storage,
    Text,
    Tools,
}

impl SettingsTab {
    const ALL: [SettingsTab; 7] = [
        SettingsTab::Interface,
        SettingsTab::Model,
        SettingsTab::Index,
        SettingsTab::Tags,
        SettingsTab::Storage,
        SettingsTab::Text,
        SettingsTab::Tools,
    ];

    /// The icon of the section: the mock-up's Material Symbols by name (`settings`,
    /// `psychology`, `folder_supervised`, `label`, `inventory_2`, `terminal`). The face model has
    /// no section of its own: it lives on the People screen (M26.5).
    fn icon(self) -> Icon {
        match self {
            SettingsTab::Interface => Icon::Settings,
            SettingsTab::Model => Icon::Psychology,
            SettingsTab::Index => Icon::FolderSpecial,
            SettingsTab::Tags => Icon::Label,
            SettingsTab::Storage => Icon::Inventory,
            SettingsTab::Text => Icon::TextFields,
            SettingsTab::Tools => Icon::Terminal,
        }
    }

    fn label(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                SettingsTab::Interface => "Interface",
                SettingsTab::Model => "AI model",
                SettingsTab::Index => "Indexing & duplicates",
                SettingsTab::Tags => "Tags",
                SettingsTab::Storage => "Storage",
                SettingsTab::Text => "Text on photos",
                SettingsTab::Tools => "External tools",
            },
        )
    }
}

/// What the album dialog does (M19): create, rename, move or delete.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum AlbumDialog {
    New,
    Sub,
    Rename,
    Move,
    Delete,
}

impl AlbumDialog {
    fn title(self, lang: Lang) -> &'static str {
        match self {
            AlbumDialog::New => t(lang, "New album"),
            AlbumDialog::Sub => t(lang, "New sub-album"),
            AlbumDialog::Rename => t(lang, "Rename the album"),
            AlbumDialog::Move => t(lang, "Move the album"),
            AlbumDialog::Delete => t(lang, "Delete the album?"),
        }
    }
}

/// An action of the "Albums" panel: applied after the frame, when the texture borrows are
/// released (`M19`). The dialogs open separately.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum AlbumAction {
    Select(i64),
    /// Back to the root: the cards of the top level albums (M22.20).
    Root,
    Up,
    Down,
    AddPicked,
    RemovePicked,
    FileUp,
    FileDown,
}

/// The "add photos to an album" dialog (M22.20). It is the one path for adding a photo: from the
/// file card (one photo), from the selection of the grid (N photos) and from inside an album.
/// Nothing here opens a file: rows only.
pub(super) struct AlbumPick {
    /// The files to add, in the order they were picked.
    files: Vec<i64>,
    /// The chosen target: 0 means "nothing chosen yet".
    target: i64,
    /// A new album at the root, made and filled by the same press. Empty means "use `target`".
    new_name: String,
    /// The filter of the album list inside the dialog.
    filter: String,
}


/// Which click means which action. Ctrl and Cmd are the same action: the owner is on Linux,
/// but the code does not lean on the OS.
pub(super) fn pick_kind(mods: &egui::Modifiers) -> PickClick {
    if mods.shift {
        PickClick::Range
    } else if mods.command || mods.ctrl {
        PickClick::Toggle
    } else {
        PickClick::Plain
    }
}

/// The year filter of the left panel and the chips row (M25.2): one year, or "all the years
/// older than the newest five in the cloud". The cloud never grows — the ellipsis is a filter,
/// not an expander.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum YearPick {
    Year(String),
    /// Everything strictly before this year: the boundary is the oldest year of the cloud.
    Older(String),
}

impl YearPick {
    /// Whether a file of this `taken_at` belongs to the pick. A file without a date belongs to
    /// no year at all.
    fn matches(&self, taken_at: Option<&str>) -> bool {
        let Some(year) = taken_at.and_then(|d| d.get(0..4)) else {
            return false;
        };
        match self {
            YearPick::Year(want) => year == want,
            YearPick::Older(bound) => year < bound.as_str(),
        }
    }
}

/// Why the built-in player refused to open a file (M26.12): the viewer names the reason and
/// offers an external player only by an explicit press.
#[derive(Clone, Debug)]
pub(super) struct VideoError {
    file_id: i64,
    path: String,
    reason: String,
}

/// The set of files the selection was made in: the view, the filter, the search, the order.
/// While it stays the same the selection lives; a change of any field clears it (M18), so
/// that an action does not touch files that are no longer on the screen.
#[derive(Clone, PartialEq)]
pub(super) struct PickScope {
    view: View,
    query: String,
    /// The catalog scope (M26.7): another catalog means another set of files.
    catalog: Option<String>,
    kind: KindFilter,
    tags: Vec<String>,
    year: Option<YearPick>,
    /// The two "missing" filters (M25.4): no date, no preview.
    no_date: bool,
    no_preview: bool,
    hits: Option<usize>,
    sort: db::GridSort,
    layout: db::GridLayout,
    /// The open album and the "All files" mode inside it (M19).
    album: Option<i64>,
    browse_all: bool,
}


/// The tooltip of the path/date field (M25.3): the filter is literal, and the content search lives
/// in another field. One source for the hint and the test.
pub(super) const PATH_DATE_HINT: &str = "The field is literal: a case-insensitive part of the path or of the ISO date — “2024-05” finds May 2024, “vacation” finds a folder or a file with that word. A search by what is on the photo is in the top bar: “Semantic / By text”.";
/// The hint of the location row (M25.9): what the file knows and why half of the mock-up's row is
/// absent. A place name is not in a photograph.
pub(super) const LOCATION_HINT: &str = "EXIF carries the coordinates only — a place name is not in the file. A name needs a reverse geocoder: the network is forbidden by §1 of AGENTS.md, and an offline data set is a new dependency and an ADR (docs/DECISIONS.md). The button copies the coordinates.";
/// The tooltips of the two archive buttons (M25.7): what a pass does and what it never touches. One
/// source for the window and the test.
pub(super) const INDEX_HINT: &str = "Walk the folders and read only the new and changed files — the path, the size and the modification time decide. The pass computes the hash, the date, the dimensions, the sharpness and a 320 px preview, and gives a video its cover through ffmpeg. It writes to the cache only — the database and the previews, never the archive — and it can be stopped and resumed.";
const REFRESH_HINT: &str = "Re-read the database into the window: reads no file, indexes nothing and changes nothing. Use it after a change made by the CLI or in another window.";


/// The tile order options and their words on the screen (M17). "Album order" is M19.
pub(super) const GRID_SORTS: [(db::GridSort, &str); 4] = [
    (db::GridSort::DateDesc, "Date: newest first"),
    (db::GridSort::DateAsc, "Date: oldest first"),
    (db::GridSort::Name, "Name"),
    (db::GridSort::SizeDesc, "Size: largest first"),
];

pub(super) fn sort_label(sort: db::GridSort, lang: i18n::Lang) -> &'static str {
    match sort {
        db::GridSort::Album => t(lang, "Album order"),
        _ => GRID_SORTS
            .iter()
            .find(|(value, _)| *value == sort)
            .map(|(_, label)| t(lang, label))
            .unwrap_or(t(lang, "Date: newest first")),
    }
}

/// Date comparison: "no date" is always last, in both directions (M17).
fn cmp_date_none_last(a: Option<&str>, b: Option<&str>, desc: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            if desc {
                y.cmp(x)
            } else {
                x.cmp(y)
            }
        }
    }
}

/// Months in the chosen sort order; "No date" is always the last group (M17).
/// Inside a group the order comes from `ordered`, there is no second sort key.
fn month_groups(
    ordered: &[usize],
    items: &[db::FileRow],
    ascend: bool,
) -> Vec<(String, Vec<usize>)> {
    let mut by_month: std::collections::BTreeMap<String, Vec<usize>> =
        std::collections::BTreeMap::new();
    for &i in ordered {
        let key = items[i]
            .taken_at
            .as_deref()
            .map(|d| d.chars().take(7).collect::<String>())
            .filter(|k| k.len() == 7)
            .unwrap_or_else(|| "no date".into());
        by_month.entry(key).or_default().push(i);
    }
    let undated = by_month.remove("no date");
    let mut groups: Vec<(String, Vec<usize>)> = if ascend {
        by_month.into_iter().collect()
    } else {
        by_month.into_iter().rev().collect()
    };
    if let Some(ids) = undated {
        groups.push(("no date".into(), ids));
    }
    groups
}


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

/// What the owner pressed in the settings block of the People screen (M26.14). The block is drawn
/// inside the content panel, where the tiles already hold the textures, so it borrows its numbers
/// and the consent rather than the whole `App` and reports the press for the frame to apply.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum FaceSettingsPress {
    #[default]
    None,
    Save,
    Check,
    Download,
    StopDownload,
    FindFaces,
    Recluster,
    StopPass,
    /// The thresholds open and close (M26.16).
    Tune,
    /// Look for the named people only, without rebuilding the groups (M26.17).
    Match,
}

/// The settings of the People screen (M26.14, compact since M26.16): one line of state, one line of
/// counters, one row of actions and, on demand, the three thresholds with a count of what the
/// matching sliders would do. They were the block of the left panel since M26.5; the page that owns
/// the faces owns its settings, and the left panel stays the map of the application.
pub(super) struct FaceSettings<'a> {
    lang: Lang,
    threshold: &'a mut f32,
    match_at: &'a mut f32,
    match_margin: &'a mut f32,
    consent: &'a mut bool,
    model_here: bool,
    model_bytes: i64,
    downloading: bool,
    download_progress: Option<&'a db::Progress>,
    pass_running: bool,
    pass_progress: Option<&'a db::Progress>,
    clusters: usize,
    faces: i64,
    photos: i64,
    todo: i64,
    images: i64,
    skipped: i64,
    /// Faces waiting in the quarantine (M26.17): named in the counters and counted by the list.
    quarantine: usize,
    /// The thresholds are open. The page spends the room only when the owner asks for it (M26.16).
    open: bool,
    /// What the matching step would propose at the openness and the lead shown (M26.16): counted in
    /// the background, never per frame.
    plan: Option<&'a faces::MatchReport>,
    /// The values the plan was counted at, so a stale count names its own numbers.
    plan_at: Option<(f32, f32)>,
    /// The count is running; the row says so instead of showing an older number as the new one.
    plan_counting: bool,
}

impl FaceSettings<'_> {
    fn draw(&mut self, ui: &mut egui::Ui) -> FaceSettingsPress {
        let lang = self.lang;
        let mut press = FaceSettingsPress::None;
        block(ui, |ui| {
            // The model, its size and its licence: the weights come by the owner's press only and
            // never leave the machine afterwards. The one action of the line rides next to it, so
            // with the weights in place the block opens with two facts and no button of its own.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {} · {}",
                        faces::MODEL_ID,
                        db::human_in(lang, self.model_bytes),
                        if self.model_here {
                            t(lang, "in place")
                        } else {
                            t(lang, "not downloaded")
                        }
                    ))
                    .size(11.0)
                    .color(if self.model_here { accent(ui) } else { dim(ui) }),
                );
                if self.model_here
                    && !self.downloading
                    && word_button(ui, Icon::CheckCircle, t(lang, "Check the face model")).clicked()
                {
                    press = FaceSettingsPress::Check;
                }
            });
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use",
                ))
                .size(10.0)
                .color(dim(ui)),
            );
            // The consent and the download stand here only while the weights are missing or coming:
            // with the model in place the block keeps its room for the pass (M26.5).
            if !self.model_here || self.downloading {
                ui.add_space(4.0);
                ui.checkbox(
                    self.consent,
                    t(lang, "I allow the face weights to be downloaded (photos are not sent)"),
                );
                if ui
                    .add_enabled(
                        *self.consent && !self.downloading,
                        WordButton::primary(Icon::Download, t(lang, "Download the face model")),
                    )
                    .clicked()
                {
                    press = FaceSettingsPress::Download;
                }
                if !*self.consent {
                    ui.label(
                        egui::RichText::new(t(
                            lang,
                            "the button is disabled: network consent is required",
                        ))
                        .size(10.0)
                        .color(dim(ui)),
                    );
                }
                if let Some(p) = self.download_progress {
                    let (done, total) = (p.done(), p.total());
                    let frac = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width(ui.available_width())
                            .text(if total > 0 {
                                format!("{} {done}/{total}", t(lang, "face files:"))
                            } else {
                                p.msg()
                            }),
                    );
                    ui.label(egui::RichText::new(p.msg()).size(10.0).color(dim(ui)));
                    if word_button(ui, Icon::Stop, t(lang, "Stop")).clicked() {
                        press = FaceSettingsPress::StopDownload;
                    }
                }
            }
            // The counters: one line, and the quarantine is named inside it while it is not empty
            // (M26.17) — a proposal nobody sees would be a proposal nobody answers.
            let mut facts = format!(
                "{} · {}",
                i18n::fill(lang, "{} faces in {} photos, {} groups", &[self.faces.to_string(), self.photos.to_string(), self.clusters.to_string()]),
                i18n::fill(lang, "{} of {} photos have no faces yet", &[self.todo.to_string(), self.images.to_string()])
            );
            if self.skipped > 0 {
                facts.push_str(&format!(
                    " · {}",
                    i18n::fill(
                        lang,
                        "{} photos skipped — their folders have faces off",
                        &[self.skipped.to_string()],
                    )
                ));
            }
            ui.label(egui::RichText::new(facts).size(11.0).color(dim(ui)));
            if self.quarantine > 0 {
                ui.label(
                    egui::RichText::new(i18n::fill(
                        lang,
                        "in quarantine: {} — open the group list to confirm them",
                        &[i18n::count(lang, self.quarantine, "proposal")],
                    ))
                    .size(11.0)
                    .color(accent(ui)),
                );
            }
            // The passes and the switch of the thresholds: one row, so the crops start high on the
            // page (M26.16). The values stand on the switch, and its hint says what they do not do.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if self.pass_running {
                    ui.label(t(lang, "reclustering…"));
                    if self.pass_progress.is_some()
                        && word_button(ui, Icon::Stop, t(lang, "Stop")).clicked()
                    {
                        press = FaceSettingsPress::StopPass;
                    }
                } else {
                    let scan_label = if self.todo < self.images {
                        format!("{} ({})", t(lang, "Resume"), self.todo)
                    } else {
                        format!("{} ({})", t(lang, "Find faces"), self.todo)
                    };
                    if ui
                        .add_enabled(
                            self.model_here && self.todo > 0,
                            WordButton::new(
                                if self.todo < self.images {
                                    Icon::Play
                                } else {
                                    Icon::Face
                                },
                                scan_label,
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "a long pass: detection and embeddings run locally, no network; photos already scanned are skipped by sha256",
                        ))
                        .clicked()
                    {
                        press = FaceSettingsPress::FindFaces;
                    }
                    if ui
                        .add_enabled(
                            self.faces > 0,
                            WordButton::new(Icon::Refresh, t(lang, "Rebuild groups")),
                        )
                        .on_hover_text(t(
                            lang,
                            "the threshold applies to faces; manual names and splits are kept",
                        ))
                        .clicked()
                    {
                        press = FaceSettingsPress::Recluster;
                    }
                }
                if ui
                    .add(WordButton::picked(
                        Icon::Settings,
                        format!(
                            "{} · {:.2} / {:.2} / {:.2}",
                            t(lang, "Tuning"),
                            self.threshold,
                            self.match_at,
                            self.match_margin
                        ),
                        self.open,
                    ))
                    .on_hover_text(t(
                        lang,
                        "the merge threshold and the two sliders of the matching step; they decide the next pass, not the group on screen",
                    ))
                    .clicked()
                {
                    press = FaceSettingsPress::Tune;
                }
            });
            if self.open {
                ui.add_space(4.0);
                // The three values, one 26 px row each: the word on the left, the slider and its
                // number on the right. Stacked, no label has to wrap and no row moves on a click
                // (M26.16).
                let mut save = false;
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = 150.0;
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 4.0);
                    save |= tuning_row(
                        ui,
                        t(lang, "Merge threshold"),
                        self.threshold,
                        0.20..=0.70,
                        t(
                            lang,
                            "A higher threshold — fewer false merges, but one person may split into groups. The SCRFD and ArcFace models are ONNX, local.",
                        ),
                    );
                    save |= tuning_row(
                        ui,
                        t(lang, "Closeness to a named person"),
                        self.match_at,
                        0.30..=0.80,
                        t(lang, "how close a free face must be to a named person to be offered to you"),
                    );
                    save |= tuning_row(
                        ui,
                        t(lang, "Lead over the next person"),
                        self.match_margin,
                        0.00..=0.10,
                        t(
                            lang,
                            "a face is offered only when it is at least that close and leads the next person by this much; a wrong match is turned down on its tile",
                        ),
                    );
                });
                if save {
                    press = FaceSettingsPress::Save;
                }
                ui.label(
                    egui::RichText::new(t(
                        lang,
                        "These values decide the next pass — not the group on screen. “Rebuild groups” applies the merge threshold and looks for the named people; a name is checked as soon as it is saved.",
                    ))
                    .size(10.0)
                    .color(dim(ui)),
                );
                // What the matching sliders would do right now (M26.16): the count runs in the
                // background when the block opens and after a value changes. A stale count names
                // the values it was counted at, so the sentence can never lie.
                if self.plan_counting {
                    ui.label(
                        egui::RichText::new(i18n::fill(
                            lang,
                            "counting the free faces at {} / {}…",
                            &[
                                format!("{:.2}", self.match_at),
                                format!("{:.2}", self.match_margin),
                            ],
                        ))
                        .size(10.0)
                        .color(dim(ui)),
                    );
                } else if let (Some(plan), Some((at, margin))) = (self.plan, self.plan_at) {
                    let total = plan.matched + plan.left_small + plan.left_far;
                    let line = if plan.named == 0 {
                        t(
                            lang,
                            "No named people yet: name a group and the free faces that resemble it will be offered here.",
                        )
                        .to_string()
                    } else if plan.matched == 0 {
                        i18n::fill(
                            lang,
                            "At {} / {}: 0 of {} free faces would join a named person ({} close but ambiguous, {} farther)",
                            &[
                                format!("{at:.2}"),
                                format!("{margin:.2}"),
                                total.to_string(),
                                plan.left_small.to_string(),
                                plan.left_far.to_string(),
                            ],
                        )
                    } else {
                        i18n::fill(
                            lang,
                            "At {} / {}: {} of {} free faces would join a named person ({} close but ambiguous, {} farther)",
                            &[
                                format!("{at:.2}"),
                                format!("{margin:.2}"),
                                plan.matched.to_string(),
                                total.to_string(),
                                plan.left_small.to_string(),
                                plan.left_far.to_string(),
                            ],
                        )
                    };
                    ui.label(egui::RichText::new(line).size(10.0).color(dim(ui)));
                    if ui
                        .add_enabled(
                            plan.named > 0,
                            WordButton::new(Icon::Face, t(lang, "Look for the named people")),
                        )
                        .on_hover_text(t(
                            lang,
                            "compares the free faces with the named people and puts the close ones into the quarantine; no group changes until you confirm a face",
                        ))
                        .clicked()
                    {
                        press = FaceSettingsPress::Match;
                    }
                }
            }
        });
        press
    }
}

/// What the owner pressed in the settings block of the duplicates screen (M26.18). The block is
/// drawn inside the content panel, where the rows and the groups are already borrowed, so it holds
/// the threshold and the counted facts and reports the press for the frame to apply.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum DupesPress {
    #[default]
    None,
    /// The threshold was released: the settings file takes the new value, not every frame of a drag.
    Save,
    FindGroups,
    ExportPlan,
    CopyPlan,
}

/// The settings of the duplicates screen (M26.18): the threshold, the pass and the plan. They were
/// the block of the left panel since M21.4; the page that owns the groups owns its settings, and
/// the left panel stays the map of the application — the rule of M26.14, applied to the second
/// screen that carried its own drawer.
pub(super) struct DupesSettings<'a> {
    lang: Lang,
    /// The threshold the screen works at; the settings file takes it on release.
    threshold: &'a mut u32,
    /// What the groups hold, counted from the rows the page already borrowed.
    summary: dupes::Summary,
    /// Photos without a sharpness value: the "keep" advice of a similar group cannot name the
    /// better frame for them.
    missing_sharpness: usize,
}

impl DupesSettings<'_> {
    fn draw(&mut self, ui: &mut egui::Ui) -> DupesPress {
        let lang = self.lang;
        let mut press = DupesPress::None;
        block(ui, |ui| {
            // The threshold is one sentence with its slider: the number sits in the words, so a
            // drag moves the slider and never re-wraps the line.
            ui.label(egui::RichText::new(i18n::fill(
                lang,
                "Similarity threshold: {} bits out of 64",
                &[self.threshold.to_string()],
            )));
            let r = ui.add(egui::Slider::new(&mut *self.threshold, 0..=16).show_value(false));
            if r.drag_stopped() || r.lost_focus() {
                press = DupesPress::Save;
            }
            r.on_hover_text(t(
                lang,
                "More bits — more similar photos in a group. Exact copies are found at any threshold.",
            ));
            // The one action of the screen and the plan, on one wrapping row: the room under them
            // belongs to the groups (the lesson of M26.16).
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .add(WordButton::primary(Icon::BurstMode, t(lang, "Find groups")))
                    .clicked()
                {
                    press = DupesPress::FindGroups;
                }
                let has_groups = self.summary.groups > 0;
                if ui
                    .add_enabled(
                        has_groups,
                        WordButton::new(Icon::Download, t(lang, "Export the plan")),
                    )
                    .on_hover_text(t(
                        lang,
                        "write a CSV into the app cache: group, keep_path, drop_path, reason, \
                         wasted_bytes; a list to review, not a deletion",
                    ))
                    .clicked()
                {
                    press = DupesPress::ExportPlan;
                }
                if ui
                    .add_enabled(
                        has_groups,
                        WordButton::new(Icon::ContentCopy, t(lang, "Copy the list")),
                    )
                    .on_hover_text(t(lang, "the whole CSV plan to the clipboard"))
                    .clicked()
                {
                    press = DupesPress::CopyPlan;
                }
            });
            let summary = i18n::fill(
                lang,
                "{} in the groups, {} marked spare, {} will be freed",
                &[
                    self.summary.groups.to_string(),
                    self.summary.marked_drop.to_string(),
                    db::human_in(lang, self.summary.freed),
                ],
            );
            ui.label(egui::RichText::new(summary).size(11.0).color(dim(ui)));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "“keep” picks the best frame of the group: it stays, the rest are marked spare. \
                     No file is deleted; the decision lives in the DB and lands in the plan.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "“Export the plan” writes a CSV into the app cache — a report to review, not a deletion.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            if self.missing_sharpness > 0 {
                ui.label(
                    egui::RichText::new(i18n::fill(
                        lang,
                        "the sharpness is not computed for {} photos — index the folder",
                        &[self.missing_sharpness.to_string()],
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
            }
        });
        press
    }
}

/// The width a dialog may ask for (M26.6): its design width, but never more than the window leaves
/// once the 24 px margins of the modal and the padding of its card (16 px and a 1 px line on each
/// side) are taken. A dialog is never wider than the window.
fn dialog_width(ctx: &egui::Context, want: f32) -> f32 {
    (ctx.content_rect().width() - DIALOG_MARGIN - DIALOG_FRAME_PAD).min(want)
}

/// The same for the height: a short window shrinks the dialog's body, which scrolls.
fn dialog_height(ctx: &egui::Context, want: f32) -> f32 {
    (ctx.content_rect().height() - DIALOG_MARGIN - DIALOG_FRAME_PAD).min(want)
}

/// A grid group heading: the month at 14 px, the file count and the volume at 11 px (as in PhotoPrism).
/// A month without a date is a separate last group, not a junk key at the top of the list.
fn month_header(ui: &mut egui::Ui, key: &str, files: usize, bytes: i64, lang: i18n::Lang) {
    month_row(ui, key, files, bytes, lang);
    ui.add_space(4.0);
}

/// The month title and its facts, without the spacing around: the group heading and the pinned
/// heading (M22.4) draw the same words, so they cannot drift apart.
fn month_labels(key: &str, files: usize, bytes: i64, lang: i18n::Lang) -> (String, String) {
    let title = if key == "no date" {
        t(lang, "No date").to_string()
    } else {
        match (key.get(0..4), key.get(5..7)) {
            (Some(y), Some(m)) => match (y.parse::<i32>(), m.parse::<usize>()) {
                (Ok(y), Ok(m)) if (1..=12).contains(&m) => {
                    format!("{} {y}", i18n::month_name(lang, m))
                }
                _ => key.to_string(),
            },
            _ => key.to_string(),
        }
    };
    let summary = i18n::fill(
        lang,
        "· {}, {}",
        &[i18n::count(lang, files, "file"), db::human_in(lang, bytes)],
    );
    (title, summary)
}

/// One heading row: the month at 14 px strong, the facts at 11 px in the numeric family.
fn month_row(ui: &mut egui::Ui, key: &str, files: usize, bytes: i64, lang: i18n::Lang) {
    let (title, summary) = month_labels(key, files, bytes, lang);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(14.0).strong());
        ui.label(num(ui, summary, 11.0).color(dim(ui)));
    });
}

/// A group heading as it was drawn this frame: where it lies and what it says. The pinned heading
/// (M22.4) needs the places to know which group is under the top edge of the grid area.
pub(super) struct MonthHead {
    /// The top of the heading in window coordinates (it moves up with the scroll).
    top: f32,
    /// The heading with its spacing: the height the pinned heading takes.
    height: f32,
    key: String,
    files: usize,
    bytes: i64,
}

/// The month heading pinned at the top of the grid area (M22.4, the former M13e): while a group is
/// on screen its heading stays at the top edge, and the next group's heading pushes it out. It is
/// drawn over the grid on the canvas tone — not in a nested `ScrollArea`, so the grid keeps one
/// scroll of its own.
fn draw_sticky_month(ui: &mut egui::Ui, viewport: egui::Rect, heads: &[MonthHead], lang: i18n::Lang) {
    if heads.is_empty() || viewport.height() <= 1.0 {
        return;
    }
    let top = viewport.top();
    // The group whose heading has already gone above the top edge; the next group's heading is the
    // one that will push it out.
    let mut current: Option<&MonthHead> = None;
    let mut next_top = None;
    for head in heads {
        if head.top <= top + 0.5 {
            current = Some(head);
        } else {
            next_top = Some(head.top);
            break;
        }
    }
    let Some(current) = current else {
        return;
    };
    // The heading is still drawn in its own place (the first line of the group): nothing to pin yet.
    if current.top >= top - 0.5 {
        return;
    }
    let mut y = top;
    if let Some(next_top) = next_top {
        y = y.min(next_top - current.height);
    }
    // The next group's heading has pushed this one out completely.
    if y + current.height <= top {
        return;
    }
    let rect = egui::Rect::from_min_size(
        egui::pos2(viewport.left(), y),
        egui::vec2(viewport.width(), current.height),
    );
    // The tiles scroll under the heading: the canvas tone is opaque, so nothing shows through it.
    ui.painter()
        .with_clip_rect(viewport.intersect(ui.clip_rect()))
        .rect_filled(rect, 0.0, theme(ui).canvas);
    // The same row as the group heading, in a child area that does not advance the grid's cursor.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    month_row(&mut child, &current.key, current.files, current.bytes, lang);
}

/// The album path in the tree over the loaded nodes: "Dacha 2024 / May".
fn album_label(albums: &[db::AlbumNode], id: i64) -> String {
    let mut names = Vec::new();
    let mut at = id;
    for _ in 0..256 {
        let Some(node) = albums.iter().find(|n| n.id == at) else {
            break;
        };
        names.push(node.name.clone());
        if node.parent_id == 0 {
            break;
        }
        at = node.parent_id;
    }
    names.reverse();
    names.join(" / ")
}

/// Whether a node is visible at the current collapsing: all its parents are expanded.
fn album_visible(albums: &[db::AlbumNode], node: &db::AlbumNode, expanded: &BTreeSet<i64>) -> bool {
    let mut parent = node.parent_id;
    for _ in 0..256 {
        if parent == 0 {
            return true;
        }
        if !expanded.contains(&parent) {
            return false;
        }
        let Some(up) = albums.iter().find(|n| n.id == parent) else {
            return true;
        };
        parent = up.parent_id;
    }
    true
}

/// One row of the album tree (M22.24): a folder glyph, the name and the facts, in the selected
/// tone of the screen. The whole row is one click target — the glyph is not a second, dead spot.
fn album_tree_row(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    let th = theme(ui);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(60.0), 26.0),
        egui::Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            painter.rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_CTRL as u8),
                th.accent_soft,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height())),
                0.0,
                th.accent,
            );
        } else if resp.hovered() {
            painter.rect_filled(
                rect,
                egui::CornerRadius::same(RADIUS_CTRL as u8),
                th.card,
            );
        }
        let color = if selected { th.accent } else { th.text };
        let icon = if selected { th.accent } else { th.text_med };
        paint_icon(
            painter,
            egui::pos2(rect.left() + 11.0, rect.center().y),
            14.0 * 0.34,
            Icon::Folder,
            icon,
        );
        painter.with_clip_rect(rect.shrink(2.0)).text(
            egui::pos2(rect.left() + 24.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            shorten(text, ((rect.width() - 30.0) / 7.0).max(6.0) as usize),
            egui::FontId::proportional(14.0),
            color,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    resp
}

/// The album tree: an indent by depth, a collapse triangle, the folder glyph and counters.
/// Returns the selected node; a click on the triangle does not change the selection.
fn draw_album_tree(
    ui: &mut egui::Ui,
    albums: &[db::AlbumNode],
    selected: Option<i64>,
    expanded: &mut BTreeSet<i64>,
    lang: i18n::Lang,
) -> Option<i64> {
    let mut chosen = None;
    for node in albums {
        if !album_visible(albums, node, expanded) {
            continue;
        }
        ui.horizontal(|ui| {
            ui.add_space(node.depth as f32 * 14.0);
            if node.subalbums > 0 {
                let open = expanded.contains(&node.id);
                if ui
                    .add(egui::Button::new(if open { "▾" } else { "▸" }).small())
                    .on_hover_text(if open {
                        t(lang, "collapse the sub-albums")
                    } else {
                        t(lang, "expand the sub-albums")
                    })
                    .clicked()
                {
                    if open {
                        expanded.remove(&node.id);
                    } else {
                        expanded.insert(node.id);
                    }
                }
            } else {
                ui.add_space(22.0);
            }
            let trashed = if node.trashed > 0 {
                format!(" · {} in the trash", node.trashed)
            } else {
                String::new()
            };
            let text = i18n::fill(
                lang,
                "{} · {}{} · {} sub-albums · {}",
                &[
                    node.name.to_string(),
                    i18n::count(lang, node.files as usize, "file"),
                    trashed,
                    node.subalbums.to_string(),
                    db::human_in(lang, node.bytes).to_string(),
                ],
            );
            let hint = if !node.note.trim().is_empty() {
                node.note.clone()
            } else if !node.covers.is_empty() {
                t(lang, "open the album; the cover shows its first photos in order").to_string()
            } else {
                t(lang, "open the album").to_string()
            };
            if album_tree_row(ui, &text, selected == Some(node.id))
                .on_hover_text(hint)
                .clicked()
            {
                chosen = Some(node.id);
            }
        });
    }
    chosen
}

/// The header of an open album (M22.6): the name at 14 px and the facts of its card next to it —
/// "N files · M sub-albums · size" in mono 11, with the app trash after them when it is not empty.
fn album_header(ui: &mut egui::Ui, node: &db::AlbumNode, lang: i18n::Lang) {
    let th = theme(ui);
    let mut facts = format!(
        "{} · {} · {}",
        i18n::count(lang, node.files as usize, "file"),
        i18n::count(lang, node.subalbums as usize, "sub_album"),
        db::human_in(lang, node.bytes)
    );
    if node.trashed > 0 {
        facts.push_str(&i18n::fill(
            lang,
            " · {} in the trash",
            &[node.trashed.to_string()],
        ));
    }
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(&node.name)
                .size(14.0)
                .strong()
                .color(th.text),
        );
        ui.label(num(ui, facts, 11.0).color(th.text_med));
    });
}



/// The language of a window that is about to open. On the very first launch it comes from the system
/// locale and is stored once (`db::ensure_lang`), so the window, the CLI reports and the owner's
/// later choice always agree — before M24.2 the GUI read the default English and stored nothing,
/// while the CLI detected the locale, so a fresh install showed two languages at once.
fn first_lang(db_path: &Path) -> i18n::Lang {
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
fn window_icon() -> Option<egui::IconData> {
    const PNG: &[u8] = include_bytes!("../../assets/photocat-icon-256.png");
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

pub fn run(explicit: Option<PathBuf>) -> Result<()> {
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
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1240.0, 840.0])
        // The smallest window the layout is checked in (M26.6): below it the left panel turns
        // into one scroll and the ribbon into two rows, and nothing else can be said about it.
        .with_min_inner_size([700.0, 600.0])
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
            Ok(Box::new(App::new(db_path.clone())))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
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
    /// When the video texture was last refreshed: filling the frame is the most expensive
    /// operation in a frame, so there is no point in doing it more than 30 times a second.
    pub(super) video_tex_at: Option<std::time::Instant>,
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
    pub(super) picker_open: bool,
    pub(super) picker_current: PathBuf,
    /// The path typed or pasted into the picker; "Go" or Enter opens it (M24.4: on Windows the
    /// drive list is not a folder, so a path has to be reachable without one).
    pub(super) picker_path_input: String,
    pub(super) picker_entries: Vec<PathBuf>,
    pub(super) picker_error: String,
    /// The used space is counted on a button press, not on every frame.
    pub(super) storage_usage: Option<storage::Usage>,
    pub(super) storage_confirm: Option<StorageAction>,
    /// The free pages inside the database file (M26.8): read once when "Storage" is opened and
    /// after a cleanup or a compaction. `None` means it has not been read for this visit.
    pub(super) db_space: Option<db::DbSpace>,
    pub(super) compact_progress: Option<Arc<Progress>>,
    pub(super) compact_rx: Option<mpsc::Receiver<Result<db::Compaction>>>,
    pub(super) status: String,
    /// The theme allowed for the last frame: the palette is rebuilt only when it changes
    /// (a setting or the OS theme), not on every frame.
    pub(super) theme_key: Option<egui::Theme>,
    /// Scrolling with the wheel and the touchpad: the speed, the coast, the pause (M22.2b).
    pub(super) scroll: Scroll,
}

impl App {
    fn new(db_path: PathBuf) -> Self {
        let thumb_dir = db::cache_dir().join("thumbs");
        let mut me = Self {
            db_path,
            thumbs_dir: thumb_dir,
            items: Vec::new(),
            trash_items: Vec::new(),
            albums: Vec::new(),
            album_selected: None,
            album_expanded: BTreeSet::new(),
            album_files: Vec::new(),
            album_set: HashSet::new(),
            album_trashed: 0,
            album_browse_all: false,
            album_dialog: None,
            album_name_input: String::new(),
            album_move_parent: 0,
            album_delete_text: String::new(),
            album_delete_facts: String::new(),
            file_albums: Vec::new(),
            file_albums_for: None,
            album_filter: String::new(),
            album_pick: None,
            export_open: false,
            export_album: None,
            export_out: String::new(),
            export_name: organize::EXPORT_TEMPLATE.to_string(),
            export_error: String::new(),
            export_plan: None,
            export_plan_for: None,
            export_report: None,
            export_progress: None,
            export_rx: None,
            integrity_a: String::new(),
            integrity_b: String::new(),
            integrity_manifest: String::new(),
            integrity_show_all: false,
            integrity_result: None,
            integrity_error: String::new(),
            integrity_progress: None,
            integrity_rx: None,
            integrity_overwrite: false,
            verify_due: db::VerifyDue::NoManifest,
            verify_banner_hidden: false,
            mark_tex: None,
            textures: HashMap::new(),
            missing: HashSet::new(),
            selected: None,
            picked: BTreeSet::new(),
            pick_anchor: None,
            pick_scope: PickScope {
                view: View::Grid,
                query: String::new(),
                catalog: None,
                kind: KindFilter::All,
                tags: Vec::new(),
                year: None,
                no_date: false,
                no_preview: false,
                hits: None,
                sort: db::GridSort::DateDesc,
                layout: db::GridLayout::Months,
                album: None,
                browse_all: false,
            },
            view: View::Grid,
            groups: Vec::new(),
            max_dist: 6,
            catalog_scope: None,
            catalog_facts: Vec::new(),
            catalog_visible: (0, 0),
            roots_focus: None,
            forget_root: None,
            query: String::new(),
            kind_filter: KindFilter::All,
            year_filter: None,
            only_no_date: false,
            only_no_preview: false,
            previews_missing: HashSet::new(),
            progress: None,
            rx: None,
            tags: HashMap::new(),
            tag_defs: Vec::new(),
            tag_dict_dirty: false,
            tag_new_label: String::new(),
            tag_new_prompts: String::new(),
            tag_json_path: String::new(),
            retag_rx: None,
            tag_dists: HashMap::new(),
            user_tags: HashMap::new(),
            user_tag_input: String::new(),
            tag_filters: Vec::new(),
            semantic_query: String::new(),
            semantic_hits: None,
            ml_model: None,
            search_rx: None,
            embed_progress: None,
            embed_rx: None,
            settings: db::Settings::default(),
            models_dir_input: String::new(),
            download_consent: false,
            download_progress: None,
            download_rx: None,
            cal_year: 0,
            cal_month: 1,
            cal_day: None,
            face_clusters: Vec::new(),
            face_views: Vec::new(),
            face_proposals: Vec::new(),
            face_quarantine: false,
            face_tuning_open: false,
            face_plan: None,
            face_plan_at: None,
            face_plan_rx: None,
            face_textures: HashMap::new(),
            face_missing: HashSet::new(),
            face_selected_cluster: None,
            face_label_input: String::new(),
            face_images: 0,
            face_skipped: 0,
            face_todo: 0,
            face_faces: 0,
            face_photos: 0,
            face_progress: None,
            face_rx: None,
            face_download_consent: false,
            face_download_progress: None,
            face_download_rx: None,
            hidden_tags: HashMap::new(),
            ocr_text: HashMap::new(),
            ocr_snippets: HashMap::new(),
            search_ocr: false,
            ocr_files: 0,
            ocr_chars: 0,
            ocr_candidates: 0,
            ocr_skipped: 0,
            ocr_remaining: 0,
            ocr_progress: None,
            ocr_rx: None,
            tesseract: None,
            tools_input: tools::Tools::default(),
            tool_states: vec![String::new(); tools::ALL.len()],
            tools_missing: Vec::new(),
            limited_open: false,
            tool_search_rx: None,
            tool_search: None,
            settings_open: false,
            settings_tab: SettingsTab::Interface,
            details_open: true,
            tile_size: 150.0,
            viewer: None,
            viewer_tex: None,
            viewer_faces: None,
            photo_cache: HashMap::new(),
            photo_loading: HashSet::new(),
            photo_jobs: VecDeque::new(),
            photo_rx: None,
            video: None,
            video_tex: None,
            video_child: None,
            video_error: None,
            video_tex_at: None,
            video_id: None,
            video_lag_shown: false,
            video_ended: false,
            cal_scale: CalScale::Month,
            cal_week: chrono::Local::now().date_naive(),
            face_picked: HashSet::new(),
            face_group_input: String::new(),
            face_picked_clusters: HashSet::new(),
            face_together: false,
            trash_confirm: false,
            trash_progress: None,
            trash_rx: None,
            roots: Vec::new(),
            root_counts: BTreeMap::new(),
            roots_open: false,
            picker_open: false,
            picker_current: std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("/")),
            picker_path_input: String::new(),
            picker_entries: Vec::new(),
            picker_error: String::new(),
            storage_usage: None,
            storage_confirm: None,
            db_space: None,
            compact_progress: None,
            compact_rx: None,
            status: String::new(),
            theme_key: None,
            scroll: Scroll::default(),
        };
        me.reload();
        me
    }

    pub(crate) fn reload(&mut self) {
        // While the database is rebuilt the window must not read it (M26.8): `VACUUM` needs the
        // file to itself. The pass reloads once at its end, so nothing is lost by waiting.
        if self.compact_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        self.textures.clear();
        self.missing.clear();
        self.photo_cache.clear();
        self.photo_jobs.clear();
        self.photo_loading.clear();
        self.viewer_tex = None;
        self.stop_video();
        self.face_textures.clear();
        self.face_missing.clear();
        self.semantic_hits = None;
        self.file_albums_for = None;
        self.ocr_text.clear();
        self.ocr_snippets.clear();
        match db::open(&self.db_path).and_then(|c| {
            let settings = db::load_settings(&c);
            let source = embed::tag_source(embed::active_entry(&settings));
            // A switched-off folder is hidden from every view (M26.1). The rows are dropped here,
            // before they reach `items`, so the grid, the calendar, the albums, the duplicates,
            // the faces, the trash, the search and the counters all see one visible set. Nothing
            // is deleted: the rows, the previews and the files on disk stay, and switching the
            // folder back on needs no pass.
            let all_rows = db::load_all(&c)?;
            let hidden_ids: std::collections::HashSet<i64> = all_rows
                .iter()
                .filter(|r| settings.path_hidden(&r.path))
                .map(|r| r.id)
                .collect();
            let visible: Vec<db::FileRow> = all_rows
                .into_iter()
                .filter(|r| !hidden_ids.contains(&r.id))
                .collect();
            // The catalog scope of the window (M26.7) is a filter like the others: it lives in
            // memory and drops the rows of the other roots before they reach `items`, so the grid,
            // the calendar, the trash, the faces and every counter see one set. The facts of every
            // catalog are read here, before the scope, so the pill and its menu can name them all.
            self.catalog_visible = (
                visible.len(),
                visible.iter().map(|r| r.size).sum::<i64>(),
            );
            self.catalog_facts = settings
                .roots
                .iter()
                .map(|root| {
                    let (n, b) = visible
                        .iter()
                        .filter(|r| db::under_root(&r.path, root))
                        .fold((0usize, 0i64), |(n, b), r| (n + 1, b + r.size));
                    (root.clone(), n, b)
                })
                .collect();
            if let Some(scope) = &self.catalog_scope
                && !settings.roots.iter().any(|r| r == scope)
            {
                self.catalog_scope = None;
            }
            let in_scope = |path: &str| match &self.catalog_scope {
                None => true,
                Some(scope) => db::under_root(path, scope),
            };
            let rows: Vec<db::FileRow> = visible
                .into_iter()
                .filter(|r| in_scope(&r.path))
                .collect();
            let trashed: Vec<db::FileRow> = db::load_trashed(&c)?
                .into_iter()
                .filter(|r| !settings.path_hidden(&r.path) && in_scope(&r.path))
                .collect();
            let mut tags = db::load_tags(&c, &source)?;
            let mut user_tags = db::load_user_tags(&c)?;
            let mut hidden = db::load_hidden_counts(&c)?;
            tags.retain(|id, _| !hidden_ids.contains(id));
            user_tags.retain(|id, _| !hidden_ids.contains(id));
            hidden.retain(|id, _| !hidden_ids.contains(id));
            // The counters that come from the DB alone are recomputed over the visible set (M26.1).
            let (ocr_files, ocr_chars) = {
                let per = db::ocr_file_counts(&c)?;
                let mut n = 0i64;
                let mut chars = 0i64;
                for r in &rows {
                    if let Some(&c2) = per.get(&r.id) {
                        n += 1;
                        chars += c2;
                    }
                }
                (n, chars)
            };
            let face_views: Vec<db::FaceView> = db::load_face_views(&c, None)?
                .into_iter()
                .filter(|v| !settings.path_hidden(&v.path) && in_scope(&v.path))
                .collect();
            let visible_clusters: std::collections::HashSet<i64> =
                face_views.iter().filter_map(|v| v.cluster_id).collect();
            // A named group stays even when its photos are all hidden: the name is the owner's.
            let face_clusters: Vec<db::FaceCluster> = db::load_face_clusters(&c)?
                .into_iter()
                .filter(|cl| !cl.label.is_empty() || visible_clusters.contains(&cl.id))
                .collect();
            // The quarantine (M26.17): a proposal about a hidden file is not shown, so a
            // switched-off catalog takes its faces out of the list as it does everywhere else.
            let face_proposals: Vec<db::FaceProposal> = db::load_face_proposals(&c)?
                .into_iter()
                .filter(|p| !settings.path_hidden(&p.face.path) && in_scope(&p.face.path))
                .collect();
            let face_faces = face_views.len() as i64;
            let face_photos = face_views
                .iter()
                .map(|v| v.file_id)
                .collect::<std::collections::HashSet<i64>>()
                .len() as i64;
            let scans = db::face_scan_shas(&c)?;
            // A catalog with the face pass off is counted apart and not planned for (M26.9).
            let face_allowed = |r: &db::FileRow| settings.pass_allows(&r.path, db::Pass::Faces);
            let face_images = rows
                .iter()
                .filter(|r| r.kind == "image" && face_allowed(r))
                .count();
            let face_skipped = rows
                .iter()
                .filter(|r| r.kind == "image" && !face_allowed(r))
                .count();
            let face_todo = rows
                .iter()
                .filter(|r| r.kind == "image" && face_allowed(r) && scans.get(&r.id) != Some(&r.sha256))
                .count();
            Ok((
                settings,
                rows,
                trashed,
                tags,
                user_tags,
                hidden,
                ocr_files,
                ocr_chars,
                face_clusters,
                face_views,
                face_faces,
                face_photos,
                face_images,
                face_skipped,
                face_todo,
                face_proposals,
            ))
        }) {
            Ok((
                settings,
                rows,
                trashed,
                tags,
                user_tags,
                hidden,
                ocr_files,
                ocr_chars,
                face_clusters,
                face_views,
                face_faces,
                face_photos,
                face_images,
                face_skipped,
                face_todo,
                face_proposals,
            )) => {
                // The language comes from the settings that have just been read: the `lang` of
                // this frame is still the default one on the first load, and the first status line
                // stayed English in a Russian window (M22.12).
                let loaded_lang = settings.lang;
                self.status = i18n::fill(
                    loaded_lang,
                    "{} in the index, {}",
                    &[
                        i18n::count(loaded_lang, rows.len(), "file"),
                        db::human_in(loaded_lang, rows.iter().map(|r| r.size).sum()),
                    ],
                );
                self.settings = settings;
                self.tag_defs = embed::ensure_tag_defs(
                    &self.db_path,
                    embed::active_entry(&self.settings),
                )
                .unwrap_or_default();
                self.tools_input = self.settings.tools.clone();
                // Check tesseract and the other programs by the paths from the settings — once.
                self.tesseract = self.settings.tools.probe(Tool::Tesseract);
                self.refresh_tool_states();
                self.models_dir_input = self.settings.models_dir.to_string_lossy().to_string();
                self.max_dist = self.settings.max_dist;
                self.tile_size = self.settings.tile_size.clamp(100.0, 260.0);
                self.roots = self.settings.roots.clone();
                // The "Integrity" screen knows the archive and the place for the manifest by default:
                // one press instead of three fields typed by hand. If the owner has already configured
                // a reminder (M10) — take exactly its folder and manifest.
                if !self.settings.verify_root.trim().is_empty() {
                    self.integrity_a = self.settings.verify_root.clone();
                }
                if self.integrity_a.trim().is_empty()
                    && let Some(first) = self.roots.first()
                {
                    self.integrity_a = first.clone();
                }
                if !self.settings.verify_manifest.trim().is_empty() {
                    self.integrity_manifest = self.settings.verify_manifest.clone();
                }
                if self.integrity_manifest.trim().is_empty() {
                    self.integrity_manifest = db::cache_dir()
                        .join("manifest.sha256")
                        .to_string_lossy()
                        .into_owned();
                }
                // "Time to check" is recomputed on load and after every pass, not on every frame:
                // the term changes once a day.
                self.verify_due = db::verify_due(&self.settings, chrono::Utc::now());
                self.items = rows;
                self.refresh_missing_previews();
                self.trash_items = trashed;
                self.tag_dists = embed::tag_distributions(&tags);
                self.tags = tags;
                self.user_tags = user_tags;
                self.hidden_tags = hidden;
                self.ocr_files = ocr_files;
                self.ocr_chars = ocr_chars;
                self.face_clusters = face_clusters;
                self.face_views = face_views;
                self.face_faces = face_faces;
                self.face_photos = face_photos;
                self.face_images = face_images;
                self.face_skipped = face_skipped;
                self.face_todo = face_todo;
                self.face_proposals = face_proposals;
                if !self
                    .face_clusters
                    .iter()
                    .any(|c| Some(c.id) == self.face_selected_cluster)
                {
                    self.face_selected_cluster = None;
                    self.face_label_input.clear();
                }
                if let Ok(plan) = ocr::plan(&self.db_path, false) {
                    self.ocr_candidates = plan.candidates;
                    self.ocr_skipped = plan.pass_skipped;
                    self.ocr_remaining = plan.todo;
                }
                self.groups.clear();
                self.init_calendar();
                // The selection lives in memory: after the index is re-read only the files that still
                // exist remain in it, and the comparison set is fresh.
                let alive: HashSet<i64> = self.items.iter().map(|r| r.id).collect();
                self.picked.retain(|id| alive.contains(id));
                self.pick_anchor = self.pick_anchor.filter(|id| alive.contains(id));
                if self.selected.is_some_and(|id| !alive.contains(&id)) {
                    self.selected = None;
                }
                self.pick_scope = self.pick_scope_now();
            }
            Err(e) => {
                self.status = i18n::fill(lang, "index read error: {}", &[e.to_string()]);
            }
        }
        self.refresh_albums();
        self.refresh_root_counts();
        // The state is visible, not guessed: the status line says how many files the switched-off
        // folders keep out of the views (M26.1). The rows themselves are intact.
        let hidden: usize = self
            .settings
            .roots_off
            .iter()
            .map(|r| self.root_counts.get(r).copied().unwrap_or(0))
            .sum();
        if hidden > 0 {
            let lang = self.settings.lang;
            self.status.push_str(&i18n::fill(
                lang,
                " · {} in switched-off folders",
                &[i18n::count(lang, hidden, "file")],
            ));
        }
    }

    /// The files of each root for the folder list: one pass over the index, not one per frame.
    /// A switched-off root is counted too — the switch hides, it does not delete (M26.1).
    fn refresh_root_counts(&mut self) {
        self.root_counts = db::root_file_counts(&self.db_path, &self.roots)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default();
    }

    /// The album tree and the files of the open node (M19). DB rows only.
    pub(crate) fn refresh_albums(&mut self) {
        let lang = self.settings.lang;
        // The album contents changed — the "Albums" row in the card is read anew.
        self.file_albums_for = None;
        let loaded = db::open(&self.db_path).and_then(|c| {
            let tree = db::albums_tree(&c)?;
            let items = match self.album_selected {
                Some(id) if tree.iter().any(|n| n.id == id) => Some(db::album_items(&c, id)?),
                _ => None,
            };
            Ok((tree, items))
        });
        match loaded {
            Ok((tree, items)) => {
                if self.album_expanded.is_empty() {
                    for node in tree.iter().filter(|n| n.parent_id == 0) {
                        self.album_expanded.insert(node.id);
                    }
                }
                self.albums = tree;
                match items {
                    Some(rows) => self.set_album_rows(rows),
                    None => {
                        self.album_selected = None;
                        self.album_files.clear();
                        self.album_set.clear();
                        self.album_trashed = 0;
                        if self.settings.grid_sort == db::GridSort::Album {
                            self.settings.grid_sort = db::GridSort::DateDesc;
                            self.save_settings();
                        }
                    }
                }
            }
            Err(e) => self.status = i18n::fill(lang, "albums not read: {}", &[e.to_string()]),
        }
    }

    fn set_album_rows(&mut self, rows: Vec<FileRow>) {
        // The catalog scope reaches the open album too (M26.7): its photos come from the DB, not
        // from `items`, so the same filter is applied here.
        let rows: Vec<FileRow> = match &self.catalog_scope {
            None => rows,
            Some(scope) => rows
                .into_iter()
                .filter(|r| db::under_root(&r.path, scope))
                .collect(),
        };
        self.album_trashed = rows.iter().filter(|r| r.trashed_at.is_some()).count();
        self.album_files = rows
            .into_iter()
            .filter(|r| r.trashed_at.is_none())
            .map(|r| r.id)
            .collect();
        self.album_set = self.album_files.iter().copied().collect();
    }

    /// Open an album: show its files in album order and apply that order.
    pub(crate) fn album_open(&mut self, id: i64) {
        let lang = self.settings.lang;
        self.album_selected = Some(id);
        self.album_browse_all = false;
        // The parents are expanded, otherwise the selected node is not visible in the tree.
        let mut at = id;
        for _ in 0..256 {
            let Some(node) = self.albums.iter().find(|n| n.id == at) else {
                break;
            };
            if node.parent_id == 0 {
                break;
            }
            self.album_expanded.insert(node.parent_id);
            at = node.parent_id;
        }
        self.settings.grid_sort = db::GridSort::Album;
        self.save_settings();
        match db::open(&self.db_path).and_then(|c| db::album_items(&c, id)) {
            Ok(rows) => {
                let files = rows.iter().filter(|r| r.trashed_at.is_none()).count();
                let trashed = rows.len() - files;
                self.set_album_rows(rows);
                let path = self
                    .albums
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| n.name.clone())
                    .unwrap_or_default();
                self.status = i18n::fill(
                        lang,
                        "album “{}”: {}{} — album order",
                        &[path.to_string(), i18n::count(lang, files, "file"), if trashed > 0 {
                        i18n::fill(lang, ", {} in the trash", &[trashed.to_string()])
                    } else {
                        String::new()
                    }.to_string()]);
            }
            Err(e) => self.status = i18n::fill(lang, "the album is not open: {}", &[e.to_string()]),
        }
    }

    /// Close the album: the tree stays, the grid dims, the order returns to the date.
    fn album_close(&mut self) {
        self.album_selected = None;
        self.album_browse_all = false;
        self.album_files.clear();
        self.album_set.clear();
        self.album_trashed = 0;
        if self.settings.grid_sort == db::GridSort::Album {
            self.settings.grid_sort = db::GridSort::DateDesc;
            self.save_settings();
        }
    }

    fn album_node(&self, id: i64) -> Option<&db::AlbumNode> {
        self.albums.iter().find(|n| n.id == id)
    }

    /// How many albums and file rows go away with the node: for the confirmation.
    fn album_subtree(&self, id: i64) -> Vec<&db::AlbumNode> {
        let mut out = Vec::new();
        let mut seen = vec![id];
        if let Some(node) = self.album_node(id) {
            out.push(node);
        }
        loop {
            let mut grown = false;
            for node in &self.albums {
                if seen.contains(&node.parent_id) && !seen.contains(&node.id) {
                    seen.push(node.id);
                    out.push(node);
                    grown = true;
                }
            }
            if !grown {
                break;
            }
        }
        out
    }

    fn album_open_dialog(&mut self, dialog: AlbumDialog) {
        let lang = self.settings.lang;
        let id = match self.album_selected {
            Some(id) => id,
            None if dialog == AlbumDialog::New => 0,
            None => {
                self.status = t(lang, "pick an album in the tree first").into();
                return;
            }
        };
        self.album_name_input = match dialog {
            AlbumDialog::Rename => self
                .album_node(id)
                .map(|n| n.name.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.album_move_parent = match dialog {
            AlbumDialog::Move => self.album_node(id).map(|n| n.parent_id).unwrap_or(0),
            _ => 0,
        };
        if dialog == AlbumDialog::Delete {
            let subtree = self.album_subtree(id);
            let rows: i64 = subtree.iter().map(|n| n.files).sum();
            let names = subtree
                .iter()
                .map(|n| format!("«{}»", n.name))
                .collect::<Vec<_>>()
                .join(", ");
            // The names and the caption stay words; the counters are a mono row of their own —
            // a number inside a translated sentence cannot be put into the numeric family (M22.10).
            let facts = format!(
                "{} · {}",
                i18n::count(lang, subtree.len(), "album"),
                i18n::count(lang, rows as usize, "file")
            );
            self.album_delete_text = i18n::fill(lang, "Will be deleted: {}", &[names]);
            self.album_delete_facts = facts;
        }
        self.album_dialog = Some(dialog);
    }

    /// The confirmed action of the dialog. Every operation is DB rows, not files.
    fn album_commit_dialog(&mut self, dialog: AlbumDialog) {
        let lang = self.settings.lang;
        let selected = self.album_selected;
        let result: Result<String> = (|| {
            let conn = db::open(&self.db_path)?;
            match dialog {
                AlbumDialog::New | AlbumDialog::Sub => {
                    let parent = if dialog == AlbumDialog::New {
                        0
                    } else {
                        selected.unwrap_or(0)
                    };
                    let id = db::create_album(
                        &conn,
                        parent,
                        &self.album_name_input,
                        "",
                    )?;
                    self.album_selected = Some(id);
                    Ok(i18n::fill(lang, "album created: {}", &[db::album_path(&conn, id)?.to_string()]))
                }
                AlbumDialog::Rename => {
                    let id = selected.context(t(lang, "no album picked"))?;
                    db::rename_album(&conn, id, &self.album_name_input)?;
                    Ok(format!(
                        "album renamed: {}",
                        db::album_path(&conn, id)?
                    ))
                }
                AlbumDialog::Move => {
                    let id = selected.context(t(lang, "no album picked"))?;
                    db::move_album(&conn, id, self.album_move_parent, None)?;
                    Ok(format!(
                        "album moved: {}",
                        db::album_path(&conn, id)?
                    ))
                }
                AlbumDialog::Delete => {
                    let id = selected.context(t(lang, "no album picked"))?;
                    let albums = db::delete_album(&conn, id)?;
                    Ok(i18n::fill(
                        lang,
                        "{} albums deleted; the files on disk are untouched",
                        &[albums.to_string()],
                    ))
                }
            }
        })();
        self.album_dialog = None;
        match result {
            Ok(msg) => {
                if matches!(dialog, AlbumDialog::Delete) {
                    self.album_selected = None;
                }
                self.refresh_albums();
                if let Some(id) = self.album_selected
                    && matches!(dialog, AlbumDialog::New | AlbumDialog::Sub | AlbumDialog::Rename | AlbumDialog::Move)
                {
                    self.album_open(id);
                }
                self.status = msg;
            }
            Err(e) => self.status = i18n::fill(lang, "the album is not changed: {}", &[e.to_string()]),
        }
    }

    /// The album export dialog (M20). The plan is built by a button, the copying happens in
    /// a background thread; nothing is written into the archive folder or past the copies in `--out`.
    fn export_dialog_open(&mut self, album_id: i64) {
        self.export_open = true;
        self.export_album = Some(album_id);
        self.export_error.clear();
        self.export_plan = None;
        self.export_plan_for = None;
        self.export_report = None;
        if self.export_name.trim().is_empty() {
            self.export_name = organize::EXPORT_TEMPLATE.to_string();
        }
    }

    /// Build the plan from the current fields. DB reads and a `--out` check only.
    fn export_build(&self) -> Result<organize::ExportPlan> {
        let lang = self.settings.lang;
        let album = self.export_album.context(t(lang, "no album picked"))?;
        let out = self.export_out.trim();
        if out.is_empty() {
            anyhow::bail!(t(lang, "give the target folder — it must exist already"));
        }
        let out = PathBuf::from(out);
        organize::check_out_dir(&out, &self.settings.roots)?;
        let template = {
            let t = self.export_name.trim();
            if t.is_empty() {
                organize::EXPORT_TEMPLATE.to_string()
            } else {
                t.to_string()
            }
        };
        organize::validate_export_template(&template)?;
        let conn = db::open(&self.db_path)?;
        let data = db::album_export_data(&conn, album)?;
        let tags = if template.contains("{tag}") {
            db::load_visible_tags(&conn)?
        } else {
            HashMap::new()
        };
        let mut opts = organize::ExportOptions::new(&out);
        opts.name = template;
        opts.tags = tags;
        opts.tag_show = self.settings.tag_show;
        opts.tag_margin = self.settings.tag_margin;
        organize::plan_album(&organize::export_albums(data), &opts)
    }

    fn export_plan_key(&self) -> (i64, String, String) {
        (
            self.export_album.unwrap_or(0),
            self.export_out.trim().to_string(),
            self.export_name.trim().to_string(),
        )
    }

    fn export_show_plan(&mut self) {
        match self.export_build() {
            Ok(plan) => {
                self.export_plan = Some(plan);
                self.export_plan_for = Some(self.export_plan_key());
                self.export_error.clear();
            }
            Err(e) => {
                self.export_plan = None;
                self.export_plan_for = None;
                self.export_error = format!("{e:#}");
            }
        }
    }

    /// Start the copying: the plan is rebuilt if the fields changed after it.
    fn export_start(&mut self) {
        let lang = self.settings.lang;
        if self.export_rx.is_some() {
            return;
        }
        if self.export_plan.is_none() || self.export_plan_for.as_ref() != Some(&self.export_plan_key())
        {
            self.export_show_plan();
        }
        let Some(plan) = self.export_plan.clone() else {
            if self.export_error.is_empty() {
                self.export_error = t(lang, "build the plan first").into();
            }
            return;
        };
        let progress = Arc::new(Progress::default());
        let worker = progress.clone();
        let (tx, rx) = mpsc::channel();
        let lang = self.settings.lang;
        std::thread::spawn(move || {
            let report = organize::apply_export(&plan, lang, Some(&worker));
            let _ = tx.send(report);
        });
        self.export_progress = Some(progress);
        self.export_rx = Some(rx);
        self.export_report = None;
        self.export_error.clear();
        self.status = t(lang, "the album export runs in the background").into();
    }

    /// Check the fields of the "Integrity" screen and parse the paths. Read only: not a single
    /// file is created here — the manifest is written in the background by a button.
    fn integrity_plan(&self, job: IntegrityJob) -> Result<IntegrityPlan, String> {
        let lang = self.settings.lang;
        let dir = |s: &str, what: &str| -> Result<PathBuf, String> {
            let name = s.trim();
            if name.is_empty() {
                return Err(format!("{} {what}", t(lang, "please give")));
            }
            let p = PathBuf::from(name);
            if !p.is_dir() {
                return Err(format!("{what} {}: {name}", t(lang, "is not a folder")));
            }
            Ok(p)
        };
        let dir_a = t(lang, "folder A (archive)");
        let manifest_hint = t(lang, "manifest file");
        match job {
            IntegrityJob::Verify => {
                let a = dir(&self.integrity_a, dir_a)?;
                let b = dir(&self.integrity_b, t(lang, "folder B (copy)"))?;
                let ca = a.canonicalize().unwrap_or_else(|_| a.clone());
                let cb = b.canonicalize().unwrap_or_else(|_| b.clone());
                if ca == cb {
                    return Err(t(
                        lang,
                        "folder A and folder B are the same path; nothing to compare",
                    )
                    .into());
                }
                Ok(IntegrityPlan::Verify(a, b))
            }
            IntegrityJob::Manifest => {
                let a = dir(&self.integrity_a, dir_a)?;
                let m = self.integrity_manifest.trim();
                if m.is_empty() {
                    return Err(t(
                        lang,
                        "give the manifest file: the path it will be written to",
                    )
                    .into());
                }
                let out = PathBuf::from(m);
                if out.is_dir() {
                    return Err(format!(
                        "{manifest_hint} — {}: {m}",
                        t(lang, "that is a folder")
                    ));
                }
                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                    && !parent.is_dir()
                {
                    return Err(format!(
                        "{}: {}",
                        t(lang, "the folder for the manifest does not exist"),
                        parent.display()
                    ));
                }
                Ok(IntegrityPlan::Manifest(a, out))
            }
            IntegrityJob::Check => {
                let a = dir(&self.integrity_a, dir_a)?;
                let m = self.integrity_manifest.trim();
                if m.is_empty() {
                    return Err(t(lang, "give the manifest file to check against").into());
                }
                let file = PathBuf::from(m);
                if !file.is_file() {
                    return Err(format!("{}: {m}", t(lang, "manifest file not found")));
                }
                Ok(IntegrityPlan::Check(a, file))
            }
        }
    }

    /// Start a background pass. An existing manifest is not overwritten without a second
    /// press: returns `true` if a confirmation was asked for instead of starting.
    pub(crate) fn integrity_start(&mut self, job: IntegrityJob) {
        let lang = self.settings.lang;
        if self.integrity_rx.is_some() {
            self.status = t(lang, "a pass is already running: wait for it or press “Stop”").into();
            return;
        }
        if job == IntegrityJob::Manifest && !self.integrity_overwrite {
            let path = Path::new(self.integrity_manifest.trim());
            if path.is_file() {
                self.integrity_overwrite = true;
                self.integrity_error = match lang {
                    i18n::Lang::En => format!(
                        "the manifest already exists: {}. Press “Overwrite the manifest” to replace \
                         it whole, or “Cancel”.",
                        path.display()
                    ),
                    i18n::Lang::Ru => i18n::fill(
                        lang,
                        "the manifest file exists already: {}. Press “Overwrite the manifest” to replace it whole, or “Cancel”.",
                        &[path.display().to_string()]
                    ),
                };
                self.status =
                    t(lang, "manifest not written: the overwrite needs a confirmation").into();
                return;
            }
        }
        let plan = match self.integrity_plan(job) {
            Ok(plan) => plan,
            Err(e) => {
                self.integrity_error = e.clone();
                self.status = format!("{}: {e}", job.title(lang));
                return;
            }
        };
        // The manifest and the folder are remembered in the settings before the start (M10): if the
        // pass fails, the reminder still knows what to check and where.
        let remembered = match &plan {
            IntegrityPlan::Manifest(root, out) => Some((root.clone(), out.clone())),
            IntegrityPlan::Check(root, file) => Some((root.clone(), file.clone())),
            IntegrityPlan::Verify(..) => None,
        };
        if let Some((root, manifest)) = remembered {
            self.settings.verify_root = root.to_string_lossy().into_owned();
            self.settings.verify_manifest = manifest.to_string_lossy().into_owned();
            if let Err(e) =
                db::open(&self.db_path).and_then(|c| db::save_settings(&c, &self.settings))
            {
                self.integrity_error =
                    format!("{}: {e}", t(lang, "reminder settings not saved"));
            }
            self.verify_due = db::verify_due(&self.settings, chrono::Utc::now());
        }
        let jobs = self.settings.index_jobs;
        let progress = Arc::new(Progress::default());
        let worker = progress.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let res = match plan {
                IntegrityPlan::Verify(a, b) => verify::verify(&a, &b, jobs, lang, Some(worker)).map(
                    |mut report| {
                        report.lang = lang;
                        IntegrityOutcome::Verify { a, b, report }
                    },
                ),
                IntegrityPlan::Manifest(root, out) => {
                    verify::manifest(&root, Some(&out), jobs, lang, Some(worker)).map(|mut stats| {
                        stats.lang = lang;
                        IntegrityOutcome::Manifest { root, out, stats }
                    })
                }
                IntegrityPlan::Check(root, file) => {
                    verify::check_manifest(&root, &file, jobs, lang, Some(worker)).map(|mut report| {
                        report.lang = lang;
                        IntegrityOutcome::Check { root, file, report }
                    })
                }
            };
            let _ = tx.send((job, res));
        });
        self.integrity_progress = Some(progress);
        self.integrity_rx = Some(rx);
        self.integrity_result = None;
        self.integrity_error.clear();
        self.status = format!("{}: {}", job.title(lang), t(lang, "running in the background"));
    }

    /// The outcome of a finished pass for the reminder (M10): the date, "ok" and the full report.
    /// Written only for a manifest and a check — comparing two copies is not tied to a term;
    /// a cancel does not count as a pass, and the previous successful report stays intact.
    /// The report goes to `<cache>/photocat/verify-last.txt` (nothing is written into the archive).
    fn note_integrity(&mut self, outcome: &IntegrityOutcome) -> Option<String> {
        if outcome.job() == IntegrityJob::Verify || outcome.cancelled() {
            return None;
        }
        let now = chrono::Utc::now();
        let report = outcome.report(true);
        self.settings.verify_root = self.integrity_a.trim().to_string();
        self.settings.verify_manifest = self.integrity_manifest.trim().to_string();
        self.settings.verify_last_at = now.to_rfc3339();
        self.settings.verify_last_ok = outcome.identical();
        self.settings.verify_last_report = report.clone();
        self.verify_due = db::verify_due(&self.settings, now);
        let mut warn = None;
        if let Err(e) = db::open(&self.db_path).and_then(|c| db::save_settings(&c, &self.settings))
        {
            warn = Some(format!(
                "{}: {e}",
                t(self.settings.lang, "the outcome was not saved in the settings")
            ));
        }
        let path = db::cache_dir().join("verify-last.txt");
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&path, &report) {
            warn = Some(format!(
                "{} {}: {e}",
                t(self.settings.lang, "report not written to"),
                path.display()
            ));
        }
        warn
    }

    /// The "Integrity" screen: the fields, three buttons, progress in the top bar and the report.
    /// Drawn before the grid: it needs neither the tiles nor the preview cache.
    fn integrity_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_space(6.0);
        ui.label(egui::RichText::new(t(lang, "Integrity")).size(18.0));
        ui.label(
            num(ui, t(lang, "comparing copies and a sha256 manifest"), 12.0).color(dim(ui)),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "The comparison only reads: sizes first, sha256 only for files of the same size. The manifest is a sha256sum file for future checks; it is written by a button only. Nothing is written into the archive folder.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        let mut a_changed = false;
        let mut manifest_changed = false;
        egui::Grid::new("integrity-fields")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label(format!("{}:", t(lang, "Folder A (archive)")));
                a_changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.integrity_a)
                            .font(egui::TextStyle::Monospace)
                            .hint_text(t(lang, "/home/…/Photos from the phone"))
                            .desired_width(460.0),
                    )
                    .changed();
                ui.end_row();
                ui.label(format!("{}:", t(lang, "Folder B (copy)")));
                ui.add(
                    egui::TextEdit::singleline(&mut self.integrity_b)
                        .font(egui::TextStyle::Monospace)
                        .hint_text(t(lang, "/mnt/backup/Photos from the phone"))
                        .desired_width(460.0),
                );
                ui.end_row();
                ui.label(format!("{}:", t(lang, "Manifest file")));
                manifest_changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.integrity_manifest)
                            .font(egui::TextStyle::Monospace)
                            .hint_text(t(lang, "<cache>/photocat/manifest.sha256"))
                            .desired_width(460.0),
                    )
                    .changed();
                ui.end_row();
            });
        if a_changed {
            // A new folder — a new report: the old verdict does not apply to it.
            self.integrity_result = None;
        }
        if manifest_changed {
            // The confirmation referred to the old path — reset it so as not to overwrite someone
            // else's file at the new one.
            self.integrity_overwrite = false;
            self.integrity_error.clear();
            self.integrity_result = None;
        }
        ui.add_space(4.0);
        ui.checkbox(&mut self.integrity_show_all, t(lang, "Show all paths"));
        ui.add_space(4.0);
        let running = self.integrity_rx.is_some();
        let manifest_label = t(
            lang,
            if self.integrity_overwrite {
                "Overwrite the manifest"
            } else {
                "Write the manifest"
            },
        );
        let mut verify_clicked = false;
        let mut manifest_clicked = false;
        let mut check_clicked = false;
        let mut cancel_overwrite = false;
        let mut copy = false;
        let mut copy_last = false;
        ui.horizontal(|ui| {
            let b = WordButton::primary(Icon::CompareArrows, t(lang, "Compare the copies"));
            if ui
                .add_enabled(!running, b)
                .on_hover_text(t(lang, "compare folder A and folder B byte by byte"))
                .clicked()
            {
                verify_clicked = true;
            }
            if ui
                .add_enabled(!running, WordButton::new(Icon::Description, manifest_label))
                .on_hover_text(t(lang, "sha256 of every file in folder A into the manifest"))
                .clicked()
            {
                manifest_clicked = true;
            }
            if ui
                .add_enabled(
                    !running,
                    WordButton::new(Icon::Verified, t(lang, "Check against the manifest")),
                )
                .on_hover_text(t(lang, "compare folder A with the saved manifest"))
                .clicked()
            {
                check_clicked = true;
            }
            if self.integrity_overwrite
                && word_button(ui, Icon::Close, t(lang, "Cancel")).clicked()
            {
                cancel_overwrite = true;
            }
        });
        if running {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "the pass is running: progress and “Stop” are in the top bar",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        // The reminder (M10): the term lives in the settings, the check is started only by a button
        // or by the "Check" button at the banner. 0 days means deliberately off.
        ui.add_space(4.0);
        let mut interval_changed = false;
        ui.horizontal(|ui| {
            ui.label(t(lang, "Remind me to check every"));
            interval_changed = ui
                .add(
                    egui::DragValue::new(&mut self.settings.verify_interval_days)
                        .range(0..=3650)
                        .suffix(t(lang, " days")),
                )
                .on_hover_text(t(
                    lang,
                    "the term counts from the last complete pass over the archive",
                ))
                .changed();
            ui.label(
                egui::RichText::new(t(lang, "0 — do not remind"))
                    .size(11.0)
                    .color(dim(ui)),
            );
        });
        if interval_changed {
            let value = self.settings.verify_interval_days.to_string();
            if let Err(e) = db::open(&self.db_path)
                .and_then(|c| db::set_setting(&c, "verify_interval_days", &value))
            {
                self.integrity_error =
                    format!("{}: {e}", t(lang, "reminder interval not saved"));
            }
            self.verify_due = db::verify_due(&self.settings, chrono::Utc::now());
        }
        let last = if self.settings.verify_manifest.trim().is_empty() {
            t(lang, "no manifest set — the reminder stays quiet").to_string()
        } else if self.settings.verify_last_at.trim().is_empty() {
            t(lang, "no pass has happened yet").to_string()
        } else if let Some(stamp) = db::parse_stamp(&self.settings.verify_last_at) {
            let when = stamp
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string();
            let outcome = t(
                lang,
                if self.settings.verify_last_ok {
                    "matched"
                } else {
                    "there were differences"
                },
            );
            i18n::fill(lang, "the last pass: {} · {}", &[when.to_string(), outcome.to_string()])
        } else {
            t(lang, "the date of the last pass is unclear — we will remind on launch").to_string()
        };
        ui.label(egui::RichText::new(last).size(11.0).color(dim(ui)));
        let (next, urgent) = match self.verify_due {
            db::VerifyDue::NoManifest => {
                (t(lang, "reminder: no manifest set").to_string(), false)
            }
            db::VerifyDue::Disabled => {
                (t(lang, "reminder disabled (interval 0)").to_string(), false)
            }
            db::VerifyDue::NotYet { days_left } => (
                format!(
                    "{} {days_left} {}",
                    t(lang, "next check in"),
                    t(lang, "days")
                ),
                false,
            ),
            db::VerifyDue::Due { days_over: 0 } => {
                (t(lang, "time to check: overdue").to_string(), true)
            }
            db::VerifyDue::Due { days_over } => (
                format!(
                    "{} {days_over} {}",
                    t(lang, "time to check: overdue"),
                    t(lang, "days ago")
                ),
                true,
            ),
        };
        ui.label(
            egui::RichText::new(next)
                .size(11.0)
                .color(if urgent { accent(ui) } else { dim(ui) }),
        );
        if !self.settings.verify_last_report.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}",
                        t(lang, "report of the last pass"),
                        db::cache_dir().join("verify-last.txt").display()
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
                if word_button(ui, Icon::ContentCopy, t(lang, "Copy the last report")).clicked() {
                    copy_last = true;
                }
            });
        }
        if !self.integrity_error.is_empty() {
            ui.label(
                egui::RichText::new(&self.integrity_error)
                    .size(11.0)
                    .color(ui.visuals().error_fg_color),
            );
        }
        let verdict = self.integrity_result.as_ref().map(|r| {
            (
                r.verdict(lang),
                r.identical(),
                r.cancelled(),
                r.report(self.integrity_show_all),
                r.job().title(lang),
            )
        });
        if let Some((verdict, ok, cancelled, report, job)) = verdict {
            ui.add_space(6.0);
            ui.separator();
            let color = if cancelled {
                dim(ui)
            } else if ok {
                accent(ui)
            } else {
                ui.visuals().error_fg_color
            };
            ui.label(
                egui::RichText::new(&verdict)
                    .size(14.0)
                    .color(color),
            );
            ui.horizontal(|ui| {
                if word_button(ui, Icon::ContentCopy, t(lang, "Copy the report")).clicked() {
                    copy = true;
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{job}: {}",
                        t(lang, "the same report the CLI prints; nothing was written into the archive")
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
            });
            ui.add_space(4.0);
            let h = (ui.available_height() - 12.0).max(160.0);
            egui::ScrollArea::both()
                .id_salt("integrity-report")
                .max_height(h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(&report).monospace().size(11.0));
                });
        }
        if cancel_overwrite {
            self.integrity_overwrite = false;
            self.integrity_error.clear();
            self.status = t(lang, "manifest overwrite cancelled").into();
        }
        if copy {
            if let Some(r) = &self.integrity_result {
                ui.ctx().copy_text(r.report(self.integrity_show_all));
            }
            self.status = t(lang, "report copied to the clipboard").into();
        }
        if copy_last && !self.settings.verify_last_report.is_empty() {
            ui.ctx().copy_text(self.settings.verify_last_report.clone());
            self.status = t(lang, "the last pass report was copied to the clipboard").into();
        }
        if verify_clicked {
            self.integrity_start(IntegrityJob::Verify);
        }
        if manifest_clicked {
            self.integrity_start(IntegrityJob::Manifest);
        }
        if check_clicked {
            self.integrity_start(IntegrityJob::Check);
        }
    }

    /// The actions of the "Albums" panel. Errors go to the status bar, no data is lost.
    fn album_apply(&mut self, action: AlbumAction) {
        let lang = self.settings.lang;
        // Opening an album and going back to the root need no open album: the root of the albums is
        // the card grid, and a card there must open its album (M22.21).
        match action {
            AlbumAction::Select(id) => {
                self.album_open(id);
                return;
            }
            AlbumAction::Root => {
                self.album_close();
                return;
            }
            _ => {}
        }
        let Some(id) = self.album_selected else {
            return;
        };
        let res: Result<String> = (|| {
            let conn = db::open(&self.db_path)?;
            match action {
                AlbumAction::Select(_) | AlbumAction::Root => unreachable!(),
                AlbumAction::Up | AlbumAction::Down => {
                    let node = self.album_node(id).cloned().context(t(lang, "there is no album"))?;
                    let position = if action == AlbumAction::Up {
                        (node.position - 1).max(0)
                    } else {
                        node.position + 1
                    };
                    db::move_album(&conn, id, node.parent_id, Some(position))?;
                    Ok(i18n::fill(lang, "album moved: {}", &[db::album_path(&conn, id)?.to_string()]))
                }
                AlbumAction::AddPicked => {
                    let ids: Vec<i64> = self.picked.iter().copied().collect();
                    if ids.is_empty() {
                        return Ok(t(lang, "nothing is picked").into());
                    }
                    let (added, already) = db::add_to_album(&conn, id, &ids)?;
                    Ok(i18n::fill(
                        lang,
                        "{} added to the album, {} were there already; {} files now",
                        &[
                            added.to_string(),
                            already.to_string(),
                            db::album_items(&conn, id)?.len().to_string(),
                        ],
                    ))
                }
                AlbumAction::RemovePicked => {
                    let ids: Vec<i64> = self
                        .picked
                        .iter()
                        .copied()
                        .filter(|file| self.album_set.contains(file))
                        .collect();
                    if ids.is_empty() {
                        return Ok(t(lang, "there is nothing to remove from the album").into());
                    }
                    let removed = db::remove_from_album(&conn, id, &ids)?;
                    Ok(i18n::fill(
                        lang,
                        "{} removed from the album; {} left",
                        &[
                            removed.to_string(),
                            db::album_items(&conn, id)?.len().to_string(),
                        ],
                    ))
                }
                AlbumAction::FileUp | AlbumAction::FileDown => {
                    let Some(file) = self.selected else {
                        return Ok(t(lang, "pick a photo in the grid first").into());
                    };
                    let delta = if action == AlbumAction::FileUp { -1 } else { 1 };
                    let moved = db::move_in_album(&conn, id, file, delta)?;
                    Ok(if moved {
                        t(lang, "the album order is changed").into()
                    } else {
                        t(lang, "the file is at the edge already").into()
                    })
                }
            }
        })();
        match res {
            Ok(msg) => {
                if !msg.is_empty() {
                    self.status = msg;
                }
                self.refresh_albums();
            }
            Err(e) => self.status = i18n::fill(lang, "the album is not changed: {}", &[e.to_string()]),
        }
    }

    /// Open the "add photos to an album" dialog for a set of files (M22.20). The target starts at
    /// the open album when there is one: inside an album the owner adds photos to that album in
    /// most cases. An empty set does nothing.
    pub(crate) fn album_pick_open(&mut self, files: Vec<i64>) {
        if files.is_empty() {
            return;
        }
        let target = self.album_selected.unwrap_or(0);
        self.album_pick = Some(AlbumPick {
            files,
            target,
            new_name: String::new(),
            filter: String::new(),
        });
    }

    /// The confirmed add: rows in `album_files` only, the files on disk are untouched. A typed
    /// name makes a new root album and fills it in the same press, so "collect into a new album"
    /// is one step.
    fn album_pick_commit(&mut self) {
        let lang = self.settings.lang;
        let Some(pick) = self.album_pick.take() else {
            return;
        };
        let res: Result<String> = (|| {
            let conn = db::open(&self.db_path)?;
            let target = if pick.new_name.trim().is_empty() {
                pick.target
            } else {
                db::create_album(&conn, 0, &pick.new_name, "")?
            };
            if target == 0 {
                anyhow::bail!(t(lang, "pick an album or type a name for a new one"));
            }
            let (added, already) = db::add_to_album(&conn, target, &pick.files)?;
            let path = db::album_path(&conn, target)?;
            Ok(i18n::fill(
                lang,
                "{} added to “{}”, {} were there already",
                &[added.to_string(), path, already.to_string()],
            ))
        })();
        match res {
            Ok(msg) => self.status = msg,
            Err(e) => {
                self.status = i18n::fill(lang, "the album is not changed: {}", &[e.to_string()])
            }
        }
        self.file_albums_for = None;
        self.refresh_albums();
    }

    /// The dialog itself: the tree of albums, a filter, and the field for a new album. A press on
    /// the primary button adds the photos to the chosen album (or to the new one).
    fn album_pick_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let Some(pick) = self.album_pick.as_ref() else {
            return;
        };
        let mut target = pick.target;
        let mut new_name = pick.new_name.clone();
        let mut filter = pick.filter.clone();
        let mut confirm = false;
        let mut cancel = false;
        let albums = self.albums.clone();
        let things = i18n::count(lang, pick.files.len(), "shot");
        let modal = egui::Modal::new(egui::Id::unique("photocat-album-pick"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 460.0));
            ui.label(egui::RichText::new(t(lang, "Add to an album")).size(14.0).strong());
            ui.label(num(ui, things.clone(), 11.0).color(dim(ui)));
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "The photos go to the end of the album. The files on disk stay untouched.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(6.0);
            if albums.is_empty() {
                ui.label(t(
                    lang,
                    "There are no albums yet: type a name and the album is made with these photos.",
                ));
            } else {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut filter)
                        .hint_text(t(lang, "Filter the albums"))
                        .desired_width(ui.available_width().min(300.0)),
                );
                field.on_hover_text(t(lang, "a part of the album name"));
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_salt("album-pick-list")
                    .max_height(220.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let needle = filter.trim().to_lowercase();
                        for node in &albums {
                            let path = album_label(&albums, node.id);
                            if !needle.is_empty() && !path.to_lowercase().contains(&needle) {
                                continue;
                            }
                            let picked = target == node.id;
                            let text = i18n::fill(
                                lang,
                                "{} · {}",
                                &[path, i18n::count(lang, node.files as usize, "file")],
                            );
                            let row = ui.selectable_label(picked, text);
                            if row.clicked() {
                                target = node.id;
                            }
                        }
                    });
            }
            ui.add_space(6.0);
            ui.label(t(lang, "or a new album:"));
            ui.add(
                egui::TextEdit::singleline(&mut new_name)
                    .hint_text(t(lang, "For printing, Summer 2024"))
                    .desired_width(ui.available_width().min(360.0)),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = i18n::fill(lang, "Add {}", std::slice::from_ref(&things));
                if ui
                    .add(WordButton::primary(Icon::Add, label))
                    .on_hover_text(t(
                        lang,
                        "add the photos to the chosen album or to a new one; a repeat does not duplicate rows",
                    ))
                    .clicked()
                {
                    confirm = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            cancel = true;
        }
        if cancel {
            self.album_pick = None;
            return;
        }
        if let Some(pick) = self.album_pick.as_mut() {
            pick.target = target;
            pick.new_name = new_name;
            pick.filter = filter;
        }
        if confirm {
            self.album_pick_commit();
        }
    }

    /// Open the calendar on the month of the freshest file.
    fn init_calendar(&mut self) {
        if self.cal_year != 0 {
            return;
        }
        let date = self
            .items
            .iter()
            .filter_map(|r| r.taken_at.as_deref())
            .max();
        if let Some(date) = date {
            let y = date.get(0..4).and_then(|v| v.parse().ok()).unwrap_or(2024);
            let m = date.get(5..7).and_then(|v| v.parse().ok()).unwrap_or(1);
            self.cal_year = y;
            self.cal_month = m;
            if let Some(d) = parse_date(date) {
                self.cal_week = monday_of(d);
            }
        } else {
            self.cal_year = 2024;
            self.cal_month = 1;
            self.cal_week = monday_of(chrono::Local::now().date_naive());
        }
    }

    pub(crate) fn save_settings(&mut self) {
        let lang = self.settings.lang;
        let res = db::open(&self.db_path).and_then(|c| db::save_settings(&c, &self.settings));
        match res {
            Ok(()) => self.status = t(lang, "settings saved").into(),
            Err(e) => self.status = format!("{}: {e}", t(lang, "settings not saved")),
        }
    }

    /// The "Settings" dialog: rarely needed, but always one click away from the top bar.
    fn settings_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if !self.settings_open {
            return;
        }
        let mut close = false;
        let mut tab = self.settings_tab;
        // What every section holds right now — the mono value at the right edge of its row.
        let mut section_notes: std::collections::BTreeMap<SettingsTab, String> =
            std::collections::BTreeMap::new();
        section_notes.insert(
            SettingsTab::Interface,
            self.settings.lang.code().to_uppercase(),
        );
        let entry = embed::active_entry(&self.settings);
        section_notes.insert(
            SettingsTab::Model,
            format!("{} {}", entry.dim, t(lang, "dims")),
        );
        section_notes.insert(SettingsTab::Index, self.items.len().to_string());
        section_notes.insert(
            SettingsTab::Tags,
            self.tag_defs.iter().filter(|d| d.enabled).count().to_string(),
        );
        section_notes.insert(
            SettingsTab::Tools,
            format!(
                "{}/{}",
                self.tool_states.iter().filter(|s| !s.is_empty()).count(),
                tools::ALL.len()
            ),
        );
        let modal = egui::Modal::new(egui::Id::unique("photocat-settings"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(dialog_width(ctx, 760.0), dialog_height(ctx, 620.0)),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(
                        dialog_width(ctx, 760.0),
                        dialog_height(ctx, 620.0),
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new(t(lang, "Settings")).size(14.0));
                    });
                    ui.add_space(8.0);
                    egui::Panel::bottom("settings-footer").show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(t(
                                    lang,
                                    "Changes are saved immediately; originals are never modified.",
                                ))
                                .size(11.0)
                                .color(dim(ui)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(12.0);
                                    if word_button(ui, Icon::Close, t(lang, "Close")).clicked()
                                    {
                                        close = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                    });
                    egui::Panel::left("settings-nav")
                        .exact_size(200.0)
                        .resizable(false)
                        .show(ui, |ui| {
                            ui.add_space(8.0);
                            caps_label(ui, t(lang, "Settings sections"));
                            ui.add_space(4.0);
                            for section in SettingsTab::ALL {
                                if settings_nav_item(
                                    ui,
                                    tab == section,
                                    section.icon(),
                                    section.label(lang),
                                    section_notes.get(&section).map(String::as_str),
                                ) {
                                    tab = section;
                                }
                            }
                        });
                    // The scroll offset belongs to the section (M26.13): one shared id salt let a
                    // long pane scroll the next one, so a switch dropped the owner into the middle
                    // of a section he had not touched.
                    egui::ScrollArea::vertical()
                        .id_salt(("settings-scroll", tab as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.vertical(|ui| {
                                    ui.set_max_width(ui.available_width().min(520.0));
                                    self.settings_section(ui, tab);
                                });
                            });
                        });
                },
            );
        });
        if self.settings_tab != tab {
            self.settings_tab = tab;
            // The facts of the database file are read once per visit to "Storage" (M26.8).
            self.db_space = None;
        }
        if close
            || resp.backdrop_response.clicked()
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.settings_open = false;
            self.db_space = None;
        }
    }

    /// The list of folders: switch a folder off without losing its rows, add a new one, remove from
    /// the index (not from disk), index them all.
    fn roots_modal(&mut self, ctx: &egui::Context) {
        if !self.roots_open {
            return;
        }
        let lang = self.settings.lang;
        let mut close = false;
        let mut add = false;
        let mut index_all = false;
        let mut index_one: Option<String> = None;
        let mut refresh = false;
        let mut remove: Option<String> = None;
        // A ticked box means the folder is shown (M26.1): clearing it hides the folder from every
        // view — never removes a row and never touches a file on disk.
        let mut toggle: Option<(String, bool)> = None;
        // The three passes of a catalog (M26.9): off stops the expensive analysis, never deletes
        // what a previous pass produced.
        let mut pass_toggle: Option<(String, db::Pass, bool)> = None;
        let mut forget_now: Option<String> = None;
        let mut forget_cancel = false;
        let roots = self.roots.clone();
        let off: Vec<bool> = roots
            .iter()
            .map(|root| self.settings.root_off(root))
            .collect();
        // How many indexed files lie in each root: the folder list says where the archive is.
        let counts: Vec<usize> = roots
            .iter()
            .map(|root| self.root_counts.get(root).copied().unwrap_or(0))
            .collect();
        let modal = egui::Modal::new(egui::Id::unique("photocat-roots"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            // A fixed width, never the available one: a content-sized dialog that asks for
            // "available − 90" grows by its own padding on every frame, which the mouse's
            // movement makes visible as an endless widening.
            ui.set_width(560.0);
            ui.label(egui::RichText::new(t(lang, "Archive folders")).size(14.0));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "You can index several folders. The box switches a folder off: its files leave every view while the rows, the previews and the files on disk stay. “Add a folder…” offers indexing straight away; “Remove from the index” deletes DB rows only — the files on disk are untouched.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            if roots.is_empty() {
                ui.label(t(lang, "No folders yet — add one with the button below."));
            }
            egui::ScrollArea::vertical()
                .id_salt("roots-list")
                .max_height(260.0)
                .show(ui, |ui| {
                    for (i, root) in roots.iter().enumerate() {
                        let shown = !off.get(i).copied().unwrap_or(false);
                        ui.horizontal(|ui| {
                            let mut on = shown;
                            if ui
                                .checkbox(&mut on, "")
                                .on_hover_text(t(
                                    lang,
                                    "off: its files are hidden from every view; the rows, the previews and the files on disk stay",
                                ))
                                .changed()
                            {
                                toggle = Some((root.clone(), on));
                            }
                            // The catalog the menu sent here is marked: the owner sees which row
                            // the gear of the catalog pill meant (M26.7).
                            let focused = self.roots_focus.as_deref() == Some(root.as_str());
                            let mut name = egui::RichText::new(root);
                            if focused {
                                name = name.color(accent(ui)).strong();
                            } else if !shown {
                                name = name.color(dim(ui));
                            }
                            let label = ui.label(name);
                            if focused {
                                label.on_hover_text(t(
                                    lang,
                                    "this catalog was opened from the catalog menu",
                                ));
                            }
                            if !shown {
                                ui.label(
                                    egui::RichText::new(t(lang, "off"))
                                        .size(11.0)
                                        .color(dim(ui)),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(WordButton::small(
                                            Icon::Remove,
                                            t(lang, "Remove from the index"),
                                        ))
                                        .on_hover_text(t(lang, "files on disk are not deleted"))
                                        .clicked()
                                    {
                                        remove = Some(root.clone());
                                    }
                                    if icon_button(
                                        ui,
                                        Icon::Sync,
                                        20.0,
                                        t(
                                            lang,
                                            "index this catalog: reads only the new and changed files and writes to the cache",
                                        ),
                                    )
                                    .clicked()
                                    {
                                        index_one = Some(root.clone());
                                    }
                                    let n = counts.get(i).copied().unwrap_or(0);
                                    ui.label(
                                        num(ui, i18n::count(lang, n, "file"), 11.0)
                                            .color(dim(ui)),
                                    );
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(22.0);
                            for pass in db::Pass::ALL {
                                let mut on = self.settings.root_pass(root, pass);
                                let (label, hint) = match pass {
                                    db::Pass::Faces => (
                                        t(lang, "Faces"),
                                        t(
                                            lang,
                                            "run the face pass over this catalog: find people, group them and keep the face vectors. Off: no new groups and no new faces here; the faces found before stay",
                                        ),
                                    ),
                                    db::Pass::Tags => (
                                        t(lang, "Tags"),
                                        t(
                                            lang,
                                            "compute CLIP tags over this catalog: the tag cloud and the semantic search. Off: no new tags and no search hits from this folder; the tags computed before stay",
                                        ),
                                    ),
                                    db::Pass::Text => (
                                        t(lang, "Text on photos"),
                                        t(
                                            lang,
                                            "recognize text on the photos of this catalog: documents and screenshots. Off: no new text and no “By text” hits here; the text recognized before stays",
                                        ),
                                    ),
                                };
                                if ui
                                    .checkbox(&mut on, label)
                                    .on_hover_text(hint)
                                    .changed()
                                {
                                    pass_toggle = Some((root.clone(), pass, on));
                                }
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(WordButton::small(
                                            Icon::Delete,
                                            t(lang, "Forget…"),
                                        ))
                                        .on_hover_text(t(
                                            lang,
                                            "forget the faces, tags and text of this catalog…",
                                        ))
                                        .clicked()
                                    {
                                        self.forget_root = Some(root.clone());
                                    }
                                },
                            );
                        });
                        if self.forget_root.as_deref() == Some(root.as_str()) {
                            ui.horizontal(|ui| {
                                ui.add_space(22.0);
                                ui.label(
                                    egui::RichText::new(t(
                                        lang,
                                        "Forget the faces, tags and text of this catalog?",
                                    ))
                                    .size(11.0)
                                    .color(theme(ui).danger),
                                );
                                if ui
                                    .add(WordButton::danger(
                                        Icon::Delete,
                                        t(lang, "Forget the faces, tags and text"),
                                    ))
                                    .on_hover_text(t(
                                        lang,
                                        "DB rows only: faces, CLIP tags, vectors and recognized text of these files. The photos, the previews, your own tags and every file on disk stay",
                                    ))
                                    .clicked()
                                {
                                    forget_now = Some(root.clone());
                                }
                                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                                    forget_cancel = true;
                                }
                            });
                        }
                    }
                });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "The three boxes switch the expensive analysis for a catalog: faces, CLIP tags and text. Indexing, previews, duplicates and the calendar are not part of the switch. Off is not a deletion — what was computed before stays, and the pass comes back with the box.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if word_button(ui, Icon::CreateNewFolder, t(lang, "Add a folder…")).clicked() {
                    add = true;
                }
                let b = WordButton::primary(Icon::Sync, t(lang, "Index all"));
                if ui
                    .add_enabled(!roots.is_empty(), b)
                    .clicked()
                {
                    index_all = true;
                }
                // Re-read the DB without walking a folder (M25.7): the folder list owns the
                // archive, so the button lives here now that the left panel has the catalog menu.
                if word_button(ui, Icon::Refresh, t(lang, "Refresh"))
                    .on_hover_text(t(lang, REFRESH_HINT))
                    .clicked()
                {
                    refresh = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                    close = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            close = true;
        }
        if close {
            self.roots_open = false;
            self.roots_focus = None;
            self.forget_root = None;
        }
        if forget_cancel {
            self.forget_root = None;
        }
        if let Some((root, pass, on)) = pass_toggle {
            self.settings.set_root_pass(&root, pass, on);
            self.save_settings();
            self.reload();
            let lang = self.settings.lang;
            self.status = if on {
                i18n::fill(
                    lang,
                    "{}: the pass is on again — the next run fills what is missing",
                    &[root],
                )
            } else {
                i18n::fill(
                    lang,
                    "{}: the pass is off — nothing computed before is deleted",
                    &[root],
                )
            };
        }
        if let Some(root) = forget_now {
            self.forget_root = None;
            let lang = self.settings.lang;
            match db::open(&self.db_path)
                .and_then(|conn| db::forget_catalog_derived(&conn, &root))
            {
                Ok(f) if f.is_empty() => {
                    self.reload();
                    self.status = i18n::fill(
                        lang,
                        "{}: nothing to forget — this catalog has no faces, tags or text",
                        &[root],
                    );
                }
                Ok(f) => {
                    self.reload();
                    self.status = i18n::fill(
                        lang,
                        "{}: analysis forgotten — {} faces, {} tags, {} vectors, {} texts; the files and your own tags stay",
                        &[
                            root,
                            f.faces.to_string(),
                            f.tags.to_string(),
                            f.vectors.to_string(),
                            f.ocr.to_string(),
                        ],
                    );
                }
                Err(e) => {
                    self.status = format!(
                        "{}: {e:#}",
                        t(lang, "the analysis was not forgotten")
                    )
                }
            }
        }
        if refresh {
            self.reload();
        }
        if let Some(root) = index_one {
            self.roots_open = false;
            self.roots_focus = None;
            self.index_roots(vec![root]);
        }
        if add {
            self.roots_open = false;
            self.roots_focus = None;
            self.picker_open = true;
            self.refresh_picker();
        }
        if index_all {
            self.roots_open = false;
            self.roots_focus = None;
            self.start_index();
        }
        if let Some((root, on)) = toggle {
            self.settings.set_root_off(&root, !on);
            self.save_settings();
            // Switching off the catalog in scope clears the scope: an empty window behind a switch
            // that is about showing, not deleting, would read as a bug (M26.7).
            if !on && self.catalog_scope.as_deref() == Some(root.as_str()) {
                self.catalog_scope = None;
            }
            self.reload();
            let lang = self.settings.lang;
            self.status = if on {
                i18n::fill(
                    lang,
                    "{} is switched on again: the rows are back, nothing was read from disk",
                    &[root],
                )
            } else {
                i18n::fill(
                    lang,
                    "{} is switched off: its files are hidden from every view, the rows stay",
                    &[root],
                )
            };
        }
        if let Some(root) = remove {
            match db::remove_root(&self.db_path, &root) {
                Ok(n) => {
                    self.roots.retain(|r| r != &root);
                    self.settings.roots = self.roots.clone();
                    self.settings.set_root_off(&root, false);
                    self.save_settings();
                    self.reload();
                    self.status = format!(
                        "{}: {} {n}; {}",
                        t(lang, "folder removed from the index"),
                        t(lang, "rows deleted"),
                        t(lang, "the files on disk are intact")
                    );
                }
                Err(e) => {
                    self.status =
                        format!("{}: {e}", t(lang, "the folder was not removed from the index"))
                }
            }
        }
    }

    pub(crate) fn refresh_picker(&mut self) {
        self.picker_entries.clear();
        self.picker_error.clear();
        self.picker_path_input = self.picker_current.display().to_string();
        match std::fs::read_dir(&self.picker_current) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let p = e.path();
                    if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        self.picker_entries.push(p);
                    }
                }
                self.picker_entries.sort();
            }
            Err(e) => {
                self.picker_error = format!(
                    "{} {}: {e}",
                    t(self.settings.lang, "cannot read"),
                    self.picker_current.display()
                )
            }
        }
    }

    /// The drive roots of a Windows machine (`C:\`, `D:\`, …); empty on every other system.
    /// `GetLogicalDrives` is one bit per letter — no crate and no shell.
    #[cfg(windows)]
    fn drive_roots() -> Vec<PathBuf> {
        unsafe extern "system" {
            fn GetLogicalDrives() -> u32;
        }
        let mask = unsafe { GetLogicalDrives() };
        (0..26u32)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char)))
            .collect()
    }

    #[cfg(not(windows))]
    fn drive_roots() -> Vec<PathBuf> {
        Vec::new()
    }

    /// The built-in folder picker: no dependency on the system dialog. The path field and the drive
    /// list make every folder reachable — the parent of a Windows drive root is `None`.
    fn picker_modal(&mut self, ctx: &egui::Context) {
        if !self.picker_open {
            return;
        }
        let lang = self.settings.lang;
        let mut close = false;
        let mut nav: Option<PathBuf> = None;
        let mut add = false;
        let mut add_and_index = false;
        let mut path = self.picker_path_input.clone();
        let mut go = false;
        let current = self.picker_current.clone();
        let entries = self.picker_entries.clone();
        let drives = Self::drive_roots();
        let error = self.picker_error.clone();
        let modal = egui::Modal::new(egui::Id::unique("photocat-picker"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 520.0));
            ui.label(egui::RichText::new(t(lang, "Add a folder")).size(14.0));
            ui.label(
                egui::RichText::new(current.display().to_string())
                    .size(11.0)
                    .color(dim(ui)),
            );
            if !error.is_empty() {
                ui.label(egui::RichText::new(error).size(12.0).color(dim(ui)));
            }
            // The path: type or paste it and press Enter (or "Go"). On Windows this is also the way
            // back from a drive root, whose parent does not exist.
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut path)
                        .hint_text(t(lang, "path to a folder"))
                        .desired_width(440.0),
                );
                go = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if word_button(ui, Icon::Next, t(lang, "Go")).clicked() {
                    go = true;
                }
            });
            if drives.len() > 1 || (drives.len() == 1 && drives[0] != current) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for d in &drives {
                        let label = d.display().to_string();
                        if ui
                            .add(WordButton::new(Icon::Inventory, label.clone()).compact())
                            .clicked()
                        {
                            nav = Some(d.clone());
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(parent) = current.parent()
                    && word_button(ui, Icon::ArrowUp, t(lang, "Up")).clicked()
                {
                    nav = Some(parent.to_path_buf());
                }
                let b = WordButton::primary(Icon::Add, t(lang, "Add and index"));
                if ui
                    .add(b)
                    .clicked()
                {
                    add = true;
                    add_and_index = true;
                }
                if word_button(ui, Icon::Add, t(lang, "Add without indexing")).clicked() {
                    add = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    close = true;
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("picker-list")
                .max_height(320.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if entries.is_empty() {
                        ui.label(t(lang, "No subfolders."));
                    }
                    for p in &entries {
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                        if word_button(ui, Icon::Folder, format!("{name}/")).clicked() {
                            nav = Some(p.clone());
                        }
                    }
                });
        });
        if resp.backdrop_response.clicked() {
            close = true;
        }
        if close {
            self.picker_open = false;
        }
        if go {
            let typed = PathBuf::from(path.trim());
            if typed.is_dir() {
                nav = Some(typed);
            } else {
                self.picker_error = format!(
                    "{}: {}",
                    t(lang, "not a folder"),
                    typed.display()
                );
            }
        }
        if let Some(p) = nav {
            self.picker_current = p;
            self.refresh_picker();
        }
        if add {
            let path = self.picker_current.to_string_lossy().to_string();
            if !self.roots.iter().any(|r| r == &path) {
                self.roots.push(path.clone());
                self.settings.roots = self.roots.clone();
                self.refresh_root_counts();
                self.save_settings();
                self.status = format!("{}: {path}", t(lang, "folder added"));
            }
            self.picker_open = false;
            if add_and_index {
                // Only the catalog that was just connected: the others are not walked again
                // (M26.7; the skip rule would make that pass cheap, but it is still a pass).
                self.index_roots(vec![path]);
            }
        }
    }

    /// The confirmation of cleaning the cache or the index: the archive and the models are untouched.
    fn storage_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.storage_confirm else {
            return;
        };
        let lang = self.settings.lang;
        let (title, text, button) = match action {
            StorageAction::Thumbs => (
                t(lang, "Clear the previews?"),
                t(
                    lang,
                    "Only the files in <cache>/photocat/thumbs are deleted. The grid shows “no preview” until the folder is indexed again. The originals are unchanged.",
                ),
                t(lang, "Clear the previews"),
            ),
            StorageAction::Faces => (
                t(lang, "Clear the face crops?"),
                t(
                    lang,
                    "The crops and the face rows in the DB are deleted; the groups disappear. “Find faces” creates them again. The photos and originals are unchanged.",
                ),
                t(lang, "Clear the faces"),
            ),
            StorageAction::Index => (
                t(lang, "Reset the index?"),
                t(
                    lang,
                    "The DB rows are deleted: files, tags, text, vectors and faces. The settings, the models and every file on disk stay. Indexing is needed again afterwards.",
                ),
                t(lang, "Reset the index"),
            ),
            StorageAction::Compact => (
                t(lang, "Compact the database?"),
                t(
                    lang,
                    "The file is rebuilt in place: the free pages that deleted rows left go back to the filesystem. The archive, the previews, the faces and the models are untouched. The app does not read the database while it runs, the pass cannot be stopped once started, and it needs free disk space of about the file's size. It takes seconds for tens of megabytes.",
                ),
                t(lang, "Compact the database"),
            ),
        };
        let mut confirmed = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("photocat-storage"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 460.0));
            ui.label(egui::RichText::new(title).size(14.0));
            ui.add_space(4.0);
            ui.label(text);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let icon = match action {
                    StorageAction::Index => Icon::Delete,
                    StorageAction::Thumbs | StorageAction::Faces => Icon::Cleaning,
                    StorageAction::Compact => Icon::Inventory,
                };
                let b = WordButton::primary(icon, button);
                if ui.add(b).clicked() {
                    confirmed = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            cancel = true;
        }
        if cancel {
            self.storage_confirm = None;
        }
        if confirmed {
            self.storage_confirm = None;
            if action == StorageAction::Compact {
                // A rebuild of the file is a background pass (M26.8): the window stays live and
                // the top strip shows its row.
                self.start_compaction();
                return;
            }
            let res = match action {
                StorageAction::Thumbs => storage::clear_thumbs(&self.db_path),
                StorageAction::Faces => storage::clear_faces(&self.db_path),
                StorageAction::Index => {
                    storage::reset_index(&self.db_path).map(|()| storage::Cleared::default())
                }
                StorageAction::Compact => unreachable!(),
            };
            match res {
                Ok(c) => {
                    self.storage_usage = None;
                    // The rows that left the database left free pages behind: the facts of the
                    // compaction are read again the next time "Storage" is drawn (M26.8).
                    self.db_space = None;
                    self.selected = None;
                    self.groups.clear();
                    self.reload();
                    self.status = match action {
                        StorageAction::Index => {
                            t(lang, "index reset; index a folder now").into()
                        }
                        _ => format!("{}: {c}", t(lang, "cache cleared")),
                    };
                }
                Err(e) => {
                    self.status = format!("{}: {e:#}", t(lang, "cleaning failed"))
                }
            }
        }
    }

    /// Rebuild the database file in a background thread (M26.8). The pass cannot be stopped, so
    /// its progress row has no "Stop"; the window reads nothing from the database until it ends.
    fn start_compaction(&mut self) {
        if self.compact_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        progress.set_msg(t(lang, "rebuilding the database file…"));
        self.compact_progress = Some(progress);
        let (tx, rx) = mpsc::channel();
        self.compact_rx = Some(rx);
        self.storage_usage = None;
        self.status = t(lang, "the database is being compacted…").into();
        std::thread::spawn(move || {
            let _ = tx.send(db::vacuum(&db_path));
        });
    }

    /// The album dialog (M19): the name, the parent choice or the delete confirmation.
    /// Not a single button here opens or changes files on disk.
    fn album_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let Some(dialog) = self.album_dialog else {
            return;
        };
        let mut name = self.album_name_input.clone();
        let mut parent = self.album_move_parent;
        let mut confirm = false;
        let mut cancel = false;
        let selected = self.album_selected;
        // Own descendants are unavailable in the parent list: a cycle is forbidden both in the DB and here.
        let banned: HashSet<i64> = selected
            .map(|id| self.album_subtree(id).iter().map(|n| n.id).collect())
            .unwrap_or_default();
        let parents: Vec<(i64, String)> = std::iter::once((0i64, t(lang, "Root").to_string()))
            .chain(
                self.albums
                    .iter()
                    .filter(|n| !banned.contains(&n.id))
                    .map(|n| (n.id, album_label(&self.albums, n.id))),
            )
            .collect();
        let delete_text = self.album_delete_text.clone();
        let delete_facts = self.album_delete_facts.clone();
        let modal = egui::Modal::new(egui::Id::unique("photocat-album"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 480.0));
            ui.label(egui::RichText::new(dialog.title(lang)).size(14.0));
            ui.add_space(6.0);
            match dialog {
                AlbumDialog::Delete => {
                    ui.label(&delete_text);
                    ui.label(num(ui, &delete_facts, 11.0).color(dim(ui)));
                    ui.label(
                        egui::RichText::new(t(
                            lang,
                            "The album rows are removed; the files stay on disk.",
                        ))
                        .size(12.0),
                    );
                }
                AlbumDialog::Move => {
                    ui.label(
                        t(lang, "A new parent. Own sub-albums are unavailable in the list — otherwise there would be a cycle."),
                    );
                    let current = parents
                        .iter()
                        .find(|(id, _)| *id == parent)
                        .map(|(_, label)| label.as_str())
                        .unwrap_or(t(lang, "Root"));
                    egui::ComboBox::from_id_salt("album-parent")
                        .selected_text(current)
                        .width(360.0)
                        .show_ui(ui, |ui| {
                            for (id, label) in &parents {
                                ui.selectable_value(&mut parent, *id, label);
                            }
                        });
                }
                _ => {
                    ui.label(t(lang, "The album name: up to 80 characters, unique among siblings regardless of case."));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .hint_text(t(lang, "Dacha 2024, May, For printing"))
                            .desired_width(ui.available_width().min(360.0)),
                    );
                    field.request_focus();
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = match dialog {
                    AlbumDialog::New | AlbumDialog::Sub => t(lang, "Create"),
                    AlbumDialog::Rename => t(lang, "Save"),
                    AlbumDialog::Move => t(lang, "Move"),
                    AlbumDialog::Delete => t(lang, "Delete the album"),
                };
                let icon = match dialog {
                    AlbumDialog::New | AlbumDialog::Sub => Icon::CreateNewFolder,
                    AlbumDialog::Rename => Icon::Edit,
                    AlbumDialog::Move => Icon::MoveTo,
                    AlbumDialog::Delete => Icon::Delete,
                };
                let b = WordButton::primary(icon, label);
                if ui.add(b).clicked() {
                    confirm = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            cancel = true;
        }
        self.album_name_input = name;
        self.album_move_parent = parent;
        if cancel {
            self.album_dialog = None;
        }
        if confirm {
            self.album_commit_dialog(dialog);
        }
    }

    /// The album export dialog (M20): the folder, the template, the plan tree and the report.
    /// Closing the window does not cancel a pass already started — "Stop" is in the top bar.
    fn export_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if !self.export_open {
            return;
        }
        let mut out = self.export_out.clone();
        let mut name = self.export_name.clone();
        let mut show_plan = false;
        let mut start = false;
        let mut close = false;
        let mut copy = false;
        let title = self
            .export_album
            .map(|id| album_label(&self.albums, id))
            .unwrap_or_else(|| t(lang, "no album picked").into());
        let plan = self.export_plan.clone();
        let report_text = self
            .export_report
            .as_ref()
            .map(|r| r.to_string())
            .unwrap_or_default();
        let errors: Vec<String> = self
            .export_report
            .as_ref()
            .map(|r| r.errors.clone())
            .unwrap_or_default();
        let running = self.export_rx.is_some();
        let progress_text = self.export_progress.as_ref().map(|p| {
            let (d, total) = (p.done(), p.total());
            if total > 0 {
                i18n::fill(lang, "export: {}/{}", &[d.to_string(), total.to_string()])
            } else {
                t(lang, "exporting…").to_string()
            }
        });
        let error = self.export_error.clone();
        let files = plan.as_ref().map(|p| p.files()).unwrap_or(0);
        let modal = egui::Modal::new(egui::Id::unique("photocat-export"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 640.0));
            ui.label(egui::RichText::new(t(lang, "Export the album to disk")).size(14.0));
            ui.label(i18n::fill(lang, "Album “{}”", std::slice::from_ref(&title)));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "File copies: the structure and the order repeat the album. The originals and the archive folder do not change; nothing in the target is overwritten or deleted.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(6.0);
            egui::Grid::new("export-fields")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(t(lang, "Folder:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut out)
                            .hint_text(t(lang, "/mnt/disk/export — the folder exists already"))
                            .desired_width((ui.available_width() - 110.0).clamp(120.0, 440.0)),
                    );
                    ui.end_row();
                    ui.label(t(lang, "File name:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .hint_text(organize::EXPORT_TEMPLATE)
                            .desired_width((ui.available_width() - 110.0).clamp(120.0, 440.0)),
                    );
                    ui.end_row();
                });
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "Placeholders: {n} {date} {time} {camera} {tag} {orig} {ext} {hash8}. {n} is the position in the album; sub-album folders carry no numbers.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if word_button(ui, Icon::Preview, t(lang, "Show the plan")).clicked() {
                    show_plan = true;
                }
                if ui
                    .add_enabled(
                        !running,
                        WordButton::primary(
                            Icon::Download,
                            i18n::fill(lang, "Export {} files", &[files.to_string()]),
                        ),
                    )
                    .on_hover_text(t(lang, "copies, not links; a repeated pass duplicates nothing"))
                    .clicked()
                {
                    start = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                    close = true;
                }
            });
            if let Some(text) = &progress_text {
                ui.label(num(ui, text, 11.0).color(dim(ui)));
            }
            if !error.is_empty() {
                ui.label(
                    egui::RichText::new(&error)
                        .size(11.0)
                        .color(ui.visuals().error_fg_color),
                );
            }
            if let Some(plan) = &plan {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(plan.summary(self.settings.lang))
                        .size(11.0)
                        .color(dim(ui)),
                );
                egui::ScrollArea::both()
                    .id_salt("export-plan")
                    .max_height(240.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(plan.outline(160))
                                .monospace()
                                .size(11.0),
                        );
                    });
            }
            if !report_text.is_empty() {
                ui.add_space(6.0);
                hairline(ui);
                ui.add_space(6.0);
                // A report is read line by line and copied as is: the numeric family, 11 px (M22.10).
                egui::ScrollArea::both()
                    .id_salt("export-report")
                    .max_height(160.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.label(num(ui, &report_text, 11.0));
                    });
                for line in errors.iter().take(5) {
                    ui.label(num(ui, line, 11.0).color(dim(ui)));
                }
                if word_button(ui, Icon::ContentCopy, t(lang, "Copy the report")).clicked() {
                    copy = true;
                }
            }
        });
        if resp.backdrop_response.clicked() {
            close = true;
        }
        self.export_out = out;
        self.export_name = name;
        if show_plan {
            self.export_show_plan();
        }
        if start {
            self.export_start();
        }
        if copy {
            ctx.copy_text(report_text.clone());
            self.status = t(lang, "the export report is copied to the clipboard").into();
        }
        if close {
            self.export_open = false;
        }
    }

    /// The confirmation of emptying the trash: the only action that removes a file from disk.
    fn trash_modal(&mut self, ctx: &egui::Context) {
        if !self.trash_confirm {
            return;
        }
        let mut confirmed = false;
        let mut cancel = false;
        let n = self.trash_items.len();
        let bytes: i64 = self.trash_items.iter().map(|r| r.size).sum();
        let lang = self.settings.lang;
        let facts = format!("{} · {}", i18n::count(lang, n, "file"), db::human_in(lang, bytes));
        let modal = egui::Modal::new(egui::Id::unique("photocat-trash"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 460.0));
            ui.label(egui::RichText::new(t(lang, "Empty the trash?")).size(14.0));
            ui.add_space(4.0);
            ui.label(num(ui, &facts, 11.0).color(dim(ui)));
            ui.label(t(lang, "Will be moved to the OS trash."));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "Nothing is deleted for good inside the app: the files stay in the OS trash until you empty it yourself. The originals will disappear from their folders in the archive — the app cannot undo that.",
                ))
                .size(12.0),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                // The one path that touches the disk wears the danger border, not the accent (M22.9).
                let b = WordButton::danger(Icon::Delete, t(lang, "Move to the OS trash"));
                if ui
                    .add(b)
                    .clicked()
                {
                    confirmed = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            cancel = true;
        }
        if cancel {
            self.trash_confirm = false;
        }
        if confirmed {
            self.trash_confirm = false;
            self.start_trash();
        }
    }

    /// M26.2: the dialog behind the warning mark of the status bar. One row per program that does
    /// not start — what is lost without it — and the commands that install it on the running
    /// system. The app installs and downloads nothing and opens no browser (AGENTS.md §1): the
    /// commands are copied to the clipboard, the download pages are only named.
    fn limited_modal(&mut self, ctx: &egui::Context) {
        if !self.limited_open {
            return;
        }
        // The programs came back while the dialog was open: the mark is gone, the dialog follows.
        if self.tools_missing.is_empty() {
            self.limited_open = false;
            return;
        }
        let lang = self.settings.lang;
        let missing = self.tools_missing.clone();
        let states = self.tool_states.clone();
        let commands = tools::installer().commands();
        let mut close = false;
        let mut copy = false;
        let modal = egui::Modal::new(egui::Id::unique("photocat-limited")).frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 560.0));
            // The widest form, but never past the window (M26.6): the commands and the page
            // addresses wrap inside it.
            ui.set_max_width(dialog_width(ctx, 640.0));
            ui.horizontal(|ui| {
                icon_mark_color(ui, Icon::Warning, 18.0, theme(ui).accent);
                ui.label(
                    egui::RichText::new(t(lang, "Some features are limited"))
                        .size(14.0)
                        .strong(),
                );
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "photocat works without them: only their own work is off, everything else works as before.",
                ))
                .size(12.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            // One row per program: its name, the honest state line of "Settings" (the version or
            // the error, the file found, why it is needed) and what is lost without it.
            for tool in &missing {
                let i = tools::ALL.iter().position(|t| t == tool).unwrap_or_default();
                ui.label(
                    egui::RichText::new(tool.name())
                        .monospace()
                        .size(12.0)
                        .strong(),
                );
                let state = states.get(i).map(String::as_str).unwrap_or("");
                ui.add(egui::Label::new(num(ui, state, 10.0).color(dim(ui))).wrap());
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}: {}",
                            t(lang, "without it"),
                            tool.without(lang)
                        ))
                        .size(11.0),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
            }
            ui.add_space(6.0);
            self.install_hint(ui);
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t(
                        lang,
                        "photocat installs and downloads nothing itself and opens no browser: copy the command and run it in a terminal.",
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t(
                        lang,
                        "After installing, press “Find the programs” in “Settings → External programs” (“Text on photos” for tesseract) — or leave the field empty, and photocat finds the program in PATH.",
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if !commands.is_empty()
                    && ui
                        .add(WordButton::primary(
                            Icon::ContentCopy,
                            t(lang, "Copy the commands"),
                        ))
                        .clicked()
                {
                    copy = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                    close = true;
                }
            });
        });
        if resp.backdrop_response.clicked() || close {
            self.limited_open = false;
        }
        if copy {
            ctx.copy_text(commands.join("\n"));
            self.status = t(lang, "the commands are copied to the clipboard").into();
        }
    }

    /// The install block (M26.2, reused by the report of M26.3): the heading with the system, the
    /// commands on the `field` tone, the language-pack note, and the pages when the system has no
    /// package manager. Nothing is installed and nothing is opened: the words are for the owner's
    /// terminal.
    fn install_hint(&self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let installer = tools::installer();
        let commands = installer.commands();
        ui.label(
            egui::RichText::new(i18n::fill(
                lang,
                "How to install on {}:",
                &[installer.system().to_string()],
            ))
            .size(12.0)
            .strong(),
        );
        if !commands.is_empty() {
            let th = theme(ui);
            egui::Frame::new()
                .fill(th.field)
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    for command in commands {
                        ui.add(egui::Label::new(num(ui, *command, 11.0).color(th.text)).wrap());
                    }
                });
            let note = installer.note(lang);
            if !note.is_empty() {
                ui.label(egui::RichText::new(note).size(11.0).color(dim(ui)));
            }
        }
        let pages = installer.pages();
        if !pages.is_empty() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "The pages the programs come from — named here only, nothing is opened:",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            for page in pages {
                ui.add(egui::Label::new(num(ui, *page, 11.0).color(dim(ui))).wrap());
            }
        }
    }

    fn start_trash(&mut self) {
        if self.trash_rx.is_some() {
            return;
        }
        let items: Vec<(i64, String, i64)> = self
            .trash_items
            .iter()
            .map(|r| (r.id, r.path.clone(), r.size))
            .collect();
        if items.is_empty() {
            return;
        }
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.trash_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.trash_rx = Some(rx);
        let lang = self.settings.lang;
        self.status = i18n::fill(lang, "trash: moving {} files to the OS trash…", &[items.len().to_string()]);
        std::thread::spawn(move || {
            let r = recycle::empty(&db_path, &items, lang, Some(progress));
            let _ = tx.send(r);
        });
    }

    fn settings_section(&mut self, ui: &mut egui::Ui, tab: SettingsTab) {
        let lang = self.settings.lang;
        ui.label(egui::RichText::new(tab.label(lang)).size(14.0));
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(8.0);
        match tab {
            SettingsTab::Interface => self.settings_interface(ui),
            SettingsTab::Model => self.settings_model(ui),
            SettingsTab::Index => self.settings_index(ui),
            SettingsTab::Tags => self.settings_tags(ui),
            SettingsTab::Storage => self.settings_storage(ui),
            SettingsTab::Text => self.settings_text(ui),
            SettingsTab::Tools => self.settings_tools(ui),
        }
    }

    /// The "Interface" section: the only place where the language is chosen (M21, ADR 0040).
    /// The choice applies at once and is saved in `settings.lang`, without an "Apply" button:
    /// to change one's mind it is enough to pick another language in the same list.
    fn settings_interface(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Interface language"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let mut chosen = self.settings.lang;
        egui::ComboBox::from_id_salt("lang_pick")
            .width(240.0)
            .selected_text(chosen.label())
            .show_ui(ui, |ui| {
                for l in i18n::Lang::ALL {
                    ui.selectable_value(&mut chosen, l, l.label());
                }
            });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "The choice is saved immediately. English is the project's main language, Russian stays second; screens not translated yet fall back to Russian.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if chosen != self.settings.lang {
            self.settings.lang = chosen;
            self.save_settings();
        }
        // The theme (M22): the two palettes of the mock-up and following the OS theme. The choice is visible in the same frame.
        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Interface theme"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let mut mode = self.settings.theme;
        ui.horizontal(|ui| {
            for (value, label) in [
                (db::ThemeMode::Dark, t(lang, "Dark")),
                (db::ThemeMode::Light, t(lang, "Light")),
                (db::ThemeMode::System, t(lang, "Follow the system")),
            ] {
                ui.selectable_value(&mut mode, value, label);
            }
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "Dark is the main one: snapshots are looked at in the evening. Light is the same grid on white, for daytime work. The theme changes neither files nor the database.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if mode != self.settings.theme {
            self.settings.theme = mode;
            self.save_settings();
            self.theme_key = None;
        }
    }

    fn settings_model(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let current = embed::active_entry(&self.settings);
        let current_id = current.id;
        let mut chosen = current_id;
        ui.label(egui::RichText::new(t(lang, "Model")).size(12.0).color(dim(ui)));
        ui.add_space(2.0);
        egui::ComboBox::from_id_salt("model_pick")
            .width(380.0)
            .selected_text(format!(
                "{} — {} {} · {}",
                t(lang, current.title),
                current.dim,
                t(lang, "dims"),
                db::human_in(lang, current.bytes() as i64)
            ))
            .show_ui(ui, |ui| {
                for e in embed::catalog() {
                    ui.selectable_value(
                        &mut chosen,
                        e.id,
                        format!(
                            "{} — {} {} · {} · {} · {}",
                            t(lang, e.title),
                            e.dim,
                            t(lang, "dims"),
                            db::human_in(lang, e.bytes() as i64),
                            e.license,
                            t(lang, e.note)
                        ),
                    );
                }
            });
        if chosen != current_id {
            self.settings.model_id = chosen.to_string();
            self.ml_model = None;
            self.semantic_hits = None;
            self.save_settings();
            self.reload();
        }
        ui.add_space(8.0);

        ui.label(
            egui::RichText::new(t(lang, "Model state"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let state = if embed::model_present(&self.settings) {
            format!(
                "{} · {}",
                t(lang, "Downloaded · verified"),
                db::human_in(
                    lang,
                    embed::model_bytes_in(&self.settings.models_dir, current)
                )
            )
        } else {
            t(lang, "Not downloaded").to_string()
        };
        ui.label(egui::RichText::new(state).size(12.0).color(
            if embed::model_present(&self.settings) {
                accent(ui)
            } else {
                dim(ui)
            },
        ));
        if word_button(ui, Icon::CheckCircle, t(lang, "Check the model")).clicked() {
            match embed::check_model(&self.settings) {
                Ok(()) => {
                    self.status = i18n::fill(lang, "the model {} is verified: the sha256 matches", &[t(lang, embed::active_entry(&self.settings).title).to_string()])
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "the model is not ready")),
            }
        }
        ui.add_space(12.0);

        ui.label(
            egui::RichText::new(t(lang, "Model folder"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        // A wrapped row (M26.13): the field and its button never ask for more than the 520 px
        // column, so the dialog cannot be widened by a path.
        ui.horizontal_wrapped(|ui| {
            let field = (ui.available_width() - 150.0).clamp(120.0, 380.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.models_dir_input)
                    .hint_text(t(lang, "where to download the weights"))
                    .desired_width(field),
            );
            if word_button(ui, Icon::Check, t(lang, "Apply the path")).clicked() {
                let p = self.models_dir_input.trim();
                if p.is_empty() {
                    self.status = t(lang, "the model path is empty").into();
                } else {
                    self.settings.models_dir = PathBuf::from(p);
                    self.save_settings();
                    self.reload();
                }
            }
        });
        ui.label(
            egui::RichText::new(self.settings.models_dir.display().to_string())
                .size(11.0)
                .color(dim(ui)),
        );
        ui.add_space(12.0);

        ui.label(
            egui::RichText::new(t(lang, "Download limit"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::Slider::new(&mut self.settings.max_model_mb, 50..=2000)
                    .suffix(t(lang, " MiB"))
                    .step_by(10.0),
            );
            if r.drag_stopped() || r.lost_focus() {
                self.save_settings();
            }
        });
        ui.label(
            egui::RichText::new(t(
                lang,
                "A model over the limit is not downloaded. If the chosen one is unavailable, the downloader looks for a compatible one within the limit.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        for e in embed::catalog() {
            let present = embed::model_present_in(&self.settings.models_dir, e);
            let fits = e.fits(self.settings.max_model_mb);
            let state = if present {
                t(lang, "in place")
            } else if fits {
                t(lang, "not downloaded")
            } else {
                t(lang, "over the limit")
            };
            ui.label(
                egui::RichText::new(format!(
                    "{} — {} {} · {} · {} · {}",
                    t(lang, e.title),
                    e.dim,
                    t(lang, "dims"),
                    db::human_in(lang, e.bytes() as i64),
                    e.license,
                    state
                ))
                .size(12.0),
            );
        }
        ui.add_space(12.0);

        ui.label(
            egui::RichText::new(t(lang, "Network consent"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        ui.checkbox(
            &mut self.download_consent,
            t(
                lang,
                "I allow the model weights to be downloaded (photos, paths and queries are not sent)",
            ),
        );
        ui.label(
            egui::RichText::new(t(
                lang,
                "The network is used only when “Download the model” is pressed. No user data is sent.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        let busy = self.download_rx.is_some();
        ui.horizontal(|ui| {
            let b = WordButton::primary(Icon::Download, t(lang, "Download the model"));
            if ui
                .add_enabled(self.download_consent && !busy, b)
                .clicked()
            {
                self.start_download();
            }
            if ui
                .add_enabled(
                    self.embed_rx.is_none() && embed::model_present(&self.settings),
                    WordButton::new(Icon::AutoAwesome, t(lang, "Compute tags")),
                )
                .clicked()
            {
                self.start_embed();
            }
        });
        if !self.download_consent {
            ui.label(
                egui::RichText::new(t(lang, "the button is disabled: network consent is required"))
                    .size(11.0)
                    .color(dim(ui)),
            );
        }
        if let Some(p) = &self.download_progress {
            let (done, total) = (p.done(), p.total());
            let frac = if total > 0 {
                done as f32 / total as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(frac)
                    .desired_width(380.0)
                    .text(if total > 0 {
                        format!("{}: {done}/{total}", t(lang, "files:"))
                    } else {
                        p.msg()
                    }),
            );
            ui.label(egui::RichText::new(p.msg()).size(11.0).color(dim(ui)));
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "Tags and vectors belong to the model: after switching models they must be computed again.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }

    fn settings_index(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Indexing threads"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(
            egui::DragValue::new(&mut self.settings.index_jobs)
                .range(1..=64)
                .suffix(format!(" {}", t(lang, "threads"))),
        );
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t(lang, "Duplicate threshold"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(
            egui::Slider::new(&mut self.settings.max_dist, 0..=16)
                .text(t(lang, "bits out of 64")),
        );
        if r.drag_stopped() || r.lost_focus() {
            self.max_dist = self.settings.max_dist;
            self.save_settings();
        }
        ui.label(
            egui::RichText::new(t(
                lang,
                "More bits — more similar photos in a group. Exact copies are found at any threshold.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }

    fn settings_tags(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Tag filter threshold"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        self.tag_filter_slider(ui);
        let hits = self
            .tags
            .values()
            .filter(|scores| {
                scores
                    .iter()
                    .any(|(tag, score)| *score >= self.tag_threshold(tag))
            })
            .count();
        let above = if self.tags.is_empty() {
            t(lang, "tags are not computed yet").to_string()
        } else {
            match lang {
                i18n::Lang::En => format!(
                    "above the threshold: {hits} of {} files with tags; the percentile is \
                     computed per tag",
                    self.tags.len()
                ),
                i18n::Lang::Ru => i18n::fill(
                    lang,
                    "above the threshold: {} of {} files with tags; the percentile is counted per tag",
                    &[self.tags.len().to_string()]
                ),
            }
        };
        ui.label(egui::RichText::new(above).size(11.0).color(dim(ui)));
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t(lang, "Confident tag threshold (cosine)"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(
            egui::Slider::new(&mut self.settings.tag_show, 0.10..=0.50).step_by(0.01),
        );
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        ui.label(
            egui::RichText::new(t(
                lang,
                "This is about the card, OCR and the {tag} in the showcase, not the filter: a tag is highlighted only when it is above the threshold and clearly ahead of the second one.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t(lang, "Margin over the second tag"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(egui::Slider::new(&mut self.settings.tag_margin, 0.0..=0.10));
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "A lower threshold — more tags and more mistakes. “Remove” on a tag in the card hides it for one photo and survives a recompute.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        self.settings_tag_dictionary(ui);
    }

    /// The dictionary editor (M15.4): labels and prompts are stored in the DB per model.
    /// An edit does not recompute the photos: the image vectors do not depend on the prompts.
    fn settings_tag_dictionary(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Tag dictionary"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.label(
            egui::RichText::new(t(
                lang,
                "The label and the prompts live in the DB per model. Editing prompts does not re-read photos: the vectors are already stored, only the weights are recomputed.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if self.tag_defs.is_empty() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "the dictionary is not seeded yet — it appears after the first “Compute tags”",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        let mut edited: Option<db::TagDef> = None;
        let mut removed: Option<String> = None;
        for d in self.tag_defs.iter_mut() {
            ui.add_space(6.0);
            // A wrapped row (M26.13): a tick, the label, the percentile and the removal are 420 px
            // wide together and a 402 px pane must not be widened by them.
            ui.horizontal_wrapped(|ui| {
                if ui
                    .checkbox(&mut d.enabled, "")
                    .on_hover_text(t(
                        lang,
                        "a disabled tag is not computed and not shown in the filter",
                    ))
                    .changed()
                {
                    edited = Some(d.clone());
                }
                if ui
                    .add(egui::TextEdit::singleline(&mut d.label).desired_width(130.0))
                    .on_hover_text(t(
                        lang,
                        "the label in Russian: it is shown in the filter and in the card",
                    ))
                    .changed()
                {
                    edited = Some(d.clone());
                }
                let mut pct = d.min_percentile;
                if ui
                    .add(
                        egui::DragValue::new(&mut pct)
                            .range(0..=100)
                            .speed(1)
                            .suffix("%"),
                    )
                    .on_hover_text(t(lang, "the minimum percentile for showing this tag"))
                    .changed()
                {
                    d.min_percentile = pct;
                    edited = Some(d.clone());
                }
                if word_button(ui, Icon::Delete, t(lang, "Remove from the dictionary")).clicked()
                {
                    removed = Some(d.id.clone());
                }
            });
            let mut text = d.prompts.join("\n");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(1)
                        .desired_width(f32::INFINITY)
                        .hint_text(t(
                            lang,
                            "prompts: one per line; 2–3 general templates",
                        )),
                )
                .changed()
            {
                d.prompts = text
                    .lines()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect();
                edited = Some(d.clone());
            }
        }
        if let Some(d) = edited {
            self.save_tag_def_row(&d);
        }
        if let Some(id) = removed {
            self.delete_tag_def_row(&id);
        }
        ui.add_space(8.0);
        // The two fields wrap and the second one takes what is left (M26.13): 150 + 260 = 410 px
        // as one unwrapped row would widen the pane at a narrow window.
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.tag_new_label)
                    .desired_width(150.0)
                    .hint_text(t(lang, "a new label, e.g. “Wardrobe”")),
            );
            let prompt = (ui.available_width() - 8.0).clamp(120.0, 260.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.tag_new_prompts)
                    .desired_width(prompt)
                    .hint_text(t(lang, "prompt: “a photo of a wardrobe”")),
            );
        });
        let mut add = false;
        let mut retag = false;
        let mut export = false;
        let mut import = false;
        let mut reset = false;
        // The five actions wrap (M26.13): as one horizontal row they asked for 716 px inside the
        // 520 px column and widened the whole dialog by 172 px.
        ui.horizontal_wrapped(|ui| {
            add = ui
                .add_enabled(
                    !self.tag_new_label.trim().is_empty(),
                    WordButton::new(Icon::Add, t(lang, "Add to the dictionary")),
                )
                .on_hover_text(t(
                    lang,
                    "then “Recompute tags”: the weights are recomputed from the stored vectors",
                ))
                .clicked();
            let can = self.retag_rx.is_none() && embed::model_present(&self.settings);
            let title = if self.tag_dict_dirty {
                format!("{} •", t(lang, "Recompute tags"))
            } else {
                t(lang, "Recompute tags").to_string()
            };
            retag = ui
                .add_enabled(can, WordButton::new(Icon::Refresh, title))
                .on_hover_text(t(
                    lang,
                    "recompute the tag weights from the vectors already stored, without running CLIP over the photos again",
                ))
                .clicked();
            export = ui
                .add(WordButton::new(Icon::Download, t(lang, "Export JSON")))
                .on_hover_text(t(
                    lang,
                    "the dictionary without paths or photos — it can be moved to another machine",
                ))
                .clicked();
            import = ui
                .add(WordButton::new(Icon::Upload, t(lang, "Import JSON")))
                .on_hover_text(t(
                    lang,
                    "replace the model dictionary with a file; the old weights disappear after a recompute",
                ))
                .clicked();
            reset = ui
                .add(WordButton::new(Icon::Restore, t(lang, "Restore the defaults")))
                .on_hover_text(t(
                    lang,
                    "the 14 general tags from the code; your edits will be replaced",
                ))
                .clicked();
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.tag_json_path)
                .desired_width(f32::INFINITY)
                .hint_text(t(
                    lang,
                    "the JSON file for export/import; empty — <cache>/photocat/tags.json",
                )),
        );
        if self.tag_dict_dirty {
            ui.label(
                egui::RichText::new(t(lang, "the dictionary has changed — press “Recompute tags”"))
                    .size(11.0)
                    .color(accent(ui)),
            );
        }
        if add {
            self.add_tag_def();
        }
        if retag {
            self.start_retag();
        }
        if export {
            self.export_tag_defs();
        }
        if import {
            self.import_tag_defs();
        }
        if reset {
            self.reset_tag_defs();
        }
    }

    fn save_tag_def_row(&mut self, d: &db::TagDef) {
        let lang = self.settings.lang;
        let r = db::open(&self.db_path).and_then(|c| db::save_tag_def(&c, d));
        match r {
            Ok(()) => {
                self.tag_dict_dirty = true;
                self.status = i18n::fill(lang, "dictionary: “{}” saved", std::slice::from_ref(&d.label));
            }
            Err(e) => {
                // The label may have collided with a taken one: show the dictionary from the DB, not our copy.
                if let Ok(c) = db::open(&self.db_path)
                    && let Ok(defs) =
                        db::load_tag_defs(&c, embed::active_entry(&self.settings).id)
                {
                    self.tag_defs = defs;
                }
                self.status = i18n::fill(lang, "the dictionary is not saved: {}", &[e.to_string()]);
            }
        }
    }

    fn add_tag_def(&mut self) {
        let lang = self.settings.lang;
        let label = self.tag_new_label.trim().to_string();
        if label.is_empty() {
            return;
        }
        if self.tag_defs.iter().any(|d| d.label == label) {
            self.status = i18n::fill(lang, "the tag “{}” is in the dictionary already", std::slice::from_ref(&label));
            return;
        }
        let n = self
            .tag_defs
            .iter()
            .filter_map(|d| d.id.strip_prefix("custom-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let prompts: Vec<String> = self
            .tag_new_prompts
            .lines()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect();
        let d = db::TagDef {
            model: embed::active_entry(&self.settings).id.to_string(),
            id: format!("custom-{n}"),
            label,
            prompts,
            enabled: true,
            position: self.tag_defs.iter().map(|d| d.position).max().unwrap_or(0) + 1,
            min_percentile: 0,
        };
        let r = db::open(&self.db_path).and_then(|c| db::save_tag_def(&c, &d));
        match r {
            Ok(()) => {
                self.tag_new_label.clear();
                self.tag_new_prompts.clear();
                self.tag_defs.push(d.clone());
                self.tag_dict_dirty = true;
                self.status = i18n::fill(
                    lang,
                    "the tag “{}” is added — press “Recompute the tags”",
                    std::slice::from_ref(&d.label),
                );
            }
            Err(e) => self.status = format!("{}: {e}", t(lang, "tag not added")),
        }
    }

    fn delete_tag_def_row(&mut self, id: &str) {
        let lang = self.settings.lang;
        let model = embed::active_entry(&self.settings).id.to_string();
        let r = db::open(&self.db_path)
            .and_then(|c| db::delete_tag_def(&c, &model, id));
        match r {
            Ok(_) => {
                self.tag_defs.retain(|d| d.id != id);
                self.tag_dict_dirty = true;
                self.status = t(
                    lang,
                    "the tag is removed from the dictionary — its weights disappear after “Recompute tags”",
                )
                .into();
            }
            Err(e) => self.status = format!("{}: {e}", t(lang, "tag not removed")),
        }
    }

    fn reset_tag_defs(&mut self) {
        let lang = self.settings.lang;
        let entry = embed::active_entry(&self.settings);
        let r = embed::reset_to_defaults(&self.db_path, entry).map(|defs| {
            self.tag_defs = defs;
        });
        match r {
            Ok(()) => {
                self.tag_dict_dirty = true;
                self.status = t(
                    lang,
                    "the dictionary is back to the default — press “Recompute tags”",
                )
                .into();
            }
            Err(e) => self.status = format!("{}: {e}", t(lang, "dictionary not reset")),
        }
    }

    fn tag_json_file(&self) -> PathBuf {
        let p = self.tag_json_path.trim();
        if p.is_empty() {
            db::cache_dir().join("tags.json")
        } else {
            PathBuf::from(p)
        }
    }

    fn export_tag_defs(&mut self) {
        let lang = self.settings.lang;
        let path = self.tag_json_file();
        let json = embed::tag_defs_to_json(&self.tag_defs);
        match std::fs::write(&path, json) {
            Ok(()) => {
                self.tag_json_path = path.to_string_lossy().to_string();
                self.status = match lang {
                    i18n::Lang::En => format!(
                        "dictionary exported: {} ({})",
                        path.display(),
                        i18n::count(
                            lang,
                            self.tag_defs.len(),"tag")
                    ),
                    i18n::Lang::Ru => format!(
                        "dictionary exported: {} ({} tags)",
                        path.display(),
                        self.tag_defs.len()
                    ),
                };
            }
            Err(e) => self.status = format!("{}: {e}", t(lang, "dictionary not exported")),
        }
    }

    fn import_tag_defs(&mut self) {
        let lang = self.settings.lang;
        let path = self.tag_json_file();
        let model = embed::active_entry(&self.settings).id.to_string();
        let r = std::fs::read_to_string(&path)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{} {}: {e}",
                    t(lang, "cannot read"),
                    path.display()
                )
            })
            .and_then(|text| embed::tag_defs_from_json(&model, &text))
            .and_then(|defs| {
                embed::import_defs(&self.db_path, &model, &defs)?;
                Ok(defs)
            });
        match r {
            Ok(defs) => {
                self.tag_json_path = path.to_string_lossy().to_string();
                self.tag_defs = defs;
                self.tag_dict_dirty = true;
                self.status = i18n::fill(lang, "the dictionary is loaded: {} tags — press “Recompute the tags”", &[self.tag_defs.len().to_string()]);
            }
            Err(e) => self.status = format!("{}: {e}", t(lang, "dictionary not loaded")),
        }
    }

    fn start_retag(&mut self) {
        if self.retag_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.embed_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.retag_rx = Some(rx);
        self.status = t(lang, "CLIP: recomputing tags from the stored vectors…").into();
        std::thread::spawn(move || {
            let r = embed::retag(&db_path, 8, Some(progress));
            let _ = tx.send(r);
        });
    }

    fn settings_storage(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let bytes: i64 = self.items.iter().map(|r| r.size).sum();
        let trashed = self.trash_items.len();
        let index = i18n::fill(
            lang,
            "{}, {} · {} in the trash",
            &[
                i18n::count(lang, self.items.len(), "file"),
                db::human_in(lang, bytes),
                trashed.to_string(),
            ],
        );
        meta_row(ui, t(lang, "Index"), &index);
        meta_row(ui, t(lang, "DB"), &self.db_path.display().to_string());
        meta_row(ui, t(lang, "Cache"), &db::cache_dir().display().to_string());
        meta_row(
            ui,
            t(lang, "Models"),
            &format!(
                "{} · {}",
                self.settings.models_dir.display(),
                db::human_in(
                    lang,
                    embed::model_bytes_in(
                        &self.settings.models_dir,
                        embed::active_entry(&self.settings)
                    )
                )
            ),
        );
        meta_row(
            ui,
            t(lang, "People"),
            &format!(
                "{} · {}",
                faces::MODEL_ID,
                db::human_in(lang, faces::model_bytes(&self.settings))
            ),
        );
        ui.add_space(8.0);
        if word_button(ui, Icon::Calculate, t(lang, "Compute the used space")).clicked() {
            self.storage_usage = Some(storage::usage(&self.db_path, &self.settings.models_dir));
            // The same press refreshes the facts of the file itself (M26.8).
            self.db_space = None;
        }
        if let Some(u) = &self.storage_usage {
            stat_row(ui, t(lang, "Database:"), &db::human_in(lang, u.db_bytes as i64));
            stat_row(ui, t(lang, "Previews:"), &db::human_in(lang, u.thumbs_bytes as i64));
            stat_row(ui, t(lang, "Face crops:"), &db::human_in(lang, u.faces_bytes as i64));
            stat_row(ui, t(lang, "Models:"), &db::human_in(lang, u.models_bytes as i64));
            stat_row(ui, t(lang, "Whole cache:"), &db::human_in(lang, u.total_bytes as i64));
        }
        ui.add_space(8.0);
        // M26.8: the free pages inside the file are the facts before the press — the button is
        // disabled when there is nothing to reclaim, so it never pretends to do work.
        if self.db_space.is_none() && self.compact_rx.is_none() {
            self.db_space = db::db_space(&self.db_path).ok();
        }
        let space = self.db_space.unwrap_or_default();
        let facts = if space.file_bytes == 0 {
            t(lang, "the database is not created yet").to_string()
        } else {
            i18n::fill(
                lang,
                "{}, of which {} is free",
                &[
                    db::human_in(lang, space.file_bytes as i64),
                    db::human_in(lang, space.free_bytes as i64),
                ],
            )
        };
        stat_row(ui, t(lang, "Database file:"), &facts);
        let can_compact = space.worth_compacting() && self.compact_rx.is_none();
        let hint = if can_compact {
            t(
                lang,
                "rebuild the file in place: the free pages that deleted rows left go back to the filesystem; the archive, the previews, the faces and the models are untouched. Free pages are left by “Remove from the index”, a reset of the index, tags and faces wiped after a file changed and deleted album rows",
            )
        } else if self.compact_rx.is_some() {
            t(lang, "the database is being rebuilt")
        } else {
            t(
                lang,
                "nothing to reclaim — under 1 MiB or under 5 % of the file is free. Free pages are left by “Remove from the index”, a reset of the index, tags and faces wiped after a file changed and deleted album rows",
            )
        };
        if ui
            .add_enabled(
                can_compact,
                WordButton::new(Icon::Inventory, t(lang, "Compact the database…")),
            )
            .on_hover_text(hint)
            .clicked()
        {
            self.storage_confirm = Some(StorageAction::Compact);
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Cleaning the cache and the index"))
                .size(11.0)
                .color(dim(ui)),
        );
        if ui
            .add(WordButton::new(Icon::Cleaning, t(lang, "Clear the previews…")))
            .on_hover_text(t(lang, "only <cache>/photocat/thumbs; the archive is untouched"))
            .clicked()
        {
            self.storage_confirm = Some(StorageAction::Thumbs);
        }
        if ui
            .add(WordButton::new(Icon::Cleaning, t(lang, "Clear the face crops…")))
            .on_hover_text(t(
                lang,
                "the crops and the face rows; after that “Find faces” runs again",
            ))
            .clicked()
        {
            self.storage_confirm = Some(StorageAction::Faces);
        }
        if ui
            .add(WordButton::new(Icon::Delete, t(lang, "Reset the index…")))
            .on_hover_text(t(
                lang,
                "DB rows: files, tags, OCR, vectors, faces; the originals are intact",
            ))
            .clicked()
        {
            self.storage_confirm = Some(StorageAction::Index);
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "photocat never writes into the archive folder: only DB rows and previews in the cache. The date showcase is a separate command with an explicit confirmation.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }

    fn settings_tools(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(
                lang,
                "Empty — the program is looked up in PATH. A path is checked by running it when saved; without the program only its part is disabled.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        // tesseract moved to "Text on photos" (M25.13); the two programs that read the files stay.
        for tool in [tools::Tool::Ffmpeg, tools::Tool::Ffprobe] {
            self.tool_row(ui, tool);
        }
        self.find_tools_row(ui);
        ui.add_space(6.0);
        if ui
            .add(WordButton::new(
                Icon::CheckCircle,
                t(lang, "Check and save the programs"),
            ))
            .clicked()
        {
            self.apply_tools();
        }
    }

    /// A row of an external program: the name, the path field, the version and what is lost
    /// without it. Shared by "External tools" (ffmpeg, ffprobe) and "Text on photos" (tesseract,
    /// M25.13).
    fn tool_row(&mut self, ui: &mut egui::Ui, tool: tools::Tool) {
        let lang = self.settings.lang;
        let i = tools::ALL
            .iter()
            .position(|t| *t == tool)
            .unwrap_or_default();
        ui.label(egui::RichText::new(tool.name()).size(12.0).color(dim(ui)));
        ui.add_space(2.0);
        let input = self.tools_input.get_mut(tool);
        ui.add(
            egui::TextEdit::singleline(input)
                .hint_text(t(lang, "empty — from PATH"))
                .desired_width(380.0),
        );
        ui.label(
            egui::RichText::new(self.tool_states.get(i).map(String::as_str).unwrap_or(""))
                .size(11.0)
                .color(dim(ui)),
        );
        ui.label(
            egui::RichText::new(format!(
                "{}: {}",
                t(lang, "without it"),
                tool.without(lang)
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
    }

    fn reset_filters(&mut self) {
        let lang = self.settings.lang;
        // The catalog scope is a filter too (M26.7): "Reset" brings every catalog back, and the
        // rows of the other roots return with it.
        if self.catalog_scope.is_some() {
            self.catalog_scope = None;
            self.reload();
        }
        self.query.clear();
        self.kind_filter = KindFilter::All;
        self.tag_filters.clear();
        self.year_filter = None;
        self.only_no_date = false;
        self.only_no_preview = false;
        self.semantic_hits = None;
        self.ocr_snippets.clear();
        self.status = t(lang, "the filters are reset").into();
    }

    /// The "Text on photos" pane (M25.13): the tesseract program, the state of the recognized text and
    /// the pass itself — the left panel stopped carrying a feature used once a month.
    fn settings_text(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(
                lang,
                "The pass walks over the documents and screenshots without a camera and over the photos with a confident “document” or “screenshot” tag; a single photo is recognized with the button in the file card. The text goes to the database and is searched by the top bar's “By text”.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        self.tool_row(ui, tools::Tool::Tesseract);
        self.find_tools_row(ui);
        ui.add_space(6.0);
        if ui
            .add(WordButton::new(
                Icon::CheckCircle,
                t(lang, "Check and save the programs"),
            ))
            .clicked()
        {
            self.apply_tools();
        }
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Text on the photo"))
                .size(12.0)
                .strong(),
        );
        ui.add_space(2.0);
        if self.tesseract.is_none() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "tesseract does not start — set its path above",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        let images = self.items.iter().filter(|r| r.kind == "image").count();
        let with_text = i18n::fill(
            lang,
            "with text: {} of {} photos",
            &[self.ocr_files.to_string(), images.to_string()],
        );
        ui.label(egui::RichText::new(with_text).size(11.0).color(dim(ui)));
        let candidates = i18n::fill(
            lang,
            "{} candidates, {} left",
            &[self.ocr_candidates.to_string(), self.ocr_remaining.to_string()],
        );
        ui.label(
            egui::RichText::new(candidates).size(11.0).color(dim(ui)),
        );
        if self.ocr_skipped > 0 {
            let skipped = i18n::fill(
                lang,
                "{} candidates skipped — their folders have text off",
                &[self.ocr_skipped.to_string()],
            );
            ui.label(egui::RichText::new(skipped).size(11.0).color(dim(ui)));
        }
        ui.add_space(4.0);
        if self.ocr_rx.is_some() {
            if word_button(ui, Icon::Stop, t(lang, "Stop")).clicked()
                && let Some(p) = &self.ocr_progress
            {
                p.cancel();
                self.status = t(lang, "OCR: stopping after the current files…").into();
            }
        } else {
            let label = if self.ocr_remaining < self.ocr_candidates {
                format!("{} ({})", t(lang, "Resume"), self.ocr_remaining)
            } else {
                format!(
                    "{} ({})",
                    t(lang, "Recognize documents"),
                    self.ocr_candidates
                )
            };
            let hover = t(
                lang,
                "a long pass: documents and screenshots without a camera and with a confident tag; a single photo — with the button in the file card",
            );
            if ui
                .add_enabled(
                    self.tesseract.is_some() && self.ocr_remaining > 0,
                    WordButton::new(
                        if self.ocr_remaining < self.ocr_candidates {
                            Icon::Play
                        } else {
                            Icon::TextFields
                        },
                        label,
                    ),
                )
                .on_hover_text(hover)
                .clicked()
            {
                self.start_ocr(None);
            }
        }
    }

    /// Going from a face to the photo: not into the common grid but into the calendar day it lies in.
    /// Without a date — the common grid with this file selected.
    fn open_from_faces(&mut self, file_id: i64) {
        let lang = self.settings.lang;
        // The old search and filter must not hide the photo inside a calendar day.
        self.reset_filters();
        self.select_one(file_id);
        // The filters were removed on purpose: that is no reason to drop the selection just made.
        self.pick_scope = self.pick_scope_now();
        let date = self
            .items
            .iter()
            .find(|r| r.id == file_id)
            .and_then(|r| r.taken_at.as_deref())
            .and_then(parse_date);
        match date {
            Some(d) => {
                self.cal_year = d.year();
                self.cal_month = d.month();
                self.cal_day = Some(d.format("%Y-%m-%d").to_string());
                self.cal_week = monday_of(d);
                self.cal_scale = CalScale::Month;
                self.view = View::Calendar;
                self.status = i18n::fill(lang, "the photo is open in the calendar: {}", &[d.format("%Y-%m-%d").to_string()]);
            }
            None => {
                self.view = View::Grid;
                self.status = t(lang, "the photo has no date — it is open in all files, selected").into();
            }
        }
    }

    /// Queue a frame for background decoding. `front` — the current frame matters more than its neighbours.
    fn request_photo(&mut self, id: i64, front: bool) {
        if self.photo_cache.contains_key(&id) || self.photo_loading.contains(&id) {
            return;
        }
        let Some(f) = self
            .items
            .iter()
            .chain(self.trash_items.iter())
            .find(|r| r.id == id)
        else {
            return;
        };
        if f.kind != "image" {
            return;
        }
        self.photo_loading.insert(id);
        if front {
            self.photo_jobs.push_front(id);
        } else {
            self.photo_jobs.push_back(id);
        }
        while self.photo_jobs.len() > 8 {
            if let Some(old) = self.photo_jobs.pop_back() {
                self.photo_loading.remove(&old);
            }
        }
        self.pump_photo();
    }

    /// One background decoder at a time: the queue does not let dozens of threads eat the memory.
    fn pump_photo(&mut self) {
        if self.photo_rx.is_some() {
            return;
        }
        while let Some(id) = self.photo_jobs.pop_front() {
            if self.photo_cache.contains_key(&id) {
                self.photo_loading.remove(&id);
                continue;
            }
            let Some(f) = self
                .items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
            else {
                self.photo_loading.remove(&id);
                continue;
            };
            let path = PathBuf::from(&f.path);
            let (tx, rx) = mpsc::channel();
            self.photo_rx = Some(rx);
            std::thread::spawn(move || {
                let res = derive::fast_view(&path, 1920);
                let _ = tx.send((id, res));
            });
            return;
        }
    }

    /// The current frame, the next, the previous and one past the next — for paging and the slideshow.
    fn request_around(&mut self, ids: &[i64], idx: usize) {
        if ids.is_empty() {
            return;
        }
        let n = ids.len();
        self.request_photo(ids[idx], true);
        if n > 1 {
            self.request_photo(ids[(idx + 1) % n], false);
        }
        if n > 2 {
            self.request_photo(ids[(idx + n - 1) % n], false);
        }
        if n > 3 {
            self.request_photo(ids[(idx + 2) % n], false);
        }
    }

    /// Preloading the selected file (a click on a tile before the double click).
    fn prefetch_photo(&mut self, id: i64) {
        self.request_photo(id, true);
    }

    fn trim_photo_cache(&mut self) {
        let current = self.viewer.as_ref().and_then(|v| v.ids.get(v.idx)).copied();
        while self.photo_cache.len() > 4 {
            let Some(k) = self
                .photo_cache
                .keys()
                .find(|k| Some(**k) != current)
                .copied()
            else {
                break;
            };
            self.photo_cache.remove(&k);
        }
    }

    fn poll_photo(&mut self, ctx: &egui::Context) {
        let res = {
            let Some(rx) = &self.photo_rx else { return };
            rx.try_recv()
        };
        match res {
            Ok((id, Ok((w, h, raw)))) => {
                self.photo_loading.remove(&id);
                self.photo_rx = None;
                let current = self.viewer.as_ref().and_then(|v| v.ids.get(v.idx)).copied();
                if current == Some(id) {
                    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
                    let tex = ctx.load_texture(
                        format!("viewer{id}"),
                        color,
                        egui::TextureOptions::LINEAR,
                    );
                    self.viewer_tex = Some((id, tex));
                } else {
                    self.photo_cache.insert(id, (w, h, raw));
                    self.trim_photo_cache();
                }
                if let Some(sel) = self.selected
                    && sel != id
                    && self.viewer.is_none()
                {
                    self.prefetch_photo(sel);
                }
                self.pump_photo();
            }
            Ok((id, Err(e))) => {
                self.photo_loading.remove(&id);
                self.photo_rx = None;
                self.status = format!("{}: {e:#}", t(self.settings.lang, "the frame was not decoded"));
                self.pump_photo();
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.photo_rx = None;
                self.pump_photo();
            }
        }
    }

    /// The built-in player plays the video: the frame into a texture, the sound through cpal.
    /// If the file is beyond it (a codec out of scope, a broken container), nothing is started:
    /// the viewer names the reason and offers an external player only by an explicit press
    /// (M26.12).
    fn start_video_playback(&mut self, f: &FileRow) {
        let lang = self.settings.lang;
        self.stop_video();
        self.video_lag_shown = false;
        self.video_error = None;
        self.video_id = Some(f.id);
        match player::Player::open(Path::new(&f.path), player::Options::default()) {
            Ok(p) => {
                self.status = format!(
                    "{}: {}{}",
                    t(lang, "video"),
                    f.path,
                    if p.has_audio() {
                        t(lang, " (with sound)")
                    } else {
                        t(lang, " (without sound)")
                    }
                );
                self.video = Some(p);
            }
            Err(e) => {
                let reason = format!("{e:#}");
                self.status = i18n::fill(
                    lang,
                    "the built-in player could not open it: {}",
                    std::slice::from_ref(&reason),
                );
                self.video_error = Some(VideoError {
                    file_id: f.id,
                    path: f.path.clone(),
                    reason,
                });
            }
        }
    }

    fn stop_video(&mut self) {
        self.video_lag_shown = false;
        self.video_ended = false;
        self.video_tex_at = None;
        if let Some(mut p) = self.video.take() {
            p.stop();
        }
        self.video_tex = None;
        if let Some(mut child) = self.video_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.video_id = None;
        self.video_error = None;
    }

    /// The player frame → a texture. While the video plays the window is repainted 30 times a second.
    fn poll_video(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if let Some(child) = &mut self.video_child
            && child.try_wait().ok().flatten().is_some()
        {
            self.video_child = None;
            self.video_id = None;
            self.status = t(lang, "ffplay: the video is closed").into();
        }
        let Some(p) = self.video.as_ref() else { return };
        let due = self
            .video_tex_at
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_millis(25));
        if due && let Some(frame) = p.take_frame() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width, frame.height],
                &frame.rgba,
            );
            match &mut self.video_tex {
                Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.video_tex = Some(ctx.load_texture(
                        "photocat-video",
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
            self.video_tex_at = Some(std::time::Instant::now());
        }
        if p.audio_lag() && !self.video_lag_shown {
            self.video_lag_shown = true;
            self.status = t(
                lang,
                "the decoder cannot keep up with the sound: sound is off, the video runs slower",
            )
            .into();
        }
        if let Some(e) = p.error() {
            self.status = format!("{}: {e}", t(lang, "the video stopped"));
            self.video = None;
            self.video_id = None;
            self.video_tex = None;
            return;
        }
        if p.is_finished() {
            self.status = t(lang, "the video has finished").into();
            // A finished file gives way to the next one by itself (see `viewer_modal`).
            self.video_ended = self.viewer.is_some();
            self.video = None;
            self.video_id = None;
            self.video_tex = None;
            if self.video_ended {
                ctx.request_repaint();
            }
            return;
        }
        if p.is_playing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    /// The list for paging in the full-screen viewer: the current view and the current filter.
    fn viewer_ids(&self) -> Vec<i64> {
        match self.view {
            View::Faces if self.face_together && self.face_picked_clusters.len() >= 2 => {
                let mut per_file: HashMap<i64, HashSet<i64>> = HashMap::new();
                for f in &self.face_views {
                    if let Some(cid) = f.cluster_id
                        && self.face_picked_clusters.contains(&cid)
                    {
                        per_file.entry(f.file_id).or_default().insert(cid);
                    }
                }
                per_file
                    .into_iter()
                    .filter(|(_, set)| self.face_picked_clusters.iter().all(|c| set.contains(c)))
                    .map(|(id, _)| id)
                    .collect()
            }
            View::Faces => {
                let mut seen = HashSet::new();
                self.face_views
                    .iter()
                    .filter(|f| {
                        self.face_selected_cluster.is_none()
                            || f.cluster_id == self.face_selected_cluster
                    })
                    .filter(|f| seen.insert(f.file_id))
                    .map(|f| f.file_id)
                    .collect()
            }
            View::Trash => self.trash_items.iter().map(|r| r.id).collect(),
            View::Calendar => {
                let ids = self
                    .ordered(&self.filtered())
                    .into_iter()
                    .map(|i| self.items[i].id);
                match &self.cal_day {
                    Some(day) => ids
                        .filter(|id| {
                            self.items
                                .iter()
                                .find(|r| r.id == *id)
                                .and_then(|r| r.taken_at.as_deref())
                                .is_some_and(|d| d.starts_with(day.as_str()))
                        })
                        .collect(),
                    None => ids.collect(),
                }
            }
            _ => self
                .ordered(&self.filtered())
                .into_iter()
                .map(|i| self.items[i].id)
                .collect(),
        }
    }

    pub(crate) fn open_viewer(&mut self, file_id: i64) {
        self.stop_video();
        self.video_ended = false;
        let mut ids = self.viewer_ids();
        if !ids.contains(&file_id) {
            ids.push(file_id);
        }
        let idx = ids.iter().position(|&id| id == file_id).unwrap_or(0);
        self.request_around(&ids, idx);
        let mut viewer = Viewer {
            ids,
            idx,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            rotation: 0,
            inspector: false,
            show_faces: false,
            face_focus: None,
            day: None,
            series: Vec::new(),
            show_text: false,
            slideshow: false,
            interval_s: 3,
            last_advance: std::time::Instant::now(),
        };
        self.set_series(&mut viewer);
        self.viewer = Some(viewer);
        self.viewer_tex = None;
    }

    /// Changing the file in the full-screen viewer.
    ///
    /// The video is stopped without fail: otherwise the frame of the old video stays on the
    /// screen over the new photo, and paging looks like "nothing is shown".
    fn viewer_step(&mut self, v: &mut Viewer, step: i32) {
        if step == 0 || v.ids.len() <= 1 {
            return;
        }
        self.stop_video();
        v.idx = (v.idx as i64 + step as i64).rem_euclid(v.ids.len() as i64) as usize;
        v.last_advance = std::time::Instant::now();
        // A new frame is shown from the centre: someone else's offset on another photo looks
        // like a cropped frame for no reason.
        v.pan = egui::Vec2::ZERO;
        // A sideways-looking frame was turned on purpose for one file; the next one is shown
        // as it is stored (M22.7).
        v.rotation = 0;
        // The panel lists the photos of the face picked on the previous frame: another photo is
        // another face, so the panel closes (M22.28).
        v.face_focus = None;
        self.set_series(v);
    }

    /// Jump to a file of the series strip: the same as a step, but straight to the sixth
    /// neighbour; the video is stopped and the frame is centred and turned back (M22.7).
    fn viewer_goto(&mut self, v: &mut Viewer, idx: usize) {
        if idx >= v.ids.len() || idx == v.idx {
            return;
        }
        self.stop_video();
        v.idx = idx;
        v.last_advance = std::time::Instant::now();
        v.pan = egui::Vec2::ZERO;
        v.rotation = 0;
        v.face_focus = None;
        self.set_series(v);
    }

    /// The photos of the face picked in the full screen (M22.28): every photo of the same group,
    /// oldest first. A face that is not grouped yet lists only the frame on screen.
    fn face_focus_for(&self, face: &db::FaceBox, current: i64) -> FaceFocus {
        let mut file_ids: Vec<i64> = Vec::new();
        if let Some(cid) = face.cluster_id {
            for f in &self.face_views {
                if f.cluster_id == Some(cid) && !file_ids.contains(&f.file_id) {
                    file_ids.push(f.file_id);
                }
            }
        }
        if file_ids.is_empty() {
            file_ids.push(current);
        }
        let date_of = |id: i64| {
            self.items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
                .and_then(|r| r.taken_at.clone())
        };
        file_ids.sort_by(|a, b| {
            cmp_date_none_last(date_of(*a).as_deref(), date_of(*b).as_deref(), false)
                .then(a.cmp(b))
        });
        FaceFocus {
            label: face.label.clone(),
            cluster_id: face.cluster_id,
            file_ids,
        }
    }

    /// Keep the series strip of the viewer in step with the file on screen (M22.7).
    fn set_series(&self, v: &mut Viewer) {
        let (day, series) = self.viewer_series(v);
        v.day = day;
        v.series = series;
    }

    /// The neighbours of the current file inside its day — the "series" of the full screen
    /// (M22.7): the snapshots of one date, in the order of the viewer. The strip is a window
    /// around the current file, so it needs no scroll area of its own.
    ///
    /// A file without a date has no series: there is nothing to stand next to.
    fn viewer_series(&self, v: &Viewer) -> (Option<String>, Vec<StripItem>) {
        let day_of = |id: i64| {
            self.items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
                .and_then(|r| r.taken_at.as_deref())
                .map(|d| d.chars().take(10).collect::<String>())
        };
        let Some(day) = v.ids.get(v.idx).copied().and_then(day_of) else {
            return (None, Vec::new());
        };
        let mut all: Vec<StripItem> = Vec::new();
        let mut pos = 0usize;
        let mut cur_pos = 0usize;
        for (idx, id) in v.ids.iter().copied().enumerate() {
            if day_of(id).as_deref() != Some(day.as_str()) {
                continue;
            }
            let Some(f) = self
                .items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
            else {
                continue;
            };
            pos += 1;
            if idx == v.idx {
                cur_pos = pos;
            }
            all.push(StripItem {
                idx,
                id,
                thumb: f.thumb.clone(),
                video: f.kind == "video",
                pos,
            });
        }
        let start = cur_pos
            .saturating_sub(SERIES_WINDOW / 2)
            .min(all.len().saturating_sub(SERIES_WINDOW));
        let series = all.into_iter().skip(start).take(SERIES_WINDOW).collect();
        (Some(day), series)
    }

    fn viewer_modal(&mut self, ctx: &egui::Context) {
        let Some(mut v) = self.viewer.take() else {
            return;
        };
        if v.ids.is_empty() {
            return;
        }
        let lang = self.settings.lang;
        v.idx = v.idx.min(v.ids.len() - 1);
        // The video is over — show the next file by ourselves: otherwise the viewer stands on the
        // last frame and it seems that paging does not work.
        let ended = std::mem::take(&mut self.video_ended);
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut step = 0i32;
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            step = 1;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            step = -1;
        }
        // An arrow pressed in the same frame wins: one step per frame.
        if step == 0 && ended && v.idx + 1 < v.ids.len() {
            step = 1;
        }
        self.viewer_step(&mut v, step);
        if v.slideshow
            && v.last_advance.elapsed() >= std::time::Duration::from_secs(v.interval_s)
        {
            let next = v.ids[(v.idx + 1) % v.ids.len()];
            // The video needs no waiting: the cover frame is shown, there is no full decode.
            let is_video = self
                .items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == next)
                .is_some_and(|r| r.kind == "video");
            let ready = is_video
                || self.photo_cache.contains_key(&next)
                || self.viewer_tex.as_ref().is_some_and(|(t, _)| *t == next);
            if ready {
                self.viewer_step(&mut v, 1);
            } else {
                // Do not show mush: wait for the ready next frame.
                self.request_photo(next, true);
            }
        }
        let id = v.ids[v.idx];
        let Some(f) = self
            .items
            .iter()
            .chain(self.trash_items.iter())
            .find(|r| r.id == id)
            .cloned()
        else {
            self.status = t(lang, "file not found in the index — viewer closed").into();
            return;
        };
        self.request_around(&v.ids, v.idx);
        if v.show_text
            && !self.ocr_text.contains_key(&id)
            && let Ok(conn) = db::open(&self.db_path)
            && let Ok(text) = db::load_ocr(&conn, id)
        {
            self.ocr_text.insert(id, text.unwrap_or_default());
        }
        let need_full = self
            .viewer_tex
            .as_ref()
            .map(|(t, _)| *t != id)
            .unwrap_or(true);
        if need_full
            && let Some((w, h, raw)) = self.photo_cache.remove(&id)
        {
            let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
            let tex = ctx.load_texture(
                format!("viewer{id}"),
                color,
                egui::TextureOptions::LINEAR,
            );
            self.viewer_tex = Some((id, tex));
        }
        if !self.textures.contains_key(&id)
            && !self.missing.contains(&id)
            && let Some(rel) = f.thumb.as_ref()
            && let Some(t) = load_texture(
                ctx,
                &self.thumbs_dir.join(rel),
                &format!("t{id}"),
            )
        {
            self.textures.insert(id, t);
        }
        let mut open_video = false;
        let mut start_video = false;
        let mut stop_video = false;
        let mut toggle_video = false;
        let mut seek_video: Option<f64> = None;
        let mut volume_video: Option<f32> = None;
        let mut step_click = 0i32;
        let video_active =
            self.video_id == Some(id) && (self.video.is_some() || self.video_child.is_some());
        // The built-in player refused this file (M26.12): the frame area explains it, and an
        // external player is offered only as a press, never started by itself.
        let video_error = self
            .video_error
            .as_ref()
            .filter(|e| e.file_id == id)
            .cloned();
        let ffplay_found = tools::find_ffplay(&self.settings.tools).is_some();
        let mut video_copy_reason = false;
        let mut video_system = false;
        let mut video_ffplay = false;
        // Space is the same as ▶: play and pause for video, a slideshow for a photo.
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if f.kind == "video" {
                if video_active && self.video.is_some() {
                    toggle_video = true;
                } else if !video_active {
                    start_video = true;
                }
            } else {
                v.slideshow = !v.slideshow;
                v.last_advance = std::time::Instant::now();
            }
        }
        if v.slideshow || video_active {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        // A player frame belongs to a particular file: without the check the old video is drawn
        // over the new photo and the file change is not visible.
        // The textures are cloned out of `self`: the inspector draws the file card, which needs
        // the whole `App`, so the modal closure borrows it mutably (M22.7).
        let video_frame = self
            .video_tex
            .as_ref()
            .filter(|_| self.video_id == Some(id))
            .cloned();
        let paused = video_active && self.video.as_ref().is_some_and(|p| !p.is_playing());
        let full_tex = self.viewer_tex.as_ref().filter(|(t, _)| *t == id).cloned();
        // A video has no "full frame": there it is the cover frame, not a loading state.
        let stale_tex = self
            .viewer_tex
            .as_ref()
            .filter(|(t, _)| *t != id && f.kind != "video")
            .map(|(_, t)| t.clone());
        let preview_tex = self.textures.get(&id).cloned();
        // The faces of the frame: read once per file, only when the model has run (M22.7).
        if self.viewer_faces.as_ref().map(|(fid, _)| *fid) != Some(id) {
            let boxes = db::open(&self.db_path)
                .and_then(|c| db::load_face_boxes(&c, id))
                .unwrap_or_default();
            self.viewer_faces = Some((id, boxes));
        }
        let faces = self
            .viewer_faces
            .as_ref()
            .filter(|(fid, _)| *fid == id)
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        // The boxes are drawn only on demand (M22.28): the tool "Show faces" decides.
        let shown_faces: &[db::FaceBox] = if v.show_faces { &faces } else { &[] };
        // The neighbours of the same day: the strip under the frame, computed on a file change.
        // The thumbnails come from the same cache as the grid: a file that has just been on the
        // screen costs nothing.
        for item in &v.series {
            if self.textures.contains_key(&item.id) || self.missing.contains(&item.id) {
                continue;
            }
            let loaded = item.thumb.as_ref().and_then(|rel| {
                load_texture(ctx, &self.thumbs_dir.join(rel), &format!("t{}", item.id))
            });
            match loaded {
                Some(t) => {
                    self.textures.insert(item.id, t);
                }
                None => {
                    self.missing.insert(item.id);
                }
            }
        }
        let mut new_zoom = v.zoom;
        let mut new_pan = v.pan;
        let mut new_text = v.show_text;
        let mut new_slideshow = v.slideshow;
        let mut new_interval = v.interval_s;
        let mut new_rotation = v.rotation;
        let mut new_inspector = v.inspector;
        let mut new_show_faces = v.show_faces;
        let mut new_focus = v.face_focus.clone();
        let mut want_one_to_one = false;
        let mut goto: Option<usize> = None;
        let mut image_clicked = false;
        let mut face_click: Option<i64> = None;
        let mut panel_open: Option<i64> = None;
        let mut panel_close = false;
        let mut reopen: Option<i64> = None;
        if ctx.input(|i| i.key_pressed(egui::Key::I)) {
            new_inspector = !v.inspector;
        }

        let screen = ctx.content_rect();
        let resp = egui::Modal::new(egui::Id::unique("photocat-viewer")).show(ctx, |ui| {
            let min_size = screen.size() - egui::vec2(48.0, 48.0);
            ui.set_min_size(min_size);
            let avail = ui.available_size();
            let chrome_top = ui.cursor().top();
            // The column is decided by what is on the screen at the start of the frame: a face
            // picked now opens its panel on the next frame, when the body has made room for it
            // (M22.28).
            let insp_w = if v.inspector || v.face_focus.is_some() {
                RIGHT_W + 16.0
            } else {
                0.0
            };
            let left_w = (avail.x - insp_w).max(200.0);
            let strip_h = if v.series.len() > 1 {
                VIEWER_SERIES_H
            } else {
                0.0
            };
            // The chrome flows by itself, so a narrow window may wrap the tools row without
            // clipping it; the body takes what is left (M22.7).
                // The header: the way back, the name, the facts in mono, the position in the
                // accent (M22.7).
                ui.horizontal(|ui| {
                    if ui
                        .add(WordButton::new(Icon::ArrowBack, t(lang, "Back to the grid")))
                        .on_hover_text(t(lang, "close the full screen — Esc"))
                        .clicked()
                    {
                        close = true;
                    }
                    ui.label(egui::RichText::new(file_name(&f.path)).size(14.0));
                    let mut facts =
                        format!("{} · {}×{}", db::human_in(lang, f.size), f.width, f.height);
                    if f.kind == "video"
                        && let Some(d) = f.duration_s
                    {
                        facts.push_str(&format!(" · ▶ {}", db::duration(d)));
                    }
                    let date = f
                        .taken_at
                        .as_deref()
                        .map(|d| d.replace('T', " ").chars().take(16).collect::<String>())
                        .unwrap_or_else(|| t(lang, "no date").into());
                    ui.label(num(ui, format!("{date} · {facts}"), 11.0).color(dim(ui)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // The mock-up's "×": the close target of the whole screen, next to the
                        // position counter (M22.28).
                        if icon_button(
                            ui,
                            Icon::Close,
                            22.0,
                            t(lang, "close the full screen — Esc"),
                        )
                        .clicked()
                        {
                            close = true;
                        }
                        ui.label(
                            num(ui, i18n::position(lang, v.idx + 1, v.ids.len()), 11.0)
                                .color(accent(ui)),
                        );
                    });
                });
                hairline(ui);
                // The tools row: a word and a hint for every tool, no icon-only path (M22.7).
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(WordButton::new(Icon::ZoomOut, t(lang, "Zoom out")))
                        .on_hover_text(t(lang, "100 % fits the frame into the window"))
                        .clicked()
                    {
                        new_zoom = (v.zoom - 0.25).max(0.5);
                    }
                    ui.label(num(ui, format!("{:.0} %", v.zoom * 100.0), 11.0));
                    if ui
                        .add(WordButton::new(Icon::ZoomIn, t(lang, "Zoom in")))
                        .on_hover_text(t(lang, "above 100 % the frame is dragged with the mouse"))
                        .clicked()
                    {
                        new_zoom = (v.zoom + 0.25).min(MAX_ZOOM);
                    }
                    if ui
                        .add(WordButton::new(Icon::FitScreen, t(lang, "Fit")))
                        .on_hover_text(t(lang, "the whole frame in the window"))
                        .clicked()
                    {
                        new_zoom = 1.0;
                        new_pan = egui::Vec2::ZERO;
                    }
                    if ui
                        .add_enabled(
                            full_tex.is_some(),
                            WordButton::new(Icon::OneToOne, t(lang, "1:1")),
                        )
                        .on_hover_text(t(lang, "one image pixel per screen pixel"))
                        .clicked()
                    {
                        want_one_to_one = true;
                    }
                    if ui
                        .add(WordButton::new(Icon::Rotate, t(lang, "Rotate")))
                        .on_hover_text(t(
                            lang,
                            "turn the view by 90°; the file on disk is unchanged",
                        ))
                        .clicked()
                    {
                        new_rotation = (v.rotation + 1) % 4;
                    }
                    if v.zoom > 1.0 {
                        ui.label(
                            egui::RichText::new(t(lang, "drag to move the frame"))
                                .size(11.0)
                                .color(dim(ui)),
                        );
                    }
                    if ui
                        .add(WordButton::picked(
                            Icon::TextFields,
                            t(lang, "Text on the photo"),
                            v.show_text,
                        ))
                        .clicked()
                    {
                        new_text = !v.show_text;
                    }
                    // The face boxes are a tool, not a permanent overlay: off by default, one
                    // word and the silhouette glyph turn them on (M22.28).
                    let faces_hint = if faces.is_empty() {
                        t(lang, "no faces found in this file")
                    } else {
                        t(lang, "the boxes of the found faces — a click on a face lists its photos")
                    };
                    if ui
                        .add_enabled(
                            !faces.is_empty(),
                            WordButton::picked(Icon::Face, t(lang, "Show faces"), v.show_faces),
                        )
                        .on_hover_text(faces_hint)
                        .clicked()
                    {
                        new_show_faces = !v.show_faces;
                    }
                    if f.kind != "video"
                        && word_button(ui, Icon::OpenInNew, t(lang, "In the system viewer"))
                            .clicked()
                    {
                        open_video = true;
                    }
                    if ui
                        .add(WordButton::picked(
                            Icon::Info,
                            t(lang, "Inspector"),
                            v.inspector,
                        ))
                        .on_hover_text(t(lang, "the file card next to the frame — I"))
                        .clicked()
                    {
                        new_inspector = !v.inspector;
                    }
                });
            // The chrome may take two rows on a narrow window: the body follows what it used up,
            // measured from the cursor, so nothing is clipped (M22.7).
            let chrome_h = ui.cursor().top() - chrome_top;
            ui.add_space(4.0);
            let body_h = (min_size.y - chrome_h - 4.0).max(120.0);
            let frame_h = (body_h - VIEWER_PLAYER_H - strip_h).max(120.0);
            // 1:1 — one image pixel per screen pixel: the frame is fitted at `fit`, so the scale
            // that shows it as it is stored is `1 / fit` (M22.7).
            if want_one_to_one
                && let Some((_, t)) = full_tex.as_ref()
            {
                new_zoom = one_to_one_zoom(
                    rotated_size(t.size_vec2(), v.rotation),
                    egui::vec2(left_w, frame_h),
                );
            }
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, body_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let mut image_resp = None;
                        if let Some(err) = video_error.as_ref() {
                            let th = theme(ui);
                            let card = egui::Rect::from_min_size(
                                ui.available_rect_before_wrap().min,
                                egui::vec2(left_w, frame_h),
                            );
                            ui.painter()
                                .rect_filled(card, RADIUS_CARD, th.card);
                            ui.painter().rect_stroke(
                                card,
                                RADIUS_CARD,
                                egui::Stroke::new(1.0, th.border),
                                egui::StrokeKind::Inside,
                            );
                            ui.allocate_ui_with_layout(
                                card.shrink(16.0).size(),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_max_width((card.width() - 32.0).max(120.0));
                                    ui.horizontal(|ui| {
                                        icon_mark(ui, Icon::Warning, 16.0);
                                        ui.label(
                                            egui::RichText::new(t(
                                                lang,
                                                "The built-in player cannot open this video",
                                            ))
                                            .size(14.0)
                                            .strong(),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        num(ui, file_name(&err.path), 11.0)
                                            .color(dim(ui)),
                                    );
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(&err.reason)
                                                .monospace()
                                                .size(11.0)
                                                .color(dim(ui)),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui
                                            .add(WordButton::new(
                                                Icon::ContentCopy,
                                                t(lang, "Copy the reason"),
                                            ))
                                            .clicked()
                                        {
                                            video_copy_reason = true;
                                        }
                                        if ffplay_found
                                            && ui
                                                .add(WordButton::new(
                                                    Icon::Play,
                                                    t(lang, "Play with ffplay in a separate window"),
                                                ))
                                                .on_hover_text(t(
                                                    lang,
                                                    "the video leaves the app — a separate window",
                                                ))
                                                .clicked()
                                        {
                                            video_ffplay = true;
                                        }
                                        if ui
                                            .add(WordButton::new(
                                                Icon::OpenInNew,
                                                t(lang, "Open in the system player"),
                                            ))
                                            .on_hover_text(t(
                                                lang,
                                                "the video leaves the app — a separate window",
                                            ))
                                            .clicked()
                                        {
                                            video_system = true;
                                        }
                                    });
                                },
                            );
                        } else if v.show_text {
                            ui.horizontal(|ui| {
                                let img_w = (left_w * 0.62).max(160.0);
                                ui.allocate_ui(egui::vec2(img_w, frame_h), |ui| {
                                    let (r, face) = draw_viewer_image(
                                        ui,
                                        ViewerFrame {
                                            textures: ViewerTextures {
                                                full: full_tex.as_ref(),
                                                preview: preview_tex.as_ref(),
                                                stale: stale_tex.as_ref(),
                                                video: video_frame.as_ref(),
                                                paused,
                                            },
                                            rot: v.rotation,
                                            faces: shown_faces,
                                        },
                                        &f,
                                        v.zoom,
                                        &mut new_pan,
                                        egui::vec2(img_w, frame_h),
                                        lang,
                                    );
                                    image_resp = Some(r);
                                    if face.is_some() {
                                        face_click = face;
                                    }
                                });
                                ui.separator();
                                egui::ScrollArea::vertical()
                                    .id_salt("viewer-text")
                                    .max_height(frame_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(t(lang, "Text on the photo"))
                                                .size(11.0)
                                                .color(dim(ui)),
                                        );
                                        let text =
                                            self.ocr_text.get(&id).cloned().unwrap_or_default();
                                        if text.trim().is_empty() {
                                            ui.label(
                                                egui::RichText::new(t(
                                                    lang,
                                                    "No text recognized. The “Recognize text” button is in the file card.",
                                                ))
                                                .size(12.0)
                                                .color(dim(ui)),
                                            );
                                        } else {
                                            ui.add(egui::Label::new(text).wrap());
                                        }
                                    });
                            });
                        } else {
                            let (r, face) = draw_viewer_image(
                                ui,
                                ViewerFrame {
                                    textures: ViewerTextures {
                                        full: full_tex.as_ref(),
                                        preview: preview_tex.as_ref(),
                                        stale: stale_tex.as_ref(),
                                        video: video_frame.as_ref(),
                                        paused,
                                    },
                                    rot: v.rotation,
                                    faces: shown_faces,
                                },
                                &f,
                                v.zoom,
                                &mut new_pan,
                                egui::vec2(left_w, frame_h),
                                lang,
                            );
                            image_resp = Some(r);
                            if face.is_some() {
                                face_click = face;
                            }
                        }
                        // A click on the video frame is like a big ▶ button: play or pause.
                        if f.kind == "video" && image_resp.as_ref().is_some_and(|r| r.clicked()) {
                            if video_active {
                                toggle_video = true;
                            } else {
                                start_video = true;
                            }
                        }
                        image_clicked = image_resp.as_ref().is_some_and(|r| r.clicked());
                        // A click on a face opens its photos in the right panel; a click on the
                        // empty part of the frame closes the panel (M22.28).
                        if let Some(fid) = face_click.take() {
                            if let Some(face) = shown_faces.iter().find(|b| b.id == fid) {
                                new_focus = Some(self.face_focus_for(face, id));
                            }
                        } else if image_clicked && f.kind != "video" {
                            new_focus = None;
                        }
                        // The playback bar: paging, play and pause, seeking, the volume.
                        ui.horizontal_wrapped(|ui| {
                            if icon_button(ui, Icon::Prev, 32.0, t(lang, "previous file — ←"))
                                .clicked()
                            {
                                step_click = -1;
                            }
                            let playing =
                                video_active && self.video.as_ref().is_some_and(|p| p.is_playing());
                            if f.kind == "video" {
                                if video_active && self.video.is_none() {
                                    ui.label(
                                        egui::RichText::new(t(lang, "ffplay in its own window"))
                                            .size(11.0)
                                            .color(dim(ui)),
                                    );
                                } else if icon_button(
                                    ui,
                                    if playing { Icon::Pause } else { Icon::Play },
                                    32.0,
                                    if video_active {
                                        t(lang, "pause and resume — space")
                                    } else {
                                        t(lang, "play the video — space")
                                    },
                                )
                                .clicked()
                                {
                                    if video_active {
                                        toggle_video = true;
                                    } else {
                                        start_video = true;
                                    }
                                }
                            } else if icon_button(
                                ui,
                                if v.slideshow { Icon::Pause } else { Icon::Play },
                                32.0,
                                t(lang, "slideshow — space"),
                            )
                            .clicked()
                            {
                                new_slideshow = !v.slideshow;
                            }
                            if icon_button(ui, Icon::Next, 32.0, t(lang, "next file — →")).clicked()
                            {
                                step_click = 1;
                            }
                            if f.kind == "video" {
                                if video_active && let Some(p) = self.video.as_ref() {
                                    let dur = p.duration_s().max(0.001);
                                    let mut pos = p.position_s().min(dur);
                                    ui.label(
                                        num(
                                            ui,
                                            format!(
                                                "{} / {}",
                                                db::duration(pos),
                                                db::duration(dur)
                                            ),
                                            11.0,
                                        )
                                        .color(dim(ui)),
                                    );
                                    let w = (ui.available_width() - 220.0).max(160.0);
                                    let resp = ui.add_sized(
                                        [w, 18.0],
                                        egui::Slider::new(&mut pos, 0.0..=dur)
                                            .show_value(false)
                                            .trailing_fill(true),
                                    );
                                    if resp.dragged() || resp.clicked() {
                                        seek_video = Some(pos);
                                    }
                                    icon_mark(ui, Icon::Volume, 18.0);
                                    let mut vol = p.volume();
                                    if ui
                                        .add_sized(
                                            [90.0, 18.0],
                                            egui::Slider::new(&mut vol, 0.0..=1.0)
                                                .show_value(false),
                                        )
                                        .changed()
                                    {
                                        volume_video = Some(vol);
                                    }
                                    if !p.has_audio() {
                                        ui.label(
                                            egui::RichText::new(t(lang, "no device"))
                                                .size(11.0)
                                                .color(dim(ui)),
                                        );
                                    }
                                }
                                if video_active
                                    && ui
                                        .add(WordButton::picked(
                                            Icon::Stop,
                                            t(lang, "Stop the video"),
                                            true,
                                        ))
                                        .on_hover_text(t(
                                            lang,
                                            "stop and go back to the poster frame",
                                        ))
                                        .clicked()
                                {
                                    stop_video = true;
                                }
                            } else {
                                if ui
                                    .add(WordButton::picked(
                                        Icon::Slideshow,
                                        if v.slideshow {
                                            t(lang, "Stop the slideshow")
                                        } else {
                                            t(lang, "Slideshow")
                                        },
                                        v.slideshow,
                                    ))
                                    .on_hover_text(t(
                                        lang,
                                        "space — start/stop; walks the current list",
                                    ))
                                    .clicked()
                                {
                                    new_slideshow = !v.slideshow;
                                }
                                ui.label(
                                    egui::RichText::new(t(lang, "interval:")).size(11.0).color(dim(ui)),
                                );
                                for secs in [3u64, 5, 10] {
                                    if ui
                                        .selectable_label(
                                            v.interval_s == secs,
                                            i18n::seconds(lang, secs),
                                        )
                                        .clicked()
                                    {
                                        new_interval = secs;
                                    }
                                }
                            }
                        });
                        // The series of the day: the neighbours with their position in it.
                        if strip_h > 0.0 {
                            goto = draw_series_strip(
                                ui,
                                v.day.as_deref(),
                                &v.series,
                                v.idx,
                                &self.textures,
                                lang,
                            );
                        }
                    },
                );
                if insp_w > 0.0 {
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_width(RIGHT_W);
                        if let Some(focus) = &new_focus {
                            let (open, close_panel) = self.viewer_face_panel(ui, focus, id);
                            panel_open = open;
                            panel_close = close_panel;
                        } else if v.inspector {
                            panel_edge(ui, true);
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("viewer-card")
                                .auto_shrink([false, false])
                                .show(ui, |ui| self.file_card(ui, Some(id)));
                        }
                    });
                }
            });
        });
        if resp.backdrop_response.clicked() {
            close = true;
        }
        v.zoom = new_zoom;
        v.pan = new_pan;
        v.show_text = new_text;
        v.rotation = new_rotation;
        v.inspector = new_inspector;
        if v.slideshow != new_slideshow {
            v.last_advance = std::time::Instant::now();
        }
        v.slideshow = new_slideshow;
        v.interval_s = new_interval;
        v.show_faces = new_show_faces;
        if !v.show_faces || panel_close {
            new_focus = None;
        }
        v.face_focus = new_focus;
        if open_video {
            match tools::open_path(Path::new(&f.path)) {
                Ok(()) => {
                    self.status = format!(
                        "{}: {}",
                        t(lang, "opening in the system player"),
                        f.path
                    )
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "cannot open")),
            }
        }
        if let Some(p) = self.video.as_ref() {
            if toggle_video {
                p.toggle();
            }
            if let Some(t) = seek_video {
                p.seek(t);
            }
            if let Some(v) = volume_video {
                p.set_volume(v);
            }
        }
        if stop_video {
            self.stop_video();
        }
        if start_video {
            self.start_video_playback(&f);
        }
        if video_copy_reason
            && let Some(err) = self.video_error.as_ref()
        {
            ctx.copy_text(err.reason.clone());
            self.status = t(lang, "the reason is copied").into();
        }
        if video_system {
            match tools::open_path(Path::new(&f.path)) {
                Ok(()) => {
                    self.status = format!(
                        "{}: {}",
                        t(lang, "opening in the system player"),
                        f.path
                    )
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "cannot open")),
            }
        }
        if video_ffplay {
            match tools::ffplay(&self.settings.tools, Path::new(&f.path)) {
                Ok(child) => {
                    self.video_child = Some(child);
                    self.status = t(lang, "ffplay in its own window").into();
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "ffplay did not start")),
            }
        }
        // The ←/→ buttons page after the drawing: the frame of the new file comes next frame.
        if step_click != 0 {
            self.viewer_step(&mut v, step_click);
            ctx.request_repaint();
        }
        // A click in the series strip opens that file at once.
        if let Some(idx) = goto {
            self.viewer_goto(&mut v, idx);
            ctx.request_repaint();
        }
        // A photo picked in the face panel opens in place when the walk holds it, otherwise the
        // viewer is rebuilt around it (M22.28).
        if let Some(fid) = panel_open {
            match v.ids.iter().position(|&x| x == fid) {
                Some(idx) => {
                    self.viewer_goto(&mut v, idx);
                    ctx.request_repaint();
                }
                None => reopen = Some(fid),
            }
        }
        if let Some(fid) = reopen {
            self.open_viewer(fid);
            return;
        }
        if close {
            self.stop_video();
            self.viewer = None;
            self.viewer_tex = None;
            self.viewer_faces = None;
        } else {
            self.request_around(&v.ids, v.idx);
            self.viewer = Some(v);
        }
    }

    /// The right panel of the full screen: every photo that carries the picked face, oldest
    /// first (M22.28). A click on a row opens that photo; the "×" in the band closes the panel.
    /// Returns the photo picked in the list and whether the band asked to close.
    fn viewer_face_panel(
        &mut self,
        ui: &mut egui::Ui,
        focus: &FaceFocus,
        current: i64,
    ) -> (Option<i64>, bool) {
        let lang = self.settings.lang;
        let th = theme(ui);
        panel_edge(ui, true);
        let w = ui.available_width();
        let (band, _) = ui.allocate_exact_size(egui::vec2(w, PANEL_HEAD_H), egui::Sense::hover());
        ui.painter().rect_filled(band, 0.0, th.card);
        ui.painter().hline(
            band.x_range(),
            band.bottom() - 0.5,
            egui::Stroke::new(1.0, th.border),
        );
        let mut close = false;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(band.shrink2(egui::vec2(PANEL_PAD, 0.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    icon_mark(ui, Icon::Face, 14.0);
                    let name = if focus.label.is_empty() {
                        t(lang, "face")
                    } else {
                        focus.label.as_str()
                    };
                    ui.label(egui::RichText::new(name).size(12.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 22.0, t(lang, "close the face panel"))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            },
        );
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let open = egui::Frame::NONE
            .inner_margin(egui::Margin::same(PANEL_PAD as i8))
            .show(ui, |ui| {
                ui.label(
                    num(ui, i18n::count(lang, focus.file_ids.len(), "photo"), 11.0)
                        .color(dim(ui)),
                );
                if focus.cluster_id.is_none() {
                    ui.label(
                        egui::RichText::new(t(lang, "This face is not in a group yet."))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                }
                ui.add_space(6.0);
                let rows: Vec<db::FileRow> = focus
                    .file_ids
                    .iter()
                    .filter_map(|id| {
                        self.items
                            .iter()
                            .chain(self.trash_items.iter())
                            .find(|r| r.id == *id)
                            .cloned()
                    })
                    .collect();
                let mut open = None;
                egui::ScrollArea::vertical()
                    .id_salt("viewer-face-photos")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for f in &rows {
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 56.0),
                                egui::Sense::click(),
                            );
                            ui.painter().rect_filled(rect, 4.0, th.card);
                            let p = ui.painter().with_clip_rect(rect.shrink(1.0));
                            let thumb = egui::Rect::from_min_size(
                                rect.min + egui::vec2(4.0, 4.0),
                                egui::vec2(64.0, 48.0),
                            );
                            if !self.textures.contains_key(&f.id)
                                && !self.missing.contains(&f.id)
                            {
                                let loaded = f.thumb.as_ref().and_then(|rel| {
                                    load_texture(
                                        ui.ctx(),
                                        &self.thumbs_dir.join(rel),
                                        &format!("t{}", f.id),
                                    )
                                });
                                match loaded {
                                    Some(t) => {
                                        self.textures.insert(f.id, t);
                                    }
                                    None => {
                                        self.missing.insert(f.id);
                                    }
                                }
                            }
                            if let Some(t) = self.textures.get(&f.id) {
                                p.image(
                                    t.id(),
                                    fit_rect(thumb, t.size_vec2()),
                                    uv,
                                    egui::Color32::WHITE,
                                );
                                // The tone under the cut corners is the card the row lies on.
                                round_preview(ui, thumb, 4.0, th.card, false);
                            }
                            let text_x = thumb.right() + 8.0;
                            let name = file_name(&f.path);
                            p.text(
                                egui::pos2(text_x, rect.top() + 6.0),
                                egui::Align2::LEFT_TOP,
                                name.clone(),
                                egui::FontId::proportional(12.0),
                                th.text_med,
                            );
                            let date = f
                                .taken_at
                                .as_deref()
                                .map(|d| d.chars().take(10).collect::<String>())
                                .unwrap_or_else(|| t(lang, "no date").to_string());
                            p.text(
                                egui::pos2(text_x, rect.top() + 24.0),
                                egui::Align2::LEFT_TOP,
                                date,
                                egui::FontId::monospace(10.0),
                                th.text_dim,
                            );
                            p.text(
                                egui::pos2(text_x, rect.top() + 38.0),
                                egui::Align2::LEFT_TOP,
                                db::human_in(lang, f.size),
                                egui::FontId::monospace(10.0),
                                th.text_dim,
                            );
                            if f.id == current {
                                ui.painter().rect_stroke(
                                    rect,
                                    4.0,
                                    egui::Stroke::new(1.5, accent(ui)),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let resp = resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(name);
                            if resp.clicked() {
                                open = Some(f.id);
                            }
                        }
                    });
                open
            })
            .inner;
        (open, close)
    }

    /// One pass over the programs: the version, the file found, the source. Run on reload and on save.
    /// The same pass fills `tools_missing` (M26.2), so the warning mark of the status bar costs no
    /// second launch of the programs: a register that does not start is missing.
    fn refresh_tool_states(&mut self) {
        let lang = self.settings.lang;
        let mut missing = Vec::new();
        self.tool_states = tools::ALL.iter().map(|&tool| {
            let where_ = match self.settings.tools.locate(tool) {
                Some(p) => format!(
                    "{} ({})",
                    p.display(),
                    self.settings.tools.source(tool, lang)
                ),
                None => format!(
                    "{} ({})",
                    self.settings.tools.program(tool),
                    self.settings.tools.source(tool, lang)
                ),
            };
            match self.settings.tools.version(tool) {
                Ok(v) => format!(
                    "{} · {where_} · {}",
                    short_version(&v),
                    tool.purpose(lang)
                ),
                Err(e) => {
                    missing.push(tool);
                    format!(
                        "{}: {e:#} · {where_} · {}",
                        t(lang, "does not work"),
                        tool.purpose(lang)
                    )
                }
            }
        }).collect();
        self.tools_missing = missing;
    }

    /// The path to a program is saved only after a successful version launch.
    /// The error stays in the status bar (at the bottom of the window), not in the console.
    fn apply_tools(&mut self) {
        let lang = self.settings.lang;
        let mut problems = Vec::new();
        let mut checked = Vec::new();
        for tool in tools::ALL {
            if !self.tools_input.configured(tool) {
                continue;
            }
            match self.tools_input.version(tool) {
                Ok(v) => checked.push(format!("{} {}", tool.name(), short_version(&v))),
                Err(e) => problems.push(format!("{e:#}")),
            }
        }
        if !problems.is_empty() {
            self.status = format!(
                "{}: {}",
                t(lang, "programs not saved"),
                problems.join("; ")
            );
            return;
        }
        self.settings.tools = self.tools_input.clone();
        self.save_settings();
        self.tesseract = self.settings.tools.probe(Tool::Tesseract);
        self.refresh_tool_states();
        self.status = if checked.is_empty() {
            t(lang, "programs: all taken from PATH").into()
        } else {
            format!(
                "{}: {}",
                t(lang, "programs saved and checked"),
                checked.join(", ")
            )
        };
    }

    /// "Find the programs" (M26.3): one press instead of typing paths. The search and the version
    /// launches run off the UI thread, because each candidate is a started process; nothing is
    /// installed or downloaded, and a missing program does not stop the others.
    fn start_find_tools(&mut self) {
        if self.tool_search_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        self.status = t(lang, "looking for the programs…").into();
        let input = self.tools_input.clone();
        let (tx, rx) = mpsc::channel();
        self.tool_search_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(tools::find_all(&input));
        });
    }

    /// The outcome of the search: the paths are saved and checked as "Check and save" saves them,
    /// so the found programs work in the same frame. The per-program report stays for the pane, and
    /// the warning mark of the status bar follows the same verdict.
    fn apply_tool_search(&mut self, found: tools::Search) {
        let lang = self.settings.lang;
        self.tools_input = found.tools.clone();
        self.settings.tools = found.tools.clone();
        self.save_settings();
        self.tesseract = found.rows.iter().find_map(|row| match row {
            tools::Found::Works {
                tool: Tool::Tesseract,
                version,
                ..
            } => Some(version.clone()),
            _ => None,
        });
        self.refresh_tool_states();
        let missing = found.missing();
        self.status = if missing.is_empty() {
            i18n::fill(
                lang,
                "the programs are found: {} of {}",
                &[found.works().to_string(), found.rows.len().to_string()],
            )
        } else {
            i18n::fill(lang, "not found: {}", &[missing.join(", ")])
        };
        self.tool_search = Some(found);
    }

    /// The "Find the programs" button with the report of the last press (M26.3). Shared by
    /// "External programs" and "Text on photos": one search covers all three programs.
    fn find_tools_row(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let running = self.tool_search_rx.is_some();
        let pressed = ui
            .add_enabled(
                !running,
                WordButton::new(Icon::Search, t(lang, "Find the programs")),
            )
            .on_hover_text(t(
                lang,
                "looks in PATH and in the usual places of the system; an empty field is filled, a path you set is checked and never overwritten",
            ))
            .clicked();
        if pressed {
            self.start_find_tools();
        }
        let Some(found) = self.tool_search.clone() else {
            return;
        };
        if running {
            return;
        }
        ui.add_space(4.0);
        for row in &found.rows {
            let (text, ok) = match row {
                tools::Found::Works { tool, version, path } => (
                    i18n::fill(
                        lang,
                        "found {} {} at {}",
                        &[
                            tool.name().to_string(),
                            version_number(version, *tool),
                            path.display().to_string(),
                        ],
                    ),
                    true,
                ),
                tools::Found::Broken { tool, path, error } => (
                    i18n::fill(
                        lang,
                        "found {} at {}, but it does not start: {}",
                        &[
                            tool.name().to_string(),
                            path.display().to_string(),
                            error.clone(),
                        ],
                    ),
                    false,
                ),
                tools::Found::Missing { tool } => (
                    i18n::fill(lang, "not found: {}", &[tool.name().to_string()]),
                    false,
                ),
            };
            let colour = if ok { dim(ui) } else { theme(ui).danger };
            ui.add(egui::Label::new(egui::RichText::new(text).size(11.0).color(colour)).wrap());
        }
        if found.works() == found.rows.len() {
            return;
        }
        // Nothing is installed by the app: the command of the running system is named, the same
        // lines the warning dialog of M26.2 shows, and the press repeats after the install.
        ui.add_space(4.0);
        self.install_hint(ui);
        ui.label(
            egui::RichText::new(t(
                lang,
                "press “Find the programs” again after installing",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }

    fn start_download(&mut self) {
        let lang = self.settings.lang;
        if self.download_rx.is_some() || !self.download_consent {
            return;
        }
        let settings = self.settings.clone();
        let requested = settings.model_id.clone();
        let progress = Arc::new(Progress::default());
        self.download_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.download_rx = Some(rx);
        self.status = t(lang, "downloading a model: weights only, no user data").into();
        std::thread::spawn(move || {
            let r = embed::download_model(&settings, &requested, true, Some(progress));
            let _ = tx.send(r);
        });
    }

    /// The only place where the tile order is decided (M17).
    /// In a semantic search the search sets the order, otherwise `settings.grid_sort` does.
    /// The key is total and stable: the date (or the name or size), then `id`, so equal dates
    /// are not reshuffled between frames. The grid, the full screen and the selection (M18)
    /// take their order only from here.
    fn ordered(&self, visible: &[usize]) -> Vec<usize> {
        let mut out = visible.to_vec();
        if self.semantic_hits.is_some() {
            // `filtered()` has already given the indices in descending similarity.
            return out;
        }
        let items = &self.items;
        match self.settings.grid_sort {
            db::GridSort::DateDesc => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                cmp_date_none_last(ra.taken_at.as_deref(), rb.taken_at.as_deref(), true)
                    .then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::DateAsc => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                cmp_date_none_last(ra.taken_at.as_deref(), rb.taken_at.as_deref(), false)
                    .then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::Name => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                file_name(&ra.path)
                    .to_lowercase()
                    .cmp(&file_name(&rb.path).to_lowercase())
                    .then(ra.path.cmp(&rb.path))
                    .then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::SizeDesc => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                rb.size.cmp(&ra.size).then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::Album => {
                // Album order is data (M19). Outside an open album or in the temporary "All files"
                // look it reads as the date ↓.
                if self.view == View::Albums
                    && self.album_selected.is_some()
                    && !self.album_browse_all
                {
                    let rank: HashMap<i64, usize> = self
                        .album_files
                        .iter()
                        .enumerate()
                        .map(|(n, id)| (*id, n))
                        .collect();
                    out.sort_by_key(|&i| {
                        (rank.get(&items[i].id).copied().unwrap_or(usize::MAX), items[i].id)
                    });
                } else {
                    out.sort_by(|&a, &b| {
                        let (ra, rb) = (&items[a], &items[b]);
                        cmp_date_none_last(
                            ra.taken_at.as_deref(),
                            rb.taken_at.as_deref(),
                            true,
                        )
                        .then(ra.id.cmp(&rb.id))
                    });
                }
            }
        }
        out
    }

    /// The current set of files the selection lives in (M18).
    pub(crate) fn pick_scope_now(&self) -> PickScope {
        PickScope {
            view: self.view,
            query: self.query.trim().to_lowercase(),
            catalog: self.catalog_scope.clone(),
            kind: self.kind_filter,
            tags: self.tag_filters.clone(),
            year: self.year_filter.clone(),
            no_date: self.only_no_date,
            no_preview: self.only_no_preview,
            hits: self.semantic_hits.as_ref().map(|h| h.len()),
            sort: self.settings.grid_sort,
            layout: self.settings.grid_layout,
            album: self.album_selected,
            browse_all: self.album_browse_all,
        }
    }

    /// A change of the view, filter, query, search or order clears the selection: an action
    /// must not touch files that are no longer on the screen. The status bar says why (M18).
    fn sync_pick_scope(&mut self) {
        let lang = self.settings.lang;
        let now = self.pick_scope_now();
        if now == self.pick_scope {
            return;
        }
        let reason = if now.view != self.pick_scope.view {
            t(lang, "the view changed")
        } else if now.catalog != self.pick_scope.catalog {
            t(lang, "the catalog changed")
        } else if now.query != self.pick_scope.query {
            t(lang, "the folder and date filter changed")
        } else if now.kind != self.pick_scope.kind {
            t(lang, "the photo and video filter changed")
        } else if now.tags != self.pick_scope.tags {
            t(lang, "the tag filter changed")
        } else if now.year != self.pick_scope.year {
            t(lang, "the year filter changed")
        } else if now.no_date != self.pick_scope.no_date
            || now.no_preview != self.pick_scope.no_preview
        {
            t(lang, "the no-date and no-preview filters changed")
        } else if now.hits != self.pick_scope.hits {
            t(lang, "the search changed")
        } else if now.album != self.pick_scope.album {
            if now.album.is_none() {
                t(lang, "the album was closed")
            } else {
                t(lang, "another album was opened")
            }
        } else if now.browse_all != self.pick_scope.browse_all {
            t(lang, "the grid of the album changed")
        } else {
            t(lang, "the order changed")
        };
        self.pick_scope = now;
        self.clear_picked(&i18n::fill(lang, "the selection is cleared: {}", &[reason.to_string()]));
    }

    /// Clear the selection. The fact goes to the status bar only if there was something to
    /// clear: otherwise the action stays silent and does not overwrite someone else's message.
    fn clear_picked(&mut self, message: &str) {
        if self.picked.is_empty() {
            return;
        }
        self.picked.clear();
        self.pick_anchor = None;
        self.status = message.to_string();
    }

    /// Select one file: it is also the last one selected for the inspector.
    fn select_one(&mut self, id: i64) {
        self.selected = Some(id);
        self.picked.clear();
        self.picked.insert(id);
        self.pick_anchor = Some(id);
    }

    /// A click on a tile: a plain one selects one, Ctrl adds or removes, Shift takes a range
    /// in the current grid order (`order` — the ids in the order of `App::ordered`).
    fn pick_clicked(&mut self, id: i64, click: PickClick, order: &[i64]) {
        let lang = self.settings.lang;
        match click {
            PickClick::Plain => self.select_one(id),
            PickClick::Toggle => {
                if !self.picked.remove(&id) {
                    self.picked.insert(id);
                }
                self.pick_anchor = Some(id);
                if self.picked.is_empty() {
                    self.selected = None;
                    self.status = t(lang, "the selection is cleared").into();
                } else {
                    // A removed tile is no longer "the last selected": take one of the remaining.
                    self.selected = if self.picked.contains(&id) {
                        Some(id)
                    } else {
                        self.picked.iter().next_back().copied()
                    };
                }
            }
            PickClick::Range => {
                let anchor = self.pick_anchor.unwrap_or(id);
                match (
                    order.iter().position(|&x| x == anchor),
                    order.iter().position(|&x| x == id),
                ) {
                    (Some(a), Some(b)) => {
                        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                        self.picked = order[lo..=hi].iter().copied().collect();
                        self.selected = Some(id);
                        // The anchor is not moved: the next Shift+click continues from it.
                    }
                    // The anchor is not in the current set (the filter changed) — a plain click.
                    _ => self.select_one(id),
                }
            }
        }
    }

    /// "Select all": only what is visible now (filter, search and order come from `ordered`).
    fn pick_all(&mut self) {
        let order: Vec<i64> = self
            .ordered(&self.filtered())
            .iter()
            .map(|&i| self.items[i].id)
            .collect();
        let Some(first) = order.first().copied() else {
            return;
        };
        let bytes: i64 = self
            .items
            .iter()
            .filter(|r| order.contains(&r.id))
            .map(|r| r.size)
            .sum();
        self.picked = order.iter().copied().collect();
        self.pick_anchor = Some(first);
        if !self.selected.is_some_and(|id| self.picked.contains(&id)) {
            self.selected = Some(first);
        }
        let lang = self.settings.lang;
        self.status = i18n::fill(
            lang,
            "{} selected · {}",
            &[
                self.picked.len().to_string(),
                db::human_in(self.settings.lang, bytes),
            ],
        );
    }

    /// Esc clears the selection, Ctrl+A takes what was found — only in the grid, when the
    /// keyboard is not taken by an input field and no dialog or full screen is open.
    fn pick_keys(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let modal = self.viewer.is_some()
            || self.settings_open
            || self.roots_open
            || self.picker_open
            || self.storage_confirm.is_some()
            || self.trash_confirm;
        let grid_active = self.view == View::Grid
            || (self.view == View::Albums && self.album_selected.is_some());
        if modal || !grid_active || ctx.text_edit_focused() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.clear_picked(t(lang, "the selection is cleared"));
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
            self.pick_all();
        }
    }

    /// How the file grid is shown. On the Albums screen the "Cards / List" switch of the album
    /// control row drives the photos too, so one switch changes the album cards and its snapshots
    /// (M22.23); everywhere else the cell view of the ribbon decides.
    fn grid_cell_style(&self) -> db::CellStyle {
        if self.view == View::Albums {
            if self.settings.album_list {
                db::CellStyle::List
            } else {
                db::CellStyle::Tiles
            }
        } else {
            self.settings.cell_style
        }
    }

    fn filtered(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        let album_scope = self.view == View::Albums
            && self.album_selected.is_some()
            && !self.album_browse_all;
        let mut out: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, r)| !album_scope || self.album_set.contains(&r.id))
            .filter(|(_, r)| match self.kind_filter {
                KindFilter::All => true,
                KindFilter::Images => r.kind == "image",
                KindFilter::Videos => r.kind == "video",
            })
            .filter(|(_, r)| {
                q.is_empty()
                    || r.path.to_lowercase().contains(&q)
                    || r.taken_at.clone().unwrap_or_default().contains(&q)
            })
            .filter(|(_, r)| match &self.year_filter {
                None => true,
                Some(pick) => pick.matches(r.taken_at.as_deref()),
            })
            .filter(|(_, r)| !self.only_no_date || r.taken_at.is_none())
            .filter(|(_, r)| !self.only_no_preview || self.has_no_preview(r))
            .filter(|(_, r)| {
                self.tag_filters.iter().all(|want| {
                    self.user_tags
                        .get(&r.id)
                        .is_some_and(|tags| tags.iter().any(|t| t == want))
                        || self.tags.get(&r.id).is_some_and(|t| {
                            embed::tag_above(t, want, self.tag_threshold(want))
                        })
                })
            })
            .map(|(i, _)| i)
            .collect();
        if let Some(hits) = &self.semantic_hits {
            let rank: HashMap<i64, usize> =
                hits.iter().enumerate().map(|(n, id)| (*id, n)).collect();
            out.retain(|&i| rank.contains_key(&self.items[i].id));
            out.sort_by_key(|&i| rank.get(&self.items[i].id).copied().unwrap_or(usize::MAX));
        }
        out
    }

    /// Whether this file has no preview (M25.4): either the index never built one, or the preview
    /// it names is no longer on disk.
    pub(crate) fn has_no_preview(&self, r: &db::FileRow) -> bool {
        r.thumb.is_none() || self.previews_missing.contains(&r.id)
    }

    /// The files whose preview is recorded but missing on disk. Read once per `reload`, so the
    /// filter does not stat the cache on every frame (M25.4).
    fn refresh_missing_previews(&mut self) {
        let thumbs = self.thumbs_dir.clone();
        self.previews_missing = self
            .items
            .iter()
            .filter(|r| {
                r.thumb
                    .as_deref()
                    .is_some_and(|rel| !thumbs.join(rel).exists())
            })
            .map(|r| r.id)
            .collect();
    }

    pub(crate) fn start_embed(&mut self) {
        let lang = self.settings.lang;
        if self.embed_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.embed_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.embed_rx = Some(rx);
        self.status = t(lang, "CLIP: computing the embeddings and the tags…").into();
        std::thread::spawn(move || {
            let r = embed::embed_and_retag(&db_path, 8, 8, Some(progress));
            let _ = tx.send(r);
        });
    }


    /// `Some(id)` — this photo only (the main action), `None` — a batch pass over the candidates.
    pub(crate) fn start_ocr(&mut self, file: Option<i64>) {
        let lang = self.settings.lang;
        if self.ocr_rx.is_some() || self.tesseract.is_none() {
            return;
        }
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.ocr_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.ocr_rx = Some(rx);
        self.status = match file {
            Some(id) => {
                let name = self
                    .items
                    .iter()
                    .find(|r| r.id == id)
                    .and_then(|r| {
                        Path::new(&r.path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| t(lang, "the selected photo").into());
                i18n::fill(lang, "OCR: recognizing the text of {}…", &[name])
            }
            None => i18n::fill(lang, "OCR: a batch pass over {} candidates…", &[self.ocr_candidates.to_string()]),
        };
        std::thread::spawn(move || {
            let r = match file {
                Some(id) => ocr::run_files(&db_path, &[id], Some(progress)),
                None => {
                    let jobs = std::thread::available_parallelism()
                        .map(|n| n.get())
                        .unwrap_or(4)
                        .clamp(2, 8);
                    ocr::run(&db_path, jobs, false, Some(progress))
                }
            };
            let _ = tx.send(r);
        });
    }

    pub(crate) fn start_search(&mut self) {
        let lang = self.settings.lang;
        let q = self.semantic_query.trim().to_string();
        if q.is_empty() {
            self.semantic_hits = None;
            self.ocr_snippets.clear();
            return;
        }
        self.ocr_snippets.clear();
        if self.search_ocr {
            let t = std::time::Instant::now();
            let res = db::open(&self.db_path).and_then(|c| db::search_ocr(&c, &q, 200));
            match res {
                Ok(hits) => {
                    self.status = i18n::fill(lang, "text search “{}”: {} files in {} ms", &[q.to_string(), hits.len().to_string(), t.elapsed().as_millis().to_string()]);
                    self.ocr_snippets = hits.iter().cloned().collect();
                    self.semantic_hits = Some(hits.into_iter().map(|(id, _)| id).collect());
                }
                Err(e) => self.status = i18n::fill(lang, "the text search failed: {}", &[e.to_string()]),
            }
            return;
        }
        if !embed::model_present(&self.settings) {
            self.status = t(lang, "the word search is unavailable: the model is not downloaded (see the Settings)").into();
            return;
        }
        if let Some(model) = self.ml_model.as_mut() {
            let t = std::time::Instant::now();
            match embed::search(&self.db_path, model, &q, 200) {
                Ok(hits) => {
                    self.status = i18n::fill(lang, "word search “{}”: {} files in {} ms", &[q.to_string(), hits.len().to_string(), t.elapsed().as_millis().to_string()]);
                    self.semantic_hits = Some(hits.into_iter().map(|(id, _)| id).collect());
                }
                Err(e) => self.status = i18n::fill(lang, "the search failed: {}", &[e.to_string()]),
            }
            return;
        }
        if self.search_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::channel();
        self.search_rx = Some(rx);
        self.status = i18n::fill(lang, "CLIP: loading the model for the query “{}”…", std::slice::from_ref(&q));
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let res = embed::Model::load(&settings, 8).and_then(|mut model| {
                let hits = embed::search(&db_path, &mut model, &q, 200)?;
                let ms = t.elapsed().as_secs_f32() * 1000.0;
                Ok((model, hits, ms))
            });
            let _ = tx.send(res);
        });
    }

    fn start_faces(&mut self) {
        if self.face_rx.is_some() || !faces::model_present(&self.settings) {
            return;
        }
        let db_path = self.db_path.clone();
        let threshold = self.settings.face_threshold;
        let progress = Arc::new(Progress::default());
        self.face_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.face_rx = Some(rx);
        let lang = self.settings.lang;
        self.status = i18n::fill(
            lang,
            "faces: {} models, the threshold {}…",
            &[faces::MODEL_ID.to_string(), format!("{threshold:.2}")],
        );
        std::thread::spawn(move || {
            let jobs = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .clamp(2, 8);
            let r = faces::run(&db_path, jobs, threshold, Some(progress));
            let _ = tx.send(FaceReply::Scan(r));
        });
    }

    fn start_face_clusters(&mut self) {
        if self.face_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let threshold = self.settings.face_threshold;
        let (tx, rx) = mpsc::channel();
        self.face_rx = Some(rx);
        self.status = t(self.settings.lang, "people: rebuilding groups…").into();
        std::thread::spawn(move || {
            let r = faces::recluster(&db_path, threshold);
            let _ = tx.send(FaceReply::Cluster(r));
        });
    }

    /// One face leaves the open group into a new one (M26.10). The screen stays where it was:
    /// the open group is never switched to the new one, and a group the split left empty simply
    /// disappears from the list. `open` is the selection at the moment of the click.
    fn split_face_keeping_view(&mut self, face_id: i64, open: Option<i64>) {
        let lang = self.settings.lang;
        match faces::split(&self.db_path, face_id) {
            Ok(_cid) => {
                self.reload();
                self.status = if open.is_some() && self.face_selected_cluster.is_none() {
                    t(lang, "the face is in a new group; the group was left empty").into()
                } else {
                    t(lang, "the face is in a new group; the screen stays here").into()
                };
            }
            Err(e) => self.status = format!("{}: {e:#}", t(lang, "face not split off")),
        }
    }

    /// Count what the matching sliders would propose (M26.16): the same step as a rebuild's last
    /// phase, in dry-run mode, off the UI thread. It reads the DB and writes nothing.
    fn start_face_plan(&mut self) {
        if self.face_plan_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::channel();
        self.face_plan_rx = Some(rx);
        self.face_plan = None;
        self.face_plan_at = Some((settings.face_match, settings.face_match_margin));
        std::thread::spawn(move || {
            let _ = tx.send(faces::plan_named(&db_path, &settings));
        });
    }

    /// Look for the named people only (M26.17): the cheap half of a rebuild, it rewrites the
    /// quarantine and moves no face. The groups stay as they are.
    fn start_face_match(&mut self) {
        if self.face_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let settings = self.settings.clone();
        let lang = self.settings.lang;
        let (tx, rx) = mpsc::channel();
        self.face_rx = Some(rx);
        self.status = t(lang, "looking for the named people…").into();
        std::thread::spawn(move || {
            let _ = tx.send(FaceReply::Match(faces::match_named(&db_path, &settings)));
        });
    }

    /// The owner answered the quarantine (M26.17): confirmed faces join the person they resemble
    /// and are pinned, turned-down ones stay where they are and are pinned too. Rows only.
    fn answer_quarantine(&mut self, face_ids: &[i64], confirm: bool) {
        let lang = self.settings.lang;
        let result = if confirm {
            faces::confirm_matches(&self.db_path, face_ids)
        } else {
            faces::reject_matches(&self.db_path, face_ids)
        };
        match result {
            Ok(n) => {
                self.face_plan_at = None;
                self.reload();
                self.status = faces::answer_report(lang, n, confirm);
            }
            Err(e) => {
                self.status = format!(
                    "{}: {e:#}",
                    t(
                        lang,
                        if confirm {
                            "the faces are not confirmed"
                        } else {
                            "the faces are not turned down"
                        }
                    )
                )
            }
        }
    }

    /// Every ticked face leaves the open group into its own new one, in one DB action (M26.10):
    /// the ticks clear, the group stays open and the status says how many left.
    fn split_picked_keeping_view(&mut self, open: Option<i64>) {
        let ids: Vec<i64> = self.face_picked.iter().copied().collect();
        let lang = self.settings.lang;
        match faces::split_many(&self.db_path, &ids) {
            Ok(out) => {
                self.face_picked.clear();
                self.reload();
                let stayed = open.is_none() || self.face_selected_cluster == open;
                self.status = if out.missing > 0 {
                    i18n::fill(
                        lang,
                        "{} faces are in new groups; {} not found",
                        &[out.moved.to_string(), out.missing.to_string()],
                    )
                } else if stayed {
                    i18n::fill(
                        lang,
                        "{} faces left the group; the screen stays here",
                        &[out.moved.to_string()],
                    )
                } else {
                    i18n::fill(
                        lang,
                        "{} faces left the group and it was left empty",
                        &[out.moved.to_string()],
                    )
                };
            }
            Err(e) => self.status = format!("{}: {e:#}", t(lang, "faces not split off")),
        }
    }

    fn start_face_download(&mut self) {
        if self.face_download_rx.is_some() || !self.face_download_consent {
            return;
        }
        let settings = self.settings.clone();
        let progress = Arc::new(Progress::default());
        self.face_download_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.face_download_rx = Some(rx);
        self.status = t(
            self.settings.lang,
            "downloading the face model: weights only, no photos",
        )
        .into();
        std::thread::spawn(move || {
            let r = faces::download_model(&settings, true, Some(progress));
            let _ = tx.send(r);
        });
    }

    pub(crate) fn start_index(&mut self) {
        let roots = self.roots.clone();
        self.index_roots(roots);
    }

    /// Index exactly these catalogs (M26.7): "Re-index" of the catalog menu passes every root and
    /// "Index this catalog" of the folder list passes one. Paths are typed nowhere any more — the
    /// picker and the folder list own them.
    fn index_roots(&mut self, roots: Vec<String>) {
        let lang = self.settings.lang;
        let mut roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
        if roots.is_empty() {
            self.status = t(
                lang,
                "connect a catalog first: the “+” above the catalog pill, or “Connect a catalog…” in its menu",
            )
            .into();
            return;
        }
        // A switched-off folder is skipped: no new rows, and switching it back on needs no pass
        // because the rows are still there (M26.1).
        let closed: Vec<String> = roots
            .iter()
            .filter(|r| self.settings.root_off(&r.to_string_lossy()))
            .map(|r| r.display().to_string())
            .collect();
        roots.retain(|r| !self.settings.root_off(&r.to_string_lossy()));
        if roots.is_empty() {
            self.status = i18n::fill(
                lang,
                "every folder is switched off: {} — switch one on in the folder list",
                &[closed.join(", ")],
            );
            return;
        }
        let missing: Vec<String> = roots
            .iter()
            .filter(|r| !r.is_dir())
            .map(|r| r.display().to_string())
            .collect();
        roots.retain(|r| r.is_dir());
        if roots.is_empty() {
            self.status = i18n::fill(lang, "not a folder: {}", &[missing.join(", ").to_string()]);
            return;
        }
        let db_path = self.db_path.clone();
        let tools = self.settings.tools.clone();
        let jobs = self.settings.index_jobs;
        let lang = self.settings.lang;
        let progress = Arc::new(Progress::default());
        self.progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.status = if roots.len() == 1 {
            i18n::fill(lang, "indexing {}…", &[roots[0].display().to_string()])
        } else {
            i18n::fill(lang, "indexing {} folders…", &[roots.len().to_string()])
        };
        if !missing.is_empty() {
            self.status.push_str(&i18n::fill(lang, " (skipped: {})", &[missing.join(", ").to_string()]));
        }
        if !closed.is_empty() {
            self.status.push_str(&i18n::fill(
                lang,
                " (switched off: {})",
                &[closed.join(", ")],
            ));
        }
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let mut total = 0usize;
            let mut indexed = 0usize;
            let mut skipped = 0usize;
            let mut errors = missing.len();
            let mut bytes = 0i64;
            let mut cancelled = false;
            for root in roots {
                progress.reset();
                match index::run(&root, jobs, &db_path, &tools, lang, Some(progress.clone())) {
                    Ok(st) => {
                        total += st.total;
                        indexed += st.indexed;
                        skipped += st.skipped;
                        errors += st.errors;
                        bytes += st.bytes;
                        cancelled |= st.cancelled;
                        if st.cancelled {
                            break;
                        }
                    }
                    Err(e) => {
                        errors += 1;
                        eprintln!(
                            "{}",
                            i18n::fill(
                                lang,
                                "indexing {}: {}",
                                &[root.display().to_string(), e.to_string()],
                            )
                        );
                    }
                }
            }
            let _ = tx.send(Ok(index::Stats {
                total,
                indexed,
                skipped,
                errors,
                bytes,
                seconds: t0.elapsed().as_secs_f64(),
                cancelled,
                lang,
            }));
        });
    }
}


/// A short version caption: the first line and the first three words ("ffmpeg version 9.0.2").
fn short_version(line: &str) -> String {
    line.split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The version alone, for the report of "Find the programs" (M26.3): the first line of the
/// program's report without its own name and the word "version" — `ffmpeg version 6.1.2
/// Copyright …` becomes `6.1.2` and `tesseract 5.3.4-1` becomes `5.3.4-1`.
fn version_number(line: &str, tool: tools::Tool) -> String {
    let short = short_version(line);
    let rest = short.strip_prefix(tool.name()).unwrap_or(&short).trim();
    rest.strip_prefix("version").unwrap_or(rest).trim().to_string()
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


/// The offset of a zoomed frame: the frame does not leave the edges of the area, and when it
/// is fitted (one of the sides is not bigger than the area) it is centred along that side.
fn clamp_pan(pan: egui::Vec2, image: egui::Vec2, area: egui::Rect) -> egui::Vec2 {
    let room = ((image - area.size()) / 2.0).max(egui::Vec2::ZERO);
    egui::vec2(pan.x.clamp(-room.x, room.x), pan.y.clamp(-room.y, room.y))
}


fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let m = month as i32 - 1 + delta;
    let y = year + m.div_euclid(12);
    let m = m.rem_euclid(12) as u32 + 1;
    (y.clamp(1900, 2199), m)
}

/// A date from `taken_at` (`YYYY-MM-DD[THH:MM]`) without a panic on garbage.
fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s.get(0..10)?, "%Y-%m-%d").ok()
}

/// The Monday of the week the date falls into.
fn monday_of(d: chrono::NaiveDate) -> chrono::NaiveDate {
    d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64)
}

#[allow(dead_code)] // the calendar's week and day layers of M25.11.
fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = shift_month(year, month, 1);
    let next = chrono::NaiveDate::from_ymd_opt(ny, nm, 1);
    let first = chrono::NaiveDate::from_ymd_opt(year, month, 1);
    match (first, next) {
        (Some(a), Some(b)) => (b - a).num_days() as u32,
        _ => 30,
    }
}

#[allow(dead_code)] // the calendar's week and day layers of M25.11.
fn first_weekday_monday(year: i32, month: u32) -> u32 {
    chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .map(|d| d.weekday().num_days_from_monday())
        .unwrap_or(0)
}

fn month_key(year: i32, month: u32) -> String {
    format!("{year:04}-{month:02}")
}

/// The nearest month in the direction of `delta` that has files.
/// Empty months are not shown: paging through them is pointless.
fn shift_to_file_month(
    months: &BTreeSet<String>,
    year: i32,
    month: u32,
    delta: i32,
) -> Option<(i32, u32)> {
    let mut cur = (year, month);
    for _ in 0..1200 {
        cur = shift_month(cur.0, cur.1, delta);
        if months.contains(&month_key(cur.0, cur.1)) {
            return Some(cur);
        }
    }
    None
}

/// The nearest month with files to the given one (backwards first, then forwards).
fn nearest_file_month(months: &BTreeSet<String>, year: i32, month: u32) -> Option<(i32, u32)> {
    for d in 0..1200 {
        let back = shift_month(year, month, -d);
        if months.contains(&month_key(back.0, back.1)) {
            return Some(back);
        }
        let forward = shift_month(year, month, d);
        if months.contains(&month_key(forward.0, forward.1)) {
            return Some(forward);
        }
    }
    None
}

/// A calendar cell: the card tone with a 1 px line while the cell holds files, the accent fill and
/// a 1 px accent frame while it is picked (the month, the day), nothing while it is empty — so the
/// archive's shape is visible without reading the numbers (M22.5). Returns the palette of the
/// frame, because the number, the counter and the bar inside are drawn in its tones.
fn cal_cell(ui: &egui::Ui, rect: egui::Rect, radius: f32, has_files: bool, picked: bool) -> Theme {
    let th = theme(ui);
    let corners = egui::CornerRadius::same(radius as u8);
    let (fill, stroke) = if picked {
        (th.accent_soft, egui::Stroke::new(1.0, th.accent))
    } else if has_files {
        (th.card, egui::Stroke::new(1.0, th.border))
    } else {
        // An empty cell keeps the panel tone instead of vanishing: the month stays a grid, and the
        // gaps of the archive are seen instead of searched for.
        (th.panel, egui::Stroke::NONE)
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, corners, fill);
    }
    if stroke != egui::Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, corners, stroke, egui::StrokeKind::Inside);
    }
    th
}

/// A card of the year or the month layer (M25.10): the mono lead, the name beside it, the counter
/// at the right edge, the first snapshot as a cover fitted whole, a volume bar against the fullest
/// card of the layer and the size at the right. One helper for both layers, so they cannot drift.
#[allow(clippy::too_many_arguments)]
fn paint_arch_card(
    ui: &egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells,
    items: &[db::FileRow],
    rect: egui::Rect,
    lead: &str,
    name: &str,
    count: usize,
    bytes: i64,
    first: Option<usize>,
    selected: bool,
    busiest: usize,
    lang: i18n::Lang,
) {
    let th = cal_cell(ui, rect.shrink(1.0), RADIUS_CARD, count > 0, selected);
    let r = rect.shrink(1.0);
    let pad = 8.0;
    // The lead is the mono index of a month ("01"); a year has none and its name starts at the edge.
    let name_x = if lead.is_empty() {
        r.left() + pad
    } else {
        ui.painter().text(
            egui::pos2(r.left() + pad, r.top() + 6.0),
            egui::Align2::LEFT_TOP,
            lead,
            egui::FontId::monospace(10.0),
            th.text_dim,
        );
        r.left() + pad + 18.0
    };
    // The counter keeps the right edge, so the name is cut to the room it leaves (M26.6): in a
    // 700 px window a month card is ~100 px wide and "September" used to run into its number.
    let count_color = if selected { th.accent } else { th.text_med };
    let count_galley = ui.painter().layout_no_wrap(
        format!("{count}"),
        egui::FontId::monospace(10.0),
        count_color,
    );
    let name_color = if selected {
        th.accent
    } else if count > 0 {
        th.text
    } else {
        th.text_dim
    };
    let name_room = (r.right() - pad - count_galley.size().x - 6.0 - name_x).max(12.0);
    let name_galley = caption_name(
        ui,
        name,
        egui::FontId::proportional(12.0),
        name_color,
        name_room,
    );
    ui.painter()
        .galley(egui::pos2(name_x, r.top() + 4.0), name_galley, name_color);
    let count_x = r.right() - pad - count_galley.size().x;
    ui.painter()
        .galley(egui::pos2(count_x, r.top() + 5.0), count_galley, count_color);
    // The cover: the first snapshot of the cell, fitted whole — a preview is never cropped.
    let cover = egui::Rect::from_min_max(
        egui::pos2(r.left() + pad, r.top() + 23.0),
        egui::pos2(r.right() - pad, r.bottom() - 17.0),
    );
    if cover.height() > 8.0 {
        ui.painter()
            .rect_filled(cover, egui::CornerRadius::same(RADIUS_CTRL as u8), th.canvas);
        if let Some(i) = first {
            paint_thumb(ui, ctx, cells, &items[i], cover);
        }
    }
    // The footer: the volume at the left edge and the size at the right one.
    let bar = egui::Rect::from_min_size(
        egui::pos2(r.left() + pad, r.bottom() - 9.0),
        egui::vec2(44.0, 4.0),
    );
    if count > 0 && busiest > 0 {
        cal_bar(ui, bar, count as f32 / busiest as f32);
        ui.painter().text(
            egui::pos2(r.right() - pad, r.bottom() - 5.0),
            egui::Align2::RIGHT_BOTTOM,
            db::human_in(lang, bytes),
            egui::FontId::monospace(10.0),
            th.text_dim,
        );
    }
}

/// The Mondays of the weeks that touch the month (M25.11): 4–6 of them, the first may start in the
/// previous month and the last may end in the next one.
fn weeks_of_month(year: i32, month: u32) -> Vec<chrono::NaiveDate> {
    let Some(first) = chrono::NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let last = first + chrono::Duration::days(days_in_month(year, month) as i64 - 1);
    let mut out = Vec::new();
    let mut monday = monday_of(first);
    while monday <= last {
        out.push(monday);
        monday += chrono::Duration::days(7);
    }
    out
}

/// The label of a week tile (M25.11): "12–18 May" inside one month, "28 Apr – 4 May" across two.
fn week_range(lang: i18n::Lang, monday: chrono::NaiveDate) -> String {
    let sunday = monday + chrono::Duration::days(6);
    if monday.month() == sunday.month() {
        format!(
            "{}–{} {}",
            monday.day(),
            sunday.day(),
            i18n::month_name(lang, monday.month() as usize)
        )
    } else {
        format!(
            "{} {} – {} {}",
            monday.day(),
            i18n::month_name(lang, monday.month() as usize),
            sunday.day(),
            i18n::month_name(lang, sunday.month() as usize)
        )
    }
}

/// The first and the last year that have files: "2024-05" keys of the calendar's month set
/// (M25.10). The years layer's arrows step inside this range, never into an empty year.
fn year_bounds(months: &BTreeSet<String>) -> (Option<i32>, Option<i32>) {
    let mut first: Option<i32> = None;
    let mut last: Option<i32> = None;
    for key in months {
        let Some(year) = key.get(0..4).and_then(|y| y.parse::<i32>().ok()) else {
            continue;
        };
        first = Some(first.map_or(year, |f| f.min(year)));
        last = Some(last.map_or(year, |l| l.max(year)));
    }
    (first, last)
}

/// The volume of a calendar cell as a bar: the share of the fullest month of the year or the
/// fullest day of the month — the mock-up's 4 px strip under the cell.
fn cal_bar(ui: &egui::Ui, rect: egui::Rect, share: f32) {
    let th = theme(ui);
    let corners = egui::CornerRadius::same(2);
    ui.painter().rect_filled(rect, corners, th.field);
    let w = rect.width() * share.clamp(0.0, 1.0);
    if w >= 1.0 {
        let filled = egui::Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        ui.painter().rect_filled(filled, corners, th.accent);
    }
}

/// The title of a day: "Wed, 01.05.2024"; a key that is not a date is shown as it is.
fn day_title(lang: i18n::Lang, key: &str) -> String {
    match parse_date(key) {
        Some(d) => format!(
            "{}, {}",
            i18n::weekday(lang, d.weekday().num_days_from_monday() as usize),
            d.format("%d.%m.%Y")
        ),
        None => key.to_string(),
    }
}

/// The heading of a day: the date at 14 px and its facts at 11 px in the numeric family — the same
/// words as a month heading, so the calendar and the grid speak alike.
fn day_heading(ui: &mut egui::Ui, title: &str, files: usize, bytes: i64, lang: i18n::Lang) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(14.0).strong());
        let facts = i18n::fill(
            lang,
            "· {}, {}",
            &[i18n::count(lang, files, "file"), db::human_in(lang, bytes)],
        );
        ui.label(num(ui, facts, 11.0).color(dim(ui)));
    });
    ui.add_space(4.0);
}



impl egui::Widget for WordButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let (w, h, icon_size, font) = self.size(ui);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
        #[cfg(test)]
        tests::note_target(&self.text, rect.intersect(ui.clip_rect()));
        let th = theme(ui);
        let visuals = if self.selected {
            ui.style().interact_selectable(&resp, true)
        } else {
            *ui.style().interact(&resp)
        };
        // Every role reads its tones from the palette, never from a literal colour.
        let (fill, stroke, color) = match self.kind {
            WordKind::Primary => (
                if resp.hovered() {
                    th.accent_hover
                } else {
                    th.accent
                },
                egui::Stroke::NONE,
                th.on_accent,
            ),
            WordKind::Danger => (
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0, th.danger),
                th.danger,
            ),
            WordKind::Normal if self.selected => (
                ui.visuals().selection.bg_fill,
                egui::Stroke::NONE,
                ui.visuals().selection.stroke.color,
            ),
            WordKind::Normal => (visuals.weak_bg_fill, visuals.bg_stroke, visuals.fg_stroke.color),
        };
        let color = if ui.is_enabled() {
            color
        } else {
            th.text_dim
        };
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect(
                rect,
                egui::CornerRadius::same(RADIUS_CTRL as u8),
                fill,
                stroke,
                egui::StrokeKind::Inside,
            );
            let pad = if self.small { 6.0 } else { 10.0 };
            let icon_c = egui::pos2(rect.left() + pad + icon_size * 0.5, rect.center().y);
            paint_icon(p, icon_c, icon_size * 0.34, self.icon, color);
            p.text(
                egui::pos2(icon_c.x + icon_size * 0.5 + 6.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &self.text,
                egui::FontId::proportional(font),
                color,
            );
        }
        if resp.hovered() && ui.is_enabled() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp
    }
}


/// One way to draw a frame in the full-screen viewer: 100% means fitted, more means
/// zoomed; a zoomed frame is dragged with the mouse (`pan`) and does not leave the edges
/// of the area (the wheel does not page the file).
/// `rot` turns the view by 90° steps, `faces` marks who is in the frame (M22.7) and makes every
/// box a target: a click lists the photos of that face (M22.28).
/// Returns the response of the frame area (a click on a video is play or pause) and the id of the
/// face clicked, if any.
fn draw_viewer_image(
    ui: &mut egui::Ui,
    frame: ViewerFrame<'_>,
    f: &FileRow,
    zoom: f32,
    pan: &mut egui::Vec2,
    size: egui::Vec2,
    lang: i18n::Lang,
) -> (egui::Response, Option<i64>) {
    let tex = frame.textures;
    let rot = frame.rot;
    let (area, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let mut resp = if f.kind == "video" {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    ui.painter()
        .rect_filled(area, 4.0, ui.visuals().extreme_bg_color);
    if let Some(t) = tex.video {
        // A playing frame: fitted into the area, without mush and without waiting.
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        p.image(
            t.id(),
            fit_rect(area.shrink(1.0), t.size_vec2()),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        if tex.paused {
            paint_play_overlay(ui, area, lang);
        }
        return (resp, None);
    }
    let mut shown: Option<(egui::Rect, egui::Rect)> = None;
    if let Some((tid, t)) = tex.full
        && *tid == f.id
    {
        let ts = rotated_size(t.size_vec2(), rot);
        let fit = (area.width() / ts.x).min(area.height() / ts.y);
        let size = ts * (fit * zoom);
        // A zoomed frame is dragged with the left button: without this, at a scale above 100%
        // only the centre was visible and a detail could not be examined.
        *pan = clamp_pan(*pan + resp.drag_delta(), size, area);
        if size.x > area.width() + 0.5 || size.y > area.height() + 0.5 {
            if resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
        }
        let disp = egui::Rect::from_center_size(area.center() + *pan, size);
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        paint_frame(&p, t.id(), disp, rot, egui::Color32::WHITE);
        // The box the picture occupies before the turn: the face chips are placed in it.
        shown = Some((
            egui::Rect::from_center_size(disp.center(), rotated_size(disp.size(), rot)),
            disp,
        ));
    } else if let Some(t) = tex.stale {
        // While the next frame is decoding the previous sharp one is held — without mush. The
        // chips stay away: they belong to the file that is opening, not to the frame on screen.
        let disp = fit_rect(area.shrink(1.0), rotated_size(t.size_vec2(), rot));
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        paint_frame(&p, t.id(), disp, rot, egui::Color32::WHITE);
        ui.painter().text(
            egui::pos2(area.left() + 8.0, area.bottom() - 8.0),
            egui::Align2::LEFT_BOTTOM,
            i18n::t(lang, "loading the next frame…"),
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(235),
        );
    } else if let Some(t) = tex.preview {
        // The native 320 px thumbnail in the centre, without stretching it over the whole screen.
        let native = rotated_size(t.size_vec2(), rot);
        let scale = (area.width() / native.x).min(area.height() / native.y).min(1.0);
        let disp = egui::Rect::from_center_size(area.center(), native * scale);
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        paint_frame(&p, t.id(), disp, rot, egui::Color32::from_gray(230));
        shown = Some((
            egui::Rect::from_center_size(disp.center(), rotated_size(disp.size(), rot)),
            disp,
        ));
        // A video never has a "full frame": that is the cover frame, there is nothing to wait for.
        if f.kind != "video" {
            ui.painter().text(
                egui::pos2(area.left() + 8.0, area.bottom() - 8.0),
                egui::Align2::LEFT_BOTTOM,
                i18n::t(lang, "the full frame is loading…"),
                egui::FontId::proportional(11.0),
                egui::Color32::from_gray(235),
            );
        }
    } else if f.kind != "video" {
        ui.painter().text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            t(lang, "the full frame is loading…"),
            egui::FontId::proportional(14.0),
            dim(ui),
        );
    }
    let mut face_click = None;
    if let Some((content, disp)) = shown {
        face_click = paint_face_chips(ui, content, disp, rot, f, frame.faces, lang);
    }
    if f.kind == "video" {
        paint_play_overlay(ui, area, lang);
    }
    (resp, face_click)
}

/// The scale that shows one image pixel per screen pixel (M22.7): the frame is fitted into the
/// area at `fit`, so the frame as it is stored needs `1 / fit`. The smallest frame is still shown
/// at half size, the biggest at `MAX_ZOOM`.
fn one_to_one_zoom(frame: egui::Vec2, area: egui::Vec2) -> f32 {
    let fit = (area.x / frame.x.max(1.0))
        .min(area.y / frame.y.max(1.0))
        .max(0.01);
    (1.0 / fit).clamp(0.5, MAX_ZOOM)
}

/// The size of a frame as the view shows it: a 90° turn swaps the sides (M22.7).
fn rotated_size(size: egui::Vec2, rot: u8) -> egui::Vec2 {
    if rot % 2 == 1 {
        egui::vec2(size.y, size.x)
    } else {
        size
    }
}

/// A frame drawn into `disp` and turned by 90° steps about its centre. Only the view turns:
/// the file on disk and the DB are unchanged (M22.7).
fn paint_frame(
    p: &egui::Painter,
    tex: egui::TextureId,
    disp: egui::Rect,
    rot: u8,
    tint: egui::Color32,
) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let rot = rot % 4;
    if rot == 0 {
        p.image(tex, disp, uv, tint);
        return;
    }
    let content = egui::Rect::from_center_size(disp.center(), rotated_size(disp.size(), rot));
    let mut mesh = egui::Mesh::with_texture(tex);
    mesh.add_rect_with_uv(content, uv, tint);
    mesh.rotate(
        egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_2 * rot as f32),
        disp.center(),
    );
    p.add(egui::Shape::mesh(mesh));
}

/// A box turned about a centre by 90° steps: the sides stay axis-aligned, so its corners are
/// enough to know the new rectangle (M22.7).
fn rotate_rect(r: egui::Rect, center: egui::Pos2, rot: u8) -> egui::Rect {
    let rot = rot % 4;
    if rot == 0 {
        return r;
    }
    let turn = egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_2 * rot as f32);
    egui::Rect::from_points(
        &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
            .map(|p| center + turn * (p - center)),
    )
}

/// The face chips over the frame: who is in the picture and with what confidence. Drawn only
/// when the face model has seen this file; the boxes are image pixels of the same oriented frame
/// the viewer shows, so a turn moves them with it (M22.7). Every box is a click target: it returns
/// the id of the face pressed, which opens the photos of that face (M22.28).
fn paint_face_chips(
    ui: &egui::Ui,
    content: egui::Rect,
    disp: egui::Rect,
    rot: u8,
    f: &FileRow,
    faces: &[db::FaceBox],
    lang: i18n::Lang,
) -> Option<i64> {
    if faces.is_empty() || f.width == 0 || f.height == 0 {
        return None;
    }
    let mut clicked = None;
    let p = ui.painter().with_clip_rect(disp);
    for face in faces {
        let r = egui::Rect::from_min_size(
            content.min
                + egui::vec2(
                    face.x as f32 / f.width as f32 * content.width(),
                    face.y as f32 / f.height as f32 * content.height(),
                ),
            egui::vec2(
                face.w as f32 / f.width as f32 * content.width(),
                face.h as f32 / f.height as f32 * content.height(),
            ),
        );
        let r = rotate_rect(r, disp.center(), rot);
        if r.width() < 8.0 || r.height() < 8.0 {
            continue;
        }
        let resp = ui
            .interact(
                r,
                ui.scope_id().with(("face-box", face.id)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(t(lang, "all photos with this face"));
        if resp.clicked() {
            clicked = Some(face.id);
        }
        p.rect_stroke(
            r,
            2.0,
            egui::Stroke::new(1.5, accent(ui)),
            egui::StrokeKind::Outside,
        );
        let name: &str = if face.label.is_empty() {
            i18n::t(lang, "face")
        } else {
            &face.label
        };
        let text = format!("{name} ({:.0}%)", face.score * 100.0);
        let galley = p.layout_no_wrap(
            text,
            egui::FontId::proportional(10.0),
            egui::Color32::from_gray(235),
        );
        // The chip sits above the box and never leaves the frame.
        let pos = egui::pos2(
            r.left(),
            (r.top() - galley.size().y - 6.0).max(disp.top() + 2.0),
        );
        let plate = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(4.0, 2.0));
        p.rect_filled(plate, 4.0, egui::Color32::from_black_alpha(180));
        p.rect_stroke(
            plate,
            4.0,
            egui::Stroke::new(1.0, accent(ui)),
            egui::StrokeKind::Inside,
        );
        p.galley(pos, galley, egui::Color32::from_gray(235));
    }
    clicked
}

/// The series strip under the frame: the day, the number of its snapshots and the neighbours
/// with their position inside the day. A click opens one; the current one has the accent frame
/// (M22.7).
fn draw_series_strip(
    ui: &mut egui::Ui,
    day: Option<&str>,
    series: &[StripItem],
    cur: usize,
    textures: &HashMap<i64, egui::TextureHandle>,
    lang: i18n::Lang,
) -> Option<usize> {
    let mut open = None;
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        caps_label(ui, t(lang, "Series"));
        ui.label(num(ui, day.unwrap_or_default(), 11.0));
        ui.label(
            egui::RichText::new(format!("· {}", i18n::count(lang, series.len(), "file")))
                .size(11.0)
                .color(dim(ui)),
        );
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for item in series {
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(SERIES_THUMB_W, SERIES_THUMB_H),
                egui::Sense::click(),
            );
            let picked = item.idx == cur;
            let th = theme(ui);
            ui.painter().rect_filled(rect, 4.0, th.card);
            if let Some(tex) = textures.get(&item.id) {
                ui.painter().with_clip_rect(rect.shrink(1.0)).image(
                    tex.id(),
                    fit_rect(rect.shrink(1.0), tex.size_vec2()),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            // The position inside the day: the number the owner walks by in the grid.
            let plate = egui::Rect::from_min_size(
                rect.left_bottom() + egui::vec2(3.0, -15.0),
                egui::vec2(20.0, 12.0),
            );
            ui.painter()
                .rect_filled(plate, 2.0, egui::Color32::from_black_alpha(150));
            ui.painter().text(
                plate.center(),
                egui::Align2::CENTER_CENTER,
                item.pos.to_string(),
                egui::FontId::monospace(10.0),
                if picked {
                    accent(ui)
                } else {
                    egui::Color32::from_gray(235)
                },
            );
            if item.video {
                ui.painter().text(
                    rect.right_top() + egui::vec2(-4.0, 3.0),
                    egui::Align2::RIGHT_TOP,
                    "▶",
                    egui::FontId::proportional(10.0),
                    egui::Color32::from_gray(235),
                );
            }
            let stroke = if picked {
                egui::Stroke::new(2.0, accent(ui))
            } else {
                egui::Stroke::new(1.0, th.border)
            };
            ui.painter()
                .rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
            let resp = resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(i18n::fill(
                    lang,
                    "photo {} of the day",
                    &[item.pos.to_string()],
                ));
            if resp.clicked() {
                open = Some(item.idx);
            }
        }
    });
    open
}



impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let lang = self.settings.lang;
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        // M22: the palette is applied before the first shape of the frame and only on a theme change.
        // "System" is read from the OS, so a theme change in the system is visible without a restart.
        let resolved = match self.settings.theme {
            db::ThemeMode::Dark => egui::Theme::Dark,
            db::ThemeMode::Light => egui::Theme::Light,
            db::ThemeMode::System => ctx.system_theme().unwrap_or(egui::Theme::Dark),
        };
        if self.theme_key != Some(resolved) {
            apply_theme(ctx, self.settings.theme);
            self.theme_key = Some(resolved);
        }
        // M22.2b: scrolling is carried through to every area at once — before the frame draws them.
        // While the touchpad coast runs the frames are requested by themselves; at rest they are not.
        if self.scroll.pump(ctx) {
            ctx.request_repaint();
        }
        // M18: the selection lives inside one set of files; a change of the view, filter, search or
        // order clears it and says why. Esc and Ctrl+A work on the same grid.
        self.sync_pick_scope();
        self.pick_keys(ctx);
        // the end of the background indexing
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.status = match res {
                        Ok(mut s) => {
                            s.lang = self.settings.lang;
                            s.to_string()
                        }
                        Err(e) => i18n::fill(lang, "the indexing failed: {}", &[e.to_string()]),
                    };
                    self.rx = None;
                    self.progress = None;
                    self.reload();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.progress = None;
                }
            }
        }

        if let Some(rx) = &self.embed_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.embed_rx = None;
                    self.embed_progress = None;
                    match res {
                        Ok((mut embed, mut tags)) => {
                            self.reload();
                            embed.lang = self.settings.lang;
                            tags.lang = self.settings.lang;
                            self.status = format!("{embed}; {tags}");
                        }
                        Err(e) => self.status = i18n::fill(lang, "CLIP is not computed: {}", &[e.to_string()]),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.embed_rx = None;
                    self.embed_progress = None;
                }
            }
        }

        if let Some(rx) = &self.retag_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.retag_rx = None;
                    self.embed_progress = None;
                    match res {
                        Ok(mut stats) => {
                            self.tag_dict_dirty = false;
                            self.reload();
                            stats.lang = self.settings.lang;
                            self.status = stats.to_string();
                        }
                        Err(e) => self.status = i18n::fill(lang, "the tags are not recomputed: {}", &[e.to_string()]),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.retag_rx = None;
                    self.embed_progress = None;
                }
            }
        }

        if let Some(rx) = &self.compact_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.compact_rx = None;
                    self.compact_progress = None;
                    match res {
                        Ok(c) => {
                            self.db_space = Some(c.after);
                            self.status = i18n::fill(
                                lang,
                                "database compacted: {} → {}",
                                &[
                                    db::human_in(lang, c.before.file_bytes as i64),
                                    db::human_in(lang, c.after.file_bytes as i64),
                                ],
                            );
                            self.reload();
                        }
                        Err(e) => {
                            self.status = i18n::fill(
                                lang,
                                "the database is not compacted: {}",
                                &[e.to_string()],
                            )
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.compact_rx = None;
                    self.compact_progress = None;
                }
            }
        }

        if let Some(rx) = &self.search_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.search_rx = None;
                    match res {
                        Ok((model, hits, ms)) => {
                            self.ml_model = Some(model);
                            self.status =
                                i18n::fill(
                                    lang,
                                    "word search: {} files in {} ms",
                                    &[hits.len().to_string(), ms.to_string()],
                                );
                            self.semantic_hits = Some(hits.into_iter().map(|(id, _)| id).collect());
                        }
                        Err(e) => self.status = i18n::fill(lang, "the search failed: {}", &[e.to_string()]),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.search_rx = None;
                }
            }
        }

        if let Some(rx) = &self.download_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.download_rx = None;
                    self.download_progress = None;
                    match res {
                        Ok(mut report) => {
                            self.settings.model_id = report.model.to_string();
                            self.ml_model = None;
                            self.semantic_hits = None;
                            self.save_settings();
                            self.reload();
                            report.lang = self.settings.lang;
                            self.status = report.to_string();
                        }
                        Err(e) => self.status = i18n::fill(lang, "the model is not downloaded: {}", &[e.to_string()]),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.download_rx = None;
                    self.download_progress = None;
                }
            }
        }

        if let Some(rx) = &self.ocr_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.ocr_rx = None;
                    self.ocr_progress = None;
                    match res {
                        Ok(mut stats) => {
                            self.reload();
                            stats.lang = self.settings.lang;
                            self.status = if stats.cancelled {
                                stats.to_string()
                            } else if stats.candidates == 1 {
                                if stats.chars > 0 {
                                    i18n::fill(lang, "the text is recognized: {} characters", &[stats.chars.to_string()])
                                } else {
                                    t(lang, "no text is found on this photo").into()
                                }
                            } else {
                                stats.to_string()
                            };
                        }
                        Err(e) => self.status = i18n::fill(lang, "the text is not recognized: {}", &[format!("{:#}", e)]),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.ocr_rx = None;
                    self.ocr_progress = None;
                }
            }
        }

        if let Some(rx) = &self.tool_search_rx {
            match rx.try_recv() {
                Ok(found) => {
                    self.tool_search_rx = None;
                    self.apply_tool_search(found);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.tool_search_rx = None;
                }
            }
        }

        if let Some(rx) = &self.face_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.face_rx = None;
                    self.face_progress = None;
                    match res {
                        FaceReply::Scan(Ok(mut stats)) => {
                            self.reload();
                            // The groups and the quarantine moved: count them again (M26.16).
                            self.face_plan_at = None;
                            stats.lang = self.settings.lang;
                            self.status = stats.to_string();
                        }
                        FaceReply::Scan(Err(e)) => {
                            let lang = self.settings.lang;
                            self.status = format!("{}: {e:#}", t(lang, "no faces found"))
                        }
                        FaceReply::Cluster(Ok(mut stats)) => {
                            self.reload();
                            self.face_plan_at = None;
                            stats.lang = self.settings.lang;
                            self.status = stats.to_string();
                        }
                        FaceReply::Cluster(Err(e)) => {
                            let lang = self.settings.lang;
                            self.status = format!("{}: {e:#}", t(lang, "groups not built"))
                        }
                        FaceReply::Match(Ok(mut report)) => {
                            self.reload();
                            self.face_plan_at = None;
                            report.lang = self.settings.lang;
                            self.status = report.to_string();
                        }
                        FaceReply::Match(Err(e)) => {
                            let lang = self.settings.lang;
                            self.status = format!("{}: {e:#}", t(lang, "the named people are not looked for"))
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_rx = None;
                    self.face_progress = None;
                }
            }
        }

        // The count of what the matching sliders would propose (M26.16): a background dry run,
        // never per frame. A stale count names the values it was counted at, so this only has to
        // store the result.
        if let Some(rx) = &self.face_plan_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.face_plan_rx = None;
                    match res {
                        // A count asked for before a face moved is not the count of now: the
                        // frame that changed the faces cleared `face_plan_at`, so the answer is
                        // dropped and the next frame asks again (M26.16).
                        Ok(report) => {
                            if self.face_plan_at.is_some() {
                                self.face_plan = Some(report);
                            }
                        }
                        Err(e) => {
                            let lang = self.settings.lang;
                            self.status =
                                format!("{}: {e:#}", t(lang, "the free faces are not counted"));
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_plan_rx = None;
                }
            }
        }

        if let Some(rx) = &self.trash_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.trash_rx = None;
                    self.trash_progress = None;
                    match res {
                        Ok(report) => {
                            self.reload();
                            self.status = report.to_string();
                        }
                        Err(e) => {
                            let lang = self.settings.lang;
                            self.status =
                                format!("{}: {e:#}", t(lang, "trash not emptied"))
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.trash_rx = None;
                    self.trash_progress = None;
                }
            }
        }

        if let Some(rx) = &self.face_download_rx {
            match rx.try_recv() {
                Ok(res) => {
                    // A stop is not a failure: the transfer ends with an error, and the owner is
                    // told what he asked for (M26.5).
                    let stopped = self
                        .face_download_progress
                        .as_ref()
                        .is_some_and(|p| p.cancelled());
                    self.face_download_rx = None;
                    self.face_download_progress = None;
                    match res {
                        Ok(mut report) => {
                            report.lang = self.settings.lang;
                            self.status = report.to_string();
                            self.reload();
                        }
                        Err(e) => {
                            let lang = self.settings.lang;
                            self.status = if stopped {
                                t(lang, "the face model download is stopped: the pass can be started again").into()
                            } else {
                                format!("{}: {e:#}", t(lang, "face model not downloaded"))
                            };
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_download_rx = None;
                    self.face_download_progress = None;
                }
            }
        }

        if let Some(rx) = &self.export_rx {
            match rx.try_recv() {
                Ok(mut report) => {
                    self.export_rx = None;
                    self.export_progress = None;
                    report.lang = self.settings.lang;
                    self.status = report.to_string();
                    self.export_report = Some(report);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.export_rx = None;
                    self.export_progress = None;
                    self.status = t(lang, "the export was interrupted without a report").into();
                }
            }
        }

        if let Some(rx) = &self.integrity_rx {
            match rx.try_recv() {
                Ok((job, res)) => {
                    self.integrity_rx = None;
                    self.integrity_progress = None;
                    // The next record of the manifest will ask for a confirmation again.
                    if job == IntegrityJob::Manifest {
                        self.integrity_overwrite = false;
                    }
                    match res {
                        Ok(outcome) => {
                            self.integrity_error.clear();
                            let warn = self.note_integrity(&outcome);
                            let lang = self.settings.lang;
                            let done = outcome.status(lang);
                            self.status = match warn {
                                Some(w) => format!("{done}; {w}"),
                                None => done,
                            };
                            self.integrity_result = Some(outcome);
                        }
                        Err(e) => {
                            // A failed pass does not touch the previous successful report and date: the reminder keeps
                            // counting from it.
                            self.integrity_error = format!("{e:#}");
                            let lang = self.settings.lang;
                            self.status = format!(
                                "{}: {}",
                                job.title(lang),
                                t(lang, "error")
                            );
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.integrity_rx = None;
                    self.integrity_progress = None;
                    self.status = t(lang, "the check was interrupted without a report").into();
                }
            }
        }

        // The strip is exactly `TOP_H` logical points: the panel reserves that size from the first
        // frame and drops the egui separator line, because the bar paints its own 1 px bottom line
        // (M26.4). A pass row or the reminder grows it under the one row.
        egui::Panel::top("top")
            .resizable(false)
            .default_size(TOP_H)
            .show_separator_line(false)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(8, 0)),
            )
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .resizable(false)
            .show(ui, |ui| self.status_bar(ui));

        // The details live in the right panel while the grid keeps 4 columns; in a narrow window
        // the card moves to the left one, and the grid does not shrink.
        // There is no card on "Integrity": it checks folders, not files. The "People" screen keeps
        // its group list in the right panel instead of the card (M22.26), and only a narrow window
        // puts that list back into the left panel.
        let wide = ui.available_width() >= DETAILS_MIN_W;
        let faces_panel = self.view == View::Faces && wide;
        let show_faces = self.view == View::Faces && !faces_panel;
        let details = self.details_open
            && self.view != View::Integrity
            && self.view != View::Faces
            && wide;
        let show_card =
            self.details_open && self.view != View::Integrity && self.view != View::Faces && !wide;
        egui::Panel::left("left")
            .exact_size(LEFT_W)
            .resizable(false)
            .show(ui, |ui| self.left_panel(ui, show_card, show_faces));
        if faces_panel {
            egui::Panel::right("faces")
                .exact_size(RIGHT_W)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(theme(ui).panel))
                .show(ui, |ui| self.faces_panel(ui));
        } else if details {
            // The panel carries no margin of its own: the 1 px line stands on its edge and the
            // file card keeps the mock-up's 12 px of air (M22.16).
            egui::Panel::right("details")
                .exact_size(RIGHT_W)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(theme(ui).panel))
                .show(ui, |ui| self.details_panel(ui));
        }

        self.settings_modal(ctx);
        self.roots_modal(ctx);
        self.picker_modal(ctx);
        self.storage_modal(ctx);
        self.album_modal(ctx);
        self.album_pick_modal(ctx);
        self.export_modal(ctx);
        self.trash_modal(ctx);
        self.limited_modal(ctx);
        self.poll_photo(ctx);
        self.poll_video(ctx);

        // "Integrity" is a form, not a grid: it needs neither the tiles nor their cache nor the order.
        // The screen is drawn before `self.items`/`self.textures` are borrowed and leaves the frame by itself.
        // A form is still a screen of the same window: the canvas tone and the 12/6 margin of the
        // content panel, so the title stands where the title of the grid stands (M22.9).
        if self.view == View::Integrity {
            let canvas = theme(ui).canvas;
            egui::CentralPanel::default().show(ui, |ui| {
                egui::Frame::new()
                    .fill(canvas)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .show(ui, |ui| self.integrity_panel(ui));
            });
            return;
        }

        let visible = self.filtered();
        // The tile order is computed here and nowhere else (M17): the grid, the full screen and the
        // selection (M18) take the very same list.
        let ordered = self.ordered(&visible);
        // The order for Shift+click — the same ids in the same order as the tiles.
        let pick_order: Vec<i64> = ordered.iter().map(|&i| self.items[i].id).collect();
        // The snapshot of the filters is taken before the grid borrows `&mut self.textures`.
        let chips = self.chips_snapshot();
        let tag_filter_now = self.tag_filters.clone();
        let tag_filter_raw = tag_filter_now
            .iter()
            .map(|t| self.tag_threshold(t))
            .fold(0.0_f32, f32::max);
        let items = std::mem::take(&mut self.items);
        let grid_cell_style = self.grid_cell_style();
        let mut cells = Cells {
            textures: &mut self.textures,
            missing: &mut self.missing,
            thumbs_dir: &self.thumbs_dir,
            selected: self.selected,
            picked: &self.picked,
            clicked: None,
            open_clicked: None,
            show_keep: self.view == View::Dupes,
            keep_clicked: None,
            trash_mode: self.view == View::Trash,
            restore_clicked: None,
            tile: self.tile_size,
            lang: self.settings.lang,
            budget: 8,
            cell_style: grid_cell_style,
            time_only: false,
            // The background a tile lies on: the corner cuts of the preview paint exactly it.
            // A duplicate group is a card, so its tiles lie on the card tone (M22.9).
            bg: if self.view == View::Dupes {
                theme(ui).card
            } else {
                theme(ui).canvas
            },
        };
        let groups = std::mem::take(&mut self.groups);
        let trash_items = std::mem::take(&mut self.trash_items);
        let albums = std::mem::take(&mut self.albums);
        let album_selected = self.album_selected;
        let mut album_expanded = std::mem::take(&mut self.album_expanded);
        let mut album_browse = self.album_browse_all;
        let mut album_action: Option<AlbumAction> = None;
        let mut album_dialog_request: Option<AlbumDialog> = None;
        let mut album_export_request: Option<i64> = None;
        let mut trash_clear = false;
        let mut trash_restore_all = false;
        let face_clusters = std::mem::take(&mut self.face_clusters);
        let face_views = std::mem::take(&mut self.face_views);
        // The quarantine (M26.17): the face → person proposals, drawn as their own list.
        let face_proposals = std::mem::take(&mut self.face_proposals);
        let face_quarantine = self.face_quarantine;
        let mut face_picked = self.face_picked.clone();
        let mut clear_picked = false;
        let mut face_group_input = self.face_group_input.clone();
        let mut face_cells = FaceCells {
            textures: std::mem::take(&mut self.face_textures),
            missing: std::mem::take(&mut self.face_missing),
            dir: db::cache_dir().join("faces"),
            selected_file: self.selected,
            split_clicked: None,
            confirmed: None,
            rejected: None,
            open_clicked: None,
            viewer_clicked: None,
            picked: face_picked.clone(),
            tile: self.tile_size,
        };
        let face_selected = self.face_selected_cluster;
        let face_together = self.face_together;
        let face_picked_clusters = self.face_picked_clusters.clone();
        let mut face_label_input = self.face_label_input.clone();
        let face_total = self.face_faces;
        let face_photos = self.face_photos;
        let mut face_save_label: Option<String> = None;
        let mut face_assign: Option<String> = None;
        // The ticked strangers leave the open group in one press (M26.10).
        let mut face_split_picked = false;
        // The quarantine is answered per face, or all at once (M26.17).
        let mut face_confirm: Vec<i64> = Vec::new();
        let mut face_reject: Vec<i64> = Vec::new();
        let mut face_confirm_all = false;
        // The "all together" search switches off and on again on the page (M26.14).
        let mut face_together_toggle = false;
        // What the settings block of the People screen reported this frame (M26.14).
        let mut face_press = FaceSettingsPress::None;
        // What the settings block of the duplicates screen reported this frame (M26.18).
        let mut dupes_press = DupesPress::None;
        // The count of the matching sliders is started after the tiles release the borrows
        // (M26.16).
        let mut face_plan_request = false;
        let mut reset = false;
        let mut empty_click = false;
        let mut album_pick_request = false;
        let mut view_save = false;
        let mut clear_chips = FilterClear::default();
        let view = self.view;
        let lang = self.settings.lang;
        let files_n = |n: usize| i18n::count(lang, n,"file");
        let mut cal_year = self.cal_year;
        let mut cal_month = self.cal_month;
        let mut cal_day = self.cal_day.clone();
        let mut cal_scale = self.cal_scale;
        let mut cal_week = self.cal_week;

        let (title, count) = match view {
            View::Grid => (
                t(lang, "All files").to_string(),
                if visible.len() == items.len() {
                    files_n(items.len())
                } else {
                    {
                            i18n::fill(lang, "{} of {} files", &[visible.len().to_string(), items.len().to_string()])
                        }
                },
            ),
            // M22.6: the heading names the view, not the open album — the album's own card header
            // (the name at 14 px and its facts) is drawn above its sub-albums, so the name is not
            // printed twice on one screen.
            View::Albums => (
                t(lang, "Albums").to_string(),
                i18n::count(lang, albums.len(), "album"),
            ),
            View::Dupes => {
                let waste: i64 = groups.iter().map(|g| g.waste).sum();
                (
                    t(lang, "Duplicates & series").to_string(),
                    {
                            i18n::fill(lang, "{}, {} spare", &[i18n::count(lang, groups.len(), "group"), db::human_in(lang, waste).to_string()])
                        },
                )
            }
            // The facts of the calendar name the layer: a year, a month or a day — the title of the
            // screen stays "Calendar", so the tabs above the grid do not have to be read twice.
            View::Calendar => (
                t(lang, "Calendar").to_string(),
                match cal_scale {
                    CalScale::Year => t(lang, "the years of the archive").to_string(),
                    CalScale::Month => format!("{cal_year}"),
                    CalScale::Week => format!(
                        "{} {}",
                        i18n::month_name(lang, cal_month as usize),
                        cal_year
                    ),
                    CalScale::Day => week_range(lang, cal_week),
                },
            ),
            View::Faces => (
                t(lang, "People").to_string(),
                {
                        i18n::fill(lang, "{} faces in {} photos", &[face_total.to_string(), face_photos.to_string()])
                    },
            ),
            View::Trash => (
                t(lang, "Trash").to_string(),
                // The rows were taken from `self` above, before the title is built: the header
                // must count the local list, otherwise it always says "0 files, 0 B".
                i18n::fill(lang, "{} files, {}", &[trash_items.len().to_string(), db::human_in(lang, trash_items.iter().map(|r| r.size).sum()).to_string()]),
            ),
            // The "Integrity" screen is drawn before the grid (see `ui`); the branch is needed only
            // for the enum match to be complete.
            View::Integrity => (
                t(lang, "Integrity").to_string(),
                t(lang, "comparing copies and a sha256 manifest").to_string(),
            ),
        };

        // M26.6: the ribbon reads and writes a copy of the grid's look — the tiles' cache below has
        // already borrowed `App`, and the copy is applied to the settings after the frame.
        let mut ribbon_state = RibbonState {
            cell_style: self.settings.cell_style,
            sort: self.settings.grid_sort,
            layout: self.settings.grid_layout,
            changed: false,
        };
        let searching = self.semantic_hits.is_some();
        egui::CentralPanel::default().show(ui, |ui| {
            // The content panel: the canvas background, the view heading and the row of chips.
            egui::Frame::new()
                .fill(theme(ui).canvas)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| {
            // The content ribbon — one 44 px row, the mock-up's `h-11`: the view name and its
            // facts on the left, the controls of the view on the right (M22.19). M26.6: the row is
            // measured before it is drawn, and the title never runs under a control. The body lives
            // in `ui/shell/ribbon.rs` (M27.6).
            let album_scope_now = view == View::Albums && album_selected.is_some();
            clear_chips = ribbon(
                ui,
                view,
                lang,
                &title,
                &count,
                album_scope_now,
                searching,
                &chips,
                &mut ribbon_state,
            );
            ui.add_space(2.0);
            ui.separator();
            match view {
            View::Grid => {
                if items.is_empty() {
                    ui.add_space(12.0);
                    ui.label(t(
                        lang,
                        "Add a folder with the “+” of the catalog block, then “Re-index” in its menu.",
                    ));
                    return;
                }
                if visible.is_empty() {
                    ui.add_space(12.0);
                    match tag_filter_now.len() {
                        0 => {
                            ui.label(t(lang, "nothing found"));
                        }
                        1 => {
                            ui.label(i18n::fill(
                                lang,
                                "no photos with the tag “{}” above the threshold {}% ({}) — lower the threshold slider in the left panel",
                                &[
                                    tag_filter_now[0].clone(),
                                    self.settings.tag_show_pct.to_string(),
                                    format!("{tag_filter_raw:.2}"),
                                ],
                            ));
                        }
                        _ => {
                            ui.label(t(
                                lang,
                                "no photos carry all the picked tags above their thresholds — lower the threshold slider in the left panel",
                            ));
                        }
                    }
                    if word_button(ui, Icon::Close, t(lang, "Reset the filter")).clicked() {
                        reset = true;
                    }
                    return;
                }
                // A click on an empty place clears the selection: the area is registered before the
                // tiles, so a click on a tile stays a click on a tile.
                let bg = ui.interact(
                    ui.available_rect_before_wrap(),
                    egui::Id::unique("grid-empty"),
                    egui::Sense::click(),
                );
                let mut heads: Vec<MonthHead> = Vec::new();
                let grid_out = egui::ScrollArea::vertical()
                    .id_salt("grid")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // The order came from `App::ordered`; only the layout is here.
                        // "Run" — one continuous grid without month headings.
                        // In a semantic search the search sets the order, so the list is flat.
                        if self.semantic_hits.is_some()
                            || self.settings.grid_layout == db::GridLayout::Flat
                        {
                            let row: Vec<&FileRow> = ordered.iter().map(|&i| &items[i]).collect();
                            draw_files(ui, ctx, &mut cells, &row);
                            return;
                        }
                        // "By months": the months in sort order, "No date" as the last group in both
                        // directions; inside a month — the `ordered` order.
                        let ascend = self.settings.grid_sort == db::GridSort::DateAsc;
                        for (key, ids) in month_groups(&ordered, &items, ascend) {
                            let bytes: i64 = ids.iter().map(|&i| items[i].size).sum();
                            let head_top = ui.cursor().top();
                            month_header(ui, &key, ids.len(), bytes, lang);
                            heads.push(MonthHead {
                                top: head_top,
                                height: ui.cursor().top() - head_top,
                                key,
                                files: ids.len(),
                                bytes,
                            });
                            let row: Vec<&FileRow> = ids.iter().map(|&i| &items[i]).collect();
                            draw_files(ui, ctx, &mut cells, &row);
                            ui.add_space(24.0);
                        }
                    });
                // M22.4: the heading of the group under the top edge stays in view.
                draw_sticky_month(ui, grid_out.inner_rect, &heads, lang);
                if bg.clicked() && cells.clicked.is_none() {
                    empty_click = true;
                }
            }
            View::Albums => {
                // The control row of the screen (M22.20, the mock-up's `photocat_3`): the filter of
                // the album names, their order, the cards-or-list look, and the one main action of
                // the view with the accent. All of it is a look: the album order stays the data of
                // the export.
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if ui
                            .add(WordButton::primary(
                                Icon::CreateNewFolder,
                                t(lang, "+ New album"),
                            ))
                            .on_hover_text(t(
                                lang,
                                "an album is data only: the files on disk do not change",
                            ))
                            .clicked()
                        {
                            album_dialog_request = Some(AlbumDialog::New);
                        }
                        let mut list = self.settings.album_list;
                        for (value, icon, label) in [
                            (false, Icon::GridView, t(lang, "Cards")),
                            (true, Icon::ViewList, t(lang, "List")),
                        ] {
                            if ui
                                .add(WordButton::picked(icon, label, list == value).compact())
                                .on_hover_text(t(
                                    lang,
                                    "the album cards or rows, and its photos as tiles or a list",
                                ))
                                .clicked()
                            {
                                list = value;
                            }
                        }
                        if list != self.settings.album_list {
                            self.settings.album_list = list;
                            view_save = true;
                        }
                        let mut sort = self.settings.album_sort;
                        let resp = ui.add(WordButton::new(Icon::Sort, t(lang, "Sort")));
                        egui::Popup::menu(&resp).show(|ui| {
                            for value in db::AlbumSort::ALL {
                                ui.selectable_value(&mut sort, value, album_sort_label(value, lang));
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {}",
                                    t(lang, "now:"),
                                    album_sort_label(sort, lang)
                                ))
                                .size(11.0)
                                .color(dim(ui)),
                            );
                        });
                        if sort != self.settings.album_sort {
                            self.settings.album_sort = sort;
                            view_save = true;
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.album_filter)
                                .hint_text(t(lang, "Filter the albums"))
                                .desired_width(150.0),
                        )
                        .on_hover_text(t(lang, "a part of the album name"));
                    });
                });
                ui.add_space(4.0);
                let chosen: Option<db::AlbumNode> = album_selected
                    .and_then(|id| albums.iter().find(|n| n.id == id).cloned());
                // The breadcrumb: the way up from the open album, one press per level (M22.20).
                if let Some(node) = &chosen {
                    let mut crumbs: Vec<(i64, String)> = Vec::new();
                    let mut at = node.parent_id;
                    for _ in 0..256 {
                        if at == 0 {
                            break;
                        }
                        let Some(up) = albums.iter().find(|n| n.id == at) else {
                            break;
                        };
                        crumbs.push((up.id, up.name.clone()));
                        at = up.parent_id;
                    }
                    crumbs.reverse();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .add(WordButton::small(
                                Icon::CollectionsBookmark,
                                t(lang, "All albums"),
                            ))
                            .on_hover_text(t(lang, "the cards of the top level albums"))
                            .clicked()
                        {
                            album_action = Some(AlbumAction::Root);
                        }
                        for (id, name) in &crumbs {
                            ui.label(egui::RichText::new("›").size(11.0).color(dim(ui)));
                            if ui
                                .add(WordButton::small(Icon::Folder, name))
                                .on_hover_text(t(lang, "open the album"))
                                .clicked()
                            {
                                album_action = Some(AlbumAction::Select(*id));
                            }
                        }
                    });
                    ui.add_space(2.0);
                    ui.separator();
                }
                let Some(node) = chosen.clone() else {
                    // The root of the albums: the cards of the top level, as in the mock-up. An
                    // album without parents is what the owner sees first.
                    if albums.is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            t(
                                lang,
                                "Create the first album with “+ New album”: inside are the sub-albums and the photos in the order they will lie on disk.",
                            ),
                        );
                        ui.label(
                            egui::RichText::new(t(
                                lang,
                                "An album is a set of photos with an order and sub-albums. Data only: the files on disk do not change.",
                            ))
                            .size(11.0)
                            .color(dim(ui)),
                        );
                        return;
                    }
                    let cards = album_cards_of(
                        &albums,
                        0,
                        &self.album_filter,
                        self.settings.album_sort,
                    );
                    if cards.is_empty() {
                        ui.add_space(8.0);
                        ui.label(i18n::fill(
                            lang,
                            "no album with the name “{}”",
                            &[self.album_filter.trim().to_string()],
                        ));
                        if word_button(ui, Icon::Close, t(lang, "Reset the filter")).clicked() {
                            self.album_filter.clear();
                        }
                        return;
                    }
                    let list = self.settings.album_list;
                    egui::ScrollArea::vertical()
                        .id_salt("album-root-cards")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(id) = draw_album_cards(
                                ui,
                                ctx,
                                &mut cells,
                                &cards,
                                &items,
                                self.tile_size,
                                None,
                                list,
                                lang,
                            ) {
                                album_action = Some(AlbumAction::Select(id));
                            }
                        });
                    return;
                };
                // The tree (M19) stays inside an album: there it is the nesting and the order the
                // cards cannot show. The root of the albums is the card grid alone (M22.20).
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_salt("album-tree")
                    .max_height(190.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if let Some(id) =
                            draw_album_tree(ui, &albums, album_selected, &mut album_expanded, lang)
                        {
                            album_action = Some(AlbumAction::Select(id));
                        }
                    });
                ui.separator();
                // M22.6: the open album is a card header — the name at 14 px and the facts of the
                // card in mono 11 — over the action row of the album itself.
                ui.add_space(4.0);
                album_header(ui, &node, lang);
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    if word_button(ui, Icon::Add, t(lang, "+ Sub-album")).clicked() {
                        album_dialog_request = Some(AlbumDialog::Sub);
                    }
                    if word_button(ui, Icon::Edit, t(lang, "Rename")).clicked() {
                        album_dialog_request = Some(AlbumDialog::Rename);
                    }
                    if word_button(ui, Icon::MoveTo, t(lang, "Move to…")).clicked() {
                        album_dialog_request = Some(AlbumDialog::Move);
                    }
                    if ui
                        .add_enabled(
                            node.position > 0,
                            WordButton::new(Icon::ArrowUp, t(lang, "Up")),
                        )
                        .on_hover_text(t(lang, "move the album up among its siblings"))
                        .clicked()
                    {
                        album_action = Some(AlbumAction::Up);
                    }
                    if ui
                        .add_enabled(
                            node.position + 1
                                < albums
                                    .iter()
                                    .filter(|n| n.parent_id == node.parent_id)
                                    .count() as i64,
                            WordButton::new(Icon::ArrowDown, t(lang, "Down")),
                        )
                        .on_hover_text(t(lang, "move the album down among its siblings"))
                        .clicked()
                    {
                        album_action = Some(AlbumAction::Down);
                    }
                    if ui
                        .add(WordButton::new(Icon::Delete, t(lang, "Delete the album")))
                        .on_hover_text(t(
                            lang,
                            "delete the rows of the album and its sub-albums; the files on disk stay",
                        ))
                        .clicked()
                    {
                        album_dialog_request = Some(AlbumDialog::Delete);
                    }
                });
                let children =
                    album_cards_of(&albums, node.id, &self.album_filter, self.settings.album_sort);
                if !children.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(t(lang, "Sub-albums"))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                    // The cards scale with the "Tiles" slider, so a row of them can outgrow the
                    // window: one row is always whole, two rows at most, the rest scrolls, and the
                    // grid below keeps 220 px — many sub-albums must not hide the album's files.
                    let card_h = if self.settings.album_list {
                        album_row_height(self.tile_size)
                    } else {
                        album_card_size(self.tile_size).y
                    };
                    let room = (ui.available_height() - 220.0).clamp(card_h, card_h * 2.0 + TILE_GAP);
                    let list = self.settings.album_list;
                    egui::ScrollArea::vertical()
                        .id_salt("album-cards")
                        .max_height(room)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if let Some(id) = draw_album_cards(
                                ui,
                                ctx,
                                &mut cells,
                                &children,
                                &items,
                                self.tile_size,
                                album_selected,
                                list,
                                lang,
                            ) {
                                album_action = Some(AlbumAction::Select(id));
                            }
                        });
                }
                ui.add_space(6.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    // "All files" inside an album — a temporary look to gather photos into an album:
                    // otherwise the selection lives only in that grid (M18).
                    if ui
                        .add(WordButton::picked(
                            Icon::CollectionsBookmark,
                            t(lang, "In the album"),
                            !album_browse,
                        ))
                        .on_hover_text(t(lang, "the photos of this album in its order"))
                        .clicked()
                    {
                        album_browse = false;
                    }
                    if ui
                        .add(WordButton::picked(
                            Icon::PhotoLibrary,
                            t(lang, "All files"),
                            album_browse,
                        ))
                        .on_hover_text(
                            t(
                                lang,
                                "a temporary look at the whole archive: pick photos and press “Add the picked ones”",
                            ),
                        )
                        .clicked()
                    {
                        album_browse = true;
                    }
                    ui.separator();
                    let picked_now = self.picked.len();
                    if ui
                        .add_enabled(
                            picked_now > 0,
                            WordButton::new(
                                Icon::Add,
                                i18n::fill(
                                    lang,
                                    "Add the picked ones ({})",
                                    &[picked_now.to_string()],
                                ),
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "add the marked photos to the end of the album; a repeat does not duplicate rows",
                        ))
                        .clicked()
                    {
                        album_action = Some(AlbumAction::AddPicked);
                    }
                    let in_album = self
                        .picked
                        .iter()
                        .filter(|id| self.album_set.contains(id))
                        .count();
                    if ui
                        .add_enabled(
                            in_album > 0,
                            WordButton::new(
                                Icon::Remove,
                                i18n::fill(
                                    lang,
                                    "Remove from the album ({})",
                                    &[in_album.to_string()],
                                ),
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "the album rows go away; the files on disk do not change",
                        ))
                        .clicked()
                    {
                        album_action = Some(AlbumAction::RemovePicked);
                    }
                    let file_in_album =
                        self.selected.is_some_and(|id| self.album_set.contains(&id));
                    if ui
                        .add_enabled(
                            file_in_album,
                            WordButton::new(Icon::ArrowUp, t(lang, "File up")),
                        )
                        .on_hover_text(t(lang, "move the selected photo up in the album order"))
                        .clicked()
                    {
                        album_action = Some(AlbumAction::FileUp);
                    }
                    if ui
                        .add_enabled(
                            file_in_album,
                            WordButton::new(Icon::ArrowDown, t(lang, "File down")),
                        )
                        .on_hover_text(t(lang, "move the selected photo down in the album order"))
                        .clicked()
                    {
                        album_action = Some(AlbumAction::FileDown);
                    }
                    if ui
                        .add(WordButton::new(Icon::Download, t(lang, "Export to disk…")))
                        .on_hover_text(
                            t(
                                lang,
                                "file copies into a folder: the structure and order as in the album; nothing in the target is overwritten",
                            ),
                        )
                        .clicked()
                    {
                        album_export_request = Some(node.id);
                    }
                });
                if album_browse {
                    ui.label(
                        egui::RichText::new(
                            t(
                                lang,
                                "A temporary look: the grid shows the whole archive. Pick photos and press “Add the picked ones”.",
                            ),
                        )
                        .size(11.0)
                        .color(dim(ui)),
                    );
                }
                ui.add_space(4.0);
                if visible.is_empty() {
                    ui.add_space(8.0);
                    ui.label(if album_browse {
                        t(lang, "The archive has no photos under the current filter.")
                    } else if node.files == 0 {
                        t(
                            lang,
                            "The album has no files yet — switch to “All files”, pick photos and press “Add the picked ones”.",
                        )
                    } else {
                        t(lang, "Every file of the album is in the app trash — restore them or remove the rows.")
                    });
                    return;
                }
                let bg = ui.interact(
                    ui.available_rect_before_wrap(),
                    egui::Id::unique("album-grid-empty"),
                    egui::Sense::click(),
                );
                egui::ScrollArea::vertical()
                    .id_salt("album-grid")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let row: Vec<&FileRow> = ordered.iter().map(|&i| &items[i]).collect();
                        draw_files(ui, ctx, &mut cells, &row);
                    });
                if bg.clicked() && cells.clicked.is_none() {
                    empty_click = true;
                }
            }
            View::Dupes => {
                // The settings of the screen open its page (M26.18): the threshold, "Find
                // groups", the summary and the plan stand above the groups they act on, not in
                // the panel that is the map of the application. The block reports the press,
                // and the frame applies it once the rows are back in `App`.
                dupes_press = DupesSettings {
                    lang,
                    threshold: &mut self.max_dist,
                    summary: dupes::summary(&items, &groups),
                    missing_sharpness: items
                        .iter()
                        .filter(|r| r.kind == "image" && r.sharpness.is_none())
                        .count(),
                }
                .draw(ui);
                if groups.is_empty() {
                    ui.label(t(lang, "No groups yet: press “Find groups” above."));
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (n, g) in groups.iter().enumerate() {
                            // A group is a card of the palette, the same tone a tile lies on (M22.9).
                            card_block(ui, |ui| {
                                let reason = g.reason.label(lang);
                                let advice_text = g.advice.label(lang);
                                let facts = i18n::fill(
                                    lang,
                                    "{} files · {} spare",
                                    &[
                                        g.members.len().to_string(),
                                        db::human_in(lang, g.waste),
                                    ],
                                );
                                ui.horizontal(|ui| {
                                    ui.label(num(ui, format!("#{}", n + 1), 11.0).color(dim(ui)));
                                    ui.label(egui::RichText::new(reason).size(13.0).strong());
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(num(ui, facts, 11.0).color(dim(ui)));
                                        },
                                    );
                                });
                                let keep = dupes::keep_of(&items, g);
                                let name = Path::new(&items[keep].path)
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(&items[keep].path);
                                let decided = g
                                    .members
                                    .iter()
                                    .any(|&i| items[i].decision.as_deref() == Some("keep"));
                                let advice = i18n::fill(lang, "{}: keep {} — {}", &[if decided { "decision" } else { "advice" }.to_string(), name.to_string(), advice_text.to_string()]);
                                ui.label(egui::RichText::new(advice).size(11.0).color(dim(ui)));
                                ui.add_space(4.0);
                                let row: Vec<&FileRow> =
                                    g.members.iter().map(|&i| &items[i]).collect();
                                draw_files(ui, ctx, &mut cells, &row);
                            });
                        }
                    });
            }
            View::Calendar => {
                egui::ScrollArea::vertical()
                    .id_salt("calendar-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut by_day: std::collections::BTreeMap<String, Vec<usize>> =
                            std::collections::BTreeMap::new();
                        for &i in &visible {
                            let k = items[i]
                                .taken_at
                                .as_deref()
                                .map(|d| d.chars().take(10).collect::<String>())
                                .unwrap_or_else(|| "no date".into());
                            by_day.entry(k).or_default().push(i);
                        }
                        let months: BTreeSet<String> = by_day
                            .keys()
                            .filter(|k| k.as_str() != "no date")
                            .map(|d| d.chars().take(7).collect())
                            .collect();

                        // The calendar layers: year → month → week → day. The tabs go back up, a double click
                        // on a cell goes one layer down.
                        ui.horizontal(|ui| {
                            for (scale, label) in [
                                (CalScale::Year, "Year"),
                                (CalScale::Month, "Month"),
                                (CalScale::Week, "Week"),
                                (CalScale::Day, "Day"),
                            ] {
                                if ui
                                    .selectable_label(cal_scale == scale, t(lang, label))
                                    .clicked()
                                {
                                    // The selected day is the anchor: the month and the week open where it lies.
                                    if let Some(d) = cal_day.as_deref().and_then(parse_date) {
                                        cal_year = d.year();
                                        cal_month = d.month();
                                        cal_week = monday_of(d);
                                    }
                                    // In "Day" without a selected day we show today if it is in the open month, otherwise
                                    // the first day of it.
                                    if scale == CalScale::Day && cal_day.is_none() {
                                        let today = chrono::Local::now().date_naive();
                                        let d = if today.year() == cal_year
                                            && today.month() == cal_month
                                        {
                                            today
                                        } else {
                                            chrono::NaiveDate::from_ymd_opt(
                                                cal_year, cal_month, 1,
                                            )
                                            .unwrap_or(today)
                                        };
                                        cal_day = Some(d.format("%Y-%m-%d").to_string());
                                        cal_week = monday_of(d);
                                    }
                                    cal_scale = scale;
                                }
                            }
                            if word_button(ui, Icon::CalendarToday, t(lang, "Today")).clicked() {
                                let today = chrono::Local::now().date_naive();
                                cal_year = today.year();
                                cal_month = today.month();
                                cal_week = monday_of(today);
                                // On the "Day" layer today is a choice, not a reset.
                                cal_day = if cal_scale == CalScale::Day {
                                    Some(today.format("%Y-%m-%d").to_string())
                                } else {
                                    None
                                };
                                if cal_scale == CalScale::Year {
                                    cal_scale = CalScale::Month;
                                }
                            }
                        });

                        let mut nav = 0i32;
                        ui.horizontal(|ui| {
                            let prev_label = match cal_scale {
                                CalScale::Year => "previous year",
                                CalScale::Month => "previous month with files",
                                CalScale::Week => "previous week",
                                CalScale::Day => "previous day",
                            };
                            let next_label = match cal_scale {
                                CalScale::Year => "next year",
                                CalScale::Month => "next month with files",
                                CalScale::Week => "next week",
                                CalScale::Day => "next day",
                            };
                            // The arrows step by the layer's own unit (M25.10): a year on the
                            // years layer, a month with files on the months layer.
                            let (first_year, last_year) = year_bounds(&months);
                            let prev_enabled = match cal_scale {
                                CalScale::Year => first_year.is_some_and(|y| cal_year > y),
                                CalScale::Week | CalScale::Day => true,
                                CalScale::Month => {
                                    shift_to_file_month(&months, cal_year, cal_month, -1).is_some()
                                }
                            };
                            let next_enabled = match cal_scale {
                                CalScale::Year => last_year.is_some_and(|y| cal_year < y),
                                CalScale::Week | CalScale::Day => true,
                                CalScale::Month => {
                                    shift_to_file_month(&months, cal_year, cal_month, 1).is_some()
                                }
                            };
                            if ui
                                .add_enabled(
                                    prev_enabled,
                                    WordButton::new(Icon::ChevronLeft, ""),
                                )
                                .on_hover_text(t(lang, prev_label))
                                .clicked()
                            {
                                nav = -1;
                            }
                            let title = match cal_scale {
                                CalScale::Year => t(lang, "the years of the archive").to_string(),
                                CalScale::Month => format!("{cal_year}"),
                                CalScale::Week => format!(
                                    "{} {}",
                                    i18n::month_name(lang, cal_month as usize),
                                    cal_year
                                ),
                                CalScale::Day => week_range(lang, cal_week),
                            };
                            ui.heading(title);
                            if ui
                                .add_enabled(
                                    next_enabled,
                                    WordButton::new(Icon::ChevronRight, ""),
                                )
                                .on_hover_text(t(lang, next_label))
                                .clicked()
                            {
                                nav = 1;
                            }
                        });
                        if nav != 0 {
                            match cal_scale {
                                CalScale::Year => {
                                    let (first_year, last_year) = year_bounds(&months);
                                    let lo = first_year.unwrap_or(1900);
                                    let hi = last_year.unwrap_or(2199);
                                    cal_year = (cal_year + nav).clamp(lo, hi);
                                    cal_day = None;
                                }
                                CalScale::Month => {
                                    let target = if nav < 0 {
                                        shift_to_file_month(&months, cal_year, cal_month, -1)
                                    } else {
                                        shift_to_file_month(&months, cal_year, cal_month, 1)
                                    };
                                    if let Some((y, m)) = target {
                                        cal_year = y;
                                        cal_month = m;
                                        cal_day = None;
                                    }
                                }
                                CalScale::Week => {
                                    cal_week += chrono::Duration::days(7 * nav as i64);
                                    cal_year = cal_week.year();
                                    cal_month = cal_week.month();
                                    cal_day = None;
                                }
                                CalScale::Day => {
                                    let d = cal_day
                                        .as_deref()
                                        .and_then(parse_date)
                                        .unwrap_or_else(|| chrono::Local::now().date_naive());
                                    let d = d + chrono::Duration::days(nav as i64);
                                    cal_day = Some(d.format("%Y-%m-%d").to_string());
                                    cal_week = monday_of(d);
                                    cal_year = d.year();
                                    cal_month = d.month();
                                }
                            }
                        }

                        match cal_scale {
                            CalScale::Year => {
                                // The archive's years, newest first (M25.10): the year, its counter
                                // and size, its first snapshot as a cover and a volume bar against
                                // the fullest year.
                                let mut by_year: Vec<(String, usize, i64, Option<usize>)> =
                                    Vec::new();
                                for (day, ids) in &by_day {
                                    let Some(year) = day.get(0..4) else {
                                        continue;
                                    };
                                    if !year.bytes().all(|b| b.is_ascii_digit()) {
                                        continue;
                                    }
                                    let bytes: i64 = ids.iter().map(|&i| items[i].size).sum();
                                    match by_year.iter_mut().find(|e| e.0 == year) {
                                        Some(entry) => {
                                            entry.1 += ids.len();
                                            entry.2 += bytes;
                                        }
                                        None => by_year.push((
                                            year.to_string(),
                                            ids.len(),
                                            bytes,
                                            ids.first().copied(),
                                        )),
                                    }
                                }
                                by_year.sort_by(|a, b| b.0.cmp(&a.0));
                                if by_year.is_empty() {
                                    ui.add_space(8.0);
                                    ui.label(t(lang, "No files in the archive."));
                                    return;
                                }
                                let total_n: usize = by_year.iter().map(|e| e.1).sum();
                                let total_bytes: i64 = by_year.iter().map(|e| e.2).sum();
                                let busiest = by_year.iter().map(|e| e.1).max().unwrap_or(0);
                                ui.horizontal(|ui| {
                                    caps_label(ui, t(lang, "the years of the archive"));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let facts = i18n::fill(
                                                lang,
                                                "{} · {} · {}",
                                                &[
                                                    i18n::count(lang, by_year.len(), "year"),
                                                    i18n::count(lang, total_n, "file"),
                                                    db::human_in(lang, total_bytes),
                                                ],
                                            );
                                            ui.label(num(ui, facts, 10.0).color(dim(ui)));
                                        },
                                    );
                                });
                                ui.add_space(6.0);
                                let cell_w =
                                    ((ui.available_width() - 3.0 * CAL_GAP) / 4.0).max(40.0);
                                let rows = by_year.len().div_ceil(4);
                                for row in 0..rows {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = CAL_GAP;
                                        for col in 0..4usize {
                                            let Some((year, count, bytes, first)) =
                                                by_year.get(row * 4 + col)
                                            else {
                                                ui.allocate_space(egui::vec2(
                                                    cell_w,
                                                    CAL_CARD_H,
                                                ));
                                                continue;
                                            };
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(cell_w, CAL_CARD_H),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_text(t(
                                                lang,
                                                "double-click to open the months of the year",
                                            ));
                                            if ui.is_rect_visible(rect) {
                                                let selected = *year == cal_year.to_string();
                                                paint_arch_card(
                                                    ui,
                                                    ctx,
                                                    &mut cells,
                                                    &items,
                                                    rect,
                                                    "",
                                                    year,
                                                    *count,
                                                    *bytes,
                                                    *first,
                                                    selected,
                                                    busiest,
                                                    lang,
                                                );
                                            }
                                            if resp.double_clicked() {
                                                if let Ok(y) = year.parse::<i32>() {
                                                    cal_year = y;
                                                }
                                                cal_day = None;
                                                if let Some(next) = cal_scale.deeper() {
                                                    cal_scale = next;
                                                }
                                            } else if resp.clicked() {
                                                if let Ok(y) = year.parse::<i32>() {
                                                    cal_year = y;
                                                }
                                                cal_day = None;
                                            }
                                        }
                                    });
                                    ui.add_space(CAL_GAP);
                                }
                            }
                            CalScale::Month => {
                                // The month cards of the year: their counters, their volumes and
                                // the first snapshot of each for the cover.
                                let mut per_month = Vec::with_capacity(12);
                                for m in 1..=12u32 {
                                    let key = month_key(cal_year, m);
                                    let mut count = 0usize;
                                    let mut bytes = 0i64;
                                    let mut first: Option<usize> = None;
                                    for (day, ids) in by_day.range(key.clone()..) {
                                        if !day.starts_with(&key) {
                                            break;
                                        }
                                        count += ids.len();
                                        bytes += ids.iter().map(|&i| items[i].size).sum::<i64>();
                                        if first.is_none() {
                                            first = ids.first().copied();
                                        }
                                    }
                                    per_month.push((count, bytes, first));
                                }
                                let year_n: usize = per_month.iter().map(|(n, _, _)| *n).sum();
                                let year_bytes: i64 = per_month.iter().map(|(_, b, _)| *b).sum();
                                let busiest = per_month.iter().map(|(n, _, _)| *n).max().unwrap_or(0);
                                ui.horizontal(|ui| {
                                    caps_label(
                                        ui,
                                        &i18n::fill(
                                            lang,
                                            "12 months of {}",
                                            &[cal_year.to_string()],
                                        ),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let facts = i18n::fill(
                                                lang,
                                                "{} in the year · {}",
                                                &[
                                                    i18n::count(lang, year_n, "file"),
                                                    db::human_in(lang, year_bytes),
                                                ],
                                            );
                                            ui.label(num(ui, facts, 10.0).color(dim(ui)));
                                        },
                                    );
                                });
                                // A year without files names the nearest month that has them, so
                                // an empty year is a stop on the way, not a dead end (M25.10).
                                if year_n == 0 {
                                    ui.add_space(8.0);
                                    ui.label(t(lang, "No files in this year."));
                                    if let Some((y, m)) =
                                        nearest_file_month(&months, cal_year, cal_month)
                                    {
                                        ui.add_space(4.0);
                                        if ui
                                            .add(WordButton::new(
                                                Icon::CalendarToday,
                                                format!(
                                                    "{} {} {}",
                                                    t(lang, "Go to"),
                                                    i18n::month_name(lang, m as usize),
                                                    y
                                                ),
                                            ))
                                            .clicked()
                                        {
                                            cal_year = y;
                                            cal_month = m;
                                            cal_day = None;
                                        }
                                    }
                                    return;
                                }
                                ui.add_space(6.0);
                                let cell_w =
                                    ((ui.available_width() - 3.0 * CAL_GAP) / 4.0).max(40.0);
                                for row in 0..3u32 {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = CAL_GAP;
                                        for col in 0..4u32 {
                                            let m = row * 4 + col + 1;
                                            let (count, bytes, first) = per_month[(m - 1) as usize];
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(cell_w, CAL_CARD_H),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_text(t(
                                                lang,
                                                "double-click to open the month",
                                            ));
                                            if ui.is_rect_visible(rect) {
                                                let selected = cal_month == m;
                                                paint_arch_card(
                                                    ui,
                                                    ctx,
                                                    &mut cells,
                                                    &items,
                                                    rect,
                                                    &format!("{m:02}"),
                                                    i18n::month_name(lang, m as usize),
                                                    count,
                                                    bytes,
                                                    first,
                                                    selected,
                                                    busiest,
                                                    lang,
                                                );
                                            }
                                            if resp.double_clicked() {
                                                cal_month = m;
                                                cal_day = None;
                                                if let Some(next) = cal_scale.deeper() {
                                                    cal_scale = next;
                                                }
                                            } else if resp.clicked() {
                                                cal_month = m;
                                                cal_day = None;
                                            }
                                        }
                                    });
                                    ui.add_space(CAL_GAP);
                                }
                            }
                            CalScale::Week => {
                                // The weeks that touch the picked month (M25.11): 4–6 tiles, each
                                // with its date range, counter, size, first snapshot as a cover and
                                // a volume bar against the fullest week.
                                let mut weeks: Vec<(chrono::NaiveDate, usize, i64, Option<usize>)> =
                                    Vec::new();
                                for monday in weeks_of_month(cal_year, cal_month) {
                                    let mut count = 0usize;
                                    let mut bytes = 0i64;
                                    let mut cover: Option<usize> = None;
                                    for d in 0..7i64 {
                                        let key =
                                            (monday + chrono::Duration::days(d)).format("%Y-%m-%d").to_string();
                                        if let Some(ids) = by_day.get(&key) {
                                            count += ids.len();
                                            bytes += ids.iter().map(|&i| items[i].size).sum::<i64>();
                                            if cover.is_none() {
                                                cover = ids.first().copied();
                                            }
                                        }
                                    }
                                    weeks.push((monday, count, bytes, cover));
                                }
                                let busiest = weeks.iter().map(|w| w.1).max().unwrap_or(0);
                                let total_n: usize = weeks.iter().map(|w| w.1).sum();
                                let total_bytes: i64 = weeks.iter().map(|w| w.2).sum();
                                let facts = i18n::fill(
                                    lang,
                                    "{} · {} · {}",
                                    &[
                                        i18n::count(lang, weeks.len(), "week"),
                                        i18n::count(lang, total_n, "file"),
                                        db::human_in(lang, total_bytes),
                                    ],
                                );
                                ui.label(num(ui, facts, 11.0).color(dim(ui)));
                                ui.add_space(4.0);
                                let cell_w =
                                    ((ui.available_width() - 2.0 * CAL_GAP) / 3.0).max(60.0);
                                for row in weeks.chunks(3) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = CAL_GAP;
                                        for (monday, count, bytes, cover) in row {
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(cell_w, CAL_CARD_H),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_text(t(
                                                lang,
                                                "double-click to open the days of the week",
                                            ));
                                            if ui.is_rect_visible(rect) {
                                                let selected = *monday == cal_week;
                                                paint_arch_card(
                                                    ui,
                                                    ctx,
                                                    &mut cells,
                                                    &items,
                                                    rect,
                                                    "",
                                                    &week_range(lang, *monday),
                                                    *count,
                                                    *bytes,
                                                    *cover,
                                                    selected,
                                                    busiest,
                                                    lang,
                                                );
                                            }
                                            if resp.double_clicked() {
                                                cal_week = *monday;
                                                cal_year = monday.year();
                                                cal_month = monday.month();
                                                cal_day = None;
                                                if let Some(next) = cal_scale.deeper() {
                                                    cal_scale = next;
                                                }
                                            } else if resp.clicked() {
                                                cal_week = *monday;
                                                cal_year = monday.year();
                                                cal_month = monday.month();
                                                cal_day = None;
                                            }
                                        }
                                    });
                                    ui.add_space(CAL_GAP);
                                }
                            }
                            CalScale::Day => {
                                // The seven days of the picked week (M25.11): the weekday and the
                                // date, the counter, up to three thumbnails and the volume bar.
                                let cell_w =
                                    ((ui.available_width() - 6.0 * CAL_GAP) / 7.0).max(32.0);
                                let cell_h = 150.0;
                                let busiest = (0..7i64)
                                    .map(|d| {
                                        let key = (cal_week + chrono::Duration::days(d))
                                            .format("%Y-%m-%d")
                                            .to_string();
                                        by_day.get(&key).map_or(0, |ids| ids.len())
                                    })
                                    .max()
                                    .unwrap_or(0);
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = CAL_GAP;
                                    for d in 0..7i64 {
                                        let date = cal_week + chrono::Duration::days(d);
                                        let key = date.format("%Y-%m-%d").to_string();
                                        let idxs = by_day.get(&key);
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(cell_w, cell_h),
                                            egui::Sense::click(),
                                        );
                                        let resp = resp.on_hover_text(t(
                                            lang,
                                            "double-click to open the photos of the day",
                                        ));
                                        if ui.is_rect_visible(rect) {
                                            let selected = cal_day.as_deref()
                                                == Some(key.as_str());
                                            let n = idxs.map_or(0, |ids| ids.len());
                                            let th = cal_cell(
                                                ui,
                                                rect.shrink(1.0),
                                                RADIUS_CTRL,
                                                n > 0,
                                                selected,
                                            );
                                            let r = rect.shrink(1.0);
                                            let pad = 5.0;
                                            ui.painter().text(
                                                egui::pos2(r.left() + pad, r.top() + 4.0),
                                                egui::Align2::LEFT_TOP,
                                                i18n::weekday(lang, d as usize),
                                                egui::FontId::proportional(11.0),
                                                if selected {
                                                    th.accent
                                                } else if n > 0 {
                                                    th.text
                                                } else {
                                                    th.text_dim
                                                },
                                            );
                                            ui.painter().text(
                                                egui::pos2(r.left() + pad + 26.0, r.top() + 5.0),
                                                egui::Align2::LEFT_TOP,
                                                date.format("%d.%m").to_string(),
                                                egui::FontId::monospace(10.0),
                                                th.text_dim,
                                            );
                                            ui.painter().text(
                                                egui::pos2(r.right() - pad, r.top() + 5.0),
                                                egui::Align2::RIGHT_TOP,
                                                n.to_string(),
                                                egui::FontId::monospace(10.0),
                                                if selected { th.accent } else { th.text_med },
                                            );
                                            if let Some(ids) = idxs {
                                                let area = egui::Rect::from_min_max(
                                                    egui::pos2(r.left() + 4.0, r.top() + 22.0),
                                                    egui::pos2(r.right() - 4.0, r.bottom() - 10.0),
                                                );
                                                let shown = ids.len().min(3);
                                                let tw = ((area.width()
                                                    - (shown as f32 - 1.0) * 2.0)
                                                    / shown as f32)
                                                    .max(8.0);
                                                for (k, &i) in
                                                    ids.iter().take(shown).enumerate()
                                                {
                                                    let tr = egui::Rect::from_min_size(
                                                        egui::pos2(
                                                            area.left()
                                                                + k as f32 * (tw + 2.0),
                                                            area.top(),
                                                        ),
                                                        egui::vec2(tw, area.height()),
                                                    );
                                                    ui.painter().rect_filled(tr, 2.0, th.canvas);
                                                    paint_thumb(
                                                        ui, ctx, &mut cells, &items[i], tr,
                                                    );
                                                }
                                                let bar = egui::Rect::from_min_size(
                                                    egui::pos2(r.left() + 4.0, r.bottom() - 7.0),
                                                    egui::vec2((r.width() - 8.0).max(4.0), 3.0),
                                                );
                                                let share = if busiest > 0 {
                                                    n as f32 / busiest as f32
                                                } else {
                                                    0.0
                                                };
                                                cal_bar(ui, bar, share);
                                            }
                                        }
                                        if resp.double_clicked() || resp.clicked() {
                                            // A double click ends the drill-down: the photos of the
                                            // day appear below the tiles (M25.11).
                                            cal_day = Some(key.clone());
                                            cal_year = date.year();
                                            cal_month = date.month();
                                            cal_week = monday_of(date);
                                        }
                                    }
                                });
                            }
                        }
                        // The photos of the picked period under the tiles (M25.12): the same cell
                        // view as the grid, above a heading in the words of a month heading.
                        let mut period: Vec<usize> = Vec::new();
                        let title = match cal_scale {
                            CalScale::Year => {
                                let prefix = format!("{cal_year:04}-");
                                for (day, ids) in &by_day {
                                    if day.starts_with(&prefix) {
                                        period.extend(ids);
                                    }
                                }
                                format!("{cal_year}")
                            }
                            CalScale::Month => {
                                let prefix = format!("{cal_year:04}-{cal_month:02}-");
                                for (day, ids) in &by_day {
                                    if day.starts_with(&prefix) {
                                        period.extend(ids);
                                    }
                                }
                                format!(
                                    "{} {}",
                                    i18n::month_name(lang, cal_month as usize),
                                    cal_year
                                )
                            }
                            CalScale::Week => {
                                for d in 0..7i64 {
                                    let key = (cal_week + chrono::Duration::days(d))
                                        .format("%Y-%m-%d")
                                        .to_string();
                                    if let Some(ids) = by_day.get(&key) {
                                        period.extend(ids);
                                    }
                                }
                                week_range(lang, cal_week)
                            }
                            CalScale::Day => {
                                let day = cal_day.clone().unwrap_or_else(|| {
                                    chrono::Local::now()
                                        .date_naive()
                                        .format("%Y-%m-%d")
                                        .to_string()
                                });
                                if let Some(ids) = by_day.get(&day) {
                                    period.extend(ids);
                                }
                                day_title(lang, &day)
                            }
                        };
                        hairline(ui);
                        ui.add_space(8.0);
                        if period.is_empty() {
                            ui.label(t(lang, "No files in this period."));
                        } else {
                            let bytes: i64 = period.iter().map(|&i| items[i].size).sum();
                            day_heading(ui, &title, period.len(), bytes, lang);
                            // Within one day the date is the same on every caption, so the day
                            // layer shows the time instead (M22.5's rule kept for the new list).
                            cells.time_only = cal_scale == CalScale::Day;
                            let row: Vec<&FileRow> =
                                period.iter().map(|&i| &items[i]).collect();
                            draw_files(ui, ctx, &mut cells, &row);
                            cells.time_only = false;
                        }
                        if let Some(idxs) = by_day.get("no date") {
                            hairline(ui);
                            ui.add_space(8.0);
                            egui::CollapsingHeader::new(i18n::fill(lang, "No date — {} files", &[idxs.len().to_string()]))
                            .id_salt("no-date")
                            .show(ui, |ui| {
                                let row: Vec<&FileRow> =
                                    idxs.iter().map(|&i| &items[i]).collect();
                                draw_files(ui, ctx, &mut cells, &row);
                            });
                        }
                    });
            }
            View::Faces => {
                // The settings of the screen open its page (M26.14): the model, its licence, its
                // download, the three thresholds and the two passes stand above the groups they
                // act on, not in the panel that is the map of the application. The block reports
                // the press, and the frame applies it once the tiles release their borrows.
                let model_here = faces::model_present(&self.settings);
                let model_bytes = faces::model_bytes(&self.settings);
                // The count of what the matching sliders would do starts off the UI thread once
                // the tiles release their borrow, whenever the thresholds are open and the count
                // is stale (M26.16).
                if self.face_tuning_open
                    && self.face_plan_rx.is_none()
                    && self.face_plan_at
                        != Some((self.settings.face_match, self.settings.face_match_margin))
                {
                    face_plan_request = true;
                }
                face_press = FaceSettings {
                    lang,
                    threshold: &mut self.settings.face_threshold,
                    match_at: &mut self.settings.face_match,
                    match_margin: &mut self.settings.face_match_margin,
                    consent: &mut self.face_download_consent,
                    model_here,
                    model_bytes,
                    downloading: self.face_download_rx.is_some(),
                    download_progress: self.face_download_progress.as_deref(),
                    pass_running: self.face_rx.is_some(),
                    pass_progress: self.face_progress.as_deref(),
                    clusters: face_clusters.len(),
                    faces: face_total,
                    photos: face_photos,
                    todo: self.face_todo as i64,
                    images: self.face_images as i64,
                    skipped: self.face_skipped as i64,
                    quarantine: face_proposals.len(),
                    open: self.face_tuning_open,
                    plan: self.face_plan.as_ref(),
                    plan_at: self.face_plan_at,
                    plan_counting: self.face_plan_rx.is_some(),
                }
                .draw(ui);
                // The quarantine (M26.17): the faces the matching step offers for the named
                // people. Nothing has joined a group — each tile waits for a confirmation, and a
                // turned-down face stays where it is and is not offered again.
                if face_quarantine {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(t(lang, "Quarantine"))
                                .size(14.0)
                                .strong(),
                        );
                        let people = face_proposals
                            .iter()
                            .map(|p| p.target_id)
                            .collect::<HashSet<i64>>()
                            .len();
                        let facts = format!(
                            "{} · {}",
                            i18n::count(lang, face_proposals.len(), "proposal"),
                            i18n::count(lang, people, "person")
                        );
                        ui.label(num(ui, facts, 11.0).color(dim(ui)));
                    });
                    ui.label(t(
                        lang,
                        "Each face resembles a person you named. Nothing has joined a group: the tick confirms it, the crossed head turns it down and the face stays where it is.",
                    ));
                    if face_proposals.is_empty() {
                        ui.add_space(12.0);
                        ui.label(t(
                            lang,
                            "Nothing waits for confirmation. Name a group, then open “Tuning” and press “Look for the named people”: the close faces will be offered here.",
                        ));
                    } else {
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(WordButton::primary(
                                    Icon::CheckCircle,
                                    format!("{} ({})", t(lang, "Confirm all"), face_proposals.len()),
                                ))
                                .on_hover_text(t(
                                    lang,
                                    "every face below joins the person it resembles; a wrong one is split off on its tile afterwards",
                                ))
                                .clicked()
                            {
                                face_confirm_all = true;
                            }
                        });
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for p in &face_proposals {
                                        draw_face_cell(
                                            ui,
                                            ctx,
                                            &mut face_cells,
                                            &p.face,
                                            lang,
                                            FaceTile::Quarantine {
                                                target: &p.target_label,
                                                similarity: p.similarity,
                                            },
                                        );
                                    }
                                });
                            });
                        if let Some(id) = face_cells.confirmed.take() {
                            face_confirm.push(id);
                        }
                        if let Some(id) = face_cells.rejected.take() {
                            face_reject.push(id);
                        }
                    }
                } else {
                // "All together": the photos that hold at least one face from each marked group.
                // The switch stands with the tiles it changes (M26.14) and counts them here, where
                // the faces of the frame are at hand.
                if face_picked_clusters.len() >= 2 {
                    let mut per_file: HashMap<i64, HashSet<i64>> = HashMap::new();
                    for f in &face_views {
                        if let Some(cid) = f.cluster_id
                            && face_picked_clusters.contains(&cid)
                        {
                            per_file.entry(f.file_id).or_default().insert(cid);
                        }
                    }
                    let n = per_file
                        .values()
                        .filter(|set| face_picked_clusters.iter().all(|c| set.contains(c)))
                        .count();
                    if ui
                        .add_enabled(
                            n > 0,
                            WordButton::new(
                                Icon::Face,
                                if face_together {
                                    format!("{} ({n})", t(lang, "Show the photos (together)"))
                                } else {
                                    format!("{} ({n})", t(lang, "Photos with everyone together"))
                                },
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "show only photos that have a face from every marked group",
                        ))
                        .clicked()
                    {
                        face_together_toggle = true;
                    }
                }
                let faces_n = |n: usize| {
                    i18n::count(lang, n,"person")
                };
                let photos_n = |n: usize| {
                    i18n::count(lang, n,"photo")
                };
                if face_together && face_picked_clusters.len() >= 2 {
                    let mut per_file: HashMap<i64, HashSet<i64>> = HashMap::new();
                    for f in &face_views {
                        if let Some(cid) = f.cluster_id
                            && face_picked_clusters.contains(&cid)
                        {
                            per_file.entry(f.file_id).or_default().insert(cid);
                        }
                    }
                    let ids: HashSet<i64> = per_file
                        .into_iter()
                        .filter(|(_, set)| face_picked_clusters.iter().all(|c| set.contains(c)))
                        .map(|(id, _)| id)
                        .collect();
                    let names: Vec<String> = face_clusters
                        .iter()
                        .filter(|c| face_picked_clusters.contains(&c.id))
                        .map(|c| {
                            if c.label.is_empty() {
                                t(lang, "no name").to_string()
                            } else {
                                c.label.clone()
                            }
                        })
                        .collect();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(t(lang, "Photos with everyone together"))
                                .size(14.0)
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(names.join(" + "))
                                .size(12.0)
                                .color(dim(ui)),
                        );
                    });
                    let found = i18n::fill(lang, "photos: {}", &[ids.len().to_string()]);
                    ui.label(num(ui, found, 11.0).color(dim(ui)));
                    if ids.is_empty() {
                        ui.label(t(
                            lang,
                            "No photo has faces from all the marked groups.",
                        ));
                    }
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let row: Vec<&FileRow> =
                                items.iter().filter(|f| ids.contains(&f.id)).collect();
                            draw_files(ui, ctx, &mut cells, &row);
                        });
                } else {
                let current = face_clusters
                    .iter()
                    .find(|c| Some(c.id) == face_selected)
                    .cloned();
                if let Some(c) = &current {
                    // The name of the group is a subheading of the view: 14 px, the facts in mono 11
                    // (M22.9) — the same rhythm as the album's own card header.
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if c.label.is_empty() {
                                t(lang, "no name").to_string()
                            } else {
                                c.label.clone()
                            })
                            .size(14.0)
                            .strong(),
                        );
                        let facts = format!(
                            "{} · {}",
                            faces_n(c.faces as usize),
                            photos_n(c.photos as usize)
                        );
                        ui.label(num(ui, facts, 11.0).color(dim(ui)));
                    });
                    ui.horizontal(|ui| {
                        ui.label(t(lang, "Person's name:"));
                        ui.add(
                            egui::TextEdit::singleline(&mut face_label_input)
                                .hint_text(t(lang, "e.g. Lisa"))
                                .desired_width(220.0),
                        );
                        if word_button(ui, Icon::Check, t(lang, "Save the name")).clicked() {
                            face_save_label = Some(face_label_input.trim().to_string());
                        }
                    });
                    ui.label(t(
                        lang,
                        "A name pins the group: rebuilding by threshold will not shuffle it, and the closeness in “Tuning” adds faces only through the quarantine. A wrong merge is split by the crossed-head button on the tile and the view stays where it was; tick several strangers and “Split the picked” takes them all out at once.",
                    ));
                } else {
                    ui.label(
                        egui::RichText::new(t(
                            lang,
                            "Pick a group in the list to name it, or split the tiles.",
                        ))
                        .size(12.0)
                        .color(dim(ui)),
                    );
                }
                let shown: Vec<&db::FaceView> = face_views
                    .iter()
                    .filter(|f| face_selected.is_none() || f.cluster_id == face_selected)
                    .collect();
                // A batch naming: mark faces with the tick circle and give them one name.
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{}: {}",
                        t(lang, "People picked"),
                        face_picked.len()
                    ));
                    ui.add(
                        egui::TextEdit::singleline(&mut face_group_input)
                            .hint_text(t(lang, "name for the picked people"))
                            .desired_width(220.0),
                    );
                    if ui
                        .add_enabled(
                            !face_picked.is_empty(),
                            WordButton::new(Icon::Label, t(lang, "Name the picked people")),
                        )
                        .on_hover_text(t(
                            lang,
                            "the picked faces move into one group; an empty name creates an unnamed group",
                        ))
                        .clicked()
                    {
                        face_assign = Some(face_group_input.trim().to_string());
                    }
                    // The inverse of naming (M26.10): the ticked strangers are different people,
                    // so each leaves the open group into its own new one.
                    if ui
                        .add_enabled(
                            face_selected.is_some() && !face_picked.is_empty(),
                            WordButton::new(
                                Icon::NotHim,
                                format!(
                                    "{} ({})",
                                    t(lang, "Split the picked"),
                                    face_picked.len()
                                ),
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "each picked face leaves this group into its own new one; the rest stay",
                        ))
                        .clicked()
                    {
                        face_split_picked = true;
                    }
                    if ui
                        .add_enabled(
                            !face_picked.is_empty(),
                            WordButton::new(Icon::Remove, t(lang, "Unpick")),
                        )
                        .clicked()
                    {
                        face_picked.clear();
                        clear_picked = true;
                    }
                });
                if face_total == 0 {
                    ui.add_space(12.0);
                    ui.label(t(
                        lang,
                        "No faces yet: press “Find faces” above (the face model is required).",
                    ));
                } else if shown.is_empty() {
                    ui.label(t(lang, "No faces in this group."));
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for f in &shown {
                                draw_face_cell(
                                    ui,
                                    ctx,
                                    &mut face_cells,
                                    f,
                                    lang,
                                    FaceTile::Group {
                                        can_split: face_selected.is_some(),
                                    },
                                );
                            }
                        });
                    });
                }
                }
            }
            View::Trash => {
                ui.label(t(
                    lang,
                    "Files in the app trash: untouched on disk. “Restore” brings them back to the archive, “Empty the trash” moves them to the OS trash after a confirmation.",
                ));
                if trash_items.is_empty() {
                    ui.add_space(12.0);
                    ui.label(t(lang, "The trash is empty."));
                } else {
                    ui.horizontal(|ui| {
                        let bytes: i64 = trash_items.iter().map(|r| r.size).sum();
                        let facts = format!(
                            "{} · {}",
                            files_n(trash_items.len()),
                            db::human_in(lang, bytes)
                        );
                        ui.label(num(ui, facts, 11.0).color(dim(ui)));
                        if word_button(ui, Icon::Restore, t(lang, "Restore all")).clicked() {
                            trash_restore_all = true;
                        }
                        // The only red word in the window: this is the one path that changes the
                        // disk, and it asks for a confirmation (M22.9).
                        let b = WordButton::danger(
                            Icon::Delete,
                            format!(
                                "{} ({})",
                                t(lang, "Empty the trash"),
                                trash_items.len()
                            ),
                        );
                        if ui
                            .add(b)
                            .on_hover_text(t(
                                lang,
                                "moved to the OS trash; nothing is deleted for good",
                            ))
                            .clicked()
                        {
                            trash_clear = true;
                        }
                    });
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let row: Vec<&FileRow> = trash_items.iter().collect();
                            draw_files(ui, ctx, &mut cells, &row);
                        });
                }
            }
            // Unreachable: the screen is drawn before the grid (see `ui`), but the enum must be
            // matched completely.
            View::Integrity => {}
            }
            // The selection bar of the mock-up: a floating pill at the bottom edge of the grid,
            // where the eye is after picking a tile (M22.19). The body lives in
            // `ui/shell/selection.rs` (M27.6); the presses are applied here.
            if let Some(press) = selection_bar(ui, lang, &chips, visible.len(), albums.is_empty()) {
                if press.add_album {
                    album_pick_request = true;
                }
                if press.pick_all {
                    clear_chips.pick_all = true;
                }
                if press.clear_pick {
                    clear_chips.clear_pick = true;
                }
            }
                });
        });

        self.items = items;
        self.groups = groups;
        self.trash_items = trash_items;
        self.albums = albums;
        self.album_expanded = album_expanded;
        self.album_browse_all = album_browse;
        self.face_clusters = face_clusters;
        self.face_views = face_views;
        self.face_proposals = face_proposals;
        let face_split = face_cells.split_clicked;
        let face_open = face_cells.open_clicked;
        let face_viewer = face_cells.viewer_clicked;
        self.face_textures = std::mem::take(&mut face_cells.textures);
        self.face_missing = std::mem::take(&mut face_cells.missing);
        self.face_label_input = face_label_input;
        self.face_picked = if clear_picked {
            HashSet::new()
        } else {
            face_cells.picked.clone()
        };
        self.face_group_input = face_group_input;
        self.cal_year = cal_year;
        self.cal_month = cal_month;
        self.cal_day = cal_day;
        self.cal_scale = cal_scale;
        self.cal_week = cal_week;
        let cell_open = cells.open_clicked;
        let cell_click = cells.clicked;
        let keep_click = cells.keep_clicked;
        let restore_click = cells.restore_clicked;
        // Release the borrows of self.textures/missing before open_viewer/reload.
        #[allow(clippy::drop_non_drop)]
        drop(cells);
        // The settings of the duplicates screen (M26.18): the rows and the groups are back in
        // `App`, so the threshold is saved and the pass or the plan runs over them.
        if dupes_press != DupesPress::None {
            let lang = self.settings.lang;
            match dupes_press {
                DupesPress::None => {}
                DupesPress::Save => {
                    self.settings.max_dist = self.max_dist;
                    self.save_settings();
                }
                DupesPress::FindGroups => {
                    let t0 = std::time::Instant::now();
                    self.groups = dupes::find_groups(&self.items, self.max_dist);
                    let waste: i64 = self.groups.iter().map(|g| g.waste).sum();
                    self.status = i18n::fill(
                        lang,
                        "{}, {} duplicates, in {} s",
                        &[
                            i18n::count(lang, self.groups.len(), "group"),
                            db::human_in(lang, waste),
                            format!("{:.1}", t0.elapsed().as_secs_f32()),
                        ],
                    );
                }
                DupesPress::ExportPlan => {
                    let path = db::cache_dir().join("plan.csv");
                    let csv = dupes::plan_csv(&self.items, &self.groups, lang);
                    let rows = csv.lines().count().saturating_sub(1);
                    match std::fs::write(&path, &csv) {
                        Ok(()) => {
                            self.status = i18n::fill(
                                lang,
                                "the plan is written: {} ({} rows)",
                                &[path.display().to_string(), rows.to_string()],
                            )
                        }
                        Err(e) => {
                            self.status = format!("{}: {e}", t(lang, "plan not written"));
                        }
                    }
                }
                DupesPress::CopyPlan => {
                    ctx.copy_text(dupes::plan_csv(&self.items, &self.groups, lang));
                    self.status = t(lang, "plan copied to the clipboard").into();
                }
            }
        }
        // The ribbon's copy of the look of the grid reaches the settings once the frame is over.
        if ribbon_state.changed {
            self.settings.cell_style = ribbon_state.cell_style;
            self.settings.grid_sort = ribbon_state.sort;
            self.settings.grid_layout = ribbon_state.layout;
            view_save = true;
        }
        if view_save {
            self.save_settings();
        }
        // The album dialog opens after the grid borrows are released (M19).
        if let Some(dialog) = album_dialog_request {
            self.album_open_dialog(dialog);
        }
        if let Some(action) = album_action {
            self.album_apply(action);
        }
        if let Some(id) = album_export_request {
            self.export_dialog_open(id);
        }
        // The "add to an album" dialog takes the selection as it was at the click (M22.20).
        if album_pick_request {
            let files: Vec<i64> = self.picked.iter().copied().collect();
            self.album_pick_open(files);
        }
        // A chip removes exactly its own filter; the grid is recomputed on the next frame.
        if clear_chips.query {
            self.query.clear();
        }
        if clear_chips.catalog {
            self.set_catalog_scope(None);
        }
        if let Some(i) = clear_chips.tag_at
            && i < self.tag_filters.len()
        {
            self.tag_filters.remove(i);
        }
        if clear_chips.tags {
            self.tag_filters.clear();
        }
        if clear_chips.year {
            self.year_filter = None;
        }
        if clear_chips.no_date {
            self.only_no_date = false;
        }
        if clear_chips.no_preview {
            self.only_no_preview = false;
        }
        if clear_chips.kind {
            self.kind_filter = KindFilter::All;
        }
        if clear_chips.hits {
            self.semantic_hits = None;
            self.ocr_snippets.clear();
        }
        if clear_chips.album {
            self.album_close();
        }
        if clear_chips.pick_all {
            self.pick_all();
        } else if clear_chips.clear_pick {
            self.clear_picked(t(lang, "the selection is cleared"));
        }
        if let Some(id) = cell_open {
            self.open_viewer(id);
        } else if let Some((id, kind)) = cell_click {
            self.pick_clicked(id, kind, &pick_order);
            self.prefetch_photo(id);
        }
        if empty_click && cell_click.is_none() {
            self.clear_picked(t(lang, "the selection is cleared"));
        }
        if let Some(file_id) = face_viewer {
            self.open_viewer(file_id);
        }
        if trash_restore_all {
            let mut n = 0usize;
            for r in &self.trash_items {
                if db::untrash(&self.db_path, r.id).is_ok() {
                    n += 1;
                }
            }
            self.reload();
            let lang = self.settings.lang;
            self.status = format!(
                "{}: {n}",
                t(lang, "restored from the trash")
            );
        }
        if let Some(id) = restore_click {
            let lang = self.settings.lang;
            match db::untrash(&self.db_path, id) {
                Ok(()) => {
                    self.reload();
                    self.status = t(lang, "file restored from the trash").into();
                }
                Err(e) => self.status = format!("{}: {e}", t(lang, "file not restored")),
            }
        }
        if trash_clear {
            self.trash_confirm = true;
        }
        if let Some(keep_id) = keep_click {
            self.select_one(keep_id);
            if let Some(gi) = self
                .groups
                .iter()
                .position(|g| g.members.iter().any(|&i| self.items[i].id == keep_id))
            {
                let members = self.groups[gi].members.clone();
                let mut drops = Vec::new();
                for &i in &members {
                    if self.items[i].id == keep_id {
                        self.items[i].decision = Some("keep".into());
                    } else {
                        self.items[i].decision = Some("drop".into());
                        drops.push(self.items[i].id);
                    }
                }
                let name = self
                    .items
                    .iter()
                    .find(|r| r.id == keep_id)
                    .and_then(|r| Path::new(&r.path).file_name().and_then(|s| s.to_str()))
                    .unwrap_or(t(lang, "file"))
                    .to_string();
                match db::mark_keep(&self.db_path, keep_id, &drops) {
                    Ok(()) => {
                        self.status = match self.settings.lang {
                            i18n::Lang::En => format!("kept {name}, {} marked spare", drops.len()),
                            i18n::Lang::Ru => {
                                i18n::fill(lang, "kept {}, {} marked spare", &[name.to_string(), drops.len().to_string()])
                            }
                        }
                    }
                    Err(e) => {
                        self.status =
                            format!("{}: {e}", t(self.settings.lang, "decision not saved"))
                    }
                }
            }
        }
        if let Some(label) = face_save_label
            && let Some(id) = face_selected
        {
            let lang = self.settings.lang;
            // The name is the last decision (M26.11): the step matches the free faces at once and
            // the status says how many joined the person.
            match faces::label(&self.db_path, id, &label) {
                Ok(matched) => {
                    // The proposals have just been rewritten: the count of the thresholds is stale.
                    self.face_plan_at = None;
                    let mut line = if label.is_empty() {
                        t(lang, "group name removed").to_string()
                    } else {
                        i18n::fill(lang, "the group is named: “{}”", std::slice::from_ref(&label))
                    };
                    if matched.worth_telling() {
                        line.push_str(&format!("; {matched}"));
                    }
                    self.status = line;
                    self.reload();
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "name not saved")),
            }
        }
        if face_together_toggle {
            self.face_together = !self.face_together;
        }
        if face_press != FaceSettingsPress::None {
            let lang = self.settings.lang;
            match face_press {
                FaceSettingsPress::None => {}
                FaceSettingsPress::Save => {
                    self.save_settings();
                    // A new closeness or lead: count what it would propose (M26.16).
                    self.face_plan_at = None;
                }
                FaceSettingsPress::Tune => {
                    self.face_tuning_open = !self.face_tuning_open;
                    self.face_plan_at = None;
                }
                FaceSettingsPress::Match => self.start_face_match(),
                FaceSettingsPress::Check => match faces::check_model(&self.settings) {
                    Ok(()) => {
                        self.status = t(lang, "the face model is checked: sha256 matched").into()
                    }
                    Err(e) => {
                        self.status = format!("{}: {e:#}", t(lang, "the face model is not ready"))
                    }
                },
                FaceSettingsPress::Download => self.start_face_download(),
                FaceSettingsPress::StopDownload => {
                    if let Some(p) = &self.face_download_progress {
                        p.cancel();
                        self.status = t(lang, "the face model download: stopping…").into();
                    }
                }
                FaceSettingsPress::FindFaces => self.start_faces(),
                FaceSettingsPress::Recluster => self.start_face_clusters(),
                FaceSettingsPress::StopPass => {
                    if let Some(p) = &self.face_progress {
                        p.cancel();
                        self.status =
                            t(lang, "people: stopping after the current photos…").into();
                    }
                }
            }
        }
        // The quarantine's answers (M26.17): a confirmed face joins the person it resembles, a
        // turned-down one stays where it is and is pinned. A bulk confirmation asks nothing more —
        // the list was on the screen — and a wrong one is split off on its tile afterwards.
        if face_confirm_all {
            let ids: Vec<i64> = self.face_proposals.iter().map(|p| p.face.id).collect();
            if !ids.is_empty() {
                self.answer_quarantine(&ids, true);
            }
        }
        if !face_confirm.is_empty() {
            self.answer_quarantine(&face_confirm, true);
        }
        if !face_reject.is_empty() {
            self.answer_quarantine(&face_reject, false);
        }
        // The count of the matching sliders is started after the presses of the block: a value
        // that was just saved is counted once, with the new number (M26.16).
        if face_plan_request {
            self.start_face_plan();
        }
        if let Some(face_id) = face_split {
            let open = self.face_selected_cluster;
            self.split_face_keeping_view(face_id, open);
        }
        if face_split_picked {
            let open = self.face_selected_cluster;
            self.split_picked_keeping_view(open);
        }
        if face_split.is_none()
            && face_viewer.is_none()
            && let Some(file_id) = face_open
        {
            self.open_from_faces(file_id);
        }
        if let Some(label) = face_assign {
            let ids: Vec<i64> = self.face_picked.iter().copied().collect();
            if !ids.is_empty() {
                let lang = self.settings.lang;
                match faces::group_picked(&self.db_path, &ids, &label) {
                    Ok(cid) => {
                        self.face_selected_cluster = Some(cid);
                        self.face_picked.clear();
                        self.reload();
                        self.status = if label.trim().is_empty() {
                            {
                                    i18n::fill(lang, "{} faces are gathered into a new group; give it a name", &[ids.len().to_string()])
                                }
                        } else {
                            {
                                    i18n::fill(lang, "{} faces are assigned to the group “{}”", &[ids.len().to_string(), label.trim().to_string()])
                                }
                        };
                    }
                    Err(e) => self.status = format!("{}: {e:#}", t(lang, "faces not assigned")),
                }
            }
        }
        if reset {
            self.reset_filters();
        }
        self.viewer_modal(ctx);
        if self.photo_rx.is_some() || !self.photo_jobs.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }
}

/// The frame tests record every interactive target of a screen (M26.6); a widget that moved to
/// `ui::icon` or `ui::widgets` still reports through this one door.
#[cfg(test)]
pub(crate) fn note_target(text: &str, rect: egui::Rect) {
    tests::note_target(text, rect);
}

#[cfg(test)]
mod tests {
    use super::{
        AlbumDialog, App, COAST_DECAY_S, CalScale, IntegrityJob, IntegrityOutcome, IntegrityPlan,
        KindFilter, PickClick, Scroll, SettingsTab, StorageAction, View, Viewer, WHEEL_NOTCH_PTS,
        clamp_pan, album_card_size, cover_rect, days_in_month, db, first_weekday_monday, fit_rect,
        list_meta_px,
        list_name_px,
        list_row_height, monday_of, month_groups, nearest_file_month, one_to_one_zoom, parse_date,
        pick_kind, rotate_rect, rotated_size, score_percentile, shift_month, shift_to_file_month,
        MAX_ZOOM, PANEL_HEAD_H, PANEL_PAD, RIGHT_W,
    };
    use crate::embed;
    use crate::i18n::{self, t};
    use crate::tools;
    use std::collections::BTreeSet;

    /// M26.4: the top strip is exactly `TOP_H` logical points at every `pixels_per_point`, and no
    /// child may raise it. The regression: the search well and the "Tiles" pill filled the available
    /// height, so every pass row a running job added was kept for good — on the owner's Windows
    /// build the strip ended up twice the design (the screenshot of 2026-11-26).
    #[test]
    fn the_top_strip_is_top_h_at_every_scale_and_never_ratchets() {
        use super::{LEFT_W, PILL_H, SEARCH_H, SEARCH_MAX_W, TOP_H};
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-top-strip.db"));
        app.settings.lang = i18n::Lang::En;
        let size = egui::vec2(1240.0, 840.0);
        // One frame of the whole window at a given scale, with every filled rectangle.
        let fills = |app: &mut App, ppp: f32| -> Vec<(egui::Rect, egui::Color32)> {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(ppp);
            super::style(&ctx);
            let raw = || egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut frame = eframe::Frame::_new_kittest();
            let mut rects = Vec::new();
            // The panel remembers its size from the frame before, so the scale is measured after a
            // few frames of the same context; every frame but the last is thrown away.
            for pass in 0..4 {
                let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
                if pass == 3 {
                    for c in &out.shapes {
                        collect_fills(&c.shape, &mut rects);
                    }
                }
                out.drop_without_applying_deltas();
            }
            rects
        };
        // The band of the strip: the panel's own fill, the full window width.
        let band = |rects: &[(egui::Rect, egui::Color32)]| -> f32 {
            rects
                .iter()
                .find(|(r, _)| r.top() <= 0.5 && (r.width() - size.x).abs() < 1.0)
                .map(|(r, _)| r.height())
                .expect("the top strip is drawn")
        };
        // A child of the strip by its width and height: the well, the pill, the toggle, "Settings".
        let find = |rects: &[(egui::Rect, egui::Color32)], w: (f32, f32), h: (f32, f32)| {
            *rects
                .iter()
                .find(|(r, _)| {
                    r.top() < TOP_H
                        && (w.0..=w.1).contains(&r.width())
                        && (h.0..=h.1).contains(&r.height())
                })
                .map(|(r, _)| r)
                .unwrap_or_else(|| panic!("a child of the strip is missing: {rects:?}"))
        };

        for ppp in [1.0_f32, 1.5, 2.0] {
            let f = fills(&mut app, ppp);
            let h = band(&f);
            assert!(
                (h - TOP_H).abs() < 0.01,
                "at {ppp} the strip is {h} px instead of {TOP_H}"
            );
            // The well, the pill, the details toggle and "Settings" keep their own heights, stand on
            // the one row in that order and do not touch each other.
            let well = find(&f, (SEARCH_MAX_W - 16.0, SEARCH_MAX_W + 16.0), (SEARCH_H, SEARCH_H));
            let pill = find(&f, (100.0, 140.0), (PILL_H, PILL_H));
            let toggle = find(&f, (27.0, 29.0), (27.0, 29.0));
            let settings = find(&f, (60.0, 100.0), (PILL_H, PILL_H));
            assert!(
                well.right() < pill.left()
                    && pill.right() < toggle.left()
                    && toggle.right() < settings.left(),
                "at {ppp} the children of the strip overlap: well {well:?}, pill {pill:?}, \
                 toggle {toggle:?}, settings {settings:?}"
            );
            assert!(
                [well, pill, toggle, settings]
                    .iter()
                    .all(|r| r.top() >= 0.0 && r.bottom() <= TOP_H),
                "at {ppp} a child leaves the row: {well:?} {pill:?} {toggle:?} {settings:?}"
            );
            // The content panel begins right below the strip: no dead band.
            assert!(
                f.iter()
                    .any(|(r, _)| (r.top() - TOP_H).abs() < 0.51 && r.left() >= LEFT_W - 0.5),
                "at {ppp} the content does not begin at {TOP_H} px: {:?}",
                f.iter().filter(|(r, _)| r.top() < TOP_H + 4.0).collect::<Vec<_>>()
            );
        }

        // A pass row adds height under the one row while it runs; when the pass ends the strip is
        // exactly `TOP_H` again — nothing ratchets.
        let _ = fills(&mut app, 1.0);
        app.progress = Some(std::sync::Arc::new(db::Progress::default()));
        let running = band(&fills(&mut app, 1.0));
        assert!(
            running > TOP_H + 10.0,
            "the pass row does not add height: {running} px"
        );
        app.progress = None;
        let after = band(&fills(&mut app, 1.0));
        assert!(
            (after - TOP_H).abs() < 0.01,
            "the strip stayed at {after} px after the pass instead of {TOP_H}"
        );
    }

    fn file_row(id: i64, kind: &str, name: &str) -> db::FileRow {
        db::FileRow {
            id,
            path: format!("/tmp/{name}"),
            size: 1,
            mtime: 0,
            sha256: String::new(),
            kind: kind.into(),
            width: 320,
            height: 240,
            taken_at: Some("2024-05-01T10:00".into()),
            taken_src: "exif".into(),
            lat: None,
            lon: None,
            camera: None,
            dhash: None,
            sharpness: None,
            duration_s: (kind == "video").then_some(22.0),
            thumb: None,
            decision: None,
            trashed_at: None,
        }
    }

    /// A models folder with the active model's files present but empty (M25.6): the panel draws the
    /// model block and the tag cloud without loading any weights, and the test does not depend on
    /// the machine's cache.
    fn fake_model_dir(app: &mut App) {
        let dir = std::env::temp_dir().join("photocat-test-models-present");
        let entry = embed::active_entry(&app.settings);
        let model_dir = dir.join(entry.dir);
        std::fs::create_dir_all(&model_dir).expect("the test models folder is made");
        for f in entry.files {
            std::fs::write(model_dir.join(f.name), b"").expect("the test model file is written");
        }
        app.settings.models_dir = dir;
    }

    fn collect_text(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_text(s, out);
                }
            }
            _ => {}
        }
    }

    /// The drawn pictures: a textured rectangle and the tint it is multiplied by (M26.20).
    fn collect_pictures(
        shape: &egui::Shape,
        out: &mut Vec<(egui::Rect, egui::TextureId, egui::Color32)>,
    ) {
        match shape {
            egui::Shape::Rect(r) => {
                if let Some(brush) = &r.brush {
                    out.push((r.rect, brush.fill_texture_id, r.fill));
                }
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_pictures(s, out);
                }
            }
            _ => {}
        }
    }

    /// The boxes of the drawn pictures: a preview is a mesh on the texture, and its box says
    /// whether it was fitted into the frame or covers it (M22.15).
    fn collect_meshes(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Mesh(m) => {
                let mut r = egui::Rect::NOTHING;
                for v in &m.vertices {
                    r.extend_with(v.pos);
                }
                out.push(r);
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_meshes(s, out);
                }
            }
            _ => {}
        }
    }

    /// The drawn text with where it landed: a panel budget is checked by places, not by words.
    fn collect_text_pos(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.pos)),
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_text_pos(s, out);
                }
            }
            _ => {}
        }
    }

    /// The drawn text with its rectangle: a row wider than its panel pushes the panel out of the
    /// window, and the words are the first thing to tell (M22.12).
    fn collect_text_rects(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => {
                // A galley may be anchored at its left, its right or its centre: a right-to-left
                // row places the words by their right edge, and `pos` is that edge, not the left
                // one.
                let size = t.galley.size();
                let rect = match t.galley.job.halign {
                    egui::Align::Min => egui::Rect::from_min_size(t.pos, size),
                    egui::Align::Max => egui::Rect::from_min_size(t.pos - egui::vec2(size.x, 0.0), size),
                    egui::Align::Center => egui::Rect::from_center_size(
                        t.pos + egui::vec2(0.0, size.y * 0.5),
                        size,
                    ),
                };
                out.push((t.galley.text().to_owned(), rect));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_text_rects(s, out);
                }
            }
            _ => {}
        }
    }

    /// Every drawn text section with its font and colour: the screens without a mock-up must put
    /// their numbers in the numeric family and take their colours from the palette (M22.9).
    fn collect_text_formats(
        shape: &egui::Shape,
        out: &mut Vec<(String, egui::FontId, egui::Color32)>,
    ) {
        match shape {
            egui::Shape::Text(t) => {
                let job = &t.galley.job;
                for s in &job.sections {
                    let text = job
                        .text
                        .get(usize::from(s.byte_range.start)..usize::from(s.byte_range.end))
                        .unwrap_or_default()
                        .trim()
                        .to_owned();
                    if !text.is_empty() {
                        // A galley may leave the colour unset, so the frame's fallback and an
                        // override decide what is painted; both are the palette's doing.
                        let color = if s.format.color == egui::Color32::PLACEHOLDER {
                            t.fallback_color
                        } else {
                            s.format.color
                        };
                        out.push((
                            text,
                            s.format.font_id.clone(),
                            t.override_text_color.unwrap_or(color),
                        ));
                    }
                }
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_text_formats(s, out);
                }
            }
            _ => {}
        }
    }

    /// The bounding box of every painted non-text shape: an icon is geometry, so "is there an
    /// icon and where does it sit" is answered by the shapes and not by pixels (M22.8).
    fn collect_bounds(shape: &egui::Shape, out: &mut Option<egui::Rect>) {
        let mut add = |r: egui::Rect| {
            *out = Some(out.map_or(r, |b: egui::Rect| b.union(r)));
        };
        match shape {
            egui::Shape::Rect(r) => add(r.rect),
            egui::Shape::Circle(c) => add(egui::Rect::from_center_size(
                c.center,
                egui::vec2(c.radius * 2.0, c.radius * 2.0),
            )),
            egui::Shape::Path(p) => {
                for pt in &p.points {
                    add(egui::Rect::from_min_max(*pt, *pt));
                }
            }
            egui::Shape::LineSegment { points, .. } => {
                for pt in points {
                    add(egui::Rect::from_min_max(*pt, *pt));
                }
            }
            egui::Shape::QuadraticBezier(q) => {
                for pt in [q.points[0], q.points[1], q.points[2]] {
                    add(egui::Rect::from_min_max(pt, pt));
                }
            }
            egui::Shape::CubicBezier(c) => {
                for pt in c.points {
                    add(egui::Rect::from_min_max(pt, pt));
                }
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_bounds(s, out);
                }
            }
            // Text is not an icon; a mesh or a callback is not used by `paint_icon`.
            _ => {}
        }
    }

    /// Every filled rectangle of a frame with its colour: the 2 px accent edge of the active
    /// settings section is a fill, not a stroke (M22.8).
    fn collect_fills(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Rect(r) if r.fill != egui::Color32::TRANSPARENT => {
                out.push((r.rect, r.fill));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_fills(s, out);
                }
            }
            _ => {}
        }
    }

    /// Every outlined rectangle of a frame with its stroke: the calendar check needs to know which
    /// cell carries the accent frame, and that nothing else does (M22.5).
    fn collect_strokes(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Stroke)>) {
        match shape {
            egui::Shape::Rect(r) if r.stroke != egui::Stroke::NONE => {
                out.push((r.rect, r.stroke));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_strokes(s, out);
                }
            }
            _ => {}
        }
    }

    /// Every rectangle of a frame with its fill, its line and its rounding: a dialog is a card,
    /// so its frame is recognised by the tone, the 1 px line and the 8 px radius together (M22.10).
    fn collect_rect_styles(
        shape: &egui::Shape,
        out: &mut Vec<(egui::Rect, egui::Color32, egui::Stroke, egui::CornerRadius)>,
    ) {
        match shape {
            egui::Shape::Rect(r) => out.push((r.rect, r.fill, r.stroke, r.corner_radius)),
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_rect_styles(s, out);
                }
            }
            _ => {}
        }
    }

    /// One frame of the whole window with every outlined rectangle: the accent frame of a picked
    /// calendar cell is a 1 px stroke of the palette accent, so its colour and width are checkable.
    fn window_strokes(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(egui::Rect, egui::Stroke)> {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let mut rects = Vec::new();
        for c in &out.shapes {
            collect_strokes(&c.shape, &mut rects);
        }
        out.drop_without_applying_deltas();
        rects
    }

    /// One frame of the whole window with every filled rectangle: the accent edge of the active
    /// section of the settings dialog is a 2 px fill, and a fill is not a stroke (M22.8).
    fn window_fills(app: &mut App, ctx: &egui::Context) -> Vec<(egui::Rect, egui::Color32)> {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1240.0, 840.0),
            )),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let mut fills = Vec::new();
        for c in &out.shapes {
            collect_fills(&c.shape, &mut fills);
        }
        out.drop_without_applying_deltas();
        fills
    }

    /// One frame of the whole window at a given size with the position of every word: that is how
    /// the panel budget (M22.3) is checked without a window.
    fn window_layout(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(String, egui::Pos2)> {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// The tag chips of the left panel drawn in a frame without a window: the size of the row and
    /// the place of every chip. Two runs compare the row before and after a click.
    fn chips_layout(app: &mut App, width: f32) -> (egui::Vec2, Vec<(String, egui::Pos2)>) {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 400.0),
            )),
            ..Default::default()
        };
        let mut used = egui::Vec2::ZERO;
        let out = ctx.run_ui(raw, |ui| {
            let counts = app.tag_counts();
            app.tag_chips(ui, &counts);
            used = ui.min_rect().size();
        });
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        (used, texts)
    }

    /// A click on a chip of the cloud drawn alone: the press and the release in two frames of
    /// the same context, as `click_at` does for the whole window.
    fn chips_click(app: &mut App, width: f32, at: egui::Pos2) {
        let ctx = egui::Context::default();
        super::style(&ctx);
        // Frames in order: the chips under the pointer, the press, the release.
        let frames: Vec<Vec<egui::Event>> = vec![
            vec![egui::Event::PointerMoved(at)],
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        ];
        for events in frames {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 400.0),
                )),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| {
                let counts = app.tag_counts();
                app.tag_chips(ui, &counts);
            });
            out.drop_without_applying_deltas();
        }
    }

    /// The "Tags" heading drawn alone: every filled rectangle of the row, so a test can see
    /// whether the 20 px reset target is there or not.
    fn tags_heading_frame(
        app: &mut App,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> Vec<egui::Rect> {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(236.0, 100.0),
            )),
            events,
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| {
            ui.set_width(236.0);
            app.tags_heading(ui);
        });
        let mut fills = Vec::new();
        for c in &out.shapes {
            collect_fills(&c.shape, &mut fills);
        }
        out.drop_without_applying_deltas();
        fills.into_iter().map(|(r, _)| r).collect()
    }

    /// The whole window with the wheel turned over the left panel: the pinned threshold must stay
    /// and the cloud above which it sits must move (M25.6). The clock is shared, as in
    /// `scrolled_grid`.
    fn scrolled_left_panel(
        app: &mut App,
        ctx: &egui::Context,
        clock: &mut f64,
        notches: f32,
    ) -> Vec<(String, egui::Pos2)> {
        // A tall window: the cloud and the years under it are both on screen before the scroll.
        scrolled_panel_at(app, ctx, clock, notches, egui::vec2(1240.0, 1100.0))
    }

    /// The whole window with the wheel turned over the left panel, at any window size (M26.6).
    fn scrolled_panel_at(
        app: &mut App,
        ctx: &egui::Context,
        clock: &mut f64,
        notches: f32,
        size: egui::Vec2,
    ) -> Vec<(String, egui::Pos2)> {
        super::style(ctx);
        let mut drawn = Vec::new();
        for pass in 0..24 {
            let mut events = Vec::new();
            if pass == 0 && notches != 0.0 {
                // The wheel moves the area under the pointer: the scrolling part of the panel.
                // Over the scrolling part: the cloud starts under the pinned 660 px of the
                // panel, and at a short window the whole panel scrolls.
                events.push(egui::Event::PointerMoved(egui::pos2(
                    130.0,
                    (size.y * 0.75).clamp(200.0, 800.0),
                )));
                events.push(wheel_event(-notches));
            }
            let raw = egui::RawInput {
                time: Some(*clock),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut window = eframe::Frame::_new_kittest();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut window));
            drawn.clear();
            for c in &out.shapes {
                collect_text_pos(&c.shape, &mut drawn);
            }
            out.drop_without_applying_deltas();
            *clock += 1.0 / 60.0;
        }
        drawn
    }

    /// One frame of the full-screen viewer without a window: returns all the drawn text.
    /// The only way to check that "paging shows the next file" without a GUI.
    fn viewer_frame(
        app: &mut App,
        ctx: &egui::Context,
        key: Option<egui::Key>,
    ) -> Vec<String> {
        let raw = |key: Option<egui::Key>| {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1240.0, 840.0),
                )),
                ..Default::default()
            };
            if let Some(key) = key {
                raw.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                });
            }
            raw
        };
        // A modal window (an anchored area) does not know its size on the first frame and draws
        // only the background. So the frame is run twice: the event in the first one, the ready
        // shapes from the second.
        let first = ctx.run_ui(raw(key), |ui| {
            let ctx = ui.ctx().clone();
            app.viewer_modal(&ctx);
        });
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(None), |ui| {
            let ctx = ui.ctx().clone();
            app.viewer_modal(&ctx);
        });
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// The text of a full-screen frame with where it landed: the strip budget is checked by places,
    /// not by words (M22.7).
    fn viewer_frame_positions(app: &mut App, ctx: &egui::Context) -> Vec<(String, egui::Pos2)> {
        viewer_frame_positions_at(app, ctx, egui::vec2(1240.0, 840.0))
    }

    /// The same at any window size: the tools row wraps on a narrow window, the body must follow.
    fn viewer_frame_positions_at(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(String, egui::Pos2)> {
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let first = ctx.run_ui(raw(), |ui| {
            let ctx = ui.ctx().clone();
            app.viewer_modal(&ctx);
        });
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| {
            let ctx = ui.ctx().clone();
            app.viewer_modal(&ctx);
        });
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// One frame of the file card without a window: it checks the "not sure" text and the top 3.
    fn card_frame(app: &mut App, ctx: &egui::Context) -> Vec<String> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(320.0, 840.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| app.details_panel(ui));
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// One frame of a "Settings" section without a window: it checks the captions of the section.
    /// The modal window is not drawn: the section is the same function called inside it.
    fn settings_frame(app: &mut App, ctx: &egui::Context, tab: SettingsTab) -> Vec<String> {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(560.0, 1400.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| app.settings_section(ui, tab));
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// One frame of a modal dialog without a window: `picker_modal`, `storage_modal`, `roots_modal`.
    /// Like `viewer_frame`, the frame is run twice: a modal window on the first frame does not
    /// know its size yet and draws only the background.
    fn modal_frame(
        app: &mut App,
        ctx: &egui::Context,
        draw: fn(&mut App, &egui::Context),
    ) -> Vec<String> {
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1240.0, 840.0),
            )),
            ..Default::default()
        };
        let first = ctx.run_ui(raw(), |ui| {
            let ctx = ui.ctx().clone();
            draw(app, &ctx);
        });
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| {
            let ctx = ui.ctx().clone();
            draw(app, &ctx);
        });
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// One dialog frame with the words and their fonts, the fills and every rectangle (fill, line,
    /// rounding): a dialog is a card with one accent button and mono numbers, and all of that is
    /// checkable without a window (M22.10).
    #[derive(Default)]
    struct DialogParts {
        texts: Vec<(String, egui::FontId, egui::Color32)>,
        fills: Vec<(egui::Rect, egui::Color32)>,
        rects: Vec<(egui::Rect, egui::Color32, egui::Stroke, egui::CornerRadius)>,
    }

    /// The dialogs the window has: the folder list, the picker, the three storage confirmations,
    /// the album dialog, the export dialog, the trash confirmation and the settings dialog.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Dialog {
        Roots,
        Picker,
        Storage,
        Album,
        Export,
        Trash,
        Settings,
        /// M26.2: the info dialog of a limited feature (a program that does not start).
        Limited,
    }

    /// The state a dialog needs and the function that draws it: one place for both, so a test
    /// walks over every dialog of the window.
    fn open_dialog(app: &mut App, which: Dialog) -> fn(&mut App, &egui::Context) {
        match which {
            Dialog::Roots => {
                app.roots_open = true;
                App::roots_modal
            }
            Dialog::Picker => {
                app.picker_open = true;
                app.refresh_picker();
                App::picker_modal
            }
            Dialog::Storage => {
                app.storage_confirm = Some(StorageAction::Thumbs);
                App::storage_modal
            }
            Dialog::Album => {
                app.album_selected = app.albums.first().map(|n| n.id);
                app.album_open_dialog(AlbumDialog::Delete);
                App::album_modal
            }
            Dialog::Export => {
                if let Some(id) = app.albums.first().map(|n| n.id) {
                    app.export_dialog_open(id);
                }
                App::export_modal
            }
            Dialog::Trash => {
                let mut row = file_row(1, "image", "trashed.jpg");
                row.trashed_at = Some(1_700_000_000);
                app.trash_items = vec![row];
                app.trash_confirm = true;
                App::trash_modal
            }
            Dialog::Settings => {
                app.settings_open = true;
                App::settings_modal
            }
            Dialog::Limited => {
                // A path that does not start: the same state the status bar reports on a machine
                // without tesseract, and the mark and the dialog are built from it.
                app.settings.tools.tesseract = "/nonexistent/photocat-tesseract".into();
                app.refresh_tool_states();
                app.limited_open = true;
                App::limited_modal
            }
        }
    }

    fn dialog_parts(
        app: &mut App,
        ctx: &egui::Context,
        draw: fn(&mut App, &egui::Context),
    ) -> DialogParts {
        // The palette of the window: a modal inherits the style of the context it is shown in, so
        // the dialog is looked at in the theme the app carries (M22.11).
        super::apply_theme(ctx, app.settings.theme);
        let raw = |t: f64| egui::RawInput {
            time: Some(t),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1240.0, 840.0),
            )),
            ..Default::default()
        };
        // A modal does not know its size on the first frame and fades in over a fifth of a second:
        // the colours of the last frame are the palette's only when the clock has run.
        let mut t = 0.0_f64;
        for _ in 0..20 {
            let out = ctx.run_ui(raw(t), |ui| {
                let ctx = ui.ctx().clone();
                draw(app, &ctx);
            });
            out.drop_without_applying_deltas();
            t += 1.0 / 60.0;
        }
        let out = ctx.run_ui(raw(t), |ui| {
            let ctx = ui.ctx().clone();
            draw(app, &ctx);
        });
        let mut parts = DialogParts::default();
        for c in &out.shapes {
            collect_text_formats(&c.shape, &mut parts.texts);
            collect_fills(&c.shape, &mut parts.fills);
            collect_rect_styles(&c.shape, &mut parts.rects);
        }
        out.drop_without_applying_deltas();
        parts
    }

    /// One frame of the whole window without a window: it checks the month groups and their order.
    /// `eframe::Frame::_new_kittest` is the standard test frame of eframe, no window is opened.
    fn window_frame(app: &mut App, ctx: &egui::Context) -> Vec<String> {
        window_frame_with(app, ctx, Vec::new())
    }

    /// The same frame with keyboard events: that is how Esc and Ctrl+A are checked without a GUI.
    fn window_frame_with(
        app: &mut App,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> Vec<String> {
        window_frame_at(app, ctx, events, egui::vec2(1240.0, 840.0))
    }

    /// A frame at a given window size: a tall window is needed so that the blocks of the left
    /// panel (the list of face groups) are not cut off and land in the drawn text.
    fn window_frame_at(
        app: &mut App,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        size: egui::Vec2,
    ) -> Vec<String> {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// One frame of the whole window with every drawn word, its font and its colour: the screens
    /// without a mock-up are checked for the numeric family and for the palette (M22.9).
    fn window_text_formats(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(String, egui::FontId, egui::Color32)> {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text_formats(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// The rectangles of the frame (fills and strokes): a row that does not fit its panel paints
    /// past the window, and a word alone can hide inside the padding of a button (M22.12).
    fn collect_rect_bounds(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.rect),
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_rect_bounds(s, out);
                }
            }
            _ => {}
        }
    }

    /// One frame of the whole window with every rectangle it painted.
    fn window_rects_at(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<egui::Rect> {
        super::style(ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        let mut rects = Vec::new();
        for c in &out.shapes {
            collect_rect_bounds(&c.shape, &mut rects);
        }
        out.drop_without_applying_deltas();
        rects
    }

    /// One frame of the whole window with every word and where it landed, at any window size.
    fn window_word_rects_at(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(String, egui::Rect)> {
        super::style(ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text_rects(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
    }

    /// The whole window with the wheel turned over the grid: egui smooths a notch over ~10 frames,
    /// so the clock has to run and several frames are needed for the grid to move (M22.4). The
    /// clock is shared between the calls: egui reads a step backwards as no time at all.
    fn scrolled_grid(
        app: &mut App,
        ctx: &egui::Context,
        clock: &mut f64,
        notches: f32,
    ) -> Vec<(String, egui::Pos2)> {
        super::style(ctx);
        let size = egui::vec2(1240.0, 840.0);
        let mut drawn = Vec::new();
        for pass in 0..24 {
            let mut events = Vec::new();
            if pass == 0 && notches != 0.0 {
                // The wheel moves the area under the pointer, so it has to lie over the grid.
                events.push(egui::Event::PointerMoved(egui::pos2(700.0, 400.0)));
                events.push(wheel_event(-notches));
            }
            let raw = egui::RawInput {
                time: Some(*clock),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut window = eframe::Frame::_new_kittest();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut window));
            drawn.clear();
            for c in &out.shapes {
                collect_text_pos(&c.shape, &mut drawn);
            }
            out.drop_without_applying_deltas();
            *clock += 1.0 / 60.0;
        }
        drawn
    }

    /// A key press without modifiers — for the headless check of Esc and Ctrl+A.
    fn key_event(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    // ---- M22.2b: scrolling with the wheel and the touchpad ---------------------------------

    /// A touchpad event: on Linux and Windows winit gives exact deltas without a source.
    fn trackpad_event(dy: f32) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        }
    }

    /// A touchpad event with a modifier (Ctrl/Cmd is a scale gesture, not a scroll).
    fn trackpad_event_mod(dy: f32, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers,
        }
    }

    /// A wheel event: one "notch" is one line (winit), egui converts it into points itself.
    fn wheel_event(dy: f32) -> egui::Event {
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, dy),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        }
    }

    /// One frame of the scrolling profile: feed the events, run `Scroll::pump` and return how
    /// many points it added to the frame scroll and whether it asks for the next frame.
    fn scroll_frame(
        scroll: &mut Scroll,
        ctx: &egui::Context,
        t: f64,
        events: Vec<egui::Event>,
    ) -> (bool, egui::Vec2) {
        scroll_frame_mod(scroll, ctx, t, events, Default::default())
    }

    /// The same with the modifier held: that is how "Ctrl + scroll is a zoom" is checked.
    fn scroll_frame_mod(
        scroll: &mut Scroll,
        ctx: &egui::Context,
        t: f64,
        events: Vec<egui::Event>,
        modifiers: egui::Modifiers,
    ) -> (bool, egui::Vec2) {
        let mut events = events;
        if modifiers != egui::Modifiers::NONE {
            events.insert(0, egui::Event::ModifiersChanged(modifiers));
        }
        let raw = egui::RawInput {
            time: Some(t),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut wants = false;
        let mut added = egui::Vec2::ZERO;
        let out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            let before = ctx.input(|i| i.smooth_scroll_delta);
            wants = scroll.pump(&ctx);
            added = ctx.input(|i| i.smooth_scroll_delta) - before;
        });
        out.drop_without_applying_deltas();
        (wants, added)
    }

    /// A six-frame touchpad gesture and the coast to a stop: returns the distance travelled and
    /// how many frames it took.
    fn swipe_and_coast(scroll: &mut Scroll, ctx: &egui::Context) -> (f32, usize) {
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        // The gesture: 6 frames of 20 px — 1200 px/s, a usual short fling speed.
        for _ in 0..6 {
            let (wants, _) = scroll_frame(scroll, ctx, t, vec![trackpad_event(-20.0)]);
            assert!(!wants, "coasting does not start during a gesture");
            t += dt;
        }
        // The pause between the fingers lifting and the coast starting is not a scroll.
        let mut waited = 0;
        while waited < 20 {
            let (wants, _) = scroll_frame(scroll, ctx, t, Vec::new());
            t += dt;
            waited += 1;
            if wants {
                break;
            }
        }
        assert!(waited < 20, "coasting did not start after the fingers lift");
        let mut coasted = 0.0;
        let mut frames = 0;
        loop {
            let (wants, added) = scroll_frame(scroll, ctx, t, Vec::new());
            t += dt;
            frames += 1;
            coasted -= added.y;
            if !wants {
                break;
            }
            assert!(frames < 600, "coasting never ends");
        }
        (coasted, frames)
    }

    /// A wheel notch used to be 40 px on a grid of 2000 rows — 50 notches to a month. Now one
    /// notch is a third of the default window, and the profile is one for both themes.
    #[test]
    fn wheel_scrolls_a_third_of_the_screen() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let fallback_h = 840.0;
        let speed = ctx.options(|o| o.input_options.line_scroll_speed);
        assert!((speed - WHEEL_NOTCH_PTS).abs() < 0.01, "the notch is not from the profile: {speed}");
        assert!(
            (speed - fallback_h / 3.0).abs() < 0.01,
            "the notch {speed} is not a third of the window {fallback_h}"
        );
        super::apply_theme(&ctx, db::ThemeMode::Light);
        assert_eq!(ctx.options(|o| o.input_options.line_scroll_speed), WHEEL_NOTCH_PTS);
        let decay = ctx
            .style_of(egui::Theme::Light)
            .spacing
            .scroll
            .kinetic
            .decay_time;
        assert!((decay - COAST_DECAY_S).abs() < 1e-6, "the decay is not from the profile: {decay}");
    }

    /// The touchpad: after the fingers lift the gesture continues as a coast and stops by itself.
    /// A short gesture — 200–300 px, not "half a row" and not half a screen.
    #[test]
    fn trackpad_coasts_after_the_fingers_lift() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut scroll = Scroll::default();
        let (coasted, frames) = swipe_and_coast(&mut scroll, &ctx);
        assert!(
            (200.0..=340.0).contains(&coasted),
            "a short gesture coasts {coasted} px — not 200–300"
        );
        assert!(frames > 5, "coasting broke off after {frames} frames");
    }

    /// An end-to-end check on a real window frame: the wheel and the touchpad move the grid itself.
    /// The scrolling profile was checked by numbers above; what matters here is that the addition
    /// does not get lost on the way to the `ScrollArea`, and that the coast runs without touchpad events and fades out by itself.
    #[test]
    fn wheel_and_trackpad_move_the_grid() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-scroll.db"));
        app.settings.grid_layout = db::GridLayout::Flat;
        app.settings.lang = i18n::Lang::En;
        app.items = (0..60)
            .map(|i| file_row(i as i64 + 1, "image", &format!("f{i}.jpg")))
            .collect();
        let ctx = egui::Context::default();
        // The cursor in the centre of the grid: without it the `ScrollArea` does not take the scroll.
        let at_grid = vec![egui::Event::PointerMoved(egui::pos2(700.0, 400.0))];
        // The first visible tile: the smaller name on the screen.
        let first_shown = |texts: &[String]| {
            texts
                .iter()
                .filter_map(|t| t.strip_prefix('f')?.strip_suffix(".jpg")?.parse::<usize>().ok())
                .min()
                .unwrap_or(usize::MAX)
        };
        window_frame_with(&mut app, &ctx, at_grid.clone());
        let top = window_frame_with(&mut app, &ctx, at_grid.clone());
        assert_eq!(first_shown(&top), 0, "the grid does not start at the top: {:?}", top.len());

        // The wheel: two notches (a third of the screen each) — the first tiles go up.
        let mut after_wheel = top.clone();
        for _ in 0..2 {
            after_wheel = window_frame_with(&mut app, &ctx, vec![wheel_event(-1.0)]);
        }
        for _ in 0..20 {
            after_wheel = window_frame_with(&mut app, &ctx, Vec::new());
        }
        let wheel_top = first_shown(&after_wheel);
        assert!(wheel_top > 0, "the wheel did not move the grid");

        // The touchpad: a gesture, and after the fingers lift — frames without events.
        for _ in 0..6 {
            let mut events = vec![trackpad_event(-20.0)];
            events.extend(at_grid.clone());
            window_frame_with(&mut app, &ctx, events);
        }
        // Wait for the coast to start (the state of the profile itself, not "the frame moved":
        // the smoothing of the last deltas moves the grid without inertia too).
        let mut coast_from = None;
        let mut settled_at = None;
        for _ in 0..300 {
            let texts = window_frame_with(&mut app, &ctx, Vec::new());
            if coast_from.is_none() && app.scroll.coasting {
                coast_from = Some(first_shown(&texts));
            } else if coast_from.is_some() && !app.scroll.coasting {
                settled_at = Some(first_shown(&texts));
                break;
            }
        }
        let coast_from = coast_from.expect("coasting did not start after the fingers lift");
        let settled_at = settled_at.expect("coasting did not settle within 300 frames");
        assert!(
            settled_at > coast_from,
            "coasting does not move the grid: was {coast_from}, became {settled_at}"
        );
        // At rest the profile is silent and the grid stands.
        let mut settled = Vec::new();
        for _ in 0..40 {
            settled = window_frame_with(&mut app, &ctx, Vec::new());
        }
        assert_eq!(
            first_shown(&settled),
            settled_at,
            "the grid keeps moving after the coast"
        );
    }

    /// A change of direction gives no jump: a new touch cancels the coast in the same frame.
    #[test]
    fn a_new_gesture_cancels_the_coast() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut scroll = Scroll::default();
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        for _ in 0..4 {
            scroll_frame(&mut scroll, &ctx, t, vec![trackpad_event(-12.0)]);
            t += dt;
        }
        // The first frame after the pause starts the coast.
        let mut started = false;
        for _ in 0..10 {
            let (wants, _) = scroll_frame(&mut scroll, &ctx, t, Vec::new());
            t += dt;
            if wants {
                started = true;
                break;
            }
        }
        assert!(started, "coasting never started");
        // The reverse gesture: in this frame the profile adds nothing — no jump; after that egui
        // itself drives the wheel.
        let (wants, added) = scroll_frame(&mut scroll, &ctx, t, vec![trackpad_event(30.0)]);
        assert!(!wants, "a new gesture did not interrupt the coast");
        assert_eq!(added, egui::Vec2::ZERO, "a jump on a change of direction: {added:?}");
    }

    /// The wheel and any other way of scrolling break the touchpad coast too.
    #[test]
    fn the_wheel_cancels_the_trackpad_coast() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut scroll = Scroll::default();
        let (coasted, _) = swipe_and_coast(&mut scroll, &ctx);
        assert!(coasted > 0.0);
        let (wants, added) = scroll_frame(&mut scroll, &ctx, 10.0, vec![wheel_event(-1.0)]);
        assert!(!wants, "the wheel did not cancel the coast");
        assert_eq!(added, egui::Vec2::ZERO);
    }

    /// Ctrl/Cmd + gesture is a zoom, not a scroll: after it the grid must not roll.
    #[test]
    fn a_ctrl_gesture_does_not_coast() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut scroll = Scroll::default();
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        for _ in 0..6 {
            let (wants, added) = scroll_frame_mod(
                &mut scroll,
                &ctx,
                t,
                vec![trackpad_event_mod(-20.0, egui::Modifiers::COMMAND)],
                egui::Modifiers::COMMAND,
            );
            assert!(!wants);
            assert_eq!(added, egui::Vec2::ZERO, "a zoom gesture moved the grid");
            t += dt;
        }
        for i in 0..30 {
            let (wants, added) = scroll_frame_mod(
                &mut scroll,
                &ctx,
                t + i as f64 * dt,
                Vec::new(),
                egui::Modifiers::NONE,
            );
            assert!(!wants, "coasting started after a zoom gesture");
            assert_eq!(added, egui::Vec2::ZERO);
        }
    }

    /// At rest the profile is silent: no idle frames are requested, the window is not repainted in vain.
    #[test]
    fn frames_are_not_requested_at_rest() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut scroll = Scroll::default();
        for i in 0..30 {
            let (wants, added) = scroll_frame(&mut scroll, &ctx, i as f64 / 60.0, Vec::new());
            assert!(!wants, "a frame was requested without scrolling");
            assert_eq!(added, egui::Vec2::ZERO);
        }
    }

    /// The rule "one profile for every area": no `ScrollArea` sets wheel multipliers of its own
    /// and does not switch the scroll sources on or off.
    #[test]
    fn scroll_areas_do_not_set_their_own_multipliers() {
        // The scroll profile lives in `ui/theme.rs` (M27.6): the rule covers the whole interface.
        let src = concat!(include_str!("app.rs"), include_str!("theme.rs"));
        for needle in [concat!("wheel_scroll", "_multiplier"), concat!(".scroll_", "source(")] {
            assert!(!src.contains(needle), "a hand-rolled scroll rule was found: {needle}");
        }
        assert!(src.contains("ScrollArea"), "the file holds no scroll area at all");
    }

    /// The M22.2b measurement on the real corpus: grid frames while scrolling with the wheel and the touchpad.
    /// Not in the ordinary run: `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
    /// cargo test --release -- --ignored scroll_bench --nocapture`.
    #[test]
    #[ignore]
    fn grid_scroll_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let size = egui::vec2(1240.0, 840.0);
        let mut drive = |events: Vec<egui::Event>, t: f64| {
            let raw = egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut app, ui, &mut frame));
            out.drop_without_applying_deltas();
        };
        let dt = 1.0 / 240.0;
        let mut t: f64 = 0.0;
        let run = |drive: &mut dyn FnMut(Vec<egui::Event>, f64),
                       t: &mut f64,
                       events: Vec<egui::Event>| {
            let start = Instant::now();
            drive(events, *t);
            *t += dt;
            start.elapsed().as_secs_f32() * 1000.0
        };
        let mut times = Vec::new();
        for _ in 0..20 {
            run(&mut drive, &mut t, Vec::new());
        }
        // Wheel notches down — the grid goes from the fresh months to the old ones: one frame per
        // notch, 240 "notches per second", together with loading the previews.
        for _ in 0..80 {
            times.push(run(&mut drive, &mut t, vec![wheel_event(-1.0)]));
        }
        // The touchpad: a continuous gesture with a coast (the profile adds the inertia itself).
        for _ in 0..80 {
            times.push(run(&mut drive, &mut t, vec![trackpad_event(-14.0)]));
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
        println!(
            "corpus: {n} files; frames: {}; p50 {:.2} ms ({:.0} fps), p95 {:.2} ms ({:.0} fps), p99 {:.2} ms",
            times.len(),
            p(0.50),
            1000.0 / p(0.50),
            p(0.95),
            1000.0 / p(0.95),
            p(0.99)
        );
    }

    /// The M25.6 panel budget on the real corpus: the threshold is pinned above the scroll, the tag
    /// cloud opens it, and the years follow; at the owner's 1021 px they are on screen too.
    /// `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
    /// cargo test --release -- --ignored panel_years_measurement --nocapture`.
    #[test]
    #[ignore]
    fn panel_years_measurement() {
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        app.settings.lang = i18n::Lang::Ru;
        let years = app.year_counts();
        let cloud: Vec<&str> = years.iter().take(5).map(|(y, _)| y.as_str()).collect();
        assert_eq!(cloud.len(), 5, "the corpus needs at least five years");
        let ctx = egui::Context::default();
        for height in [840.0, 1021.0] {
            let size = egui::vec2(1240.0, height);
            let _ = window_layout(&mut app, &ctx, size);
            let drawn = window_layout(&mut app, &ctx, size);
            let at = |needle: &str| {
                drawn
                    .iter()
                    .rfind(|(text, pos)| text == needle && pos.x < super::LEFT_W)
                    .map(|(_, pos)| *pos)
                    .unwrap_or_else(|| panic!("“{needle}” is not drawn"))
            };
            let below = |needle: &str| {
                drawn
                    .iter()
                    .rfind(|(text, pos)| text == needle && pos.x < super::LEFT_W)
                    .map(|(_, pos)| format!("{:.1}", pos.y))
                    .unwrap_or_else(|| "below the strip".to_string())
            };
            let threshold = at("Порог фильтра");
            let tags = at("ТЕГИ");
            let strip = height - 28.0;
            let last_old = years.last().map(|(y, _)| y.as_str()).unwrap_or("");
            println!(
                "corpus: {n} files, {} years ({last_old}–{}), window 1240×{height:.0}; the pinned \
                 threshold at y {:.1}, the “Tags” heading at y {:.1}, the “Years” heading at y {}, \
                 the model block at y {}; the bottom strip at y {strip:.1}",
                years.len(),
                cloud[0],
                threshold.y,
                tags.y,
                below("ГОДЫ"),
                below("Модель ИИ")
            );
            assert!(threshold.y < strip, "the pinned threshold is off screen");
            assert!(tags.y < strip, "the cloud is off screen");
        }
        assert!(
            !window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0))
                .iter()
                .any(|(t, _)| t == "Сводка"),
            "the summary is still drawn"
        );
    }

    /// A month heading as `month_header` draws it: a month name, a space, a four-digit year.
    fn is_month_heading(text: &str, lang: i18n::Lang) -> bool {
        let year = text.split_whitespace().last().unwrap_or("");
        year.len() == 4
            && year.chars().all(|c| c.is_ascii_digit())
            && (1..=12).any(|m| text.starts_with(&format!("{} ", i18n::month_name(lang, m))))
    }

    /// The M22.4 pinning on the real corpus: after a wheel notch the month heading of the group
    /// under the top edge is still drawn in the same place. `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
    /// cargo test --release -- --ignored sticky_heading_measurement --nocapture`.
    #[test]
    #[ignore]
    fn sticky_heading_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        let lang = app.settings.lang;
        let ctx = egui::Context::default();
        let mut clock = 0.0_f64;
        // The owner may keep "Flat": the heading exists only in the grouped layout.
        app.settings.grid_layout = db::GridLayout::Months;
        let start = scrolled_grid(&mut app, &ctx, &mut clock, 0.0);
        let (first, top) = start
            .iter()
            .find(|(text, _)| is_month_heading(text, lang))
            .cloned()
            .expect("no month heading on the first screen");
        let began = Instant::now();
        let scrolled = scrolled_grid(&mut app, &ctx, &mut clock, 1.0);
        let frames = began.elapsed();
        let (pinned, placed) = scrolled
            .iter()
            .find(|(text, pos)| is_month_heading(text, lang) && (pos.y - top.y).abs() < 1.5)
            .cloned()
            .unwrap_or_else(|| panic!("no heading is pinned after a notch: {scrolled:?}"));
        println!(
            "corpus: {n} files; the first heading “{first}” at y {:.1}; after a wheel notch “{pinned}” \
             is drawn at y {:.1} ({}); 24 frames in {:.1} ms ({:.1} ms/frame)",
            top.y,
            placed.y,
            if pinned == first { "the same group" } else { "the next group" },
            frames.as_secs_f32() * 1000.0,
            frames.as_secs_f32() * 1000.0 / 24.0
        );
    }

    /// The M22.5 measurement on the real corpus: how much a calendar frame costs in the year and the
    /// month layers, and that the year layer fits a 1240×840 window. `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
    /// cargo test --release -- --ignored calendar_measurement --nocapture`.
    #[test]
    #[ignore]
    fn calendar_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let size = egui::vec2(1240.0, 840.0);
        app.view = View::Calendar;
        fn drive(
            app: &mut App,
            ctx: &egui::Context,
            frame: &mut eframe::Frame,
            size: egui::Vec2,
            t: f64,
        ) -> f32 {
            let raw = egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, frame));
            let ms = start.elapsed().as_secs_f32() * 1000.0;
            out.drop_without_applying_deltas();
            ms
        }
        let mut t = 0.0_f64;
        for (scale, word) in [
            (CalScale::Year, "years"),
            (CalScale::Month, "months"),
            (CalScale::Week, "weeks"),
            (CalScale::Day, "days"),
        ] {
            app.cal_scale = scale;
            for _ in 0..4 {
                drive(&mut app, &ctx, &mut frame, size, t);
                t += 1.0 / 60.0;
            }
            let mut times = Vec::new();
            for _ in 0..16 {
                times.push(drive(&mut app, &ctx, &mut frame, size, t));
                t += 1.0 / 60.0;
            }
            times.sort_by(|a, b| a.total_cmp(b));
            let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
            println!(
                "corpus {n} files, {word} layer: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
                p(0.50),
                1000.0 / p(0.50),
                p(0.95),
                p(0.99)
            );
        }
        // The years layer fits a 1240×840 window: its last year card is on the screen.
        app.cal_scale = CalScale::Year;
        let drawn = window_layout(&mut app, &ctx, size);
        let years = app.year_counts();
        let last_year = years.last().map(|(y, _)| y.clone()).unwrap_or_default();
        let last = drawn
            .iter()
            .find(|(text, _)| text == &last_year)
            .map(|(_, pos)| *pos);
        println!(
            "{} files, {} years; the oldest card “{last_year}” at {last:?} in a 1240×840 window",
            app.items.len(),
            years.len()
        );
    }

    /// The albums screen on the real DB: a root album with eight sub-albums whose covers are real
    /// previews, sixteen 1240×840 frames. The numbers go to `docs/ARCHITECTURE.md` § Measurements.
    /// `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored albums_measurement --nocapture`.
    #[test]
    #[ignore]
    fn albums_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        let ids: Vec<i64> = app.items.iter().map(|f| f.id).collect();
        let covers: Vec<String> = app
            .items
            .iter()
            .filter_map(|f| f.thumb.clone())
            .take(8)
            .collect();
        let mut albums = vec![db::AlbumNode {
            id: 1,
            parent_id: 0,
            position: 0,
            name: "Summer 2024".into(),
            note: String::new(),
            updated_at: "1714557600".into(),
            depth: 0,
            files: ids.len() as i64,
            trashed: 0,
            subalbums: covers.len() as i64,
            bytes: app.items.iter().map(|f| f.size).sum(),
            covers: covers.iter().take(4).cloned().collect(),
        }];
        for i in 0..covers.len() {
            albums.push(db::AlbumNode {
                id: i as i64 + 2,
                parent_id: 1,
                position: i as i64,
                name: format!("Month {}", i + 1),
                note: String::new(),
                updated_at: "1714557600".into(),
                depth: 1,
                files: 12,
                trashed: 0,
                subalbums: 0,
                bytes: 12 * 1024 * 1024,
                // Every sub-album card carries the full mosaic of four previews (M22.21).
                covers: covers.iter().take(4).cloned().collect(),
            });
        }
        app.albums = albums;
        app.album_selected = Some(1);
        app.album_set = ids.into_iter().collect();
        app.album_browse_all = false;
        app.view = View::Albums;

        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let size = egui::vec2(1240.0, 840.0);
        let mut drive = |app: &mut App, t: f64| -> f32 {
            let raw = egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            let ms = start.elapsed().as_secs_f32() * 1000.0;
            out.drop_without_applying_deltas();
            ms
        };
        let mut t = 0.0_f64;
        for _ in 0..4 {
            drive(&mut app, t);
            t += 1.0 / 60.0;
        }
        let mut times = Vec::new();
        for _ in 0..16 {
            times.push(drive(&mut app, t));
            t += 1.0 / 60.0;
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
        println!(
            "corpus {n} files, albums: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
            p(0.50),
            1000.0 / p(0.50),
            p(0.95),
            p(0.99)
        );
        let drawn = window_layout(&mut app, &ctx, size);
        let card = drawn
            .iter()
            .find(|(text, _)| text == "Month 1")
            .map(|(_, pos)| *pos);
        // The grid stays on screen under the cards: the album's snapshots are drawn, not pushed out.
        let snapshots = drawn
            .iter()
            .filter(|(text, _)| {
                let low = text.to_lowercase();
                low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".png") || low.ends_with(".mp4")
            })
            .count();
        println!(
            "{} files, albums at 1240×840: the first sub-album card at {card:?}, {snapshots} snapshot tiles on screen",
            app.items.len()
        );
    }

    /// The full screen on the real DB: the frame, the face chips, the series strip and the
    /// inspector, sixteen 1240×840 frames. The numbers go to `docs/ARCHITECTURE.md`
    /// § Measurements.
    /// `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored viewer_measurement --nocapture`.
    #[test]
    #[ignore]
    fn viewer_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        // The day with the most snapshots: the series strip is part of the measurement.
        let mut best = (0usize, 0i64);
        for r in app.items.iter().filter(|r| r.kind == "image" && r.taken_at.is_some()) {
            let day = r.taken_at.as_deref().map(|d| &d[..10.min(d.len())]);
            let same = app
                .items
                .iter()
                .filter(|x| x.taken_at.as_deref().map(|d| &d[..10.min(d.len())]) == day)
                .count();
            if same > best.0 {
                best = (same, r.id);
            }
        }
        assert!(best.1 != 0, "a photo with a date in the corpus");
        app.open_viewer(best.1);
        app.viewer.as_mut().expect("the viewer is open").inspector = true;
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let size = egui::vec2(1240.0, 840.0);
        let mut drive = |app: &mut App, t: f64| -> f32 {
            let raw = egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            let ms = start.elapsed().as_secs_f32() * 1000.0;
            out.drop_without_applying_deltas();
            ms
        };
        let mut t = 0.0_f64;
        for (inspector, word) in [
            (false, "frame + chips + strip"),
            (true, "frame + chips + strip + inspector"),
        ] {
            app.viewer.as_mut().expect("the viewer is open").inspector = inspector;
            for _ in 0..4 {
                drive(&mut app, t);
                t += 1.0 / 60.0;
            }
            let mut times = Vec::new();
            for _ in 0..16 {
                times.push(drive(&mut app, t));
                t += 1.0 / 60.0;
            }
            times.sort_by(|a, b| a.total_cmp(b));
            let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
            println!(
                "corpus {n} files, full screen ({word}): p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
                p(0.50),
                1000.0 / p(0.50),
                p(0.95),
                p(0.99)
            );
        }
        let faces = app.viewer_faces.as_ref().map(|(_, f)| f.len()).unwrap_or(0);
        let (day, series) = app
            .viewer
            .as_ref()
            .map(|v| (v.day.clone(), v.series.len()))
            .unwrap_or_default();
        println!(
            "the series of {day:?} — {series} snapshots, {faces} faces on the frame"
        );
    }

    fn viewer_with(ids: Vec<i64>, idx: usize) -> Viewer {
        Viewer {
            ids,
            idx,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            rotation: 0,
            inspector: false,
            show_faces: false,
            face_focus: None,
            day: None,
            series: Vec::new(),
            show_text: false,
            slideshow: false,
            interval_s: 3,
            last_advance: std::time::Instant::now(),
        }
    }

    /// Paging in the full screen must change the file within the same second, and a video must
    /// stop. Otherwise the frame of the old video is drawn over the new file.
    /// The owner: "a document on top, a screenshot below, and the furniture later". With close
    /// weights the card must say "not sure", show the top 3 and highlight nothing.
    #[test]
    fn card_writes_not_sure_when_tags_are_close() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.items = vec![file_row(1, "image", "8.jpg")];
        app.selected = Some(1);
        app.tags.insert(
            1,
            vec![
                ("документ".to_string(), 0.276),
                ("интерьер".to_string(), 0.271),
                ("мебель".to_string(), 0.255),
                ("дети".to_string(), 0.080),
            ],
        );
        app.tag_dists = embed::tag_distributions(&app.tags);
        // The Russian text is checked explicitly: the language is a settings field, not a global variable.
        app.settings.lang = i18n::Lang::Ru;
        let texts = card_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t.contains("тег: не уверен")),
            "no honest “not sure”: {texts:?}"
        );
        assert!(texts.iter().any(|t| t.starts_with("документ ")));
        assert!(texts.iter().any(|t| t.starts_with("мебель ")));
        assert!(
            !texts.iter().any(|t| t.starts_with("дети ")),
            "the fourth tag is hidden under “all tags”: {texts:?}"
        );
    }

    #[test]
    fn card_highlights_a_confident_tag() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.selected = Some(1);
        app.tags.insert(
            1,
            vec![
                ("мебель".to_string(), 0.30),
                ("интерьер".to_string(), 0.25),
            ],
        );
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.lang = i18n::Lang::Ru;
        let texts = card_frame(&mut app, &egui::Context::default());
        assert!(texts.iter().any(|t| t == "тег: мебель"), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("не уверен")), "{texts:?}");
    }

    /// M21.3: the card and the inspector are translated completely — the heading, the captions,
    /// the date source, the tags, the own tags and the recognition block. The data (the file name, the tags themselves) is not touched.
    #[test]
    fn english_translates_the_file_card() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-card-i18n.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.items[0].camera = Some("Canon".into());
        app.items[0].taken_src = "filename".into();
        app.selected = Some(1);
        app.tags.insert(
            1,
            vec![
                ("furniture".to_string(), 0.30),
                ("interior".to_string(), 0.25),
            ],
        );
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.lang = i18n::Lang::En;
        let texts = card_frame(&mut app, &egui::Context::default());
        for needle in [
            "File details",
            "SHOOTING PARAMS",
            "DATE AND TIME",
            "RESOLUTION",
            "AI TAGS",
            "MY TAGS",
            "TEXT ON THE PHOTO",
            "Open full screen",
            "To trash",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}”: {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t.starts_with("tag: ")),
            "a tag without an English label: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("file name")),
            "the date source is not translated: {texts:?}"
        );
        for ru in [
            "Сведения о файле",
            "ТЕГИ ИИ",
            "СВОИ ТЕГИ",
            "ТЕКСТ НА ФОТО",
            "Открыть полный экран",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
    }

    /// M21.4: the "Duplicates and series" screen is translated completely — the control panel,
    /// the tile captions and the group row; the names of the duplicate formats (`reason`, `advice`)
    /// are data of the `dupes` module, M21.6 translates them together with the CLI reports.
    #[test]
    fn english_translates_the_duplicates_screen() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-dupes-i18n.db"));
        let mut a = file_row(1, "image", "a.jpg");
        let mut b = file_row(2, "image", "b.jpg");
        a.sha256 = "same".into();
        b.sha256 = "same".into();
        app.items = vec![a, b];
        app.groups = crate::dupes::find_groups(&app.items, 6);
        assert_eq!(app.groups.len(), 1, "one group of exact copies");
        app.settings.lang = i18n::Lang::En;
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        app.view = View::Dupes;
        // A taller frame: the two "missing" filter chips (M25.4) start the scrolling part 28 px
        // lower, so the last control of the duplicates block needs the room the test gives it.
        let texts = window_frame_at(
            &mut app,
            &egui::Context::default(),
            Vec::new(),
            egui::vec2(1240.0, 1000.0),
        );
        for needle in [
            "Duplicates & series",
            "Find groups",
            "Export the plan",
            "Copy the list",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}”: {texts:?}"
            );
        }
        // The group is a card: "#1", the reason and the facts in mono (M22.9).
        assert!(
            texts.iter().any(|t| t == "#1")
                && texts.iter().any(|t| t.contains("2 files") && t.contains("spare")),
            "the group line is not translated: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("Similarity threshold: 6 bits")),
            "the threshold is not translated: {texts:?}"
        );
        for ru in [
            "Найти группы",
            "Экспорт плана",
            "Скопировать список",
            "оставить",
            "без даты",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
    }

    /// M21.4b, M25.10: the calendar is translated completely — the four layer tabs, the years and
    /// the months of the two upper layers, the weekdays of the week layer and the facts of each.
    #[test]
    fn english_translates_the_calendar() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-calendar-i18n.db"));
        let mut may = file_row(1, "image", "may.jpg");
        may.taken_at = Some("2024-05-01T09:10".into());
        app.items = vec![may];
        app.settings.lang = i18n::Lang::En;
        app.view = View::Calendar;
        app.cal_year = 2024;
        app.cal_month = 5;
        let ctx = egui::Context::default();
        // The years layer: its tabs, its heading and the year card.
        app.cal_scale = CalScale::Year;
        let texts = window_frame(&mut app, &ctx);
        for needle in [
            "Year",
            "Month",
            "Week",
            "Day",
            "Today",
            "the years of the archive",
            "2024",
            "1 year · 1 file · 1 B",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}”: {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t == "THE YEARS OF THE ARCHIVE"),
            "the caps heading of the years layer is not translated: {texts:?}"
        );
        // The month layer: the twelve cards of the picked year.
        app.cal_scale = CalScale::Month;
        let texts = window_frame(&mut app, &ctx);
        for needle in ["12 MONTHS OF 2024", "1 file in the year · 1 B", "May", "2024"] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}” in the month layer: {texts:?}"
            );
        }
        // The week layer: its tiles with the date ranges.
        app.cal_scale = CalScale::Week;
        app.cal_week = super::monday_of(
            chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"),
        );
        let texts = window_frame(&mut app, &ctx);
        for needle in ["May 2024", "29 April – 5 May"] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}” in the week layer: {texts:?}"
            );
        }
        // The day layer: the weekday names of the seven days of the picked week.
        app.cal_scale = CalScale::Day;
        let texts = window_frame(&mut app, &ctx);
        for needle in ["Mon", "Sun"] {
            assert!(
                texts.iter().any(|t| t == needle),
                "no weekday “{needle}”: {texts:?}"
            );
        }
        for ru in [
            "Год", "Месяц", "Неделя", "День", "Сегодня", "Пн", "Вс", "мая", "годы архива",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
    }

    /// M21.4c: the "Faces" screen is translated completely — the threshold panel, the group list,
    /// the face tiles and the name fields. The names of people and the thresholds are data and are not translated.
    #[test]
    fn english_translates_the_faces_screen() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-faces-i18n.db"));
        app.face_faces = 2;
        app.face_photos = 1;
        app.face_images = 3;
        app.face_todo = 2;
        app.face_clusters = vec![db::FaceCluster {
            id: 7,
            label: String::new(),
            faces: 2,
            photos: 1,
        }];
        app.face_views = vec![db::FaceView {
            id: 1,
            file_id: 1,
            path: "/tmp/a.jpg".into(),
            taken_at: None,
            thumb: None,
            score: 0.62,
            cluster_id: Some(7),
        }];
        app.face_selected_cluster = Some(7);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Faces;
        // A tall window: the group list in the right panel must not be cut off.
        let texts = window_frame_at(
            &mut app,
            &egui::Context::default(),
            Vec::new(),
            egui::vec2(1240.0, 1400.0),
        );
        for needle in [
            "People",
            "Resume (2)",
            "Rebuild groups",
            "Groups",
            "All people · 2",
            "no name · 1 photo",
            "Person's name:",
            "Save the name",
            "Name the picked people",
            "Unpick",
            "no frame",
            "no date",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}”: {texts:?}"
            );
        }
        for ru in [
            "Лица",
            "Найти лица (2)",
            "Продолжить (2)",
            "Пересобрать группы",
            "Группы",
            "без имени",
            "не он",
            "выбрать",
            "нет кадра",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
    }


    /// M26.16: the People page starts with the model, one line of counters and one row of actions;
    /// the three thresholds live behind the "Tuning" switch, and the switch carries their values.
    /// The group on screen begins at 223 px instead of the row that stood under a stack of
    /// sliders, which took the whole first screen of a laptop window.
    #[test]
    fn the_people_page_keeps_its_thresholds_behind_one_switch() {
        let mut app = App::new(std::path::PathBuf::from(
            "/tmp/photocat-test-people-compact.db",
        ));
        app.face_faces = 2;
        app.face_photos = 1;
        app.face_images = 2;
        app.face_todo = 0;
        app.face_clusters = vec![db::FaceCluster {
            id: 7,
            label: "Lisa".into(),
            faces: 1,
            photos: 1,
        }];
        app.face_views = vec![db::FaceView {
            id: 1,
            file_id: 1,
            path: "/tmp/a.jpg".into(),
            taken_at: Some("2024-05-01".into()),
            thumb: None,
            score: 0.62,
            cluster_id: Some(7),
        }];
        app.face_selected_cluster = Some(7);
        app.settings.lang = i18n::Lang::En;
        // The page above the group depends on whether the face model is on disk; the numbers below
        // were measured with it present, so the test brings its own (empty) model files instead of
        // reading the machine's `~/.cache`.
        app.settings.models_dir = model_dir_with_files();
        app.view = View::Faces;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let pos = |layout: &[(String, egui::Pos2)], needle: &str| {
            layout
                .iter()
                .find(|(t, _)| t == needle)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no “{needle}”: {layout:?}"))
        };
        let layout = window_layout(&mut app, &ctx, size);
        pos(&layout, "Tuning · 0.45 / 0.50 / 0.03");
        assert!(
            !layout.iter().any(|(t, _)| t == "Merge threshold"),
            "the thresholds are open without a press: {layout:?}"
        );
        // The group on screen begins at 223 px; the old stack of three slider labels pushed it
        // past the first screen of a laptop window.
        assert!(
            pos(&layout, "Person's name:").y <= 260.0,
            "the settings still take the top of the page: {:?}",
            pos(&layout, "Person's name:")
        );
        // The switch opens the three rows under the actions row, and the values stay on the switch.
        app.face_tuning_open = true;
        let layout = window_layout(&mut app, &ctx, size);
        let open = pos(&layout, "Merge threshold");
        assert!(
            open.y >= 200.0 && open.y <= 240.0,
            "the thresholds do not open under the actions row: {open:?}"
        );
        assert!(
            pos(&layout, "Closeness to a named person").y > open.y,
            "the matching sliders do not follow the merge threshold: {layout:?}"
        );
        pos(&layout, "Lead over the next person");
        assert!(
            pos(&layout, "Person's name:").y > 340.0,
            "the page did not spend the room on the open thresholds: {:?}",
            pos(&layout, "Person's name:")
        );
        // A 700 px window leaves ~400 px for the block: the open rows fold instead of painting
        // past the window edge (M26.6's rule).
        let narrow = egui::vec2(700.0, 600.0);
        let win = egui::Rect::from_min_size(egui::Pos2::ZERO, narrow);
        for (text, rect) in clipped_words_at(&mut app, &ctx, narrow) {
            assert!(
                win.contains_rect(rect),
                "the open thresholds paint “{text}” outside a 700×600 window: {rect:?}"
            );
        }
    }

    /// M26.5/M26.14: the "People" pane of the settings dialog lives on the People screen — the model
    /// with its licence, the consent and "Download the face model" with its progress and "Stop",
    /// the merge threshold and "Rebuild groups" — the screen owns its settings on its page, not in
    /// the left panel, and the dialog keeps no section for it.
    #[test]
    fn the_people_screen_owns_its_face_model_settings() {
        let mut app = App::new(std::path::PathBuf::from(
            "/tmp/photocat-test-people-settings.db",
        ));
        app.settings.models_dir = std::env::temp_dir().join("photocat-test-faces-never-downloaded");
        app.settings.face_threshold = 0.45;
        app.settings.lang = i18n::Lang::En;
        app.face_faces = 2;
        app.face_photos = 1;
        app.face_images = 3;
        app.face_todo = 2;
        app.face_clusters = vec![db::FaceCluster {
            id: 7,
            label: "Lisa".into(),
            faces: 2,
            photos: 1,
        }];
        app.view = View::Faces;
        // The thresholds live behind the "Tuning" switch since M26.16; the test opens it.
        app.face_tuning_open = true;
        let ctx = egui::Context::default();
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1400.0));
        for needle in [
            "Download the face model",
            "the button is disabled: network consent is required",
            "Merge threshold",
            "Rebuild groups",
            "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}” on the People screen: {texts:?}"
            );
        }
        assert!(
            texts
                .iter()
                .any(|t| t.contains(super::faces::MODEL_ID) && t.contains("not downloaded")),
            "the model state is not on the screen: {texts:?}"
        );
        // M26.14: the settings stand on the page of the screen, right of the 260 px left panel that
        // is the map of the application — they left the panel for the page that owns the faces.
        let layout = window_layout(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
        for needle in [
            "Merge threshold",
            "Download the face model",
            "Rebuild groups",
            "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use",
        ] {
            let pos = layout
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no “{needle}” in the frame: {layout:?}"));
            assert!(
                pos.x >= super::LEFT_W,
                "“{needle}” still stands in the left panel: {pos:?}"
            );
        }
        let model_pos = layout
            .iter()
            .find(|(text, _)| text.contains(super::faces::MODEL_ID))
            .map(|(_, p)| *p)
            .expect("the model state line is missing");
        assert!(
            model_pos.x >= super::LEFT_W,
            "the model state line still stands in the left panel: {model_pos:?}"
        );
        // A running download shows its progress and one "Stop": the transfer can be interrupted.
        let p = std::sync::Arc::new(db::Progress::default());
        p.set_total(2);
        app.face_download_progress = Some(p);
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1400.0));
        assert!(
            texts.iter().any(|t| t == "face files: 0/2"),
            "the progress of the download is not on the screen: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Stop"),
            "the download cannot be stopped: {texts:?}"
        );
        app.face_download_progress = None;
        // The dialog keeps no section for a screen that holds its own settings.
        assert!(
            !SettingsTab::ALL
                .iter()
                .any(|s| s.label(i18n::Lang::En) == "People"),
            "the settings dialog still has a People section"
        );
        app.settings_open = true;
        // The rows of the section list stand in the left column of the dialog, under its heading;
        // the words of the screen behind the modal (the view title, the navigation) do not count.
        // A modal knows its size on the second frame, so every language is drawn twice.
        for lang in i18n::Lang::ALL {
            app.settings.lang = lang;
            let _ = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
            let drawn = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
            let word = t(lang, "People");
            assert!(
                !drawn.iter().any(|(text, pos)| text == word
                    && pos.x > 270.0
                    && pos.x < 440.0
                    && pos.y > 150.0
                    && pos.y < 500.0),
                "the section list still holds “{word}” under {lang:?}: {drawn:?}"
            );
        }
    }

    /// M22.26: the group list is the right panel of the "People" screen, and the ribbon carries
    /// no dead cell-view switch there: the face tiles have one look of their own.
    #[test]
    fn the_faces_screen_keeps_its_list_in_the_right_panel() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-faces-panel.db"));
        app.face_faces = 2;
        app.face_photos = 1;
        app.face_clusters = vec![db::FaceCluster {
            id: 7,
            label: "Lisa".into(),
            faces: 2,
            photos: 1,
        }];
        app.face_views = vec![db::FaceView {
            id: 1,
            file_id: 1,
            path: "/tmp/a.jpg".into(),
            taken_at: None,
            thumb: None,
            score: 0.62,
            cluster_id: Some(7),
        }];
        app.settings.lang = i18n::Lang::En;
        app.view = View::Faces;
        app.face_tuning_open = true;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 1400.0);
        let layout = window_layout(&mut app, &ctx, size);
        let pos = |needle: &str| {
            layout
                .iter()
                .find(|(t, _)| t == needle)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no “{needle}”: {layout:?}"))
        };
        // The list lives on the right, after the 280 px panel edge, not in the left panel.
        assert!(
            pos("Groups").x >= size.x - super::RIGHT_W - 1.0,
            "the group heading is not in the right panel: {:?}",
            pos("Groups")
        );
        assert!(
            pos("All people · 2").x >= size.x - super::RIGHT_W,
            "the group rows are not in the right panel: {:?}",
            pos("All people · 2")
        );
        // The dead look switch and the card's own toggle are gone from this screen.
        for word in ["Tile", "Rows", "List", "Details"] {
            assert!(
                !layout.iter().any(|(t, _)| t == word),
                "the dead control “{word}” is drawn on the People screen: {layout:?}"
            );
        }
        // A narrow window has no room for a 280 px list beside the tiles: the list goes back into
        // the left panel, while the settings stay on the page (M26.14).
        // A tall window: at 700 px the left panel scrolls, and a word below the fold is not drawn.
        let small = egui::vec2(900.0, 1400.0);
        let layout = window_layout(&mut app, &ctx, small);
        let pos = |needle: &str| {
            layout
                .iter()
                .find(|(t, _)| t == needle)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no “{needle}” at 900×1400: {layout:?}"))
        };
        assert!(
            pos("Groups").x < super::LEFT_W,
            "the group list left the left panel of a narrow window: {:?}",
            pos("Groups")
        );
        assert!(
            pos("All people · 2").x < super::LEFT_W,
            "the group rows left the left panel of a narrow window: {:?}",
            pos("All people · 2")
        );
        assert!(
            pos("Merge threshold").x >= super::LEFT_W,
            "the settings of the screen are in the left panel of a narrow window: {:?}",
            pos("Merge threshold")
        );
    }

    /// M21.4d: the trash is translated completely — the screen, the tile and the confirmation dialog.
    /// A modal window does not know its size on the first frame, so there are two frames.
    #[test]
    fn english_translates_the_trash() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-trash-i18n.db"));
        let mut row = file_row(1, "image", "trashed.jpg");
        row.trashed_at = Some(1_700_000_000);
        app.trash_items = vec![row];
        app.settings.lang = i18n::Lang::En;
        app.view = View::Trash;
        app.trash_confirm = true;
        let ctx = egui::Context::default();
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        for needle in [
            "Restore all",
            "Empty the trash (1)",
            "in trash",
            "Empty the trash?",
            "Move to the OS trash",
            "Cancel",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}”: {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t.contains("1 file · ")),
            "the trash counter is not translated: {texts:?}"
        );
        for ru in [
            "Корзина пуста.",
            "Вернуть всё",
            "Очистить корзину (1)",
            "в корзине",
            "вернуть",
            "Очистить корзину?",
            "Переместить в системную корзину",
            "Отмена",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
    }

    /// M21.4e: the "Integrity" screen is translated completely — the fields, the three buttons,
    /// the reminder and the verdict. The report text is the output of the `verify` module (as in the CLI), M21.6 translates it.
    #[test]
    fn english_translates_the_integrity_screen() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity-i18n.db"));
        app.settings.lang = i18n::Lang::En;
        app.view = View::Integrity;
        app.integrity_result = Some(IntegrityOutcome::Verify {
            a: std::path::PathBuf::from("/tmp/a"),
            b: std::path::PathBuf::from("/tmp/b"),
            report: crate::verify::Report {
                files_a: 2,
                files_b: 2,
                only_a: Vec::new(),
                only_b: Vec::new(),
                size_diff: Vec::new(),
                content_diff: Vec::new(),
                read_errors: Vec::new(),
                same: 2,
                hashed: 2,
                hashed_bytes: 20,
                unchecked: 0,
                scan_errors: 0,
                skipped_a: 0,
                skipped_b: 0,
                cancelled: false,
                seconds: 1.0,
                lang: i18n::Lang::En,
            },
        });
        let texts = window_frame(&mut app, &egui::Context::default());
        for want in [
            "Integrity",
            "comparing copies and a sha256 manifest",
            "Folder A (archive):",
            "Folder B (copy):",
            "Manifest file:",
            "Show all paths",
            "Compare the copies",
            "Write the manifest",
            "Check against the manifest",
            "Remind me to check every",
            "0 — do not remind",
            "no manifest set — the reminder stays quiet",
            "the copies match",
            "Copy the report",
        ] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}”: {texts:?}"
            );
        }
        for ru in [
            "Сверить копии",
            "Записать слепок",
            "Проверить по слепку",
            "Показать все пути",
            "Каталог A (архив):",
            "Напоминать о проверке каждые",
            "Скопировать отчёт",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
        // Since M21.6 the report text is the `verify` output in the same language: the report and
        // the screen no longer differ in words or units.
        assert!(
            texts.iter().any(|t| t.contains("verdict: the copies match")),
            "the report is drawn in the report's language: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("вердикт: копии совпадают")),
            "a Russian report is left in the English window: {texts:?}"
        );
    }

    /// The colours a screen may use: the tokens of one palette plus white (an image tint); a
    /// colour with transparency is a tone of the palette over something else and is allowed too.
    fn palette(p: super::Theme) -> Vec<egui::Color32> {
        vec![
            p.canvas,
            p.panel,
            p.card,
            p.field,
            p.border,
            p.border_strong,
            p.text,
            p.text_med,
            p.text_dim,
            p.accent,
            p.accent_hover,
            p.on_accent,
            p.accent_soft,
            p.danger,
            egui::Color32::WHITE,
        ]
    }

    /// The WCAG 2.1 contrast ratio of two opaque tones: 1.0 is the same colour, 21.0 is black on
    /// white. M22.11 checks the palette with it instead of judging by eye.
    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let luminance = |c: egui::Color32| {
            let channel = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.039_28 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            let [r, g, b, _] = c.to_srgba_unmultiplied();
            0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
        };
        let (a, b) = (luminance(a), luminance(b));
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// What the eye sees when a translucent token is laid over a ground. egui keeps colours
    /// premultiplied, so the fill is already weighted by its alpha and is added to the ground.
    fn over(fill: egui::Color32, ground: egui::Color32) -> egui::Color32 {
        let [fr, fg, fb, fa] = fill.to_array();
        let [br, bg, bb, _] = ground.to_array();
        let k = 1.0 - fa as f32 / 255.0;
        let mix = |f: u8, b: u8| (f as f32 + b as f32 * k).round().min(255.0) as u8;
        egui::Color32::from_rgb(mix(fr, br), mix(fg, bg), mix(fb, bb))
    }

    /// One frame of the whole window in a chosen palette with every word, fill and line. The theme
    /// is set as a restart would set it: `settings.theme`, and the window applies it itself. Two
    /// frames, because a modal does not know its size on the first one.
    fn window_parts_in(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
        mode: db::ThemeMode,
    ) -> DialogParts {
        app.settings.theme = mode;
        app.theme_key = None;
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut window = eframe::Frame::_new_kittest();
        let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut window));
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut window));
        let mut parts = DialogParts::default();
        for c in &out.shapes {
            collect_text_formats(&c.shape, &mut parts.texts);
            collect_fills(&c.shape, &mut parts.fills);
            collect_rect_styles(&c.shape, &mut parts.rects);
        }
        out.drop_without_applying_deltas();
        parts
    }

    /// M22.9, M22.11: a screen writes no colour of its own — every drawn word, fill and stroke is a
    /// token of the palette of the theme in use, in both themes. (Text over a darkened photograph
    /// is the documented exception; it is the grey of a mark on a tile, never a theme tone.)
    fn assert_palette(app: &mut App, ctx: &egui::Context, screen: &str, p: super::Theme) {
        let size = egui::vec2(1240.0, 1400.0);
        let mode = if p.dark {
            db::ThemeMode::Dark
        } else {
            db::ThemeMode::Light
        };
        let allowed = palette(p);
        let theme = if p.dark { "dark" } else { "light" };
        let ok = |c: &egui::Color32, what: &str| {
            assert!(
                allowed.iter().any(|q| q == c) || c.a() < 255,
                "the {screen} screen paints {what} off the {theme} palette: {c:?}"
            );
        };
        let parts = window_parts_in(app, ctx, size, mode);
        for (text, _, color) in &parts.texts {
            // Text on a dimmed frame is the documented exception: the background there is a
            // photograph, not the theme. The marks on a tile keep gray(235)/gray(210).
            if *color == egui::Color32::from_gray(235) || *color == egui::Color32::from_gray(210) {
                continue;
            }
            ok(color, &format!("“{text}”"));
        }
        for (_, color) in &parts.fills {
            ok(color, "a fill");
        }
        for (_, _, stroke, _) in &parts.rects {
            if *stroke != egui::Stroke::NONE {
                ok(&stroke.color, "a stroke");
            }
        }
    }

    /// M22.9: the duplicates screen has no mock-up, so it is built from the parts of the main one —
    /// a group is a card of the card tone, "#1" and the facts in mono, the words "keep" and "spare"
    /// stay words, and nothing here is red: the screen touches no file.
    #[test]
    fn the_duplicates_screen_borrows_the_parts_of_the_main_one() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-dupes-card.db"));
        let mut a = file_row(1, "image", "a.jpg");
        let mut b = file_row(2, "image", "b.jpg");
        a.sha256 = "same".into();
        b.sha256 = "same".into();
        app.items = vec![a, b];
        app.groups = crate::dupes::find_groups(&app.items, 6);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Dupes;
        let ctx = egui::Context::default();
        let formats = window_text_formats(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
        let find = |needle: &str| {
            formats
                .iter()
                .find(|(t, _, _)| t == needle)
                .cloned()
                .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
        };
        // The labels are the ones the screen had: the number, the reason, the facts, the buttons.
        let (_, number_font, _) = find("#1");
        assert_eq!(number_font, egui::FontId::monospace(11.0), "the group number is mono");
        find("exact copy");
        let (_, facts_font, _) = find("2 files · 1 B spare");
        assert_eq!(facts_font, egui::FontId::monospace(11.0), "the facts are mono");
        find("Find groups");
        find("keep");
        assert!(
            formats.iter().any(|(t, _, _)| t.contains("keep b.jpg")),
            "the advice keeps its words: {formats:?}"
        );
        // The group is a card: a fill of the card tone across the content panel.
        let content = egui::Rect::from_min_max(
            egui::pos2(super::LEFT_W, 100.0),
            egui::pos2(1240.0, 800.0),
        );
        let fills = window_fills(&mut app, &ctx);
        assert!(
            fills.iter().any(|(r, c)| *c == super::DARK.card
                && content.contains_rect(*r)
                && r.width() > 400.0),
            "the group is not a card: {fills:?}"
        );
        assert!(
            !formats.iter().any(|(_, _, c)| *c == super::DARK.danger),
            "the duplicates screen has no red: {formats:?}"
        );
        assert_palette(&mut app, &ctx, "duplicates", super::DARK);
        assert_palette(&mut app, &ctx, "duplicates", super::LIGHT);
    }

    /// M26.18: the settings of the duplicates screen live on its page — the threshold, "Find
    /// groups", the summary and the plan stand right of the 260 px left panel that is the map of
    /// the application, and the panel draws none of them.
    #[test]
    fn the_duplicates_screen_owns_its_settings() {
        let mut app = App::new(std::path::PathBuf::from(
            "/tmp/photocat-test-dupes-settings.db",
        ));
        let mut a = file_row(1, "image", "a.jpg");
        let mut b = file_row(2, "image", "b.jpg");
        a.sha256 = "same".into();
        b.sha256 = "same".into();
        app.items = vec![a, b];
        app.groups = crate::dupes::find_groups(&app.items, 6);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Dupes;
        let ctx = egui::Context::default();
        let layout = window_layout(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
        let find = |needle: &str| {
            layout
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no “{needle}” in the frame: {layout:?}"))
        };
        for needle in ["Find groups", "Export the plan", "Copy the list"] {
            let pos = find(needle);
            assert!(
                pos.x >= super::LEFT_W,
                "“{needle}” still stands in the left panel: {pos:?}"
            );
        }
        let threshold = layout
            .iter()
            .find(|(text, _)| text.starts_with("Similarity threshold:"))
            .map(|(_, p)| *p)
            .expect("the threshold line is missing");
        assert!(
            threshold.x >= super::LEFT_W,
            "the threshold still stands in the left panel: {threshold:?}"
        );
        // The summary and the hint of the screen moved with the block: the panel keeps none of
        // them, and the group stays below the settings that act on it.
        for needle in [
            "1 in the groups, 0 marked spare, 0 B will be freed",
            "“keep” picks the best frame of the group: it stays, the rest are marked spare. No file is deleted; the decision lives in the DB and lands in the plan.",
        ] {
            let pos = find(needle);
            assert!(
                pos.x >= super::LEFT_W,
                "the settings line still stands in the left panel: {pos:?}"
            );
        }
        assert!(
            find("#1").y > threshold.y,
            "the group does not follow the settings block: {layout:?}"
        );
        // The numbers of the page at 1240×840 (M26.18): the threshold opens the block at 110 px and
        // the first group follows at 311 px, so the settings take ~200 px above the cards.
        let layout = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let at = |needle: &str| {
            layout
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| panic!("no “{needle}” in the frame: {layout:?}"))
        };
        let threshold = at("Similarity threshold: 6 bits out of 64");
        assert!(
            threshold.y >= 100.0 && threshold.y <= 130.0,
            "the threshold does not open the block: {threshold:?}"
        );
        let group = at("#1");
        assert!(
            group.y >= 290.0 && group.y <= 330.0,
            "the group does not start under the settings: {group:?}"
        );
        // A 700 px window: the block folds instead of painting past the edge, and the one action
        // of the screen stays on the page.
        let narrow = egui::vec2(700.0, 600.0);
        let win = egui::Rect::from_min_size(egui::Pos2::ZERO, narrow);
        for (text, rect) in clipped_words_at(&mut app, &ctx, narrow) {
            assert!(
                win.contains_rect(rect),
                "the block paints “{text}” outside a 700×600 window: {rect:?}"
            );
        }
        assert!(
            clipped_words_at(&mut app, &ctx, narrow)
                .iter()
                .any(|(text, r)| text == "Find groups" && r.min.x >= super::LEFT_W),
            "the main action leaves the page in a narrow window"
        );
    }

    /// M22.9: the faces screen keeps the metrics of a face tile (150×150 + 26) and takes the look
    /// from the palette: the date and the score in mono 10, a picked face in the accent.
    #[test]
    fn the_faces_screen_takes_its_caption_from_the_palette() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-faces-card.db"));
        app.face_faces = 1;
        app.face_photos = 1;
        app.face_images = 1;
        app.face_todo = 0;
        app.face_clusters = vec![db::FaceCluster {
            id: 7,
            label: "Lisa".into(),
            faces: 1,
            photos: 1,
        }];
        app.face_views = vec![db::FaceView {
            id: 1,
            file_id: 1,
            path: "/tmp/a.jpg".into(),
            taken_at: Some("2024-05-01 10:00".into()),
            thumb: None,
            score: 0.62,
            cluster_id: Some(7),
        }];
        app.face_selected_cluster = Some(7);
        app.face_picked.insert(1);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Faces;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 1400.0);
        let formats = window_text_formats(&mut app, &ctx, size);
        let find = |needle: &str| {
            formats
                .iter()
                .find(|(t, _, _)| t == needle)
                .cloned()
                .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
        };
        // The tile buttons are icons now: no word "not him", no word "pick" (M22.26).
        assert!(
            !formats
                .iter()
                .any(|(t, _, _)| t == "not him" || t == "pick" || t == "picked"),
            "a face tile still carries a worded button: {formats:?}"
        );
        find("Save the name");
        let (_, title_font, _) = find("Lisa");
        assert_eq!(title_font.size, 14.0, "the group's name is a 14 px subheading");
        let (_, facts_font, _) = find("1 person · 1 photo");
        assert_eq!(facts_font, egui::FontId::monospace(11.0), "the facts are mono");
        let (_, date_font, date_color) = find("2024-05-01");
        assert_eq!(date_font, egui::FontId::monospace(10.0), "the date is mono 10");
        assert_eq!(date_color, super::DARK.text_med);
        let (_, score_font, score_color) = find("0.62");
        assert_eq!(score_font, egui::FontId::monospace(10.0), "the score is mono 10");
        assert_eq!(score_color, super::DARK.text_dim);
        // A picked face carries a 2 px accent frame — the same mark as a picked tile.
        let strokes = window_strokes(&mut app, &ctx, size);
        assert!(
            strokes
                .iter()
                .any(|(_, s)| s.width == 2.0 && s.color == super::DARK.accent),
            "the picked face is not marked in the accent: {strokes:?}"
        );
        assert_palette(&mut app, &ctx, "faces", super::DARK);
        assert_palette(&mut app, &ctx, "faces", super::LIGHT);
    }

    /// M26.10: a wrong merge is undone without leaving the group. The ticked strangers leave in
    /// one press, the ticks clear, the open group stays selected, and a single split moves the
    /// face out while the screen stays where it was.
    #[test]
    fn splitting_faces_keeps_the_people_screen_where_it_was() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-split-view-{}-{stamp}.db",
            std::process::id()
        ));
        let (named, ids) = {
            let c = db::open(&path).unwrap();
            db::insert(&c, &file_row(0, "image", "people.jpg")).unwrap();
            let file_id: i64 = c
                .query_row(
                    "SELECT id FROM files WHERE path=?1",
                    ["/tmp/people.jpg"],
                    |r| r.get(0),
                )
                .unwrap();
            let faces: Vec<db::FaceRow> = (0..4u8)
                .map(|i| db::FaceRow {
                    id: 0,
                    x: i as i32,
                    y: 0,
                    w: 10,
                    h: 10,
                    score: 0.9,
                    quality: 0.8,
                    thumb: None,
                    embedding: vec![1.0, i as f32],
                    cluster_id: None,
                    manual: false,
                })
                .collect();
            db::save_faces_for_file(&c, file_id, "aa", &faces).unwrap();
            let ids: Vec<i64> = db::load_faces(&c).unwrap().iter().map(|f| f.id).collect();
            let named = db::create_face_cluster(&c).unwrap();
            db::label_face_cluster(&c, named, "Lisa").unwrap();
            db::save_face_assignments(
                &mut db::open(&path).unwrap(),
                &ids.iter().map(|&id| (id, Some(named))).collect::<Vec<_>>(),
                false,
            )
            .unwrap();
            (named, ids)
        };
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Faces;
        app.face_selected_cluster = Some(named);
        app.face_picked = ids[0..2].iter().copied().collect();
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let at = targets_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t == "Split the picked (2)")
            .map(|(_, r)| r.center())
            .expect("the ticked strangers have no split action");
        click_at(&mut app, &ctx, at);
        assert_eq!(
            app.face_selected_cluster,
            Some(named),
            "the open group was left"
        );
        assert!(app.face_picked.is_empty(), "the ticks did not clear");
        let group = app
            .face_clusters
            .iter()
            .find(|c| c.id == named)
            .expect("the named group disappeared");
        assert_eq!(group.faces, 2, "the group did not lose exactly the picked faces");
        assert!(
            app.status.contains("left the group"),
            "the status does not say what happened: {:?}",
            app.status
        );

        // One more face leaves by the single split: the view still stays, the group keeps one.
        app.split_face_keeping_view(ids[2], Some(named));
        assert_eq!(app.face_selected_cluster, Some(named));
        let group = app
            .face_clusters
            .iter()
            .find(|c| c.id == named)
            .expect("the named group disappeared");
        assert_eq!(group.faces, 1);
        let moved = app.face_views.iter().find(|v| v.id == ids[2]).unwrap();
        assert_ne!(moved.cluster_id, Some(named), "the split face is still in the group");
    }

    /// M26.17: naming a person proposes the free faces instead of adding them. The quarantine
    /// lists the proposals with the person and the closeness, "Confirm all" moves them into the
    /// group and pins them, and the screen says what happened.
    #[test]
    fn the_quarantine_confirms_a_proposal_and_moves_the_face_only_then() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-quarantine-{}-{stamp}.db",
            std::process::id()
        ));
        let (named, free) = {
            let c = db::open(&path).unwrap();
            db::insert(&c, &file_row(0, "image", "own.jpg")).unwrap();
            db::insert(&c, &file_row(0, "image", "other.jpg")).unwrap();
            let id_of = |name: &str| -> i64 {
                c.query_row(
                    "SELECT id FROM files WHERE path=?1",
                    [format!("/tmp/{name}")],
                    |r| r.get(0),
                )
                .unwrap()
            };
            let add = |name: &str, v: Vec<f32>| -> i64 {
                db::save_faces_for_file(
                    &c,
                    id_of(name),
                    "sha",
                    &[db::FaceRow {
                        id: 0,
                        x: 0,
                        y: 0,
                        w: 40,
                        h: 40,
                        score: 0.9,
                        quality: 30.0,
                        thumb: None,
                        embedding: v,
                        cluster_id: None,
                        manual: false,
                    }],
                )
                .unwrap();
                c.query_row("SELECT MAX(id) FROM faces", [], |r| r.get(0))
                    .unwrap()
            };
            let unit = |deg: f32| -> Vec<f32> {
                let a: f32 = deg.to_radians();
                vec![a.cos(), a.sin(), 0.0, 0.0]
            };
            let own = add("own.jpg", unit(2.0));
            let free = add("other.jpg", unit(20.0));
            let named = db::create_face_cluster(&c).unwrap();
            db::label_face_cluster(&c, named, "Lisa").unwrap();
            db::save_face_assignments(&mut db::open(&path).unwrap(), &[(own, Some(named))], true)
                .unwrap();
            (named, free)
        };
        // The name is the last decision: the matching step runs with it and writes a proposal.
        let report = crate::faces::label(&path, named, "Lisa").unwrap();
        assert_eq!((report.matched, report.people), (1, 1), "{report}");
        let moved = db::load_faces(&db::open(&path).unwrap()).unwrap();
        let proposed = moved.iter().find(|f| f.id == free).unwrap();
        assert_eq!(
            proposed.cluster_id, None,
            "a proposal moved the face into the group before the owner answered"
        );

        let mut app = App::new(path.clone());
        app.settings.lang = i18n::Lang::En;
        app.view = View::Faces;
        app.face_selected_cluster = Some(named);
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        assert!(
            texts.iter().any(|t| t == "in quarantine: 1 proposal — open the group list to confirm them"),
            "the counters do not name the quarantine: {texts:?}"
        );
        // The row is a selectable label of the group list, so its place comes from the frame.
        let row = window_layout(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t == "Quarantine · 1")
            .map(|(_, p)| p)
            .expect("the group list has no quarantine row");
        click_at(&mut app, &ctx, row + egui::vec2(6.0, 4.0));
        assert!(app.face_quarantine, "the quarantine did not open");
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        assert!(
            texts.iter().any(|t| t.starts_with("Lisa 0.")),
            "the proposal does not name the person and the closeness: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Each face resembles a person you named. Nothing has joined a group: the tick confirms it, the crossed head turns it down and the face stays where it is."),
            "the quarantine does not explain itself: {texts:?}"
        );
        // A wrong merge is undone on a tile, and nothing joins the group by itself.
        let at = targets_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t == "Confirm all (1)")
            .map(|(_, r)| r.center())
            .expect("the quarantine has no bulk confirmation");
        click_at(&mut app, &ctx, at);
        assert!(
            app.status.contains("joined the person it resembles"),
            "the status does not say what happened: {:?}",
            app.status
        );
        let faces = db::load_faces(&db::open(&path).unwrap()).unwrap();
        let joined = faces.iter().find(|f| f.id == free).unwrap();
        assert_eq!(joined.cluster_id, Some(named), "the confirmed face did not join");
        assert!(joined.manual, "the confirmed face is not pinned");
        assert!(app.face_proposals.is_empty(), "the answered proposal is still there");
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        assert!(
            texts.iter().any(|t| t == "Nothing waits for confirmation. Name a group, then open “Tuning” and press “Look for the named people”: the close faces will be offered here."),
            "the empty quarantine does not explain how proposals appear: {texts:?}"
        );
    }

    /// M22.9: the trash counts in mono and has exactly one red word — its one action that changes
    /// the disk.
    #[test]
    fn the_trash_paints_only_its_emptying_in_danger() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-trash-card.db"));
        let mut row = file_row(1, "image", "trashed.jpg");
        row.trashed_at = Some(1_700_000_000);
        app.trash_items = vec![row];
        app.settings.lang = i18n::Lang::En;
        app.view = View::Trash;
        let ctx = egui::Context::default();
        let formats = window_text_formats(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
        let find = |needle: &str| {
            formats
                .iter()
                .find(|(t, _, _)| t == needle)
                .cloned()
                .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
        };
        find("Restore all");
        find("in trash");
        // M22.27: the per-tile restore is a round icon target, not a worded button.
        assert!(
            !formats.iter().any(|(t, _, _)| t == "restore"),
            "a worded restore is still on the tile: {formats:?}"
        );
        let (_, empty_font, empty_color) = find("Empty the trash (1)");
        assert_eq!(empty_color, super::DARK.danger, "the emptying is the red word");
        assert_eq!(empty_font.size, 13.0);
        let restore_color = find("Restore all").2;
        assert_ne!(restore_color, super::DARK.danger, "the restore stays neutral");
        let (_, count_font, count_color) = find("1 file · 1 B");
        assert_eq!(count_font, egui::FontId::monospace(11.0), "the counter is mono");
        assert_eq!(count_color, super::DARK.text_med);
        assert_palette(&mut app, &ctx, "trash", super::DARK);
        assert_palette(&mut app, &ctx, "trash", super::LIGHT);
    }

    /// M22.9: the integrity screen is a form of the same window — the title where the grid's title
    /// stands, the path fields in the numeric family, one accent button and no other colour.
    #[test]
    fn the_integrity_screen_takes_its_fields_and_its_one_accent() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity-card.db"));
        app.integrity_a = "/tmp/archive".into();
        app.settings.lang = i18n::Lang::En;
        app.view = View::Integrity;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 1400.0);
        let formats = window_text_formats(&mut app, &ctx, size);
        let find = |needle: &str| {
            formats
                .iter()
                .find(|(t, _, _)| t == needle)
                .cloned()
                .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
        };
        // "Integrity" is also the word of the navigation row (13 px): the view title is the 18 px one.
        let title_font = formats
            .iter()
            .find(|(t, f, _)| t == "Integrity" && f.size == 18.0)
            .map(|(_, f, _)| f.clone())
            .expect("the title of the form");
        assert_eq!(title_font.size, 18.0, "the title is the view title");
        let (_, facts_font, _) = find("comparing copies and a sha256 manifest");
        assert_eq!(facts_font, egui::FontId::monospace(12.0), "the facts are mono 12");
        let (_, path_font, _) = find("/tmp/archive");
        assert_eq!(
            path_font.family,
            egui::FontFamily::Monospace,
            "a path is not proportional text"
        );
        // The title stands at the same place as the title of the grid: the content panel margin
        // of 12 px, not the raw edge of the central panel.
        let layout = window_layout(&mut app, &ctx, size);
        let (_, title_pos) = layout
            .iter()
            .find(|(t, pos)| t == "Integrity" && pos.x > super::LEFT_W)
            .expect("the title of the form");
        assert!(
            title_pos.x >= super::LEFT_W + 12.0,
            "the form starts at the edge of the panel: {title_pos:?}"
        );
        // One accent button: the main action of the screen.
        let content = egui::Rect::from_min_max(
            egui::pos2(super::LEFT_W, 100.0),
            egui::pos2(1240.0, 1000.0),
        );
        let accent_fills = window_fills(&mut app, &ctx)
            .into_iter()
            .filter(|(r, c)| *c == super::DARK.accent && content.contains_rect(*r))
            .count();
        assert_eq!(accent_fills, 1, "the form has exactly one accent fill");
        assert_palette(&mut app, &ctx, "integrity", super::DARK);
        assert_palette(&mut app, &ctx, "integrity", super::LIGHT);
    }

    /// The M22.9 measurement on the real DB: a frame of each screen without a mock-up.
    /// Not in the ordinary run: `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
    /// cargo test --release -- --ignored screens_without_a_mock_up_measurement --nocapture`.
    #[test]
    #[ignore]
    fn screens_without_a_mock_up_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        // The groups of the left panel's button: the screen is measured with its content, not empty.
        app.groups = crate::dupes::find_groups(&app.items, app.max_dist);
        let faces = app.face_views.len();
        if let Some(c) = app.face_clusters.first() {
            app.face_selected_cluster = Some(c.id);
        }
        let ctx = egui::Context::default();
        super::style(&ctx);
        let mut frame = eframe::Frame::_new_kittest();
        let size = egui::vec2(1240.0, 840.0);
        let mut t = 0.0_f64;
        let mut drive = |app: &mut App, t: &mut f64| {
            let raw = egui::RawInput {
                time: Some(*t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            let ms = start.elapsed().as_secs_f32() * 1000.0;
            out.drop_without_applying_deltas();
            *t += 1.0 / 60.0;
            ms
        };
        for (view, screen) in [
            (View::Dupes, "duplicates"),
            (View::Faces, "faces"),
            (View::Trash, "trash"),
            (View::Integrity, "integrity"),
        ] {
            app.view = view;
            // Both palettes (M22.11): the light theme must cost what the dark one costs, and on the
            // real archive no word, fill or line may fall off the palette of the theme in use.
            for (mode, name, theme) in [
                (db::ThemeMode::Dark, "dark", super::DARK),
                (db::ThemeMode::Light, "light", super::LIGHT),
            ] {
                app.settings.theme = mode;
                let mut times = Vec::new();
                for _ in 0..40 {
                    times.push(drive(&mut app, &mut t));
                }
                times.sort_by(|a, b| a.total_cmp(b));
                let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
                println!(
                    "{screen} ({name}): {} files, {} groups, {faces} faces; p50 {:.2} ms ({:.0} fps), p95 {:.2} ms",
                    n,
                    app.groups.len(),
                    p(0.50),
                    1000.0 / p(0.50),
                    p(0.95)
                );
                assert_palette(&mut app, &ctx, screen, theme);
            }
        }
    }

    /// M21.4f: the left panel is translated completely — the model block, the text block and the summary.
    /// The model titles, the tags and the paths are data and stay as they are.
    #[test]
    fn english_translates_the_left_panel() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-left-i18n.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        // An empty models folder: the block says "not downloaded" in both languages.
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 1100.0);
        window_frame_at(&mut app, &ctx, Vec::new(), size);
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        for want in [
            "AI model",
            "model not downloaded",
            "Filter threshold",
            // The two missing numbers are the counts of the filter chips (M25.4), not summary rows;
            // the summary itself is gone (M25.5). The text block moved to the settings (M25.13).
            "No date · 0",
            "No preview · 1",
        ] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}”: {texts:?}"
            );
        }
        for ru in [
            "Модель ИИ",
            "модель не скачана",
            "Настройки модели",
            "Текст на фото",
            "Сводка",
            "Файлов:",
            "Объём:",
            "Без даты ·",
            "Распознать документы",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left: {texts:?}"
            );
        }
    }

    /// M21.4f: the sections of the "Settings" dialog are translated completely: the model, the
    /// indexing, the tags with the dictionary, the storage and the external programs. The face
    /// model left the dialog in M26.5 — it is checked on the People screen itself.
    #[test]
    fn english_translates_the_settings_panes() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-settings-i18n.db"));
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        app.settings.lang = i18n::Lang::En;
        app.refresh_tool_states();
        let ctx = egui::Context::default();
        let model = settings_frame(&mut app, &ctx, SettingsTab::Model);
        for want in [
            "Model",
            "Model state",
            "Not downloaded",
            "Check the model",
            "Model folder",
            "Apply the path",
            "Download limit",
            "Network consent",
            "Download the model",
            "Compute tags",
        ] {
            assert!(
                model.iter().any(|t| t == want),
                "missing “{want}” in the model section: {model:?}"
            );
        }
        assert!(
            model.iter().any(|t| t.contains("dims")),
            "the size units are not translated: {model:?}"
        );
        let index = settings_frame(&mut app, &ctx, SettingsTab::Index);
        for want in ["Indexing threads", "Duplicate threshold", "bits out of 64"] {
            assert!(
                index.iter().any(|t| t == want),
                "missing “{want}” in the indexing section: {index:?}"
            );
        }
        // An empty dictionary: otherwise the row of buttons under 14 labels goes beyond the tall frame.
        app.tag_defs.clear();
        let tags = settings_frame(&mut app, &ctx, SettingsTab::Tags);
        for want in [
            "Tag filter threshold",
            "Confident tag threshold (cosine)",
            "Margin over the second tag",
            "Tag dictionary",
            "the dictionary is not seeded yet — it appears after the first “Compute tags”",
            "Recompute tags",
            "Add to the dictionary",
            "Export JSON",
            "Import JSON",
            "Restore the defaults",
        ] {
            assert!(
                tags.iter().any(|t| t == want),
                "missing “{want}” in the tags section: {tags:?}"
            );
        }
        let storage = settings_frame(&mut app, &ctx, SettingsTab::Storage);
        for want in [
            "Index",
            "DB",
            "Cache",
            "Models",
            "People",
            "Compute the used space",
            "Cleaning the cache and the index",
            "Clear the previews…",
            "Database file:",
            "Compact the database…",
        ] {
            assert!(
                storage.iter().any(|t| t == want),
                "missing “{want}” in the storage section: {storage:?}"
            );
        }
        // The "Text on photos" pane (M25.13): the tesseract program, the state and the pass, and
        // the honest line when the program does not start.
        app.tesseract = None;
        let text = settings_frame(&mut app, &ctx, SettingsTab::Text);
        for want in [
            "Text on photos",
            "tesseract",
            "with text: 0 of 0 photos",
            "0 candidates, 0 left",
            "Recognize documents (0)",
        ] {
            assert!(
                text.iter().any(|t| t == want),
                "missing “{want}” in the text pane: {text:?}"
            );
        }
        assert!(
            text.iter()
                .any(|t| t == "tesseract does not start — set its path above"),
            "the text pane does not say why the pass is disabled: {text:?}"
        );
        assert!(
            text.iter().any(|t| t.starts_with("The pass walks over")),
            "the candidate rule is not explained: {text:?}"
        );
        let tools = settings_frame(&mut app, &ctx, SettingsTab::Tools);
        assert!(
            tools.iter().any(|t| t == "Check and save the programs"),
            "the save-programs button is missing: {tools:?}"
        );
        assert!(
            !tools.iter().any(|t| t == "tesseract"),
            "tesseract is still in the external tools: {tools:?}"
        );
        assert!(
            tools.iter().any(|t| t.starts_with("without it: ")),
            "the “without it” label is not translated: {tools:?}"
        );
        assert!(
            tools
                .iter()
                .any(|t| t.contains("videos without duration or resolution")),
            "the ffprobe description is not translated: {tools:?}"
        );
        for (name, texts) in [
            ("model", &model),
            ("index", &index),
            ("tags", &tags),
            ("storage", &storage),
            ("tools", &tools),
        ] {
            for ru in [
                "Модель",
                "Состояние модели",
                "Порог дублей",
                "Словарь тегов",
                "Хранилище",
            ] {
                assert!(
                    !texts.iter().any(|t| t == ru),
                    "the Russian label “{ru}” is left in the {name} section: {texts:?}"
                );
            }
        }
    }

    /// M21.5: the full screen and the player controls are translated completely: the heading,
    /// paging, the slideshow, the scale, the text on a photo and the caption over a video frame.
    #[test]
    fn english_translates_the_full_screen() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-viewer-i18n.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.settings.lang = i18n::Lang::En;
        app.open_viewer(1);
        let ctx = egui::Context::default();
        let texts = viewer_frame(&mut app, &ctx, None);
        for want in [
            "Back to the grid",
            "Slideshow",
            "Fit",
            "1:1",
            "Rotate",
            "Inspector",
            "Zoom out",
            "Zoom in",
            "interval:",
            "3 s",
            "Text on the photo",
            "Show faces",
            "In the system viewer",
            "1 of 1",
            "the full frame is loading…",
        ] {
            assert!(
                texts.iter().any(|t| t == want || t.contains(want)),
                "missing “{want}” on the full screen: {texts:?}"
            );
        }
        for ru in [
            "К сетке",
            "Вписать",
            "Уменьшить",
            "Повернуть",
            "Инспектор",
            "Слайд-шоу",
            "интервал:",
            "Текст на фото",
            "Показать лица",
            "В системном просмотрщике",
            "масштаб",
            "полный кадр загружается",
            "из",
        ] {
            assert!(
                !texts.iter().any(|t| t.contains(ru)),
                "the Russian label “{ru}” is left on the full screen: {texts:?}"
            );
        }
        // Video: the caption on the big ▶ button is translated too.
        app.items = vec![file_row(2, "video", "b.mp4")];
        app.open_viewer(2);
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts.iter().any(|t| t.contains("press ▶ to play")),
            "the video label is not translated: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("нажмите ▶")),
            "a Russian label is left on the video: {texts:?}"
        );
    }

    /// M26.12: a video the built-in player refuses does not start anything by itself — the
    /// viewer names the reason and offers the external player as a press only.
    #[test]
    fn a_refused_video_explains_itself_and_starts_nothing() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-refused-video.db"));
        let mut row = file_row(1, "video", "broken.mp4");
        row.path = "/tmp/photocat-test-no-such-video.mp4".into();
        app.items = vec![row.clone()];
        app.settings.lang = i18n::Lang::En;
        app.open_viewer(1);
        app.start_video_playback(&row);
        assert!(
            app.video_error.is_some(),
            "the refusal is not remembered: {:?}",
            app.video_error
        );
        assert!(
            app.video_child.is_none(),
            "the app started an external player by itself"
        );
        let reason = app.video_error.as_ref().map(|e| e.reason.clone()).unwrap_or_default();
        assert!(
            reason.contains("No such file") || reason.contains("no such file"),
            "the reason is not the real one: {reason}"
        );
        let ctx = egui::Context::default();
        let texts = viewer_frame(&mut app, &ctx, None);
        for want in [
            "The built-in player cannot open this video",
            "Copy the reason",
            "Open in the system player",
        ] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}” in the refusal card: {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t.contains("No such file") || t.contains("no such file")),
            "the viewer does not show the reason: {texts:?}"
        );
        // The next file starts with a clean slate.
        app.stop_video();
        assert!(app.video_error.is_none(), "the refusal outlives the file");
    }

    /// M21.5: the archive folders and the built-in folder picker are translated together:
    /// opening a folder without translating the parent dialog is a half translation.
    #[test]
    fn english_translates_the_folders_and_the_folder_picker() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-picker-i18n.db"));
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        app.roots_open = true;
        let roots = modal_frame(&mut app, &ctx, App::roots_modal);
        for want in [
            "Archive folders",
            "No folders yet — add one with the button below.",
            "Add a folder…",
            "Index all",
            "Close",
        ] {
            assert!(
                roots.iter().any(|t| t == want),
                "missing “{want}” in the folder list: {roots:?}"
            );
        }
        for ru in ["Каталоги архива", "Добавить каталог", "Индексировать все", "Закрыть"] {
            assert!(
                !roots.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left in the folders: {roots:?}"
            );
        }
        // An empty folder: a hint is visible instead of the list of subfolders.
        let empty = std::env::temp_dir().join("photocat-test-picker-empty");
        std::fs::create_dir_all(&empty).expect("a temporary folder");
        app.roots_open = false;
        app.picker_open = true;
        app.picker_current = empty;
        app.refresh_picker();
        let picker = modal_frame(&mut app, &ctx, App::picker_modal);
        for want in [
            "Add a folder",
            "Up",
            "Add and index",
            "Add without indexing",
            "Cancel",
            "No subfolders.",
        ] {
            assert!(
                picker.iter().any(|t| t == want),
                "missing “{want}” in the folder picker: {picker:?}"
            );
        }
        for ru in ["Добавить каталог", "Вверх", "Отмена", "Подкаталогов нет."] {
            assert!(
                !picker.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left in the folder picker: {picker:?}"
            );
        }
        app.picker_open = false;
    }

    /// M26.1: a folder is switched off, not deleted. Its files leave every view (the grid, the
    /// counters, the trash, the tags), while the rows, the previews and the files on disk stay;
    /// switching it back on restores everything without reading a single file.
    #[test]
    fn a_switched_off_folder_hides_its_files_and_keeps_its_rows() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let db_path = std::env::temp_dir().join(format!(
            "photocat-roots-off-{}-{stamp}.db",
            std::process::id()
        ));
        let root_a = format!("/tmp/photocat-roots-off-a-{stamp}");
        let root_b = format!("/tmp/photocat-roots-off-b-{stamp}");
        let (id_a, id_trashed) = {
            let conn = db::open(&db_path).expect("a temporary DB");
            let mut a = file_row(0, "image", "a.jpg");
            a.path = format!("{root_a}/a.jpg");
            a.thumb = Some("aa/aaaaaaaaaaaaaaaaaaaaaaaa.jpg".into());
            let mut b1 = file_row(0, "image", "b1.jpg");
            b1.path = format!("{root_b}/b1.jpg");
            let mut b2 = file_row(0, "image", "b2.jpg");
            b2.path = format!("{root_b}/b2.jpg");
            let mut gone = file_row(0, "image", "gone.jpg");
            gone.path = format!("{root_a}/gone.jpg");
            for row in [&a, &b1, &b2, &gone] {
                db::insert(&conn, row).expect("a file row");
            }
            let id_of = |p: &str| -> i64 {
                conn.query_row("SELECT id FROM files WHERE path=?1", [p], |r| r.get(0))
                    .expect("a file id")
            };
            let id_a = id_of(&a.path);
            let id_trashed = id_of(&gone.path);
            conn.execute(
                "UPDATE files SET trashed_at=1700000000 WHERE id=?1",
                [id_trashed],
            )
            .expect("the trash mark");
            let mut settings = db::load_settings(&conn);
            settings.roots = vec![root_a.clone(), root_b.clone()];
            db::save_settings(&conn, &settings).expect("the settings");
            (id_a, id_trashed)
        };
        db::add_user_tag(&db_path, id_a, "summer").expect("an own tag");

        let mut app = App::new(db_path.clone());
        app.settings.lang = i18n::Lang::En;
        app.refresh_root_counts();
        assert_eq!(app.items.len(), 3, "two photos and one outside the trash");
        assert_eq!(app.trash_items.len(), 1);
        assert_eq!(app.root_counts.get(&root_a), Some(&1), "the trashed file is not counted");
        assert_eq!(app.root_counts.get(&root_b), Some(&2));

        // Switch the first folder off: exactly its files leave every view.
        app.settings.set_root_off(&root_a, true);
        app.save_settings();
        app.reload();
        assert_eq!(app.items.len(), 2, "only the files of the shown folder are left");
        assert!(
            app.items.iter().all(|r| r.path.starts_with(&root_b)),
            "a file of the switched-off folder is still in the grid: {:?}",
            app.items.iter().map(|r| r.path.clone()).collect::<Vec<_>>()
        );
        assert!(app.trash_items.is_empty(), "the trash of a hidden folder stays hidden");
        assert!(!app.user_tags.contains_key(&id_a), "the tags of hidden files leave the filters");
        assert_eq!(
            app.root_counts.get(&root_a),
            Some(&1),
            "the folder list still counts the rows of a switched-off folder"
        );
        assert!(
            app.status.contains("1 file in switched-off folders"),
            "the status line does not name the hidden files: {}",
            app.status
        );

        // Nothing is deleted: the rows, the preview and the tags are in the DB.
        {
            let conn = db::open(&db_path).expect("the DB is still there");
            let files: i64 = conn
                .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
                .expect("a count");
            assert_eq!(files, 4, "a switched-off folder lost its rows");
            let thumb: Option<String> = conn
                .query_row("SELECT thumb FROM files WHERE id=?1", [id_a], |r| r.get(0))
                .expect("the preview path");
            assert_eq!(
                thumb.as_deref(),
                Some("aa/aaaaaaaaaaaaaaaaaaaaaaaa.jpg"),
                "the preview of a hidden file was dropped"
            );
            let tags: i64 = conn
                .query_row("SELECT COUNT(*) FROM user_tags WHERE file_id=?1", [id_a], |r| {
                    r.get(0)
                })
                .expect("a count");
            assert_eq!(tags, 1, "the own tags of a hidden file were deleted");
            let rooted = db::load_settings(&conn);
            assert!(rooted.root_off(&root_a), "the switch is not saved");
            assert!(
                rooted.path_hidden(&format!("{root_a}/a.jpg")),
                "the saved switch does not hide the file"
            );
            assert!(!rooted.path_hidden(&format!("{root_a}2/a.jpg")));
        }

        // Back on: the rows return and no file is read from disk.
        app.settings.set_root_off(&root_a, false);
        app.save_settings();
        app.reload();
        assert_eq!(app.items.len(), 3);
        assert_eq!(app.trash_items.len(), 1);
        assert!(
            app.user_tags.contains_key(&id_a),
            "the tags of the folder did not come back"
        );
        assert!(
            !app.status.contains("switched-off folders"),
            "the status line still counts hidden files: {}",
            app.status
        );

        // The dialog shows the switch and the word "off" for a switched-off folder.
        app.settings.set_root_off(&root_a, true);
        app.settings.lang = i18n::Lang::En;
        app.roots_open = true;
        let ctx = egui::Context::default();
        let texts = modal_frame(&mut app, &ctx, App::roots_modal);
        assert!(
            texts.iter().any(|t| t == "off"),
            "the folder list does not say that a folder is off: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("switches a folder off")),
            "the folder list does not explain the switch: {texts:?}"
        );
        app.roots_open = false;
        let _ = id_trashed;
    }

    /// M26.7: the catalog block is one pill and its menu. A row of the menu is a scope, not a text
    /// filter: the grid, the trash and every counter see only that root, the chips row names it,
    /// and the DB is untouched. The menu lists every root with its count, keeps a switched-off
    /// catalog with the word "off" and a way back on, and its gear opens the folder list on that
    /// root. The old path field and the "Index"/"Refresh" buttons left the panel for good.
    #[test]
    fn a_catalog_scopes_every_view_and_the_menu_lists_the_roots() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let db_path = std::env::temp_dir().join(format!(
            "photocat-catalog-scope-{}-{stamp}.db",
            std::process::id()
        ));
        let root_a = format!("/tmp/photocat-catalog-a-{stamp}");
        let root_b = format!("/tmp/photocat-catalog-b-{stamp}");
        {
            let conn = db::open(&db_path).expect("a temporary DB");
            for (path, trashed) in [
                (format!("{root_a}/a.jpg"), false),
                (format!("{root_b}/b1.jpg"), false),
                (format!("{root_b}/b2.jpg"), false),
                (format!("{root_b}/gone.jpg"), true),
            ] {
                let mut row = file_row(0, "image", "photo.jpg");
                row.path = path.clone();
                db::insert(&conn, &row).expect("a file row");
                if trashed {
                    conn.execute("UPDATE files SET trashed_at=1700000000 WHERE path=?1", [&path])
                        .expect("the trash mark");
                }
            }
            let mut settings = db::load_settings(&conn);
            settings.roots = vec![root_a.clone(), root_b.clone()];
            db::save_settings(&conn, &settings).expect("the settings");
        }

        let mut app = App::new(db_path.clone());
        app.settings.lang = i18n::Lang::En;
        app.reload();
        assert_eq!(app.items.len(), 3, "three photos are in the visible index");
        assert_eq!(app.trash_items.len(), 1);
        assert_eq!(app.catalog_visible.0, 3);
        assert_eq!(app.catalog_facts.len(), 2, "every catalog has a fact");
        let name_a = super::catalog_name(&root_a);
        let name_b = super::catalog_name(&root_b);

        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        // The pill names the whole visible index; the old field and its two buttons are gone.
        let words = clipped_words_at(&mut app, &ctx, size);
        assert!(
            words.iter().any(|(t, _)| t == "WORKING CATALOG"),
            "the block has no heading: {words:?}"
        );
        assert!(
            words.iter().any(|(t, _)| t == "All catalogs"),
            "the pill does not name the whole index: {words:?}"
        );
        assert!(
            words.iter().any(|(t, _)| t.contains("3 files")),
            "the pill does not count the files: {words:?}"
        );
        for gone in ["Start indexing", "Refresh", "path to a folder"] {
            assert!(
                !words.iter().any(|(t, _)| t == gone),
                "the panel still draws “{gone}”: {words:?}"
            );
        }

        // A click on the pill opens the menu: every catalog by its last segment, the actions below.
        let pill = |app: &mut App| {
            targets_at(app, &ctx, size)
                .into_iter()
                .find(|(t, _)| t.starts_with("catalog: "))
                .map(|(_, r)| r.center())
                .expect("the catalog pill is a target")
        };
        let at = pill(&mut app);
        click_at(&mut app, &ctx, at);
        let menu = window_frame_at(&mut app, &ctx, Vec::new(), size);
        for want in [
            "STORAGE CATALOGS",
            "All catalogs",
            "Connect a catalog…",
            "Re-index",
        ] {
            assert!(
                menu.iter().any(|t| t == want),
                "missing “{want}” in the catalog menu: {menu:?}"
            );
        }
        for name in [&name_a, &name_b] {
            let cut = super::shorten(name, 18);
            assert!(
                menu.iter().any(|t| t == &cut),
                "the catalog “{cut}” has no row: {menu:?}"
            );
        }
        // Nothing of the menu leaves the window.
        let win = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        for (text, r) in clipped_words_at(&mut app, &ctx, size) {
            assert!(
                win.contains_rect(r),
                "the menu paints “{text}” outside the window: {r:?}"
            );
        }

        // A click on a row is a scope: only that root stays, the trash follows it, nothing is lost.
        let row = targets_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t == &format!("catalog row: {name_a}"))
            .map(|(_, r)| r.center())
            .expect("the catalog row is a target");
        click_at(&mut app, &ctx, row);
        assert_eq!(
            app.catalog_scope.as_deref(),
            Some(root_a.as_str()),
            "the row did not set the scope"
        );
        assert_eq!(app.items.len(), 1, "only the files of the scope are in the grid");
        assert!(app.items.iter().all(|r| r.path.starts_with(&root_a)));
        assert!(app.trash_items.is_empty(), "the trash of another catalog stays hidden");
        assert_eq!(
            app.chips_snapshot().catalog.as_deref(),
            Some(name_a.as_str()),
            "the chips row does not name the catalog"
        );
        assert!(
            app.status.contains(&name_a),
            "the status does not name the catalog: {}",
            app.status
        );
        {
            let conn = db::open(&db_path).expect("the DB is still there");
            let files: i64 = conn
                .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
                .expect("a count");
            assert_eq!(files, 4, "a scope deleted rows");
        }

        // "All catalogs" brings every root back.
        let at = pill(&mut app);
        click_at(&mut app, &ctx, at);
        let all = targets_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t == "catalog row: All catalogs")
            .map(|(_, r)| r.center())
            .expect("the “All catalogs” row is a target");
        click_at(&mut app, &ctx, all);
        assert!(app.catalog_scope.is_none(), "“All catalogs” did not drop the scope");
        assert_eq!(app.items.len(), 3);
        assert_eq!(app.trash_items.len(), 1);

        // A switched-off catalog keeps its row, says "off" and is switched on right in the menu.
        app.settings.set_root_off(&root_a, true);
        app.save_settings();
        app.reload();
        assert_eq!(app.items.len(), 2, "the switched-off root is hidden");
        let at = pill(&mut app);
        click_at(&mut app, &ctx, at);
        let menu = window_frame_at(&mut app, &ctx, Vec::new(), size);
        assert!(
            menu.iter().any(|t| t == "off"),
            "the menu does not say that a catalog is off: {menu:?}"
        );
        let on = targets_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t.starts_with("switch this catalog on again"))
            .map(|(_, r)| r.center())
            .expect("the switched-off catalog has no way back on");
        click_at(&mut app, &ctx, on);
        assert!(
            !app.settings.root_off(&root_a),
            "the catalog was not switched on from the menu"
        );
        assert_eq!(app.items.len(), 3, "the rows of the switched-on root did not come back");

        // The gear opens the folder list on that catalog: its box, "Index this catalog", "Refresh".
        let at = pill(&mut app);
        click_at(&mut app, &ctx, at);
        let gear = targets_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t.starts_with("catalog settings"))
            .map(|(_, r)| r.center())
            .expect("no gear in the catalog menu");
        click_at(&mut app, &ctx, gear);
        assert!(app.roots_open, "the gear did not open the folder list");
        assert_eq!(app.roots_focus.as_deref(), Some(root_a.as_str()));
        let dialog = modal_frame(&mut app, &ctx, App::roots_modal);
        for want in ["Archive folders", "Index all", "Refresh", "Close"] {
            assert!(
                dialog.iter().any(|t| t == want),
                "missing “{want}” in the folder list: {dialog:?}"
            );
        }
        app.roots_open = false;
        app.roots_focus = None;
    }

    /// M21.5: the confirmation of cleaning the cache and the index is translated — all four
    /// variants, the compaction of the database file included (M26.8).
    #[test]
    fn english_translates_the_emptying_confirmation() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-storage-i18n.db"));
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        for (action, title, button) in [
            (StorageAction::Thumbs, "Clear the previews?", "Clear the previews"),
            (StorageAction::Faces, "Clear the face crops?", "Clear the faces"),
            (StorageAction::Index, "Reset the index?", "Reset the index"),
            (
                StorageAction::Compact,
                "Compact the database?",
                "Compact the database",
            ),
        ] {
            app.storage_confirm = Some(action);
            let texts = modal_frame(&mut app, &ctx, App::storage_modal);
            for want in [title, button, "Cancel"] {
                assert!(
                    texts.iter().any(|t| t == want),
                    "missing “{want}” in the cleanup confirmation: {texts:?}"
                );
            }
            for ru in [
                "Очистить превью?",
                "Очистить кропы лиц?",
                "Сбросить индекс?",
                "Сжать базу данных?",
                "Отмена",
            ] {
                assert!(
                    !texts.iter().any(|t| t == ru),
                    "the Russian label “{ru}” is left in the confirmation: {texts:?}"
                );
            }
            // The frame is read only: the confirmation is cleared, nothing is deleted.
            app.storage_confirm = None;
        }
    }

    /// M26.8: the storage pane shows the size of the database file and the free share before the
    /// press; the button is live only when there is something to reclaim, and the confirmation
    /// says what is rebuilt and what is untouched.
    #[test]
    fn the_storage_pane_offers_the_compaction_with_its_facts() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-compact-pane-{}-{stamp}.db",
            std::process::id()
        ));
        {
            let c = db::open(&path).unwrap();
            c.execute_batch("CREATE TABLE junk(id INTEGER PRIMARY KEY, data BLOB)")
                .unwrap();
            for i in 0..64u8 {
                c.execute(
                    "INSERT INTO junk(id, data) VALUES (?1, ?2)",
                    rusqlite::params![i as i64, vec![i; 64 * 1024]],
                )
                .unwrap();
            }
            c.execute("DELETE FROM junk WHERE id % 2 = 0", []).unwrap();
            c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
        }
        let mut app = App::new(path.clone());
        app.settings.lang = i18n::Lang::En;
        app.db_space = None;
        let ctx = egui::Context::default();
        let texts = settings_frame(&mut app, &ctx, SettingsTab::Storage);
        for want in ["Database file:", "Compact the database…"] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}” in the storage pane: {texts:?}"
            );
        }
        assert!(
            texts
                .iter()
                .any(|t| t.contains("of which") && t.contains("is free")),
            "the pane does not name the free share: {texts:?}"
        );
        let space = app.db_space.expect("the pane read the file's facts");
        assert!(
            space.worth_compacting(),
            "the compaction is offered with nothing to reclaim: {space:?}"
        );

        // The confirmation says what is rebuilt, what is untouched and that it cannot be stopped.
        app.storage_confirm = Some(StorageAction::Compact);
        let modal = modal_frame(&mut app, &ctx, App::storage_modal);
        assert!(
            modal.iter().any(|t| t.contains("cannot be stopped")),
            "the confirmation does not promise a stoppable pass: {modal:?}"
        );
        app.storage_confirm = None;

        // After the pass the button has nothing to do: a second press is a no-op.
        db::vacuum(&path).unwrap();
        app.db_space = None;
        settings_frame(&mut app, &ctx, SettingsTab::Storage);
        let space = app.db_space.expect("the pane read the file's facts again");
        assert!(
            !space.worth_compacting(),
            "the compaction is still offered after the pass: {space:?}"
        );
    }

    /// M26.9: the folder list gives every catalog its three passes; the choice is saved, and
    /// forgetting the analysis is a second press, never an automatic deletion.
    #[test]
    fn the_folder_list_switches_the_passes_of_each_catalog() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-root-passes-{}-{stamp}.db",
            std::process::id()
        ));
        {
            let c = db::open(&path).unwrap();
            db::insert(&c, &file_row(0, "image", "a.jpg")).unwrap();
            let mut s = db::load_settings(&c);
            s.roots = vec!["/archive/a".into(), "/archive/b".into()];
            db::save_settings(&c, &s).unwrap();
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::En;
        app.roots_open = true;
        let ctx = egui::Context::default();
        let texts = modal_frame(&mut app, &ctx, App::roots_modal);
        for want in [
            "Faces",
            "Tags",
            "Text on photos",
            "Forget…",
            "The three boxes switch the expensive analysis for a catalog: faces, CLIP tags and text. Indexing, previews, duplicates and the calendar are not part of the switch. Off is not a deletion — what was computed before stays, and the pass comes back with the box.",
        ] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}” in the folder list: {texts:?}"
            );
        }

        // The switch is one catalog's business and survives a restart of the window.
        app.settings
            .set_root_pass("/archive/b", db::Pass::Tags, false);
        app.save_settings();
        let conn = db::open(&app.db_path).unwrap();
        let back = db::load_settings(&conn);
        assert!(!back.pass_allows("/archive/b/x.jpg", db::Pass::Tags));
        assert!(back.pass_allows("/archive/a/x.jpg", db::Pass::Tags));
        assert!(back.pass_allows("/archive/b/x.jpg", db::Pass::Faces));

        // "Forget" asks once: the row shows the question and the red action.
        app.forget_root = Some("/archive/b".into());
        let texts = modal_frame(&mut app, &ctx, App::roots_modal);
        for want in [
            "Forget the faces, tags and text of this catalog?",
            "Forget the faces, tags and text",
            "Cancel",
        ] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}” in the forget confirmation: {texts:?}"
            );
        }
    }

    /// M24.3: the folder list's own indexing path works on a clean install with no model at all —
    /// `App::index_roots` (the "Reindex" action of the catalog menu) walks the folder, writes the
    /// row and the window reloads it. A broken JPEG gives a row without a preview, so the test
    /// writes nothing into the owner's previews folder.
    #[test]
    fn the_folder_list_indexes_the_first_catalog_with_no_model() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "photocat-first-catalog-{}-{stamp}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken.jpg"), b"not a jpeg").unwrap();
        let db_path = std::env::temp_dir().join(format!(
            "photocat-first-catalog-{}-{stamp}.db",
            std::process::id()
        ));
        {
            let c = db::open(&db_path).unwrap();
            let mut s = db::load_settings(&c);
            s.roots = vec![dir.to_string_lossy().to_string()];
            s.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
            db::save_settings(&c, &s).unwrap();
        }
        let mut app = App::new(db_path.clone());
        app.settings.lang = i18n::Lang::En;
        assert!(
            !crate::embed::model_present(&app.settings),
            "a clean install has no CLIP model"
        );
        app.index_roots(app.settings.roots.clone());
        let ctx = egui::Context::default();
        let start = std::time::Instant::now();
        while app.rx.is_some() && start.elapsed().as_secs() < 30 {
            window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 840.0));
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            app.rx.is_none(),
            "the index started by the folder list must finish"
        );
        let conn = db::open(&db_path).unwrap();
        let rows: i64 = conn
            .query_row("select count(*) from files", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1, "the row is in the index with no model at all");
        assert_eq!(app.items.len(), 1, "the window shows what it indexed");
        assert!(
            app.items[0].thumb.is_none(),
            "the broken JPEG stays without a preview"
        );
        assert!(
            app.status.contains("1 file"),
            "the window reloaded and names what it has: {}",
            app.status
        );
    }

    #[test]
    fn paging_wraps_around_and_resets_the_slideshow_timer() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        let mut v = viewer_with(vec![7, 8, 9], 0);
        app.viewer_step(&mut v, 1);
        assert_eq!(v.idx, 1);
        app.viewer_step(&mut v, 1);
        assert_eq!(v.idx, 2);
        app.viewer_step(&mut v, 1);
        assert_eq!(v.idx, 0, "the last file gives way to the first, as in a slideshow");
        app.viewer_step(&mut v, -1);
        assert_eq!(v.idx, 2);
        assert!(v.last_advance.elapsed() < std::time::Duration::from_millis(100));
    }

    /// Changing the file stops the player: without it `video_id` stays from the old frame and
    /// `poll_video` keeps drawing it over the new photo.
    #[test]
    fn changing_the_file_stops_the_video() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.video_id = Some(7);
        let mut v = viewer_with(vec![7, 8], 0);
        app.viewer_step(&mut v, 1);
        assert_eq!(app.video_id, None);
        assert_eq!(v.idx, 1);
    }

    /// The owner: "paging back and forth shows nothing". A video must be shown with its cover
    /// frame and a ▶ button, and the arrow must open the next file.
    #[test]
    fn the_video_view_draws_the_button_and_pages_with_arrows() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.items = vec![
            file_row(1, "image", "a.jpg"),
            file_row(2, "video", "b.mp4"),
            file_row(3, "image", "c.jpg"),
        ];
        // The behaviour is checked, not the language: the captions on the frame are Russian.
        app.settings.lang = i18n::Lang::Ru;
        app.open_viewer(2);
        let ctx = egui::Context::default();
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts.iter().any(|t| t.contains("нажмите ▶")),
            "a big ▶ button must sit on the video frame: {texts:?}"
        );
        let texts = viewer_frame(&mut app, &ctx, Some(egui::Key::ArrowRight));
        assert_eq!(app.viewer.as_ref().expect("the viewer is open").idx, 2);
        assert!(
            texts.iter().any(|t| t == "c.jpg"),
            "the title must show the next file: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("нажмите ▶")),
            "the photo has no ▶ button: {texts:?}"
        );
    }

    /// The previous photo is held on the screen while the next frame loads. A video has no
    /// "next frame" — otherwise after paging an old photo stayed over the video and the owner
    /// saw "nothing is shown".
    #[test]
    fn switching_to_a_video_keeps_no_previous_photo() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "video", "b.mp4")];
        app.settings.lang = i18n::Lang::Ru;
        app.open_viewer(1);
        let ctx = egui::Context::default();
        let prev = ctx.load_texture(
            "prev",
            egui::ColorImage::from_rgba_unmultiplied([2, 2], &[200u8; 16]),
            egui::TextureOptions::LINEAR,
        );
        app.viewer_tex = Some((1, prev));
        let texts = viewer_frame(&mut app, &ctx, Some(egui::Key::ArrowRight));
        assert!(
            texts.iter().any(|t| t == "b.mp4"),
            "the next file must open: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t.contains("загрузка следующего кадра")),
            "the previous photo's frame must not stay on the video: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("нажмите ▶")),
            "the video must hold a ▶ button: {texts:?}"
        );
    }

    #[test]
    fn paging_a_single_file_does_nothing() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        let mut v = viewer_with(vec![7], 0);
        app.viewer_step(&mut v, 1);
        assert_eq!(v.idx, 0);
    }

    /// M13d: at a scale above 100% the frame is dragged with the mouse, and at "fit" the offset
    /// is reset — otherwise a new photo would open cropped.
    #[test]
    fn changing_the_file_centres_the_frame() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        let mut v = viewer_with(vec![7, 8], 0);
        v.pan = egui::vec2(40.0, -10.0);
        app.viewer_step(&mut v, 1);
        assert_eq!(v.pan, egui::Vec2::ZERO);
    }

    /// The offset does not tear the frame away from the edges of the area; the side that is
    /// fitted stands in the centre.
    #[test]
    fn panning_keeps_the_frame_off_the_edges() {
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
        // A fitted frame: there is nothing to drag.
        assert_eq!(
            clamp_pan(egui::vec2(50.0, -20.0), egui::vec2(400.0, 300.0), area),
            egui::Vec2::ZERO
        );
        // Twice the area: 200 px to each side and 150 px up and down.
        assert_eq!(
            clamp_pan(egui::vec2(999.0, -999.0), egui::vec2(800.0, 600.0), area),
            egui::vec2(200.0, -150.0)
        );
        // Wider than the area but lower than it: it moves horizontally only.
        assert_eq!(
            clamp_pan(egui::vec2(0.0, 80.0), egui::vec2(1000.0, 200.0), area),
            egui::Vec2::ZERO
        );
    }

    /// The drag hint is visible only when there is something to drag: at "fit" it would be a
    /// promise the code does not keep.
    #[test]
    fn the_pan_hint_shows_only_when_zoomed() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.settings.lang = i18n::Lang::Ru;
        app.open_viewer(1);
        let ctx = egui::Context::default();
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            !texts.iter().any(|t| t.contains("перетаскивание")),
            "at 100 % zoom there is no panning hint: {texts:?}"
        );
        app.viewer.as_mut().expect("the viewer is open").zoom = 2.0;
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts.iter().any(|t| t.contains("перетаскивание — сдвиг кадра")),
            "at 200 % zoom a panning hint is needed: {texts:?}"
        );
    }

    fn bounds() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(150.0, 150.0))
    }

    /// M22.7: the series is the day of the current file — the neighbours in viewer order with
    /// their position inside the day. A file of another date is not in it, and a file without
    /// a date has no series at all.
    #[test]
    fn the_series_is_the_day_of_the_current_file() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-series.db"));
        let mut other = file_row(2, "image", "b.jpg");
        other.taken_at = Some("2024-05-02T09:00".into());
        let mut late = file_row(3, "image", "c.jpg");
        late.taken_at = Some("2024-05-01T23:00".into());
        app.items = vec![file_row(1, "image", "a.jpg"), other, late];
        let v = viewer_with(vec![1, 2, 3], 0);
        let (day, series) = app.viewer_series(&v);
        assert_eq!(day.as_deref(), Some("2024-05-01"));
        assert_eq!(
            series.iter().map(|s| s.idx).collect::<Vec<_>>(),
            vec![0, 2],
            "only the two snapshots of that day"
        );
        assert_eq!(series.iter().map(|s| s.pos).collect::<Vec<_>>(), vec![1, 2]);

        app.items[0].taken_at = None;
        let (day, series) = app.viewer_series(&viewer_with(vec![1, 2], 0));
        assert!(day.is_none(), "a file without a date has no series");
        assert!(series.is_empty());
    }

    /// M22.7: a turn by 90° swaps the sides of the frame, and the box of a face turns with it.
    #[test]
    fn a_turn_by_ninety_degrees_swaps_the_sides_of_the_frame() {
        let portrait = egui::vec2(240.0, 320.0);
        assert_eq!(rotated_size(egui::vec2(320.0, 240.0), 0), egui::vec2(320.0, 240.0));
        assert_eq!(rotated_size(egui::vec2(320.0, 240.0), 1), portrait);
        assert_eq!(rotated_size(egui::vec2(320.0, 240.0), 2), egui::vec2(320.0, 240.0));
        assert_eq!(rotated_size(egui::vec2(320.0, 240.0), 3), portrait);

        let center = egui::pos2(100.0, 100.0);
        let r = egui::Rect::from_min_size(egui::pos2(80.0, 90.0), egui::vec2(20.0, 10.0));
        assert_eq!(rotate_rect(r, center, 0), r);
        let turned = rotate_rect(r, center, 1);
        assert_eq!(turned, egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(10.0, 20.0)));
        assert_eq!(rotate_rect(r, center, 2), egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(20.0, 10.0)));
    }

    /// M22.7: "1:1" is the scale where one image pixel takes one screen pixel, not "100 %".
    #[test]
    fn one_to_one_shows_the_frame_as_it_is_stored() {
        let area = egui::vec2(896.0, 620.0);
        // A 1920×1080 frame is fitted at 0.4667 and needs 2.14× to be seen pixel for pixel.
        let z = one_to_one_zoom(egui::vec2(1920.0, 1080.0), area);
        assert!((z - 2.1429).abs() < 0.001, "got {z}");
        // A small frame is not blown up: the fit is 100 % already, the floor keeps it sane.
        assert_eq!(one_to_one_zoom(egui::vec2(320.0, 240.0), area), 0.5);
        // A huge frame is capped by MAX_ZOOM rather than by an endless scale.
        assert_eq!(one_to_one_zoom(egui::vec2(20000.0, 15000.0), area), MAX_ZOOM);
    }

    /// M22.7: a turn is about one file; the next one is shown the way it is stored.
    #[test]
    fn turning_the_view_does_not_follow_the_next_file() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-turn.db"));
        let mut v = viewer_with(vec![7, 8], 0);
        v.rotation = 1;
        app.viewer_step(&mut v, 1);
        assert_eq!(v.rotation, 0);
    }

    /// M22.7: the full screen shows the series of the day under the frame.
    #[test]
    fn the_full_screen_draws_the_series_of_the_day() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-series-frame.db"));
        app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "image", "b.jpg")];
        app.settings.lang = i18n::Lang::En;
        app.open_viewer(1);
        let ctx = egui::Context::default();
        let positions = viewer_frame_positions(&mut app, &ctx);
        let texts: Vec<String> = positions.iter().map(|(t, _)| t.clone()).collect();
        assert!(
            texts.iter().any(|t| t == "SERIES"),
            "the strip has a label: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "2024-05-01"),
            "the strip names the day: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "· 2 files"),
            "the strip counts the snapshots of the day: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "1") && texts.iter().any(|t| t == "2"),
            "every neighbour carries its position in the day: {texts:?}"
        );
        // Neither the tools row nor the strip is cut off by the modal: the window is 840 px, the
        // modal keeps a 24 px margin, a row of buttons is 26 px and a 64×48 thumbnail ends 14 px
        // below the top of its number.
        let bottom = positions
            .iter()
            .filter(|(t, _)| t == "1" || t == "2")
            .map(|(_, p)| p.y)
            .fold(0.0_f32, f32::max);
        assert!(
            bottom + 14.0 <= 816.0,
            "the series strip must fit the modal: the number at {bottom} with a 48 px thumbnail"
        );
        let tools = positions
            .iter()
            .find(|(t, _)| t == "Zoom out")
            .map(|(_, p)| p.y)
            .expect("the tools row is drawn");
        assert!(
            tools + 20.0 <= positions
                .iter()
                .find(|(t, _)| t == "SERIES")
                .map(|(_, p)| p.y)
                .expect("the strip is below the frame"),
            "the tools row comes before the strip"
        );
        // A narrow window wraps the tools row instead of clipping it, and the body follows: the
        // strip still ends above the bottom edge of the modal.
        let narrow = viewer_frame_positions_at(&mut app, &ctx, egui::vec2(760.0, 620.0));
        let bottom = narrow
            .iter()
            .filter(|(t, _)| t == "1" || t == "2")
            .map(|(_, p)| p.y)
            .fold(0.0_f32, f32::max);
        assert!(
            bottom > 0.0 && bottom + 14.0 <= 596.0,
            "at 760×620 the strip must fit the modal: the number at {bottom}"
        );
    }

    /// M22.7, M22.28: the boxes of the found faces are a tool, off by default; the "Show faces"
    /// word turns them on, and then they are marked with the name and the score.
    #[test]
    fn the_full_screen_hides_the_face_boxes_until_asked() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-viewer-faces.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.settings.lang = i18n::Lang::En;
        app.viewer_faces = Some((
            1,
            vec![db::FaceBox {
                id: 10,
                x: 10,
                y: 20,
                w: 30,
                h: 40,
                score: 0.92,
                cluster_id: Some(7),
                label: "Lisa".into(),
            }],
        ));
        app.open_viewer(1);
        let ctx = egui::Context::default();
        let tex = ctx.load_texture(
            "frame",
            egui::ColorImage::from_rgba_unmultiplied([4, 3], &[200u8; 48]),
            egui::TextureOptions::LINEAR,
        );
        app.viewer_tex = Some((1, tex));
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            !texts.iter().any(|t| t.contains("(92%)")),
            "the boxes are hidden by default: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Show faces"),
            "the tool is on the row: {texts:?}"
        );
        // The word turns the boxes on: the face is named over the frame.
        app.viewer.as_mut().expect("the viewer is open").show_faces = true;
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts.iter().any(|t| t == "Lisa (92%)"),
            "the face is named over the frame: {texts:?}"
        );
        // Without faces nothing is marked: an empty list draws no chips.
        app.viewer_faces = Some((1, Vec::new()));
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            !texts.iter().any(|t| t.contains("(92%)")),
            "no faces, no chips: {texts:?}"
        );
        // A turned frame is drawn through the mesh and keeps the chips over it.
        app.viewer_faces = Some((
            1,
            vec![db::FaceBox {
                id: 10,
                x: 10,
                y: 20,
                w: 30,
                h: 40,
                score: 0.92,
                cluster_id: Some(7),
                label: "Lisa".into(),
            }],
        ));
        app.viewer.as_mut().expect("the viewer is open").rotation = 1;
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts.iter().any(|t| t == "Lisa (92%)"),
            "the chip turns with the frame: {texts:?}"
        );
    }

    /// M22.28: a click on a face opens the right panel with every photo of that face, oldest
    /// first; an ungrouped face lists only the frame on screen.
    #[test]
    fn a_picked_face_lists_its_photos_in_the_right_panel() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-face-panel.db"));
        app.items = vec![
            file_row(1, "image", "a.jpg"),
            file_row(2, "image", "b.jpg"),
        ];
        app.items[1].taken_at = Some("2024-04-01T10:00".into());
        app.face_views = vec![
            db::FaceView {
                id: 10,
                file_id: 1,
                path: "/tmp/a.jpg".into(),
                taken_at: Some("2024-05-01T10:00".into()),
                thumb: None,
                score: 0.9,
                cluster_id: Some(7),
            },
            db::FaceView {
                id: 11,
                file_id: 2,
                path: "/tmp/b.jpg".into(),
                taken_at: Some("2024-04-01T10:00".into()),
                thumb: None,
                score: 0.8,
                cluster_id: Some(7),
            },
        ];
        app.settings.lang = i18n::Lang::En;
        let face = db::FaceBox {
            id: 10,
            x: 10,
            y: 20,
            w: 30,
            h: 40,
            score: 0.92,
            cluster_id: Some(7),
            label: "Lisa".into(),
        };
        let focus = app.face_focus_for(&face, 1);
        assert_eq!(
            focus.file_ids,
            vec![2, 1],
            "every photo of the group, oldest first"
        );
        app.open_viewer(1);
        let viewer = app.viewer.as_mut().expect("the viewer is open");
        viewer.show_faces = true;
        viewer.face_focus = Some(focus);
        let ctx = egui::Context::default();
        let texts = viewer_frame(&mut app, &ctx, None);
        for needle in ["Lisa", "2 photos", "a.jpg", "b.jpg"] {
            assert!(
                texts.iter().any(|t| t == needle),
                "the panel lists “{needle}”: {texts:?}"
            );
        }
        // A face that is not grouped yet: the panel says so and lists only this frame.
        let lone = db::FaceBox {
            id: 12,
            x: 10,
            y: 20,
            w: 30,
            h: 40,
            score: 0.7,
            cluster_id: None,
            label: String::new(),
        };
        let focus = app.face_focus_for(&lone, 1);
        assert_eq!(focus.file_ids, vec![1]);
        app.viewer.as_mut().expect("the viewer is open").face_focus = Some(focus);
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts
                .iter()
                .any(|t| t == "This face is not in a group yet."),
            "an ungrouped face is explained: {texts:?}"
        );
    }

    /// M22.7: the inspector shows the file card of the frame inside the viewer.
    #[test]
    fn the_inspector_shows_the_card_of_the_frame() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-viewer-card.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.settings.lang = i18n::Lang::En;
        app.open_viewer(1);
        app.viewer.as_mut().expect("the viewer is open").inspector = true;
        let ctx = egui::Context::default();
        let texts = viewer_frame(&mut app, &ctx, None);
        assert!(
            texts.iter().any(|t| t == "AI TAGS"),
            "the card of the frame is next to it: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "a.jpg"),
            "the header keeps the name: {texts:?}"
        );
    }

    /// The row of an own tag has to fit the 280 px panel: the field takes what the button leaves.
    /// A fixed 150 px field plus the word button were wider than the card, egui widened the panel
    /// past the window edge, the panel was shifted right and the card was clipped on both sides
    /// (M22.12).
    #[test]
    fn the_file_card_fits_the_right_panel() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-card-fit.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        // The own-tag row is the widest row of the card and the one that used to widen the panel
        // (M22.12). Since M22.18 its button is an icon-only "+", so the hint of the field is the
        // widest word of the row; the box of the button is covered by
        // `the_file_card_keeps_the_mock_ups_band_and_air`.
        app.settings.lang = i18n::Lang::Ru;
        app.selected = Some(1);
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let words = window_word_rects_at(&mut app, &ctx, size);
        let panel_left = size.x - 280.0;
        let field = words
            .iter()
            .find(|(w, _)| w == "свой тег, например мебель")
            .unwrap_or_else(|| panic!("the own-tag row is on screen: {words:?}"));
        assert!(
            field.1.left() >= panel_left && field.1.right() <= size.x,
            "the own-tag row stays in the panel: {:?} in [{panel_left}, {}]",
            field.1,
            size.x
        );
        let title = words
            .iter()
            .find(|(w, _)| w == "Сведения о файле")
            .expect("the panel title is on screen");
        // The panel keeps its 280 px: a row wider than the card widens it past the window and
        // shifts the whole card right, so the title leaves its edge. The info icon and the gap
        // before the word take 20 px of the 12 px inner margin.
        assert!(
            title.1.left() >= panel_left && title.1.left() <= panel_left + 40.0,
            "the card is not shifted right: the title at {:?}, the panel at {panel_left}",
            title.1
        );
        // Nothing is painted past the window edge: the frame of the own-tag button used to be
        // 13 px wider than the card and the whole panel was pushed out (M22.12).
        for rect in window_rects_at(&mut app, &ctx, size) {
            assert!(
                rect.left() >= -0.5 && rect.right() <= size.x + 0.5,
                "a frame leaves the window: {rect:?} in {size:?}"
            );
        }
    }

    /// M22.25: a long file name is cut to the room the size leaves. It used to widen the card and
    /// with it the whole right panel (306 px instead of 280), the panel ran past the window and the
    /// grid changed its tile width as soon as a photo was selected.
    #[test]
    fn a_long_file_name_does_not_widen_the_right_panel() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-long-name.db"));
        let long = "66248-chelovek_logotip_chernyj_fon_2026-10-16_18-38-42_very_long_name.jpg";
        app.items = vec![file_row(1, "image", long)];
        app.settings.lang = i18n::Lang::Ru;
        app.selected = None;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let central = |rects: &[egui::Rect]| {
            let mut widths: Vec<f32> = rects
                .iter()
                .filter(|r| r.left() >= super::LEFT_W && r.right() <= size.x - super::RIGHT_W)
                .filter(|r| r.width() > 100.0 && r.width() < 300.0 && r.height() > 100.0)
                .map(|r| r.width())
                .collect();
            widths.sort_by(|a, b| a.total_cmp(b));
            widths.dedup_by(|a, b| (*a - *b).abs() < 0.5);
            widths
        };
        let before = window_rects_at(&mut app, &ctx, size);
        app.selected = Some(1);
        let after = window_rects_at(&mut app, &ctx, size);
        assert!(
            after
                .iter()
                .any(|r| (r.width() - super::RIGHT_W).abs() <= 1.5
                    && (r.right() - size.x).abs() <= 1.5),
            "the right panel keeps its 280 px at the window edge: {:?}",
            after
                .iter()
                .filter(|r| r.right() > size.x - 40.0)
                .collect::<Vec<_>>()
        );
        for rect in &after {
            assert!(
                rect.left() >= -0.5 && rect.right() <= size.x + 0.5,
                "a frame leaves the window: {rect:?} in {size:?}"
            );
        }
        let panel_left = size.x - super::RIGHT_W;
        let words = window_word_rects_at(&mut app, &ctx, size);
        for (word, r) in &words {
            assert!(
                r.right() <= size.x + 0.5,
                "the word “{word}” leaves the window: {r:?}"
            );
        }
        assert!(
            !words
                .iter()
                .any(|(w, r)| w == long && r.left() >= panel_left),
            "the long name in the panel is cut, not printed whole: {words:?}"
        );
        assert_eq!(
            central(&before),
            central(&after),
            "selecting a photo must not change the tile width"
        );
    }

    /// M22.18: the own-tag row keeps a wide field and a bare "+" — a word button took 140 px of
    /// the 255 px card and left the field short.
    #[test]
    fn the_own_tag_row_keeps_a_wide_field_and_a_bare_plus() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-add-tag.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.selected = Some(1);
        // The Russian hint of the field is the widest text of the row.
        app.settings.lang = i18n::Lang::Ru;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let words = window_word_rects_at(&mut app, &ctx, size);
        assert!(
            !words.iter().any(|(w, _)| w == "Добавить тег"),
            "the button keeps only the +: {words:?}"
        );
        let row = words
            .iter()
            .find(|(w, _)| w == "СВОИ ТЕГИ")
            .expect("the own-tag block is on screen")
            .1;
        let hint = words
            .iter()
            .find(|(w, _)| w == "свой тег, например мебель")
            .expect("the field of the own tag is on screen")
            .1;
        let plus = window_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|r| {
                (r.width() - 22.0).abs() < 0.5
                    && (r.height() - 22.0).abs() < 0.5
                    && r.center().y > row.bottom()
                    && r.left() > size.x - RIGHT_W
            })
            .expect("the + of the own-tag row is drawn");
        assert!(
            plus.left() - hint.left() >= 150.0,
            "the field stays wide: the hint at {hint:?}, the + at {plus:?}"
        );
        assert!(plus.right() <= size.x, "the + stays in the window: {plus:?}");
        // The row is the mock-up's 28 px, so the field is neither tight nor loose.
        assert!(
            window_rects_at(&mut app, &ctx, size).iter().any(|r| {
                (r.height() - 28.0).abs() < 0.5 && r.width() > 200.0 && r.contains(plus.center())
            }),
            "the own-tag row is 28 px high: {plus:?}"
        );
        // M22.18: the text edit used to be a 26 px button-like box with its text at the top, so
        // the hint stuck to the upper edge of the row and the field looked short. The "#", the tag
        // and the "+" share one line now.
        let hash = words
            .iter()
            .find(|(w, _)| w == "#")
            .expect("the # of the own-tag row is on screen")
            .1;
        for (name, r) in [("#", hash), ("the hint", hint)] {
            assert!(
                (r.center().y - plus.center().y).abs() <= 1.0,
                "the {name} sits on the line of the +: {r:?} against {plus:?}"
            );
        }
    }

    /// A press and a release at one point: egui registers a click on the release, so the two
    /// frames are needed (M22.17).
    fn click_at(app: &mut App, ctx: &egui::Context, at: egui::Pos2) {
        for pressed in [true, false] {
            window_frame_with(
                app,
                ctx,
                vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    }

    /// M22.17: the word of a card chip acts on the tag, the "×" on its right edge removes it. One
    /// click must never hide a tag that the owner only wanted to look at.
    #[test]
    fn the_word_of_a_card_chip_acts_and_the_cross_removes() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let size = egui::vec2(300.0, 120.0);
        let raw = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        // The box of the chip is known after a frame: it is the only 20 px-high rectangle here.
        let first = ctx.run_ui(raw(Vec::new()), |ui| {
            let _ = super::card_chip(ui, "beach 40%", None, false, "body", "remove");
        });
        let mut rects = Vec::new();
        for c in &first.shapes {
            collect_rect_bounds(&c.shape, &mut rects);
        }
        first.drop_without_applying_deltas();
        let chip = *rects
            .iter()
            .find(|r| (r.height() - 20.0).abs() < 0.5)
            .expect("the chip is drawn");
        let hit = |at: egui::Pos2| {
            let mut got = super::ChipClick::None;
            for pressed in [true, false] {
                let out = ctx.run_ui(
                    raw(vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::PointerButton {
                            pos: at,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]),
                    |ui| {
                        got = super::card_chip(ui, "beach 40%", None, false, "body", "remove");
                    },
                );
                out.drop_without_applying_deltas();
            }
            got
        };
        assert_eq!(
            hit(egui::pos2(chip.left() + 8.0, chip.center().y)),
            super::ChipClick::Body,
            "the word filters the photos: {chip:?}"
        );
        assert_eq!(
            hit(egui::pos2(chip.right() - 8.0, chip.center().y)),
            super::ChipClick::Remove,
            "the × removes the tag: {chip:?}"
        );
    }

    /// M22.17: a click on a tag in the card is a filter by that tag, not a removal; the accent
    /// marks the tag the photos are filtered by, and a second click clears the filter.
    #[test]
    fn a_click_on_a_tag_in_the_card_filters_the_photos() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tag-click.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.settings.lang = i18n::Lang::En;
        app.selected = Some(1);
        app.tags.insert(
            1,
            vec![("beach".to_string(), 0.40), ("sea".to_string(), 0.30)],
        );
        app.tag_dists = embed::tag_distributions(&app.tags);
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame(&mut app, &ctx);
        let chip = |app: &mut App| {
            window_word_rects_at(app, &ctx, size)
                .into_iter()
                .find(|(w, _)| w == "beach 40%")
                .unwrap_or_else(|| panic!("the tag chip is on screen"))
                .1
        };
        // The accent marks the filter and nothing else: no chip is highlighted before a click,
        // even though "beach" is the confident tag of the photo.
        let accented_chip = |app: &mut App| {
            window_fills(app, &ctx).into_iter().any(|(r, c)| {
                (r.height() - 20.0).abs() < 0.5
                    && r.left() > size.x - RIGHT_W
                    && c == super::DARK.accent_soft
            })
        };
        assert!(!accented_chip(&mut app), "no chip is accented before a click");
        let r = chip(&mut app);
        click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
        assert_eq!(
            app.tag_filters,
            vec!["beach".to_string()],
            "a click on the tag filters the photos by it"
        );
        assert_eq!(app.tags.get(&1).map(Vec::len), Some(2), "nothing is removed");
        assert!(
            accented_chip(&mut app),
            "the chip of the active filter is in the accent"
        );
        // A second tag joins the filter instead of replacing it (M25.1).
        let r = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "sea 30%")
            .unwrap_or_else(|| panic!("the second tag chip is on screen"))
            .1;
        click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
        assert_eq!(
            app.tag_filters,
            vec!["beach".to_string(), "sea".to_string()],
            "the second tag is added to the filter, not swapped in"
        );
        // A second click on one chip removes only that tag.
        let r = chip(&mut app);
        click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
        assert_eq!(
            app.tag_filters,
            vec!["sea".to_string()],
            "a second click removes exactly its own tag"
        );
        let r = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "sea 30%")
            .unwrap_or_else(|| panic!("the second tag chip is on screen"))
            .1;
        click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
        assert!(app.tag_filters.is_empty(), "the last click clears the set");
        assert!(!accented_chip(&mut app), "no chip is accented after the reset");
    }

    /// M22.17: the same split on an album chip — the word opens the album, only the "×" removes
    /// the photo from it.
    #[test]
    fn the_word_of_an_album_chip_opens_the_album_and_the_cross_removes_the_row() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-album-chip.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.settings.lang = i18n::Lang::En;
        app.selected = Some(1);
        // The album rows are taken as they are: no DB read on this path.
        app.file_albums_for = Some(1);
        app.file_albums = vec![(7, "/tmp/Album".into())];
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame(&mut app, &ctx);
        let r = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "/tmp/Album")
            .expect("the album chip is on screen")
            .1;
        click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
        assert!(app.view == View::Albums, "the word opens the album");
        assert_eq!(app.album_selected, Some(7));
        // The "×" removes the album row of the photo and does not navigate anywhere.
        app.view = View::Grid;
        let _ = window_frame(&mut app, &ctx);
        let r = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "/tmp/Album")
            .expect("the album chip is on screen")
            .1;
        click_at(&mut app, &ctx, egui::pos2(r.right() + 8.0, r.center().y));
        assert!(app.view == View::Grid, "the × does not open the album");
        assert_eq!(
            app.file_albums_for, None,
            "the row was removed: the list of the file is reloaded"
        );
    }

    /// M22.16: the right panel follows the composition of `photocat_12` — a 44 px header band on
    /// the panel's whole width with its close target at the right, and the file card on 12 px of
    /// air, so the preview and the blocks never touch the panel's lines.
    #[test]
    fn the_file_card_keeps_the_mock_ups_band_and_air() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-card-air.db"));
        app.items = vec![file_row(1, "image", "a.jpg")];
        app.selected = Some(1);
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let panel_left = size.x - RIGHT_W;
        let rects = window_rects_at(&mut app, &ctx, size);
        let band = rects
            .iter()
            .find(|r| {
                (r.height() - PANEL_HEAD_H).abs() < 0.5
                    && (r.width() - RIGHT_W).abs() <= 1.5
                    && r.left() >= panel_left - 1.5
            })
            .unwrap_or_else(|| panic!("the header band is drawn: {rects:?}"));
        let title = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "File details")
            .expect("the panel title is on screen")
            .1;
        assert!(
            title.top() >= band.top() && title.bottom() <= band.bottom(),
            "the title stands inside the band: {title:?} in {band:?}"
        );
        // The mock-up's "×" sits 12 px from the panel's right edge, inside the band.
        assert!(
            rects.iter().any(|r| (r.width() - 22.0).abs() < 0.5
                && (r.height() - 22.0).abs() < 0.5
                && (r.right() - (size.x - PANEL_PAD)).abs() < 0.5
                && r.center().y > band.top()
                && r.center().y < band.bottom()),
            "the close target is at the right of the band: {rects:?}"
        );
        // Below the band every block keeps the 12 px air of the card: the preview, the shooting
        // params, the chips and the own-tag field all start on the same column.
        let card: Vec<&egui::Rect> = rects
            .iter()
            // The scroll area paints its ground over the whole panel: the card is what is
            // narrower than the panel minus its two margins. The 1 px scrollbar of the panel is
            // not a card either — the card is taller than the panel since the "Albums" block is
            // always here (M22.20), so the bar appears.
            .filter(|r| {
                r.top() >= band.bottom()
                    && r.left() >= panel_left - 1.5
                    && r.width() <= RIGHT_W - 2.0 * PANEL_PAD + 0.5
                    && r.width() > 8.0
            })
            .collect();
        let left = card
            .iter()
            .map(|r| r.left())
            .fold(f32::INFINITY, f32::min);
        let right = card.iter().map(|r| r.right()).fold(0.0, f32::max);
        assert!(
            (left - (band.left() + PANEL_PAD)).abs() < 1.0,
            "the card starts 12 px inside the panel: {left} against {}",
            band.left() + PANEL_PAD
        );
        assert!(
            (right - (band.right() - PANEL_PAD)).abs() < 1.0,
            "the card ends 12 px before the edge: {right} against {}",
            band.right() - PANEL_PAD
        );
    }

    #[test]
    fn a_portrait_fits_by_height_and_centre() {
        let r = fit_rect(bounds(), egui::vec2(320.0, 640.0));
        assert!((r.height() - 150.0).abs() < 0.01);
        assert!((r.width() - 75.0).abs() < 0.01);
        assert!((r.center().x - bounds().center().x).abs() < 0.01);
        assert!((r.center().y - bounds().center().y).abs() < 0.01);
    }

    #[test]
    fn a_panorama_fits_by_width() {
        let r = fit_rect(bounds(), egui::vec2(1200.0, 400.0));
        assert!((r.width() - 150.0).abs() < 0.01);
        assert!((r.height() - 50.0).abs() < 0.01);
    }

    #[test]
    fn a_square_fills_the_whole_tile() {
        let r = fit_rect(bounds(), egui::vec2(320.0, 320.0));
        assert!((r.width() - 150.0).abs() < 0.01);
        assert!((r.height() - 150.0).abs() < 0.01);
    }

    #[test]
    fn a_zero_size_does_not_break_the_layout() {
        let r = fit_rect(bounds(), egui::vec2(0.0, 0.0));
        assert_eq!(r, bounds());
    }

    /// M22.15: a tile preview covers the frame — the whole tile, no margin. A portrait is cut at
    /// the top and the bottom, the proportions are kept (the picture is never stretched).
    #[test]
    fn a_portrait_covers_the_tile_and_keeps_its_proportions() {
        let r = cover_rect(bounds(), egui::vec2(320.0, 640.0));
        assert!((r.width() - 150.0).abs() < 0.01, "the frame is full: {r:?}");
        assert!((r.height() - 300.0).abs() < 0.01, "the edges are cut: {r:?}");
        assert!((r.center().x - bounds().center().x).abs() < 0.01);
        assert!((r.center().y - bounds().center().y).abs() < 0.01);
    }

    #[test]
    fn a_panorama_covers_the_tile_by_height() {
        let r = cover_rect(bounds(), egui::vec2(1200.0, 400.0));
        assert!((r.width() - 450.0).abs() < 0.01, "the sides are cut: {r:?}");
        assert!((r.height() - 150.0).abs() < 0.01, "the frame is full: {r:?}");
    }

    #[test]
    fn a_square_covers_the_whole_tile() {
        let r = cover_rect(bounds(), egui::vec2(320.0, 320.0));
        assert!((r.width() - 150.0).abs() < 0.01);
        assert!((r.height() - 150.0).abs() < 0.01);
    }

    #[test]
    fn a_zero_size_does_not_break_the_cover() {
        let r = cover_rect(bounds(), egui::vec2(0.0, 0.0));
        assert_eq!(r, bounds());
    }

    /// M22.15 end to end: a portrait preview is drawn bigger than the 4:3 tile frame, so the frame
    /// shows a cropped photograph with no field margins — the state the owner asked to bring back.
    #[test]
    fn the_tile_draws_the_preview_over_the_whole_frame() {
        let dir = std::env::temp_dir().join(format!(
            "photocat-app-tile-fill-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbImage::from_pixel(160, 320, image::Rgb([200, 120, 60]))
            .save(dir.join("p.png"))
            .unwrap();
        let mut f = file_row(1, "image", "p.png");
        f.thumb = Some("p.png".into());
        let mut textures = std::collections::HashMap::new();
        let mut missing = std::collections::HashSet::new();
        let picked = BTreeSet::new();
        let ctx = egui::Context::default();
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 400.0),
            )),
            ..Default::default()
        };
        let mut frame = egui::Rect::NOTHING;
        let out = ctx.run_ui(raw(), |ui| {
            let mut cs = super::Cells {
                bg: egui::Color32::BLACK,
                cell_style: db::CellStyle::Tiles,
                time_only: false,
                textures: &mut textures,
                missing: &mut missing,
                thumbs_dir: &dir,
                selected: None,
                picked: &picked,
                clicked: None,
                open_clicked: None,
                show_keep: false,
                keep_clicked: None,
                trash_mode: false,
                restore_clicked: None,
                tile: 150.0,
                lang: i18n::Lang::En,
                budget: 4,
            };
            super::draw_cell(ui, &ctx, &mut cs, &f, 200.0, 150.0, super::ThumbFit::Filling);
            frame = egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(200.0, 150.0));
        });
        let mut meshes = Vec::new();
        for c in &out.shapes {
            collect_meshes(&c.shape, &mut meshes);
        }
        out.drop_without_applying_deltas();
        let picture = meshes
            .first()
            .unwrap_or_else(|| panic!("the preview is drawn: {meshes:?}"));
        assert!(
            (picture.width() - 200.0).abs() < 1.0,
            "the photograph fills the frame's width: {picture:?} in {frame:?}"
        );
        assert!(
            picture.top() < frame.top() && picture.bottom() > frame.bottom(),
            "the portrait is cut above and below instead of leaving margins: {picture:?} in {frame:?}"
        );
        assert!(
            (picture.height() - 400.0).abs() < 1.0,
            "the proportions are kept: {picture:?}"
        );
    }

    #[test]
    fn months_page_across_year_boundaries() {
        assert_eq!(shift_month(2024, 12, 1), (2025, 1));
        assert_eq!(shift_month(2024, 1, -1), (2023, 12));
        assert_eq!(shift_month(2024, 5, 0), (2024, 5));
    }

    #[test]
    fn the_month_length_respects_a_leap_year() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(2024, 5), 31);
    }

    fn months(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn empty_months_are_skipped_when_paging() {
        let m = months(&["2024-01", "2024-05", "2024-09"]);
        assert_eq!(shift_to_file_month(&m, 2024, 1, 1), Some((2024, 5)));
        assert_eq!(shift_to_file_month(&m, 2024, 5, -1), Some((2024, 1)));
        assert_eq!(shift_to_file_month(&m, 2024, 5, 1), Some((2024, 9)));
        assert_eq!(shift_to_file_month(&m, 2024, 9, 1), None);
        assert_eq!(shift_to_file_month(&m, 2024, 1, -1), None);
        assert_eq!(shift_to_file_month(&months(&[]), 2024, 5, 1), None);
    }

    #[test]
    fn today_jumps_to_the_nearest_month_with_files() {
        let m = months(&["2024-01", "2024-07"]);
        assert_eq!(nearest_file_month(&m, 2024, 3), Some((2024, 1)));
        assert_eq!(nearest_file_month(&m, 2024, 6), Some((2024, 7)));
        assert_eq!(nearest_file_month(&months(&[]), 2024, 3), None);
    }

    #[test]
    fn the_date_from_a_string_and_the_monday_of_the_week() {
        let d = parse_date("2024-05-15T12:30:00").unwrap();
        assert_eq!(d.to_string(), "2024-05-15");
        assert_eq!(monday_of(d).to_string(), "2024-05-13");
        assert!(parse_date("no date").is_none());
        assert!(parse_date("2024-13-40").is_none());
    }

    #[test]
    fn the_calendar_week_starts_on_monday() {
        assert_eq!(first_weekday_monday(2024, 1), 0); // 1 January 2024 is a Monday
        assert_eq!(first_weekday_monday(2024, 5), 2); // 1 May 2024 is a Wednesday
    }

    /// The filter threshold is the percentile of its own tag, not a global maximum: at 100%
    /// "furniture" keeps its strongest photo, at 0% all of them.
    #[test]
    fn a_tag_filter_follows_its_own_percentile() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
        app.tags.clear();
        for id in 0..120 {
            let v = id as f32 / 120.0;
            app.tags.insert(
                id,
                vec![("мебель".to_string(), v), ("дети".to_string(), 1.0 - v)],
            );
        }
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.tag_show_pct = 100;
        assert!((app.tag_threshold("мебель") - 119.0 / 120.0).abs() < 1e-6);
        assert!((app.tag_threshold("дети") - 1.0).abs() < 1e-6);
        app.settings.tag_show_pct = 0;
        assert!(app.tag_threshold("мебель").abs() < 1e-6);
        let i = app
            .tag_labels()
            .iter()
            .position(|l| l == "мебель")
            .expect("the fixture tag is in the default dictionary");
        assert_eq!(app.tag_counts()[i], 120);
        // A small folder: the percentile is noisy, the raw threshold applies.
        app.tags.retain(|id, _| *id < 50);
        app.settings.tag_show = 0.22;
        assert!((app.tag_threshold("мебель") - 0.22).abs() < 1e-6);
    }

    /// M24.2: a fresh install detects the language from the locale and stores it once, so the window
    /// and the CLI reports agree; the owner's later choice is never overwritten.
    #[test]
    fn the_first_launch_detects_and_stores_the_language_once() {
        let path = std::env::temp_dir().join(format!(
            "photocat-app-first-lang-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let detected = super::first_lang(&path);
        let stored = db::open(&path)
            .ok()
            .and_then(|c| db::get_setting(&c, "lang"));
        assert_eq!(
            stored.as_deref(),
            Some(detected.code()),
            "the first launch writes the detected language to the DB"
        );
        db::open(&path)
            .map(|c| db::set_setting(&c, "lang", "ru"))
            .unwrap()
            .unwrap();
        assert_eq!(
            super::first_lang(&path),
            i18n::Lang::Ru,
            "the owner's choice is what the next launch shows"
        );
    }

    /// The filter takes the labels from the dictionary but does not hide computed tags that are
    /// no longer in it, and honours the minimum percentile of a tag.
    #[test]
    fn the_filter_takes_labels_from_the_dictionary_and_respects_the_percentile() {
        let path = std::env::temp_dir().join(format!(
            "photocat-app-tags-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let mut app = App::new(path);
        assert!(app.tag_labels().iter().any(|l| l == "beach"), "the default is seeded");
        app.tag_defs.push(db::TagDef {
            model: "m".into(),
            id: "custom-1".into(),
            label: "Шкаф".into(),
            prompts: vec!["фотография шкафа".into()],
            enabled: true,
            position: 99,
            min_percentile: 0,
        });
        assert!(app.tag_labels().iter().any(|l| l == "Шкаф"));
        // An old label outside the dictionary is not lost: the weights are computed already.
        app.tags.insert(1, vec![("старый".to_string(), 0.5)]);
        assert!(app.tag_labels().iter().any(|l| l == "старый"));
        // A disabled tag disappears from the filter.
        if let Some(d) = app.tag_defs.iter_mut().find(|d| d.id == "custom-1") {
            d.enabled = false;
        }
        assert!(!app.tag_labels().iter().any(|l| l == "Шкаф"));
        // The minimum percentile of a tag raises its threshold above the common slider.
        app.tags.clear();
        for id in 0..120 {
            app.tags.insert(id, vec![("beach".to_string(), id as f32 / 120.0)]);
        }
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.tag_show_pct = 0;
        if let Some(d) = app.tag_defs.iter_mut().find(|d| d.label == "beach") {
            d.min_percentile = 90;
        }
        let thr = app.tag_threshold("beach");
        assert!(thr > 0.8, "a 90 % threshold must be high, got {thr}");
        app.tag_defs.retain(|d| d.label != "beach");
        assert!(app.tag_threshold("beach").abs() < 1e-6, "no dictionary — a shared slider");
    }

    #[test]
    fn the_weight_percentile_counts_the_share_of_the_weakest() {
        let d = [0.30, 0.20, 0.10];
        assert_eq!(score_percentile(&d, 0.30), Some(67));
        assert_eq!(score_percentile(&d, 0.20), Some(33));
        assert_eq!(score_percentile(&d, 0.10), Some(0));
        assert_eq!(score_percentile(&d, 0.40), Some(100));
        assert_eq!(score_percentile(&[], 0.2), None);
    }

    #[test]
    fn the_calendar_drills_down_to_a_day() {
        assert_eq!(CalScale::Year.deeper(), Some(CalScale::Month));
        assert_eq!(CalScale::Month.deeper(), Some(CalScale::Week));
        assert_eq!(CalScale::Week.deeper(), Some(CalScale::Day));
        assert_eq!(CalScale::Day.deeper(), None);
    }

    // ---- M22.5: the calendar after `photocat_2` / `photocat_12` -----------------------------
    //
    // A month grid of five weeks is 510 px tall, so the day list under it falls below the fold of an
    // 840 px window: the frames below are 1200 px tall, as if the owner had scrolled — the list is
    // in the same one scroll area as the grid.

    /// Two files on one day of May, one in April and nothing else in 2024.
    /// A models folder that holds the face model's files (empty ones): the People page then draws
    /// the "downloaded" state, which is the state its layout numbers were measured in, without
    /// reading the machine's `~/.cache`.
    fn model_dir_with_files() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("photocat-test-models-{}", std::process::id()));
        let faces = dir.join(super::faces::MODEL_DIR);
        std::fs::create_dir_all(&faces).unwrap();
        for name in ["det.onnx", "rec.onnx"] {
            std::fs::write(faces.join(name), b"").unwrap();
        }
        dir
    }

    fn calendar_app() -> App {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-cal-m22.db"));
        let mut first = file_row(1, "image", "breakfast.jpg");
        first.taken_at = Some("2024-05-01T09:10".into());
        first.size = 2048;
        let mut second = file_row(2, "image", "walk.jpg");
        second.taken_at = Some("2024-05-01T14:23".into());
        second.size = 3072;
        let mut april = file_row(3, "image", "garden.jpg");
        april.taken_at = Some("2024-04-30T18:05".into());
        april.size = 1024;
        app.items = vec![first, second, april];
        app.settings.lang = i18n::Lang::En;
        app.view = View::Calendar;
        app.cal_year = 2024;
        app.cal_month = 5;
        app
    }

    /// M22.5, M25.10: the month layer is 12 month cards, each with a counter and a size in mono
    /// digits, and a line above them saying what the whole year holds. An empty month is drawn, so
    /// the gaps of the archive are visible instead of hidden.
    #[test]
    fn the_month_layer_draws_twelve_months_with_counts_and_sizes() {
        let mut app = calendar_app();
        app.cal_scale = CalScale::Month;
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t == "12 MONTHS OF 2024"),
            "no year heading: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "3 files in the year · 6.0 KiB"),
            "no facts of the year: {texts:?}"
        );
        for month in ["January", "May", "December"] {
            assert!(
                texts.iter().any(|t| t == month),
                "no card “{month}”: {texts:?}"
            );
        }
        // The counter of May is two, the others are zero; the size of May is the sum of its files.
        // Both are painted as plain numbers, so their presence is what is checked.
        assert!(
            texts.iter().filter(|t| *t == "2").count() >= 1,
            "no counter on the May card: {texts:?}"
        );
        assert!(
            texts.iter().filter(|t| *t == "0").count() >= 10,
            "an empty month lost its zero counter: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "5.0 KiB") && texts.iter().any(|t| t == "1.0 KiB"),
            "no size under the month cards: {texts:?}"
        );
    }

    /// M25.11: the week tiles cover the picked month exactly once, and there are 4–6 of them.
    #[test]
    fn the_week_tiles_cover_the_month_exactly_once() {
        use chrono::Datelike;
        for (year, month, weeks) in [(2024, 5u32, 5usize), (2024, 2, 5), (2023, 1, 6)] {
            let tiles = super::weeks_of_month(year, month);
            assert_eq!(tiles.len(), weeks, "{month}/{year} has {} weeks", tiles.len());
            assert!((4..=6).contains(&tiles.len()), "not 4–6 weeks");
            let mut seen = std::collections::HashSet::new();
            for monday in &tiles {
                for d in 0..7i64 {
                    let day = *monday + chrono::Duration::days(d);
                    if day.year() == year && day.month() == month {
                        assert!(
                            seen.insert(day.day()),
                            "the {day} of {month}/{year} is in two tiles"
                        );
                    }
                }
            }
            let month_len = super::days_in_month(year, month) as usize;
            assert_eq!(seen.len(), month_len, "a day of the month is in no tile");
        }
    }

    /// M25.11: the day layer is the seven days Monday–Sunday of the picked week; a click (or a
    /// double click that ends the drill-down) puts the photos of that day below.
    #[test]
    fn the_day_layer_shows_the_week_and_opens_a_day_below() {
        let mut app = calendar_app();
        app.cal_scale = CalScale::Day;
        app.cal_week = super::monday_of(
            chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"),
        );
        app.cal_day = None;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 1100.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        for day in ["Mon", "Tue", "Sun"] {
            assert!(
                texts.iter().any(|t| t == day),
                "no weekday “{day}”: {texts:?}"
            );
        }
        for date in ["29.04", "01.05", "05.05"] {
            assert!(
                texts.iter().any(|t| t == date),
                "no date “{date}”: {texts:?}"
            );
        }
        assert_eq!(texts.iter().filter(|t| *t == "Mon").count(), 1, "{texts:?}");
        // A click on the 1st of May opens its two photos below.
        let rects = window_word_rects_at(&mut app, &ctx, size);
        let cell = rects
            .iter()
            .find(|(text, _)| text == "01.05")
            .expect("the 1st of May is drawn")
            .1;
        click_at(&mut app, &ctx, egui::pos2(cell.left() + 8.0, cell.center().y));
        assert_eq!(app.cal_day.as_deref(), Some("2024-05-01"));
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        assert!(
            texts.iter().any(|t| t == "· 2 files, 5.0 KiB"),
            "the photos of the day do not appear below: {texts:?}"
        );
    }

    /// M25.10: the years layer draws the archive's years, newest first, one card each; a click picks
    /// a year and a double click opens its months.
    #[test]
    fn the_years_layer_draws_the_archive_years_and_drills_on_a_double_click() {
        let mut app = calendar_app();
        let mut middle = file_row(4, "image", "middle.jpg");
        middle.taken_at = Some("2023-03-01T10:00".into());
        app.items.push(middle);
        let mut older = file_row(5, "image", "old.jpg");
        older.taken_at = Some("2022-03-01T10:00".into());
        app.items.push(older);
        app.cal_scale = CalScale::Year;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let drawn = window_layout(&mut app, &ctx, size);
        let pos = |needle: &str| {
            drawn
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, pos)| *pos)
                .unwrap_or_else(|| panic!("“{needle}” is not drawn: {drawn:?}"))
        };
        // Three years, the newest first: on the same row, left to right 2024, 2023, 2022.
        assert!(pos("2024").x < pos("2023").x, "2024 is not first: {drawn:?}");
        assert!(pos("2023").x < pos("2022").x, "2023 is not second: {drawn:?}");
        assert_eq!(pos("2024").y, pos("2022").y, "the cards are not in one row");
        let texts: Vec<&str> = drawn.iter().map(|(t, _)| t.as_str()).collect();
        assert!(
            texts.iter().any(|t| t.contains("3 years")),
            "the layer does not count its years: {texts:?}"
        );
        // A click picks the year, a double click opens its months.
        let rects = window_word_rects_at(&mut app, &ctx, size);
        let card = rects
            .iter()
            .find(|(text, rect)| text == "2023" && rect.center().x >= super::LEFT_W)
            .expect("the 2023 card is drawn")
            .1;
        click_at(&mut app, &ctx, card.center());
        assert_eq!(app.cal_year, 2023, "the click does not pick the year");
        click_at(&mut app, &ctx, card.center());
        assert_eq!(
            app.cal_scale,
            CalScale::Month,
            "the double click does not open the months"
        );
        assert_eq!(app.cal_year, 2023);
    }

    /// M22.5: the picked month carries the accent frame and no other card does; the frame is 1 px of
    /// the palette accent, not the blue of the old calendar.
    #[test]
    fn the_picked_month_and_day_are_framed_in_the_accent() {
        let mut app = calendar_app();
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let accent = super::DARK.accent;
        let framed = |app: &mut App| -> Vec<egui::Rect> {
            window_strokes(app, &ctx, size)
                .into_iter()
                .filter(|(r, s)| {
                    s.color == accent
                        && (s.width - 1.0).abs() < 0.01
                        && r.left() > super::LEFT_W
                        && r.top() > super::TOP_H + 8.0
                })
                .map(|(r, _)| r)
                .collect()
        };
        // The years layer frames the picked year and nothing else.
        app.cal_scale = CalScale::Year;
        app.cal_year = 2024;
        let year_frames = framed(&mut app);
        assert_eq!(year_frames.len(), 1, "one picked year, not {year_frames:?}");
        // The month layer frames the picked month and nothing else.
        app.cal_scale = CalScale::Month;
        app.cal_month = 5;
        let month_frames = framed(&mut app);
        assert_eq!(month_frames.len(), 1, "one picked month, not {month_frames:?}");
        // The week layer frames the picked day, a day cell and not a card.
        app.cal_scale = CalScale::Week;
        app.cal_day = Some("2024-05-01".into());
        app.cal_week = super::monday_of(
            chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"),
        );
        let day_frames = framed(&mut app);
        assert_eq!(day_frames.len(), 1, "one picked day, not {day_frames:?}");
        assert!(
            day_frames[0].width() > 60.0 && day_frames[0].height() > 80.0,
            "the framed day is a cell: {:?}",
            day_frames[0]
        );
    }

    /// M25.12: under the tiles of every layer stand exactly the files of its period, drawn by the
    /// owner's cell view — the switch changes the drawing of every layer, not only of the grid.
    #[test]
    fn the_calendar_photos_are_exactly_the_periods() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-cal-periods.db"));
        let names = ["a.jpg", "b.jpg", "c.jpg", "d.jpg"];
        let months = [
            "2024-05-01T10:00",
            "2024-05-02T10:00",
            "2024-04-30T10:00",
            "2023-06-01T10:00",
        ];
        app.items = names
            .iter()
            .zip(months)
            .enumerate()
            .map(|(i, (name, at))| {
                let mut r = file_row(i as i64 + 1, "image", name);
                r.taken_at = Some(at.into());
                r
            })
            .collect();
        app.settings.lang = i18n::Lang::En;
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        app.view = View::Calendar;
        app.cal_year = 2024;
        app.cal_month = 5;
        app.cal_week = super::monday_of(
            chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"),
        );
        app.cal_day = Some("2024-05-01".into());
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 1200.0);
        for (scale, expected) in [
            (CalScale::Year, vec!["a.jpg", "b.jpg", "c.jpg"]),
            (CalScale::Month, vec!["a.jpg", "b.jpg"]),
            (CalScale::Week, vec!["a.jpg", "b.jpg", "c.jpg"]),
            (CalScale::Day, vec!["a.jpg"]),
        ] {
            for style in [db::CellStyle::List, db::CellStyle::Tiles] {
                app.cal_scale = scale;
                app.settings.cell_style = style;
                let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
                let drawn: Vec<&str> = names
                    .iter()
                    .copied()
                    .filter(|n| texts.iter().any(|t| t == n))
                    .collect();
                assert_eq!(
                    drawn, expected,
                    "{scale:?} in {style:?} does not hold exactly its period: {texts:?}"
                );
                // The list draws "date · size" in one row; the tile caption keeps the date only.
                // The day layer lists the time, because the date is the same on every row.
                let row = if scale == CalScale::Day {
                    "10:00 · 1 B"
                } else {
                    "2024-05-01 10:00 · 1 B"
                };
                let meta = texts.iter().any(|t| t == row);
                assert_eq!(
                    meta,
                    style == db::CellStyle::List,
                    "the cell view does not change {scale:?}: {texts:?}"
                );
            }
        }
    }

    /// M25.12: on the day layer the photos of the day follow the tiles in the owner's cell view —
    /// the list shows the time instead of the repeated date, above the day's heading.
    #[test]
    fn the_day_layer_shows_the_photos_of_the_day_in_the_cell_view() {
        let mut app = calendar_app();
        app.cal_scale = CalScale::Day;
        app.cal_day = Some("2024-05-01".into());
        app.cal_week = super::monday_of(
            chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"),
        );
        app.settings.cell_style = db::CellStyle::List;
        let ctx = egui::Context::default();
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1200.0));
        assert!(
            texts.iter().any(|t| t == "Wed, 01.05.2024"),
            "no heading of the day: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "· 2 files, 5.0 KiB"),
            "no facts of the day: {texts:?}"
        );
        for needle in [
            "09:10 · 2.0 KiB",
            "14:23 · 3.0 KiB",
            "breakfast.jpg",
            "walk.jpg",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "no row “{needle}” in the day list: {texts:?}"
            );
        }
        // The full date would repeat on every row of one day; the time is what tells them apart.
        assert!(
            !texts.iter().any(|t| t.contains("2024-05-01 09:10")),
            "the day list repeats the date: {texts:?}"
        );
        // The same files in the tile view are the same period, drawn by the same `draw_files`.
        app.settings.cell_style = db::CellStyle::Tiles;
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1200.0));
        assert!(
            texts.iter().any(|t| t == "breakfast.jpg") && texts.iter().any(|t| t == "walk.jpg"),
            "the tile view lost the day's photos: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "09:10 · 2.0 KiB"),
            "the tile view still draws the list rows: {texts:?}"
        );
        // A day without files says so instead of drawing an empty list.
        app.cal_day = Some("2024-05-03".into());
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1200.0));
        assert!(
            texts.iter().any(|t| t == "No files in this period."),
            "an empty day is silent: {texts:?}"
        );
    }

    /// M25.10: an empty year is a stop on the way, not a dead end: the button names the nearest
    /// month that has files (backwards first, as `nearest_file_month`).
    #[test]
    fn an_empty_year_offers_the_nearest_month_with_files() {
        let mut app = calendar_app();
        app.cal_scale = CalScale::Month;
        app.cal_year = 2023;
        app.cal_month = 6;
        app.cal_day = None;
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t == "No files in this year."),
            "no message of an empty year: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Go to April 2024"),
            "the way out of an empty year is not named: {texts:?}"
        );
    }

    /// The grid is "moments": the fresh month first, inside a month the fresh ones on top, the
    /// files without a date in the last group (M16, ADR 0033).
    #[test]
    fn the_grid_groups_by_month_from_the_newest() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-ui.db"));
        let mut may_old = file_row(1, "image", "may-old.jpg");
        may_old.taken_at = Some("2024-05-01T08:00".into());
        let mut may_new = file_row(2, "image", "may-new.jpg");
        may_new.taken_at = Some("2024-05-09T10:00".into());
        let mut april = file_row(3, "image", "april.jpg");
        april.taken_at = Some("2024-04-30T09:00".into());
        let mut undated = file_row(4, "image", "undated.jpg");
        undated.taken_at = None;
        app.items = vec![may_old, may_new, april, undated];

        let texts = window_frame(&mut app, &egui::Context::default());
        let pos = |needle: &str| {
            texts
                .iter()
                .position(|t| t == needle)
                .unwrap_or_else(|| panic!("no heading “{needle}”: {texts:?}"))
        };
        let (may, april_pos, no_date) = (pos("May 2024"), pos("April 2024"), pos("No date"));
        assert!(may < april_pos, "May is newer than April: {texts:?}");
        assert!(april_pos < no_date, "“No date” is the last group: {texts:?}");
        // Inside a month the tile captions go from the fresh ones to the old ones.
        let may_new = texts.iter().position(|t| t == "2024-05-09 10:00").unwrap();
        let may_old = texts.iter().position(|t| t == "2024-05-01 08:00").unwrap();
        assert!(may_new < may_old, "inside a month the newest come first: {texts:?}");
    }

    /// Files for M17: two in May, one in April and a photo without a date.
    fn m17_rows() -> Vec<db::FileRow> {
        let mut may_old = file_row(1, "image", "may-old.jpg");
        may_old.taken_at = Some("2024-05-01T08:00".into());
        may_old.size = 10;
        let mut may_new = file_row(2, "image", "may-new.jpg");
        may_new.taken_at = Some("2024-05-09T10:00".into());
        may_new.size = 30;
        let mut april = file_row(3, "image", "april.jpg");
        april.taken_at = Some("2024-04-30T09:00".into());
        april.size = 20;
        let mut undated = file_row(4, "image", "undated.jpg");
        undated.taken_at = None;
        undated.size = 40;
        vec![may_old, may_new, april, undated]
    }

    fn m17_app() -> App {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-m17.db"));
        app.items = m17_rows();
        app
    }

    #[test]
    fn date_order_keeps_undated_last_in_both_directions() {
        let mut app = m17_app();
        let visible: Vec<usize> = (0..app.items.len()).collect();
        app.settings.grid_sort = db::GridSort::DateDesc;
        assert_eq!(app.ordered(&visible), vec![1, 0, 2, 3], "the newest first, the undated last");
        app.settings.grid_sort = db::GridSort::DateAsc;
        assert_eq!(app.ordered(&visible), vec![2, 0, 1, 3], "the oldest first, the undated still last");
    }

    #[test]
    fn months_flip_while_undated_stays_last() {
        let mut app = m17_app();
        let visible: Vec<usize> = (0..app.items.len()).collect();
        app.settings.grid_sort = db::GridSort::DateDesc;
        let desc = app.ordered(&visible);
        let keys: Vec<String> = month_groups(&desc, &app.items, false)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys, ["2024-05", "2024-04", "no date"]);
        app.settings.grid_sort = db::GridSort::DateAsc;
        let asc = app.ordered(&visible);
        let keys: Vec<String> = month_groups(&asc, &app.items, true)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(keys, ["2024-04", "2024-05", "no date"]);
    }

    #[test]
    fn name_and_size_are_sorted() {
        let mut app = m17_app();
        app.items[0].path = "/tmp/b.jpg".into();
        app.items[1].path = "/tmp/A.jpg".into();
        app.items[2].path = "/tmp/c.jpg".into();
        let visible: Vec<usize> = (0..app.items.len()).collect();
        app.settings.grid_sort = db::GridSort::Name;
        // The name is case-insensitive: A, b, c, undated.
        assert_eq!(app.ordered(&visible), vec![1, 0, 2, 3]);
        app.settings.grid_sort = db::GridSort::SizeDesc;
        assert_eq!(
            app.ordered(&visible),
            vec![3, 1, 2, 0],
            "the big ones first: 40, 30, 20, 10"
        );
    }

    #[test]
    fn with_semantic_search_the_search_sets_the_order() {
        let mut app = m17_app();
        app.settings.grid_sort = db::GridSort::SizeDesc;
        app.semantic_hits = Some(vec![4, 1, 3]);
        assert_eq!(app.ordered(&app.filtered()), vec![3, 0, 2]);
        // The search results are a flat list by relevance, without month groups.
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            !texts.iter().any(|t| t == "май 2024"),
            "a search does not group by month: {texts:?}"
        );
    }

    #[test]
    fn the_flat_view_draws_the_grid_without_month_headers() {
        let mut app = m17_app();
        app.settings.grid_layout = db::GridLayout::Flat;
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            !texts.iter().any(|t| t == "май 2024"),
            "the flat view must hold no month headings: {texts:?}"
        );
        assert!(texts.iter().any(|t| t.contains("2024-05-09")), "{texts:?}");
    }

    /// M18: the grid order is the same `App::ordered`, so Shift+click takes a range by the
    /// screen, not by ascending id.
    fn m18_order(app: &App) -> Vec<i64> {
        let visible: Vec<usize> = (0..app.items.len()).collect();
        app.ordered(&visible)
            .iter()
            .map(|&i| app.items[i].id)
            .collect()
    }

    #[test]
    fn ctrl_and_shift_click_change_the_selection() {
        let mut app = m17_app();
        let order = m18_order(&app);
        assert_eq!(order, vec![2, 1, 3, 4], "the order: the newest first, the undated last");

        app.pick_clicked(2, PickClick::Plain, &order);
        assert_eq!(app.picked, BTreeSet::from([2]));
        assert_eq!(app.selected, Some(2));

        app.pick_clicked(3, PickClick::Toggle, &order);
        assert_eq!(app.picked, BTreeSet::from([2, 3]), "Ctrl+click adds");
        app.pick_clicked(3, PickClick::Toggle, &order);
        assert_eq!(app.picked, BTreeSet::from([2]), "a second Ctrl+click removes");

        app.pick_anchor = Some(2);
        app.pick_clicked(3, PickClick::Range, &order);
        assert_eq!(
            app.picked,
            BTreeSet::from([2, 1, 3]),
            "Shift+click takes a range in grid order"
        );
        assert_eq!(app.selected, Some(3), "the last clicked file is in the inspector");

        // The reverse range gives the same set, and the anchor does not move.
        app.pick_anchor = Some(3);
        app.pick_clicked(2, PickClick::Range, &order);
        assert_eq!(app.picked, BTreeSet::from([2, 1, 3]));

        // The modifiers are read into an action: Ctrl/Cmd and Shift are different things.
        let mut mods = egui::Modifiers::default();
        assert_eq!(pick_kind(&mods), PickClick::Plain);
        mods.command = true;
        assert_eq!(pick_kind(&mods), PickClick::Toggle);
        mods.shift = true;
        assert_eq!(pick_kind(&mods), PickClick::Range);
    }

    #[test]
    fn select_all_takes_only_what_is_visible() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-m18.db"));
        app.settings.lang = i18n::Lang::Ru;
        let mut a = file_row(1, "image", "a.jpg");
        a.size = 10;
        let mut b = file_row(2, "video", "b.mp4");
        b.size = 20;
        let mut c = file_row(3, "image", "c.jpg");
        c.size = 30;
        app.items = vec![a, b, c];
        app.kind_filter = KindFilter::Images;
        app.pick_all();
        assert_eq!(app.picked, BTreeSet::from([1, 3]), "the video is hidden by the filter");
        assert_eq!(app.selected, Some(1), "the first visible file is in the inspector");
        assert!(app.status.starts_with("выбрано 2"), "{}", app.status);
    }

    #[test]
    fn esc_drops_the_selection_and_writes_to_the_status() {
        let mut app = m17_app();
        let lang = app.settings.lang;
        app.pick_all();
        assert_eq!(app.picked.len(), 4);
        let ctx = egui::Context::default();
        window_frame_with(&mut app, &ctx, vec![key_event(egui::Key::Escape)]);
        assert!(app.picked.is_empty(), "Esc drops the selection");
        assert_eq!(app.status, t(lang, "the selection is cleared"));
    }

    #[test]
    fn a_new_filter_or_order_drops_the_selection_with_a_reason() {
        let mut app = m17_app();
        let lang = app.settings.lang;
        app.pick_all();
        app.query = "мая".into();
        app.sync_pick_scope();
        assert!(app.picked.is_empty());
        assert!(
            app.status.contains(t(lang, "the folder and date filter changed")),
            "{}",
            app.status
        );

        // Return the set of files and reset the comparison before changing the order.
        app.query.clear();
        app.sync_pick_scope();
        app.pick_all();
        app.settings.grid_sort = db::GridSort::Name;
        app.sync_pick_scope();
        assert!(app.picked.is_empty());
        assert!(app.status.contains(t(lang, "the order changed")), "{}", app.status);

        // A change of the view is another set of files too.
        app.pick_all();
        app.view = super::View::Dupes;
        app.sync_pick_scope();
        assert!(app.picked.is_empty());
        assert!(app.status.contains(t(lang, "the view changed")), "{}", app.status);
    }

    #[test]
    fn the_chips_row_shows_the_selection_and_the_buttons() {
        let mut app = m17_app();
        app.picked = BTreeSet::from([1, 2]);
        app.selected = Some(2);
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t.starts_with("2 selected · ")),
            "the chips row shows the count and the size: {texts:?}"
        );
        assert!(texts.iter().any(|t| t == "Select all (4)"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Clear selection"), "{texts:?}");
    }

    /// M22.2a: the list scales with the same "Tiles" slider as the tile and the rows. The row
    /// height is 24 + 0.16 × the value, the font sizes 12–14 / 10–12 px.
    #[test]
    fn the_list_scales_with_the_tiles_slider() {
        assert!(
            (list_row_height(100.0) - 40.0).abs() < 0.01,
            "{}",
            list_row_height(100.0)
        );
        assert!((list_row_height(180.0) - 52.8).abs() < 0.01);
        assert!(
            (list_row_height(260.0) - 65.6).abs() < 0.01,
            "{}",
            list_row_height(260.0)
        );
        // The font sizes grow with the row and stay within 12–14 / 10–12.
        assert_eq!(list_name_px(100.0), 12.0);
        assert_eq!(list_name_px(260.0), 14.0);
        assert_eq!(list_meta_px(100.0), 10.0);
        assert_eq!(list_meta_px(260.0), 12.0);
        // One slider value for three views: the list does not reset it.
        let mut app = m17_app();
        app.tile_size = 200.0;
        app.settings.cell_style = db::CellStyle::List;
        assert_eq!(app.tile_size, 200.0);
    }

    /// Draws `draw_list` in a frame without a window and returns the height the two rows took:
    /// that is how the list scale is checked on the real drawing code.
    fn list_frame_height(tile: f32) -> f32 {
        let ctx = egui::Context::default();
        let rows = m17_rows();
        let files: Vec<&db::FileRow> = rows.iter().take(2).collect();
        let picked = BTreeSet::new();
        let mut textures = std::collections::HashMap::new();
        let mut missing = std::collections::HashSet::new();
        let mut cells = super::Cells {
            bg: egui::Color32::BLACK,
            cell_style: db::CellStyle::List,
            textures: &mut textures,
            missing: &mut missing,
            thumbs_dir: std::path::Path::new("/nonexistent/thumbs"),
            selected: None,
            picked: &picked,
            clicked: None,
            open_clicked: None,
            show_keep: false,
            keep_clicked: None,
            trash_mode: false,
            restore_clicked: None,
            tile,
            lang: i18n::Lang::Ru,
            budget: 4,
            time_only: false,
        };
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 400.0),
            )),
            ..Default::default()
        };
        let mut used = 0.0;
        let out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            super::draw_list(ui, &ctx, &mut cells, &files);
            used = ui.min_rect().height();
        });
        out.drop_without_applying_deltas();
        used
    }

    /// M22.2a: the list scales with the slider — two rows are taller at 260 than at 100, and no
    /// row cuts the text vertically.
    #[test]
    fn the_list_draws_taller_rows_with_a_bigger_slider() {
        let small = list_frame_height(100.0);
        let big = list_frame_height(260.0);
        // 40 px and 65.6 px per row, plus the gap under them: the difference matters, not the
        // initial frame offset.
        assert!((small - 84.0).abs() < 8.0, "two rows of 40 px: {small}");
        assert!((big - 135.2).abs() < 8.0, "two rows of 65.6 px: {big}");
        assert!((big - small - 51.2).abs() < 0.5, "{small} → {big}");
    }

    /// M22.19: the tile size moved from the content panel into the top strip; the pill is drawn
    /// in every cell view, so the size never disappears with a view switch.
    #[test]
    fn the_size_slider_shows_in_all_three_views() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.tile_size = 200.0;
        let ctx = egui::Context::default();
        for style in [db::CellStyle::Tiles, db::CellStyle::Rows, db::CellStyle::List] {
            app.settings.cell_style = style;
            let strokes = window_strokes(&mut app, &ctx, egui::vec2(1240.0, 840.0));
            let pill = strokes.iter().find(|(r, s)| {
                s.width < 1.5 && r.top() < 50.0 && (100.0..140.0).contains(&r.width())
            });
            assert!(
                pill.is_some(),
                "the tile size pill is gone in the {style:?} view: {strokes:?}"
            );
        }
    }

    /// M22.3, M25.2: the year block of the left panel is a filter, not a decoration. The counts
    /// come from the dates of the index, a click sets `year_filter` and a second click (or "all
    /// years") clears it. A year without files is not in the list at all, and the year is a filter
    /// of its own — the path/date field keeps its word.
    #[test]
    fn a_year_click_narrows_the_date_filter() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-years.db"));
        let dated = |id: i64, name: &str, at: &str| {
            let mut r = file_row(id, "image", name);
            r.taken_at = Some(at.into());
            r
        };
        let undated = |id: i64, name: &str| {
            let mut r = file_row(id, "image", name);
            r.taken_at = None;
            r
        };
        app.items = vec![
            dated(1, "a.jpg", "2024-05-01T08:00"),
            dated(2, "b.jpg", "2024-09-09T10:00"),
            dated(3, "c.jpg", "2023-01-01T09:00"),
            dated(4, "d.jpg", "2020-12-31T23:00"),
            undated(5, "undated.jpg"),
        ];
        let years = app.year_counts();
        let list: Vec<&str> = years.iter().map(|(y, _)| y.as_str()).collect();
        assert_eq!(list, ["2024", "2023", "2020"], "the newest first: {list:?}");
        assert_eq!(years[0].1, 2, "two files in 2024");
        // Every year of the index: the cloud takes the five newest and knows whether the rest
        // exists, so the count here is not cut (M25.2).
        app.items = (0..9)
            .map(|i| dated(i + 1, "x.jpg", &format!("{}-05-01T08:00", 2010 + i)))
            .collect();
        assert_eq!(app.year_counts().len(), 9);
        assert_eq!(app.year_counts()[0].0, "2018");
        assert_eq!(app.year_counts()[8].0, "2010");

        app.items = vec![
            dated(1, "a.jpg", "2024-05-01T08:00"),
            dated(2, "b.jpg", "2024-09-09T10:00"),
            dated(3, "c.jpg", "2023-01-01T09:00"),
            undated(5, "undated.jpg"),
        ];
        // A semantic search plus a year is a contradiction: the click drops the words.
        app.semantic_hits = Some(vec![1]);
        app.ocr_snippets.insert(1, "text".into());
        app.set_year(Some(super::YearPick::Year("2024".into())));
        assert_eq!(
            app.year_filter,
            Some(super::YearPick::Year("2024".into())),
            "the year has its own filter"
        );
        assert!(app.query.is_empty(), "the year no longer writes into the path field");
        assert!(app.semantic_hits.is_none(), "the words are gone with the year");
        assert!(app.ocr_snippets.is_empty());
        let visible: Vec<String> = app
            .filtered()
            .iter()
            .map(|&i| super::file_name(&app.items[i].path))
            .collect();
        assert_eq!(visible, ["a.jpg", "b.jpg"], "only 2024: {visible:?}");
        // A typed path word survives a year click: the two filters are independent (M25.3).
        app.query = "vacation".into();
        app.set_year(Some(super::YearPick::Year("2024".into())));
        assert_eq!(app.query, "vacation", "the typed word survives a year click");
        app.query.clear();
        // The way back: the filter is empty again and every file is visible.
        app.set_year(None);
        assert!(app.query.is_empty());
        assert!(app.year_filter.is_none());
        assert_eq!(app.filtered().len(), 4, "all years are back");
    }

    /// M25.9: a photo with GPS shows the "Location" row, the coordinates to five decimals and a
    /// copy target; a photo without GPS shows no row at all, and no place name is invented.
    #[test]
    fn the_location_row_shows_and_copies_the_coordinates() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-location.db"));
        app.settings.lang = i18n::Lang::En;
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        let mut f = file_row(1, "image", "geo.jpg");
        f.lat = Some(55.755_8);
        f.lon = Some(37.617_3);
        app.items = vec![f];
        app.selected = Some(1);
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 900.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let rects = window_word_rects_at(&mut app, &ctx, size);
        assert!(
            rects.iter().any(|(text, _)| text == "LOCATION"),
            "no location row: {:?}",
            rects.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
        let coords = rects
            .iter()
            .find(|(text, _)| text == "55.75580, 37.61730")
            .unwrap_or_else(|| panic!("no coordinates: {rects:?}"))
            .1;
        // The copy target stands right after the coordinates in the same row.
        click_at(
            &mut app,
            &ctx,
            egui::pos2(coords.right() + 18.0, coords.center().y),
        );
        assert!(
            app.status.contains("coordinates copied"),
            "the copy target did nothing: {}",
            app.status
        );
        // A photo without GPS has no row: nothing is invented about the place.
        app.items[0].lat = None;
        app.items[0].lon = None;
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let rects = window_word_rects_at(&mut app, &ctx, size);
        assert!(
            !rects.iter().any(|(text, _)| text == "LOCATION"),
            "a location row without coordinates: {:?}",
            rects.iter().map(|(t, _)| t).collect::<Vec<_>>()
        );
    }

    /// M25.7: the two archive buttons explain themselves before a click — the pass reads only new
    /// and changed files (path + size + mtime, `index::can_skip`) and never writes to the archive;
    /// "Refresh" reads no file at all (`App::reload` only re-reads the DB). Both hints are in
    /// `PAIRS` and read in Russian.
    #[test]
    fn the_two_archive_buttons_carry_their_hints() {
        for hint in [super::INDEX_HINT, super::REFRESH_HINT] {
            let ru = i18n::t(i18n::Lang::Ru, hint);
            assert_ne!(ru, hint, "the hint is not in PAIRS");
            assert!(
                ru.chars().any(|c| c.is_alphabetic() && !c.is_ascii()),
                "the hint is not translated: {ru}"
            );
            assert_eq!(i18n::t(i18n::Lang::En, hint), hint);
        }
        // The words and the code agree: the skip rule names the three keys, the pass claims the
        // cache only, and "Refresh" claims no file read.
        assert!(
            super::INDEX_HINT.contains("the path, the size and the modification time"),
            "the index hint does not name the skip rule"
        );
        assert!(
            super::INDEX_HINT.contains("never the archive"),
            "the index hint does not promise the archive is untouched"
        );
        assert!(
            super::REFRESH_HINT.contains("reads no file"),
            "the refresh hint does not promise a read-free pass"
        );
    }

    /// M25.3: the path word and the year are two filters with two chips and two "×", and the
    /// field explains itself before a key is pressed: the text is a case-insensitive part of the
    /// path or of the ISO date, and the content search lives in the top bar.
    #[test]
    fn the_path_word_and_the_year_are_two_filters_with_two_crosses() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-path-year.db"));
        let dated = |id: i64, path: &str, at: &str| {
            let mut r = file_row(id, "image", path);
            r.taken_at = Some(at.into());
            r
        };
        app.items = vec![
            dated(1, "trip-a.jpg", "2024-05-01T08:00"),
            dated(2, "vacation-b.jpg", "2023-06-01T08:00"),
            dated(3, "vacation-c.jpg", "2024-07-01T08:00"),
        ];
        app.settings.lang = i18n::Lang::En;
        app.query = "vacation".into();
        app.set_year(Some(super::YearPick::Year("2024".into())));
        let visible: Vec<String> = app
            .filtered()
            .iter()
            .map(|&i| super::file_name(&app.items[i].path))
            .collect();
        assert_eq!(
            visible,
            ["vacation-c.jpg"],
            "the word and the year apply together: {visible:?}"
        );
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let word = |app: &mut App, want: &str| {
            window_word_rects_at(app, &ctx, size)
                .into_iter()
                .find(|(text, _)| text == want)
                .unwrap_or_else(|| panic!("“{want}” is not drawn"))
                .1
        };
        let r = word(&mut app, "path/date: vacation ×");
        click_at(&mut app, &ctx, r.center());
        assert!(app.query.is_empty(), "the path chip removes the word");
        assert_eq!(
            app.year_filter,
            Some(super::YearPick::Year("2024".into())),
            "the year survives the word"
        );
        let r = word(&mut app, "year: 2024 ×");
        click_at(&mut app, &ctx, r.center());
        assert!(app.year_filter.is_none(), "the year chip removes the year");
        // The tooltip is in the table and reads in both languages.
        let ru = i18n::t(i18n::Lang::Ru, super::PATH_DATE_HINT);
        assert_ne!(ru, super::PATH_DATE_HINT, "the hint is not in PAIRS");
        assert!(
            ru.chars().any(|c| c.is_alphabetic() && !c.is_ascii()),
            "the hint is not translated: {ru}"
        );
        assert_eq!(
            i18n::t(i18n::Lang::En, super::PATH_DATE_HINT),
            super::PATH_DATE_HINT
        );
    }

    /// M25.4: clearing the previews nulls the `thumb` column, and the index sees a file without a
    /// preview as one that must be read again — otherwise a cleared cache would never heal.
    #[test]
    fn a_cleared_preview_makes_the_file_processed_again() {
        let db_path = std::env::temp_dir().join("photocat-test-cleared-thumbs.db");
        let conn = crate::db::open(&db_path).expect("the test DB opens");
        conn.execute("DELETE FROM files", [])
            .expect("the test DB starts empty");
        let row = crate::db::FileRow {
            id: 0,
            path: "/tmp/a.jpg".into(),
            size: 10,
            mtime: 100,
            sha256: "abc".into(),
            kind: "image".into(),
            width: 1,
            height: 1,
            taken_at: None,
            taken_src: "file".into(),
            lat: None,
            lon: None,
            camera: None,
            dhash: None,
            sharpness: None,
            duration_s: None,
            thumb: Some("ab/x.jpg".into()),
            decision: None,
            trashed_at: None,
        };
        crate::db::insert(&conn, &row).expect("the row is inserted");
        let existing = || {
            let rows = crate::db::load_all(&conn).expect("the rows are read");
            let r = &rows[0];
            crate::index::Existing {
                size: r.size,
                mtime: r.mtime,
                sha_ok: !r.sha256.is_empty(),
                thumb: r.thumb.is_some(),
                duration: r.duration_s.is_some(),
                kind: r.kind.clone(),
            }
        };
        assert!(
            crate::index::can_skip(Some(&existing()), 10, 100, "image"),
            "an unchanged file with a preview is skipped"
        );
        crate::storage::forget_thumbs(&db_path).expect("the preview paths are cleared");
        assert!(
            !crate::index::can_skip(Some(&existing()), 10, 100, "image"),
            "a file without a preview is read again"
        );
    }

    /// M25.4: the two "missing" chips show how many files have no date and how many have no
    /// preview (over the whole index), narrow the grid together and with each other, are dead at
    /// zero, and the chips row removes each filter on its own.
    #[test]
    fn the_no_date_and_no_preview_chips_filter_the_grid() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-missing.db"));
        let dir = std::env::temp_dir().join("photocat-test-missing-thumbs");
        std::fs::create_dir_all(dir.join("ab")).expect("the test thumbs folder is made");
        std::fs::write(dir.join("ab/on.jpg"), b"x").expect("the test preview is written");
        app.thumbs_dir = dir;
        let row = |id: i64, name: &str, at: Option<&str>, thumb: Option<&str>| {
            let mut r = file_row(id, "image", name);
            r.taken_at = at.map(|s| s.to_string());
            r.thumb = thumb.map(|s| s.to_string());
            r
        };
        app.items = vec![
            row(1, "dated-on.jpg", Some("2024-05-01T08:00"), Some("ab/on.jpg")),
            row(2, "dated-gone.jpg", Some("2024-06-01T08:00"), Some("ab/gone.jpg")),
            row(3, "undated.jpg", None, None),
        ];
        app.refresh_missing_previews();
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let word = |app: &mut App, want: &str| {
            window_word_rects_at(app, &ctx, size)
                .into_iter()
                .find(|(text, _)| text == want)
                .unwrap_or_else(|| panic!("“{want}” is not drawn"))
                .1
        };
        // The count is over the whole index: one file has no date, two have no preview (one row
        // never got a preview, one names a file that is gone from the cache).
        let r = word(&mut app, "No preview · 2");
        click_at(&mut app, &ctx, r.center());
        assert!(app.only_no_preview, "the chip is a toggle");
        let names = |app: &App| -> Vec<String> {
            app.filtered()
                .iter()
                .map(|&i| super::file_name(&app.items[i].path))
                .collect()
        };
        assert_eq!(names(&app), ["dated-gone.jpg", "undated.jpg"]);
        // The two filters work together: only the file with neither a date nor a preview passes.
        let r = word(&mut app, "No date · 1");
        click_at(&mut app, &ctx, r.center());
        assert!(app.only_no_date && app.only_no_preview);
        assert_eq!(names(&app), ["undated.jpg"]);
        // Each "×" of the chips row removes exactly its own filter.
        let r = word(&mut app, "No preview ×");
        click_at(&mut app, &ctx, r.center());
        assert!(!app.only_no_preview && app.only_no_date);
        let r = word(&mut app, "No date ×");
        click_at(&mut app, &ctx, r.center());
        assert!(!app.only_no_date);
        assert_eq!(names(&app).len(), 3, "every file is back");
        // At zero the chip is dead: a filter that promises nothing does not invite a click.
        for r in &mut app.items {
            r.taken_at = Some("2024-01-01T00:00".into());
            r.thumb = Some("ab/on.jpg".into());
        }
        app.refresh_missing_previews();
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let r = word(&mut app, "No date · 0");
        click_at(&mut app, &ctx, r.center());
        assert!(!app.only_no_date, "a chip with zero files does nothing");
    }

    /// M25.2: the cloud keeps the five newest years and a "…" that filters exactly the older
    /// ones; a second click clears either pick and "All years" is the one way back. No number is
    /// drawn inside a chip.
    #[test]
    fn the_years_cloud_keeps_five_and_filters_the_older_ones() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-years-cloud.db"));
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        app.items = (0..21)
            .map(|i| {
                let mut r = file_row(i + 1, "image", "y.jpg");
                r.taken_at = Some(format!("{}-05-01T08:00", 2004 + i));
                r
            })
            .collect();
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let drawn = |app: &mut App| window_word_rects_at(app, &ctx, size);
        let texts: Vec<String> = drawn(&mut app).into_iter().map(|(t, _)| t).collect();
        for year in ["2024", "2023", "2022", "2021", "2020"] {
            assert!(texts.iter().any(|t| t == year), "no chip “{year}”: {texts:?}");
        }
        assert!(
            !texts.iter().any(|t| t == "2019" || t == "2004"),
            "the cloud never grows: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "…"),
            "no ellipsis for the older years: {texts:?}"
        );
        // No number is drawn inside a chip: the count lives in the hint.
        assert!(
            !texts.iter().any(|t| t == "2020 · 1 file"),
            "the count is not a chip: {texts:?}"
        );
        let at = |app: &mut App, want: &str| {
            drawn(app)
                .into_iter()
                .find(|(t, _)| t == want)
                .unwrap_or_else(|| panic!("“{want}” is not drawn"))
                .1
        };
        // The "…" narrows the grid to exactly the years older than the cloud's oldest one.
        let r = at(&mut app, "…");
        click_at(&mut app, &ctx, r.center());
        assert_eq!(
            app.year_filter,
            Some(super::YearPick::Older("2020".into())),
            "the ellipsis filters the older years"
        );
        let mut years: Vec<String> = app
            .filtered()
            .iter()
            .map(|&i| app.items[i].taken_at.clone().unwrap()[0..4].to_string())
            .collect();
        years.sort();
        years.dedup();
        assert_eq!(
            years,
            ["2004", "2005", "2006", "2007", "2008", "2009", "2010", "2011", "2012", "2013",
             "2014", "2015", "2016", "2017", "2018", "2019"],
            "the older years only"
        );
        // The chips row names the pick.
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        assert!(
            texts.iter().any(|t| t == "older than 2020 ×"),
            "the chips row has no year chip: {texts:?}"
        );
        // A second click on "…" clears it.
        let r = at(&mut app, "…");
        click_at(&mut app, &ctx, r.center());
        assert!(app.year_filter.is_none(), "a second click clears the ellipsis");
        // "All years" is drawn only while a pick is on and clears it.
        let texts = drawn(&mut app).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
        assert!(
            !texts.iter().any(|t| t == "All years"),
            "no way back while the filter is empty: {texts:?}"
        );
        let r = at(&mut app, "2021");
        click_at(&mut app, &ctx, r.center());
        assert_eq!(
            app.year_filter,
            Some(super::YearPick::Year("2021".into()))
        );
        let r = at(&mut app, "All years");
        click_at(&mut app, &ctx, r.center());
        assert!(app.year_filter.is_none(), "All years is the way back");
    }

    /// M22.3: the year rows are drawn with their counts, and a year with zero files is not drawn.
    #[test]
    fn the_years_block_draws_the_newest_five_with_counts() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-years-frame.db"));
        app.settings.models_dir =
            std::env::temp_dir().join("photocat-test-models-never-downloaded");
        let dated = |id: i64, name: &str, at: &str| {
            let mut r = file_row(id, "image", name);
            r.taken_at = Some(at.into());
            r
        };
        app.items = vec![
            dated(1, "a.jpg", "2024-05-01T08:00"),
            dated(2, "b.jpg", "2024-09-09T10:00"),
            dated(3, "c.jpg", "2023-01-01T09:00"),
            dated(4, "d.jpg", "2020-12-31T23:00"),
        ];
        app.settings.lang = i18n::Lang::Ru;
        let ctx = egui::Context::default();
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        assert!(texts.iter().any(|t| t == "ГОДЫ"), "no year block: {texts:?}");
        for year in ["2024", "2023", "2020"] {
            assert!(texts.iter().any(|t| t == year), "no row “{year}”: {texts:?}");
        }
        for empty in ["2022", "2021", "2019"] {
            assert!(!texts.iter().any(|t| t == empty), "an empty year is drawn: {texts:?}");
        }
        // "All years" appears only while a year is picked: a way back, not a permanent row.
        assert!(!texts.iter().any(|t| t == "Все годы"), "{texts:?}");
        app.set_year(Some(super::YearPick::Year("2024".into())));
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        assert!(texts.iter().any(|t| t == "Все годы"), "{texts:?}");
    }

    /// M25.6: the panel budget. At 1240×840 the filter block and the pinned threshold fit the
    /// window, and the tag cloud opens the scrolling part right under the slider it is cut by.
    #[test]
    fn the_left_panel_pins_the_threshold_above_the_tag_cloud() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-budget.db"));
        fake_model_dir(&mut app);
        app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "image", "b.jpg")];
        app.tags.insert(1, vec![("beach".into(), 0.9)]);
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.lang = i18n::Lang::Ru;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_layout(&mut app, &ctx, size);
        let drawn = window_layout(&mut app, &ctx, size);
        let at = |needle: &str| {
            drawn
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, pos)| *pos)
                .unwrap_or_else(|| panic!("“{needle}” is not drawn: {drawn:?}"))
        };
        // The summary is gone (M25.5) and "Model settings" left the panel (M25.6).
        for gone in ["Сводка", "Настройки модели", "Summary", "Model settings", "Files:"] {
            assert!(
                !drawn.iter().any(|(text, _)| text == gone),
                "“{gone}” is still drawn: {drawn:?}"
            );
        }
        // The pinned threshold is seen without a scroll at the minimum window.
        let threshold = at("Порог фильтра");
        assert!(
            threshold.y < 840.0 - 28.0,
            "the threshold slider is off screen: {threshold:?}"
        );
        // The cloud is the first block of the scroll, right under the pinned threshold.
        let cloud = at("ТЕГИ");
        assert!(
            cloud.y > threshold.y,
            "the cloud is not below the threshold: {cloud:?} vs {threshold:?}"
        );
        assert!(
            cloud.y < 840.0 - 28.0,
            "the cloud is off screen: {cloud:?}"
        );
    }

    /// M25.6: the threshold is pinned above the scroll — the tag cloud scrolls under it while the
    /// slider stays exactly where it was.
    #[test]
    fn the_threshold_stays_put_while_the_tag_cloud_scrolls() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-pinned-threshold.db"));
        fake_model_dir(&mut app);
        app.items = m17_rows();
        app.tags.insert(1, vec![("beach".into(), 0.9)]);
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let mut clock = 0.0;
        let before = scrolled_left_panel(&mut app, &ctx, &mut clock, 0.0);
        let after = scrolled_left_panel(&mut app, &ctx, &mut clock, 2.0);
        let y = |drawn: &[(String, egui::Pos2)], needle: &str| {
            drawn
                .iter()
                .rfind(|(text, pos)| text == needle && pos.x < super::LEFT_W)
                .map(|(_, pos)| pos.y)
                .unwrap_or_else(|| panic!("“{needle}” is not drawn: {drawn:?}"))
        };
        assert_eq!(
            y(&after, "Filter threshold"),
            y(&before, "Filter threshold"),
            "the threshold scrolled away with the cloud"
        );
        assert!(
            y(&after, "YEARS") < y(&before, "YEARS"),
            "the cloud did not scroll: the years stand at {} before and {} after",
            y(&before, "YEARS"),
            y(&after, "YEARS")
        );
    }

    /// M22.3: a tag chip only changes colour, never its place — so the panel does not jump when a
    /// tag is picked. The frame draws the chips twice and compares every word and its position.
    #[test]
    fn the_tag_chips_do_not_jump_when_a_tag_is_picked() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-chips.db"));
        app.items = m17_rows();
        app.tags.insert(
            1,
            vec![("beach".into(), 0.9), ("mountains".into(), 0.4)],
        );
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.lang = i18n::Lang::En;
        app.tag_filters.clear();
        let _ = chips_layout(&mut app, 236.0);
        let (plain_size, plain) = chips_layout(&mut app, 236.0);
        app.tag_filters = vec!["beach".into()];
        let _ = chips_layout(&mut app, 236.0);
        let (picked_size, picked) = chips_layout(&mut app, 236.0);
        assert_eq!(
            plain.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(),
            picked.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(),
            "the same chips in the same order"
        );
        assert_eq!(plain_size, picked_size, "the row keeps its size");
        for (a, b) in plain.iter().zip(&picked) {
            assert_eq!(a.1, b.1, "“{}” moved after the click", a.0);
        }
        // The picked chip is there with the count of photos after a middle dot.
        assert!(
            picked.iter().any(|(t, _)| t == "beach · 1"),
            "no chip with a count: {picked:?}"
        );
        assert!(
            !picked.iter().any(|(t, _)| t == "all tags"),
            "the permanent “all tags” chip is gone (M25.1): {picked:?}"
        );
    }

    /// M25.1: a click on a tag chip adds it to the filter, a second click removes it, a reset
    /// beside the "Tags" heading clears the set. The grid keeps only the photos that carry every
    /// picked tag.
    #[test]
    fn the_panel_tag_cloud_accumulates_the_filter() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tags-and.db"));
        app.items = vec![
            file_row(1, "image", "a.jpg"),
            file_row(2, "image", "b.jpg"),
            file_row(3, "image", "c.jpg"),
        ];
        app.tags.insert(1, vec![("beach".into(), 0.9)]);
        app.tags.insert(
            2,
            vec![("beach".into(), 0.8), ("document".into(), 0.7)],
        );
        app.tags.insert(3, vec![("document".into(), 0.6)]);
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.settings.lang = i18n::Lang::En;
        let click = |app: &mut App, word: &str| {
            let _ = chips_layout(app, 236.0);
            let (_, chips) = chips_layout(app, 236.0);
            let pos = chips
                .iter()
                .find(|(text, _)| text == word)
                .unwrap_or_else(|| panic!("the chip “{word}” is drawn"))
                .1;
            chips_click(app, 236.0, pos + egui::vec2(4.0, 5.0));
        };
        click(&mut app, "beach · 2");
        assert_eq!(app.tag_filters, vec!["beach".to_string()]);
        click(&mut app, "document · 2");
        assert_eq!(
            app.tag_filters,
            vec!["beach".to_string(), "document".to_string()],
            "the second tag joins the filter"
        );
        let names: Vec<String> = app
            .filtered()
            .iter()
            .map(|&i| super::file_name(&app.items[i].path))
            .collect();
        assert_eq!(names, ["b.jpg"], "a file must carry every picked tag: {names:?}");
        // A second click on one chip leaves the other tag in the filter.
        click(&mut app, "beach · 2");
        assert_eq!(app.tag_filters, vec!["document".to_string()]);
        // Two tags in the filter: the chips row says both, and each "×" removes exactly one.
        app.tag_filters = vec!["beach".to_string(), "document".to_string()];
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let word = |app: &mut App, want: &str| {
            window_word_rects_at(app, &ctx, size)
                .into_iter()
                .find(|(text, _)| text == want)
                .unwrap_or_else(|| panic!("“{want}” is on screen"))
                .1
        };
        let r = word(&mut app, "tag: beach ×");
        click_at(&mut app, &ctx, r.center());
        assert_eq!(
            app.tag_filters,
            vec!["document".to_string()],
            "the “×” of a chip removes exactly its own tag"
        );
        let r = word(&mut app, "tag: document ×");
        click_at(&mut app, &ctx, r.center());
        assert!(app.tag_filters.is_empty(), "the last chip clears the row");
        // "Reset" clears the whole set in one press.
        app.tag_filters = vec!["beach".to_string(), "document".to_string()];
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let r = word(&mut app, "Reset");
        click_at(&mut app, &ctx, r.center());
        assert!(app.tag_filters.is_empty(), "Reset clears every picked tag");
    }

    /// M25.1: the reset beside the "Tags" heading is drawn only while a tag is picked and clears
    /// the whole set — an empty filter spends no room on a reset.
    #[test]
    fn the_reset_beside_the_tags_heading_clears_the_filter() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tags-reset.db"));
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let plain = tags_heading_frame(&mut app, &ctx, Vec::new());
        app.tag_filters = vec!["beach".to_string(), "document".to_string()];
        let with_reset = tags_heading_frame(&mut app, &ctx, Vec::new());
        let target = |rects: &[egui::Rect]| {
            rects
                .iter()
                .find(|r| (r.width() - 20.0).abs() < 0.5 && (r.height() - 20.0).abs() < 0.5)
                .copied()
        };
        assert!(
            target(&plain).is_none(),
            "no reset target while the filter is empty: {plain:?}"
        );
        let at = target(&with_reset)
            .unwrap_or_else(|| panic!("the reset target is drawn while a tag is picked"))
            .center();
        let press = |pressed: bool| {
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        let _ = tags_heading_frame(&mut app, &ctx, press(true));
        let _ = tags_heading_frame(&mut app, &ctx, press(false));
        assert!(
            app.tag_filters.is_empty(),
            "the reset clears every picked tag: {:?}",
            app.tag_filters
        );
    }

    // ---- M22.4: the month heading pinned while scrolling ---------------------------------

    /// Two months of snapshots, each taller than one screen and shorter than three.
    fn sticky_rows() -> Vec<db::FileRow> {
        let mut rows = Vec::new();
        let mut id = 1;
        for month in ["05", "04"] {
            for n in 0..25 {
                let mut r = file_row(id, "image", &format!("m{month}-{n:02}.jpg"));
                r.taken_at = Some(format!("2024-{month}-{:02}T08:00", 1 + n % 28));
                r.size = 1024;
                rows.push(r);
                id += 1;
            }
        }
        rows
    }

    /// M22.4: the heading of the group under the top edge stays at the top of the grid area. After
    /// less than one group of scrolling the first month is still named there (its own heading has
    /// gone above the edge, the pinned one is drawn instead); after a whole group the next month
    /// has taken its place and the first one is gone.
    #[test]
    fn the_month_heading_stays_pinned_while_its_group_is_on_screen() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-sticky.db"));
        app.items = sticky_rows();
        app.settings.lang = i18n::Lang::En;
        app.settings.grid_layout = db::GridLayout::Months;
        let ctx = egui::Context::default();
        let mut clock = 0.0_f64;
        let at_top = |drawn: &[(String, egui::Pos2)], needle: &str| {
            drawn
                .iter()
                .filter(|(t, _)| t == needle)
                .map(|(_, pos)| *pos)
                .min_by(|a, b| a.y.total_cmp(&b.y))
        };
        // The heading of the first group as drawn in its own place: the top edge of the grid area.
        let start = scrolled_grid(&mut app, &ctx, &mut clock, 0.0);
        let may_top = at_top(&start, "May 2024").expect("no May heading in the first frame");
        let top_caption = |drawn: &[(String, egui::Pos2)]| {
            drawn
                .iter()
                .filter(|(t, _)| t.ends_with(".jpg"))
                .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
                .cloned()
        };
        let first_caption = top_caption(&start).expect("no caption is drawn in the first frame");
        // Less than one group: the May heading is drawn pinned at the top edge although the tiles
        // have moved — and it is the only “May 2024” on the screen, so the pinned row is the one.
        let scrolled = scrolled_grid(&mut app, &ctx, &mut clock, 1.0);
        let moved_caption = top_caption(&scrolled).expect("no caption is drawn after a scroll");
        assert!(
            moved_caption.0 != first_caption.0 || moved_caption.1.y < first_caption.1.y - 1.0,
            "the grid did not scroll: {first_caption:?} vs {moved_caption:?}"
        );
        let may: Vec<egui::Pos2> = scrolled
            .iter()
            .filter(|(t, _)| t == "May 2024")
            .map(|(_, pos)| *pos)
            .collect();
        assert_eq!(may.len(), 1, "expected exactly one pinned heading: {scrolled:?}");
        assert!(
            (may[0].y - may_top.y).abs() <= 1.5,
            "the pinned heading is not at the top edge: {:?} vs {may_top:?}",
            may[0]
        );
        // A whole group further: April's heading has pushed May's out and is pinned itself.
        let further = scrolled_grid(&mut app, &ctx, &mut clock, 4.0);
        let april = at_top(&further, "April 2024").expect("no April heading after a scroll");
        assert!(
            (april.y - may_top.y).abs() <= 1.5,
            "April is not pinned at the top edge: {april:?} vs {may_top:?}"
        );
        assert!(
            !further.iter().any(|(t, _)| t == "May 2024"),
            "the May heading did not give way to the next group: {further:?}"
        );
    }

    /// M22.4: the next group's heading pushes the pinned one out instead of taking its place at
    /// once: the pinned row slides up by exactly the overlap and disappears under the top edge.
    #[test]
    fn the_next_month_heading_pushes_the_pinned_one_out() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let may_y = |next_top: f32| -> f32 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 600.0),
                )),
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| {
                let viewport = egui::Rect::from_min_size(
                    egui::pos2(100.0, 200.0),
                    egui::vec2(600.0, 300.0),
                );
                let heads = [
                    super::MonthHead {
                        top: -40.0,
                        height: 21.0,
                        key: "2024-05".into(),
                        files: 2,
                        bytes: 1024,
                    },
                    super::MonthHead {
                        top: next_top,
                        height: 21.0,
                        key: "2024-04".into(),
                        files: 2,
                        bytes: 1024,
                    },
                ];
                super::draw_sticky_month(ui, viewport, &heads, i18n::Lang::En);
            });
            let mut texts = Vec::new();
            for c in &out.shapes {
                collect_text_pos(&c.shape, &mut texts);
            }
            out.drop_without_applying_deltas();
            texts
                .iter()
                .find(|(t, _)| t == "May 2024")
                .map(|(_, pos)| pos.y)
                .unwrap_or_else(|| panic!("no pinned heading: {texts:?}"))
        };
        // The next heading is far below: the pinned one sits on the top edge (200 px).
        let pinned = may_y(400.0);
        assert!((pinned - 200.0).abs() < 8.0, "not on the top edge: {pinned}");
        // The next heading overlaps the last 6 px of the pinned row: it is pushed up by 6 px.
        let pushed = may_y(215.0);
        assert!(
            (pushed - (pinned - 6.0)).abs() < 0.6,
            "the heading did not slide out by the overlap: {pinned} → {pushed}"
        );
    }

    /// The caption band is 22 px: a long name must be cut with an ellipsis, not wrapped — a wrapped
    /// first line went over the preview (found while checking M22.3 on the owner's archive).
    #[test]
    fn a_long_caption_name_is_cut_to_one_line() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 200.0),
            )),
            ..Default::default()
        };
        let mut galleys = Vec::new();
        let out = ctx.run_ui(raw, |ui| {
            for (name, width) in [
                ("creeper_logotip_2026-10-16_18-38-13.png", 80.0),
                ("a.jpg", 80.0),
                ("очень_длинное_имя_снимка_на_русском.jpg", 40.0),
            ] {
                galleys.push(super::caption_name(
                    ui,
                    name,
                    egui::FontId::monospace(10.0),
                    egui::Color32::WHITE,
                    width,
                ));
            }
        });
        out.drop_without_applying_deltas();
        for g in &galleys {
            assert_eq!(g.rows.len(), 1, "a caption name must stay on one line: {g:?}");
        }
        // egui keeps `text()` as it was given and cuts the row visually; the cut is the width.
        assert!(
            galleys[0].size().x <= 80.5,
            "a long name must not run past its place: {}",
            galleys[0].size().x
        );
        assert!(
            galleys[2].size().x <= 40.5,
            "a narrow tile keeps the name inside: {}",
            galleys[2].size().x
        );
        assert_eq!(galleys[1].text(), "a.jpg", "a short name is untouched");
        assert_eq!(galleys[1].rows.len(), 1);
    }

    #[test]
    fn the_card_writes_how_many_are_selected() {
        let mut app = m17_app();
        app.picked = BTreeSet::from([1, 2]);
        app.selected = Some(2);
        app.settings.lang = i18n::Lang::Ru;
        let texts = card_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t.starts_with("в выделении 2")),
            "the inspector shows the selection size: {texts:?}"
        );
    }
    #[test]
    fn the_album_grid_shows_only_its_files_and_the_album_order() {
        let mut app = m17_app();
        app.view = View::Albums;
        app.album_selected = Some(7);
        // Album order is data: id 3, then 1, then 4. File 2 is not in the album.
        app.album_files = vec![3, 1, 4];
        app.album_set = [3, 1, 4].into_iter().collect();
        app.settings.grid_sort = db::GridSort::Album;
        let visible = app.filtered();
        assert_eq!(visible.len(), 3);
        assert!(!visible.contains(&1), "file 2 is not in the album");
        assert_eq!(app.ordered(&visible), vec![2, 0, 3], "the order comes from the album");
        // Outside an album "Album order" reads as the date ↓ instead of staying silent.
        app.view = View::Grid;
        app.album_selected = None;
        assert_eq!(app.ordered(&visible), vec![0, 2, 3], "outside an album — date ↓");
        // "All files" inside an album is a temporary look: the contents are not narrowed.
        app.view = View::Albums;
        app.album_selected = Some(7);
        app.album_browse_all = true;
        assert_eq!(app.filtered().len(), app.items.len());
    }

    #[test]
    fn the_album_chip_shows_the_name_and_clears() {
        let mut app = m17_app();
        app.view = View::Albums;
        app.album_selected = Some(7);
        app.albums = vec![db::AlbumNode {
            id: 7,
            parent_id: 0,
            position: 0,
            name: "Дача 2024".into(),
            note: String::new(),
            updated_at: "1714557600".into(),
            depth: 0,
            files: 3,
            trashed: 0,
            subalbums: 0,
            bytes: 30,
            covers: Vec::new(),
        }];
        let chips = app.chips_snapshot();
        assert_eq!(chips.album.as_deref(), Some("Дача 2024"));
        assert!(chips.pickable, "the selection works inside an open album");
        // In "All files" there is no album chip: the grid there is not narrowed by the album.
        app.view = View::Grid;
        assert!(app.chips_snapshot().album.is_none());
        app.view = View::Albums;
        // Closing the album returns the date ↓ and dims the grid.
        app.album_close();
        assert_eq!(app.album_selected, None);
        assert_eq!(app.settings.grid_sort, db::GridSort::DateDesc);
        assert!(app.chips_snapshot().album.is_none());
    }

    #[test]
    fn the_window_draws_the_album_tree_and_the_add_buttons() {
        let path = std::env::temp_dir().join(format!(
            "photocat-album-frame-{}.db",
            std::process::id()
        ));
        let album;
        {
            let conn = db::open(&path).unwrap();
            db::insert(&conn, &file_row(0, "image", "album.jpg")).unwrap();
            let file = conn
                .query_row("SELECT id FROM files WHERE path=?1", ["/tmp/album.jpg"], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap();
            album = db::create_album(&conn, 0, "Дача 2024", "").unwrap();
            db::add_to_album(&conn, album, &[file]).unwrap();
        }
        let mut app = App::new(path.clone());
        app.settings.lang = i18n::Lang::Ru;
        app.view = View::Albums;
        app.album_open(album);
        let ctx = egui::Context::default();
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t.contains("Дача 2024")),
            "the tree and the picked album are visible: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("Добавить выбранные")),
            "the add button is in place: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("Выгрузить на диск")),
            "the export (M20) is marked: {texts:?}"
        );
        // Nothing is created on disk: an album is DB rows only.
        assert!(!std::path::Path::new("/tmp/album.jpg").exists());
    }

    #[test]
    fn the_export_dialog_builds_a_plan_and_writes_nothing_into_the_archive() {
        let path = std::env::temp_dir().join(format!(
            "photocat-export-frame-{}.db",
            std::process::id()
        ));
        let out = std::env::temp_dir().join(format!(
            "photocat-export-out-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&out).unwrap();
        let album;
        {
            let conn = db::open(&path).unwrap();
            db::insert(&conn, &file_row(0, "image", "export.jpg")).unwrap();
            let file = conn
                .query_row("SELECT id FROM files WHERE path=?1", ["/tmp/export.jpg"], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap();
            album = db::create_album(&conn, 0, "На печать", "").unwrap();
            db::add_to_album(&conn, album, &[file]).unwrap();
        }
        let mut app = App::new(path);
        app.export_dialog_open(album);
        app.export_out = out.to_string_lossy().to_string();
        app.export_name = "{n}_{orig}".into();
        let plan = app.export_build().expect("the plan is built from the DB row");
        assert_eq!(plan.files(), 1);
        assert!(
            plan.items[0].rel.ends_with("01_export.jpg"),
            "{:?}",
            plan.items[0].rel
        );
        assert!(!out.join("На_печать").exists(), "the plan creates nothing");

        // A folder inside the archive is a refusal with a clear text, not an export into the originals.
        let archive = out.join("archive");
        std::fs::create_dir_all(archive.join("sub")).unwrap();
        app.settings.roots = vec![archive.to_string_lossy().to_string()];
        app.export_out = archive.join("sub").to_string_lossy().to_string();
        let err = app.export_build().unwrap_err().to_string();
        assert!(err.contains("inside the archive folder"), "{err}");
    }

    /// The "Integrity" screen exists without a terminal: the fields, three actions, the hint.
    #[test]
    fn the_integrity_screen_shows_the_fields_and_the_buttons() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
        app.settings.lang = i18n::Lang::Ru;
        app.view = View::Integrity;
        let texts = window_frame(&mut app, &egui::Context::default());
        for want in [
            "Целостность",
            "Каталог A (архив):",
            "Каталог B (копия):",
            "Файл слепка:",
            "Показать все пути",
            "Сверить копии",
            "Записать слепок",
            "Проверить по слепку",
        ] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}”: {texts:?}"
            );
        }
    }

    /// Comparing one and the same folder with itself is not a check but a waste of time: the
    /// refusal comes before the background thread starts.
    #[test]
    fn the_check_refuses_one_path_twice() {
        let dir = std::env::temp_dir().join(format!(
            "photocat-integrity-same-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
        app.settings.lang = i18n::Lang::Ru;
        app.integrity_a = dir.to_string_lossy().to_string();
        app.integrity_b = dir.to_string_lossy().to_string();
        let err = app
            .integrity_plan(IntegrityJob::Verify)
            .err()
            .expect("identical paths are an error");
        assert!(err.contains("один и тот же путь"), "{err}");
        app.integrity_start(IntegrityJob::Verify);
        assert!(app.integrity_rx.is_none(), "the pass does not start");
    }

    /// An existing manifest is not overwritten by the first press: a confirmation comes first, and
    /// only it unlocks the start. The file stays intact until the confirmation.
    #[test]
    fn the_manifest_requires_a_confirmation_to_overwrite() {
        let dir = std::env::temp_dir().join(format!(
            "photocat-integrity-manifest-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let manifest = dir.join("list.sha256");
        std::fs::write(&manifest, b"old").unwrap();
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
        app.settings.lang = i18n::Lang::Ru;
        app.integrity_a = dir.to_string_lossy().to_string();
        app.integrity_manifest = manifest.to_string_lossy().to_string();
        app.integrity_start(IntegrityJob::Manifest);
        assert!(app.integrity_rx.is_none(), "nothing is written without a confirmation");
        assert!(app.integrity_overwrite, "a confirmation is expected");
        assert!(app.integrity_error.contains("уже есть"), "{}", app.integrity_error);
        assert_eq!(std::fs::read(&manifest).unwrap(), b"old", "the old manifest is intact");
        // The paths are parsed on the confirmation too: the plan is ready, the thread is not started yet.
        assert!(matches!(
            app.integrity_plan(IntegrityJob::Manifest),
            Ok(IntegrityPlan::Manifest(_, _))
        ));
    }

    /// The background pass is not a stub: the thread computes sha256 and returns the report
    /// through `mpsc`, which the window frame then takes.
    #[test]
    fn the_check_runs_in_the_background_and_returns_a_report() {
        let base = std::env::temp_dir().join(format!(
            "photocat-integrity-bg-{}",
            std::process::id()
        ));
        let a = base.join("a");
        let b = base.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("x.jpg"), b"same").unwrap();
        std::fs::write(b.join("x.jpg"), b"same").unwrap();
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
        app.integrity_a = a.to_string_lossy().to_string();
        app.integrity_b = b.to_string_lossy().to_string();
        app.integrity_start(IntegrityJob::Verify);
        let rx = app.integrity_rx.take().expect("the pass is started");
        let (job, res) = rx
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect("the pass returned a result");
        assert_eq!(job, IntegrityJob::Verify);
        match res.expect("no error") {
            IntegrityOutcome::Verify { report, .. } => {
                assert!(report.identical(), "the copies are identical");
                assert_eq!(report.same, 1);
            }
            _ => panic!("not the expected report kind"),
        }
    }

    /// The finished report is visible in words: the verdict, the counters and the copy button take
    /// the text from `verify` instead of building their own.
    #[test]
    fn the_check_result_shows_on_the_screen() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
        app.settings.lang = i18n::Lang::Ru;
        app.view = View::Integrity;
        app.integrity_result = Some(IntegrityOutcome::Verify {
            a: std::path::PathBuf::from("/tmp/a"),
            b: std::path::PathBuf::from("/tmp/b"),
            report: crate::verify::Report {
                files_a: 2,
                files_b: 2,
                only_a: Vec::new(),
                only_b: Vec::new(),
                size_diff: Vec::new(),
                content_diff: Vec::new(),
                read_errors: Vec::new(),
                same: 2,
                hashed: 2,
                hashed_bytes: 20,
                unchecked: 0,
                scan_errors: 0,
                skipped_a: 0,
                skipped_b: 0,
                cancelled: false,
                seconds: 1.0,
                lang: i18n::Lang::Ru,
            },
        });
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(texts.iter().any(|t| t == "копии совпадают"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Скопировать отчёт"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("вердикт: копии совпадают")),
            "the report prints the same wording: {texts:?}"
        );
    }

    /// M10: the term is over — there is a banner with words and two buttons, but the pass itself
    /// is not started. "Remind me later" hides the banner until the next launch.
    #[test]
    fn the_banner_reminds_about_the_check_and_does_not_start_it() {
        // The name is unique rather than "over the previous DB": the tests do not delete files.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-reminder-banner-{}-{stamp}.db",
            std::process::id()
        ));
        {
            let c = db::open(&path).unwrap();
            let s = db::Settings {
                verify_root: "/tmp/архив".into(),
                verify_manifest: "/tmp/архив.sha256".into(),
                verify_interval_days: 30,
                verify_last_at: (chrono::Utc::now() - chrono::Duration::days(31)).to_rfc3339(),
                verify_last_ok: true,
                ..Default::default()
            };
            db::save_settings(&c, &s).unwrap();
        }
        let mut app = App::new(path);
        assert!(
            matches!(app.verify_due, db::VerifyDue::Due { days_over: 1 }),
            "must be a day overdue: {:?}",
            app.verify_due
        );
        assert!(!app.settings.verify_manifest.is_empty(), "the manifest is lost");
        assert!(app.settings.verify_interval_days == 30);
        // The panel remembers its height from the previous frame: a banner added to it is visible
        // on the second frame (as the window on a 60 fps screen).
        let ctx = egui::Context::default();
        // The banner text is checked in Russian: the language is a settings field, the test sets it itself.
        app.settings.lang = i18n::Lang::Ru;
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "Пора проверить архив"),
            "no banner: {texts:?}"
        );
        assert!(texts.iter().any(|t| t == "Проверить"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Напомнить позже"), "{texts:?}");
        assert!(app.integrity_rx.is_none(), "the banner does not start the pass itself");
        assert!(app.integrity_progress.is_none());
        // "Remind me later" is a session decision: the term stays the same, the banner is hidden.
        app.verify_banner_hidden = true;
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        assert!(
            !texts.iter().any(|t| t == "Пора проверить архив"),
            "the banner is hidden until a restart: {texts:?}"
        );
    }

    /// M21, ADR 0040: the language is a settings field, not a global variable, so the test sets it
    /// itself. The shell of the window (navigation, top bar, filter) is translated completely.
    #[test]
    fn english_translates_the_window_shell() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-i18n.db"));
        app.settings.lang = i18n::Lang::En;
        let texts = window_frame(&mut app, &egui::Context::default());
        for needle in [
            "All files", "Albums", "Settings", "LIBRARY", "FILTER", "All", "Photos", "Videos",
        ] {
            assert!(
                texts.iter().any(|t| t == needle),
                "missing “{needle}”: {texts:?}"
            );
        }
        // The content of the screens (the view heading, the chips, the card) is translated by the
        // next M21 steps: here the shell is checked — the navigation, the top bar, the filter.
        // The state pill left the top strip in M25.8: the status bar carries the state now.
        assert!(
            !texts.iter().any(|t| t == "Synced" || t == "Syncing"),
            "the state pill is still in the top strip: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|t| t == "0 files in the index, 0 B"),
            "the status bar lost the last message: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Search"),
            "no English search button: {texts:?}"
        );
        app.settings.lang = i18n::Lang::Ru;
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(texts.iter().any(|t| t == "Все файлы"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Настройки"), "{texts:?}");
    }

    /// M25.8: the state moved from the top strip into the status bar — the bar names the running
    /// pass within one frame, "N passes" for several, and keeps the last message when nothing runs.
    #[test]
    fn the_status_bar_names_the_running_pass() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-state-word.db"));
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        assert!(
            !texts.iter().any(|t| t == "Synced" || t == "Syncing"),
            "the top strip still carries a state pill: {texts:?}"
        );
        // One pass: its name, not a generic "syncing".
        let (_tx, rx) = std::sync::mpsc::channel();
        app.rx = Some(rx);
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "Indexing"),
            "the status bar does not name the pass: {texts:?}"
        );
        // Two passes: the number instead of a list that would not fit.
        let (_tx2, rx2) = std::sync::mpsc::channel();
        app.ocr_rx = Some(rx2);
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "2 passes"),
            "the status bar does not count the passes: {texts:?}"
        );
        // Nothing runs: the last message comes back.
        app.rx = None;
        app.ocr_rx = None;
        app.status = "ready for a check".into();
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "ready for a check"),
            "the last status message is lost: {texts:?}"
        );
    }

    /// M26.2: a program that does not start limits only its own work, and the status bar says so
    /// with a warning mark before the owner hunts for the reason. A click opens the dialog of the
    /// running system: one row per program, what is lost without it and the command to copy. No
    /// mark when every program is found, and the mark and the dialog go in the same frame the
    /// programs are repaired.
    #[test]
    fn a_missing_program_leaves_a_warning_mark_and_its_dialog() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-limited.db"));
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        // The mark is the only 16×16 target in the bottom strip (the separator there is 1 px wide):
        // it is found by its size and its place, as a person finds it by the eye.
        let mark = |app: &mut App| {
            window_fills(app, &ctx)
                .into_iter()
                .map(|(r, _)| r)
                .find(|r| {
                    (r.height() - 16.0).abs() < 0.5
                        && (r.width() - 16.0).abs() < 0.5
                        && r.bottom() > 840.0 - 28.0
                })
        };
        // What is installed on the machine must not decide the frame: the mark is drawn from
        // `tools_missing`, so the test sets that list itself. The probe behind it — a path that
        // does not start, a program missing from `PATH` — is checked in `tools::tests` and in
        // `the_find_programs_button_reports_every_program`.
        app.tools_missing.clear();
        assert!(mark(&mut app).is_none(), "the mark is drawn with no missing program");
        // A path that does not start is the missing one; the other two may be absent on this
        // machine, so only the tesseract row is asserted.
        app.settings.tools.tesseract = "/nonexistent/photocat-tesseract".into();
        app.tools_input = app.settings.tools.clone();
        app.refresh_tool_states();
        assert!(
            app.tools_missing.contains(&tools::Tool::Tesseract),
            "a path that does not start is not reported: {:?}",
            app.tools_missing
        );
        let r = mark(&mut app).expect("the warning mark of a limited feature is not drawn");
        // The dialog stays closed until the mark is pressed.
        let texts = window_frame(&mut app, &ctx);
        assert!(
            !texts.iter().any(|t| t == "Some features are limited"),
            "the dialog opens by itself: {texts:?}"
        );
        click_at(&mut app, &ctx, r.center());
        assert!(app.limited_open, "the mark does not open its dialog");
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "Some features are limited"),
            "the dialog has no title: {texts:?}"
        );
        assert!(texts.iter().any(|t| t == "tesseract"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.contains("OCR is off")),
            "the dialog does not say what is lost: {texts:?}"
        );
        // The command of the running system, and the honest promise that nothing is installed.
        let commands = tools::installer().commands();
        assert!(!commands.is_empty(), "no command for this system");
        for command in commands {
            assert!(
                texts.iter().any(|t| t == command),
                "the dialog hides “{command}”: {texts:?}"
            );
        }
        assert!(
            texts
                .iter()
                .any(|t| t.contains("installs and downloads nothing")),
            "the dialog does not say that the app installs nothing: {texts:?}"
        );
        assert!(texts.iter().any(|t| t == "Copy the commands"), "{texts:?}");
        // The dialog fits the window: a modal that runs past the frame hides its own buttons (M22.12).
        let mut sized = dialog_app("limited-size");
        let draw = open_dialog(&mut sized, Dialog::Limited);
        // A context of its own: the dialog parts measure the clock from zero, and the window's
        // clock has already run here.
        let dctx = egui::Context::default();
        let parts = dialog_parts(&mut sized, &dctx, draw);
        let card = parts
            .rects
            .iter()
            .filter(|(_, fill, stroke, radius)| {
                *fill == super::DARK.card
                    && stroke.color == super::DARK.border
                    && *radius == egui::CornerRadius::same(super::RADIUS_CARD as u8)
            })
            .max_by(|a, b| a.0.width().total_cmp(&b.0.width()))
            .map(|(r, ..)| *r)
            .expect("the dialog is not a card");
        assert!(
            card.width() <= 1240.0 - 32.0 && card.height() <= 840.0 - 32.0,
            "the dialog does not fit the window: {card:?}"
        );
        // The same dialog in the second language: the rows and the command stay the command.
        app.settings.lang = i18n::Lang::Ru;
        app.refresh_tool_states();
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "Часть возможностей ограничена"),
            "the dialog is not translated: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "Скопировать команды"),
            "the copy button is not translated: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t.contains("OCR выключен")),
            "what is lost is not translated: {texts:?}"
        );
        // The program is back: the mark and the dialog go in the same frame, without a restart.
        app.settings.lang = i18n::Lang::En;
        app.settings.tools.tesseract.clear();
        app.tools_input = app.settings.tools.clone();
        // The repair in one frame: the list is empty again. The probe that fills it is checked in
        // `tools::tests`; here only the frame's reaction to the list is at stake.
        app.tools_missing.clear();
        assert!(mark(&mut app).is_none(), "the mark survives the repair");
        assert!(!app.limited_open, "the dialog survives the repair");
    }

    /// M26.3: one press of "Find the programs" instead of typing paths. The button is in both panes
    /// of the settings, the report names every program — with its version, or that the file does
    /// not start, or that nothing was found — and a missing one brings the command of the running
    /// system and the promise of a second press. Nothing is installed and nothing is downloaded.
    #[test]
    fn the_find_programs_button_reports_every_program() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-find-programs.db"));
        app.settings.lang = i18n::Lang::En;
        app.refresh_tool_states();
        let ctx = egui::Context::default();
        for (name, tab) in [
            ("External programs", SettingsTab::Tools),
            ("Text on photos", SettingsTab::Text),
        ] {
            let texts = settings_frame(&mut app, &ctx, tab);
            assert!(
                texts.iter().any(|text| text == "Find the programs"),
                "the button is missing in {name}: {texts:?}"
            );
        }
        // A press that found two programs and lost one: the report is one line per program.
        let mut paths = app.tools_input.clone();
        paths.ffmpeg = "/usr/bin/ffmpeg".into();
        paths.ffprobe = "/usr/bin/ffprobe".into();
        app.apply_tool_search(tools::Search {
            tools: paths,
            rows: vec![
                tools::Found::Works {
                    tool: tools::Tool::Ffmpeg,
                    version: "ffmpeg version 6.1.2 Copyright (c) 2000-2023".into(),
                    path: std::path::PathBuf::from("/usr/bin/ffmpeg"),
                },
                tools::Found::Missing {
                    tool: tools::Tool::Ffprobe,
                },
                tools::Found::Broken {
                    tool: tools::Tool::Tesseract,
                    path: std::path::PathBuf::from("/opt/ocr/bin/tesseract"),
                    error: "tesseract: exit code 1".into(),
                },
            ],
        });
        assert_eq!(app.tools_input.ffmpeg, "/usr/bin/ffmpeg");
        assert_eq!(app.tools_input.ffprobe, "/usr/bin/ffprobe");
        let texts = settings_frame(&mut app, &ctx, SettingsTab::Tools);
        for want in [
            "found ffmpeg 6.1.2 at /usr/bin/ffmpeg",
            "not found: ffprobe",
            "found tesseract at /opt/ocr/bin/tesseract, but it does not start: tesseract: exit code 1",
            "press “Find the programs” again after installing",
        ] {
            assert!(
                texts.iter().any(|text| text == want),
                "missing “{want}”: {texts:?}"
            );
        }
        // The package for the running system, the same lines the warning dialog of M26.2 shows.
        let installer = tools::installer();
        let heading = format!("How to install on {}:", installer.system());
        assert!(
            texts.iter().any(|text| text == &heading),
            "missing “{heading}”: {texts:?}"
        );
        for command in installer.commands() {
            assert!(
                texts.iter().any(|text| text == command),
                "the report hides “{command}”: {texts:?}"
            );
        }
        // The same report in the second language: the rows and the system's own command.
        app.settings.lang = i18n::Lang::Ru;
        let texts = settings_frame(&mut app, &ctx, SettingsTab::Tools);
        assert!(
            texts.iter().any(|text| text == "не найдено: ffprobe"),
            "the report is not translated: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .any(|text| text == "после установки нажмите «Найти программы» ещё раз"),
            "the second press is not promised in Russian: {texts:?}"
        );
    }

    /// M25.8: the state pill left the top strip and the search field took its former width — the
    /// field is the mock-up's 576 px plus the ~70 px the pill used.
    #[test]
    fn the_search_field_took_the_room_of_the_state_pill() {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-search-width.db"));
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        let _ = window_frame(&mut app, &ctx);
        let fills = window_fills(&mut app, &ctx);
        // The frame of the well is the field's cap plus its 6 px of air on each side; it is 28 px
        // high inside the 32 px strip (M26.4).
        let field = fills.iter().find(|(r, _)| {
            r.top() < super::TOP_H
                && (r.height() - super::SEARCH_H).abs() < 0.01
                && (r.width() - super::SEARCH_MAX_W).abs() <= 16.0
        });
        assert!(
            field.is_some(),
            "the search field is not about {} px wide: {fills:?}",
            super::SEARCH_MAX_W
        );
        let texts = window_frame(&mut app, &ctx);
        assert!(
            !texts.iter().any(|t| t == "Synced" || t == "Syncing"),
            "the state pill is still in the top strip: {texts:?}"
        );
    }

    /// The tiles go in rows by the frame proportion: the preview fills the tile completely, the
    /// width follows the frame, the row height follows the "Tiles" slider.
    #[test]
    fn grid_rows_are_built_by_proportions() {
        use super::{frame_aspect, row_fit};
        // 10 frames of 4:3 in 700 px at a target height of 150: 4 in a row, height ~130.
        let a = [4.0 / 3.0; 10];
        let (n, h) = row_fit(&a, 700.0, 150.0, 2.0);
        assert_eq!(n, 4, "a row must hold four 4:3 frames");
        assert!((h - 130.0).abs() < 1.0, "the row height is {h}");
        // A lone panorama is not stretched above the target height (600 px of width).
        let (n, h) = row_fit(&[4.0], 700.0, 150.0, 2.0);
        assert_eq!(n, 1);
        assert_eq!(h, 150.0);
        // A panorama and an ordinary frame share a row: the row width is exactly 700 px.
        let (n, h) = row_fit(&[4.0, 4.0 / 3.0], 700.0, 150.0, 2.0);
        assert_eq!(n, 2);
        assert!((h * (4.0 + 4.0 / 3.0) + 2.0 - 700.0).abs() < 1.0, "h={h}");
        // A narrow window: one 4:3 frame in the row, the height no more than the target.
        let (n, h) = row_fit(&[4.0 / 3.0, 4.0 / 3.0], 200.0, 150.0, 2.0);
        assert_eq!(n, 1);
        assert!(h <= 150.0, "the height is {h}");
        // The proportion comes from the file size; a broken file gives 4:3.
        let mut f = file_row(1, "image", "a.jpg");
        assert!((frame_aspect(&f) - 4.0 / 3.0).abs() < 1e-6);
        f.width = 0;
        f.height = 0;
        assert!((frame_aspect(&f) - 4.0 / 3.0).abs() < 1e-6);
        f.width = 240;
        f.height = 320;
        assert!(frame_aspect(&f) < 1.0, "a portrait must be narrower than it is tall");
    }

    /// M22, ADR 0044: the two palettes of the mock-up and the choice in the settings. The theme is
    /// settings data, not a global variable, so the test sets it itself.
    #[test]
    fn the_theme_switches_the_palette_and_persists() {
        let ctx = egui::Context::default();
        super::apply_theme(&ctx, db::ThemeMode::Light);
        assert_eq!(ctx.theme(), egui::Theme::Light);
        let light = ctx.style_of(egui::Theme::Light);
        assert!(!light.visuals.dark_mode, "the light palette was not applied");
        assert_eq!(light.visuals.panel_fill, super::LIGHT.panel);
        // M22.11: the light accent is the design system's `amber-focus`, not the drawn screen's
        // `#d97706`, which reads below AA under the words it colours.
        assert_eq!(super::LIGHT.accent, egui::Color32::from_rgb(0xb4, 0x53, 0x09));
        super::apply_theme(&ctx, db::ThemeMode::Dark);
        assert_eq!(ctx.theme(), egui::Theme::Dark);
        let dark = ctx.style_of(egui::Theme::Dark);
        assert!(dark.visuals.dark_mode, "the dark palette was not applied");
        assert_eq!(dark.visuals.panel_fill, super::DARK.panel);
        // The radii of the mock-up: 4 for buttons and chips, 6 for menus, 8 for cards and dialogs.
        assert_eq!(
            dark.visuals.widgets.inactive.corner_radius,
            egui::CornerRadius::same(super::RADIUS_CTRL as u8)
        );
        assert_eq!(
            dark.visuals.menu_corner_radius,
            egui::CornerRadius::same(super::RADIUS_ITEM as u8)
        );
        assert_eq!(
            dark.visuals.window_corner_radius,
            egui::CornerRadius::same(super::RADIUS_CARD as u8)
        );
        // The theme is stored in `settings` (key/value, the schema does not change).
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "photocat-theme-{}-{stamp}.db",
            std::process::id()
        ));
        {
            let c = db::open(&path).unwrap();
            let s = db::Settings {
                theme: db::ThemeMode::Light,
                ..Default::default()
            };
            db::save_settings(&c, &s).unwrap();
        }
        let c = db::open(&path).unwrap();
        assert_eq!(db::load_settings(&c).theme, db::ThemeMode::Light);
        // A fresh install opens the dark screen of the mock-up: the choice is a change, not a state.
        assert_eq!(db::Settings::default().theme, db::ThemeMode::Dark);
    }

    /// M22.11: contrast is a number, not a taste. AA body text is 4.5:1, a dim hint 3.0:1; the
    /// accent words — a picked chip, the active row, a confident tag — are body text. The pairs
    /// below are the ones the screens actually paint: the field tone carries only body and dim
    /// words (an idle chip, a disabled row), never an accent one.
    #[test]
    fn both_themes_pass_the_contrast_ratio() {
        for (name, p) in [("dark", super::DARK), ("light", super::LIGHT)] {
            for (ground_name, ground) in [
                ("canvas", p.canvas),
                ("panel", p.panel),
                ("card", p.card),
                ("field", p.field),
            ] {
                for (what, tone, need) in [
                    ("text", p.text, 4.5),
                    ("text_med", p.text_med, 4.5),
                    ("text_dim", p.text_dim, 3.0),
                ] {
                    let ratio = contrast(tone, ground);
                    assert!(
                        ratio >= need,
                        "{name}: {what} on {ground_name} is {ratio:.2}:1, below {need}"
                    );
                }
            }
            // The accent words: a picked chip and the active row on the selection fill, a
            // confident tag and a mode value on the card, a banner word on the panel.
            for (ground_name, ground) in [
                ("canvas", p.canvas),
                ("panel", p.panel),
                ("card", p.card),
                ("selection", over(p.accent_soft, p.card)),
            ] {
                let ratio = contrast(p.accent, ground);
                assert!(
                    ratio >= 4.5,
                    "{name}: accent on {ground_name} is {ratio:.2}:1, below 4.5"
                );
            }
            // The one red word, on the grounds it is drawn on (a danger button is transparent).
            for (ground_name, ground) in [
                ("canvas", p.canvas),
                ("panel", p.panel),
                ("card", p.card),
            ] {
                let ratio = contrast(p.danger, ground);
                assert!(
                    ratio >= 4.5,
                    "{name}: danger on {ground_name} is {ratio:.2}:1, below 4.5"
                );
            }
            // A filled accent button: white on amber in light, ink on amber in dark — idle and
            // under the cursor, because the hover tone is the darker one.
            for (state, fill) in [("idle", p.accent), ("hovered", p.accent_hover)] {
                let ratio = contrast(p.on_accent, fill);
                assert!(
                    ratio >= 4.5,
                    "{name}: text on the {state} accent fill is {ratio:.2}:1, below 4.5"
                );
            }
        }
    }

    /// M22.11: the light ground is neutral — a warm canvas casts on the photograph, and a
    /// photograph is the one thing the window must not judge. The well of a tile is the field
    /// token (the mock-up's `surface-container-highest`), so the letterbox around a preview comes
    /// from the theme and never from the accent.
    #[test]
    fn the_light_ground_is_neutral_and_the_tile_well_is_the_field() {
        let p = super::LIGHT;
        for (name, tone) in [
            ("canvas", p.canvas),
            ("panel", p.panel),
            ("card", p.card),
            ("field", p.field),
            ("border", p.border),
        ] {
            let [r, g, b, _] = tone.to_srgba_unmultiplied();
            assert!(
                r <= g && g <= b,
                "the light {name} is warm: {tone:?}"
            );
        }
        // The cool `canvas-base` of the light design system, not its warm Material `background`.
        assert_eq!(
            p.canvas,
            egui::Color32::from_rgb(0xf8, 0xfa, 0xfc),
            "the light canvas is not the neutral `canvas-base`"
        );
        // The grid paints the well of every tile in that tone: the letterbox around a preview is
        // the neutral field in both themes.
        for theme in [super::DARK, super::LIGHT] {
            let mut app = calendar_app();
            app.view = View::Grid;
            let ctx = egui::Context::default();
            let mode = if theme.dark {
                db::ThemeMode::Dark
            } else {
                db::ThemeMode::Light
            };
            let parts = window_parts_in(&mut app, &ctx, egui::vec2(1240.0, 840.0), mode);
            let frames = parts
                .fills
                .iter()
                .filter(|(r, c)| *c == theme.field && r.width() > 80.0 && r.height() > 60.0)
                .count();
            assert!(
                frames >= 3,
                "the tile wells are not the field tone in this theme: {frames} of them, {:?}",
                parts.fills
            );
        }
    }

    /// M22.11: every screen is looked at in both palettes — its words, fills and lines stay the
    /// tokens of the theme in use, so the light window is not the dark screen with a white ground.
    /// The four screens without a mock-up and the seven dialogs check themselves in their own
    /// tests; here are the main screen, the calendar in its layers, the albums and the full screen.
    #[test]
    fn every_screen_paints_only_the_tokens_of_its_theme() {
        let ctx = egui::Context::default();
        for p in [super::DARK, super::LIGHT] {
            let mut app = calendar_app();
            app.view = View::Grid;
            assert_palette(&mut app, &ctx, "grid", p);
            for scale in [CalScale::Year, CalScale::Month, CalScale::Week, CalScale::Day] {
                let mut app = calendar_app();
                app.cal_scale = scale;
                app.cal_day = Some("2024-05-01".into());
                assert_palette(&mut app, &ctx, "calendar", p);
            }
            let mut app = calendar_app();
            app.view = View::Albums;
            app.albums = vec![db::AlbumNode {
                id: 1,
                parent_id: 0,
                position: 0,
                name: "Summer".into(),
                note: String::new(),
                updated_at: "1714557600".into(),
                depth: 0,
                files: 3,
                trashed: 0,
                subalbums: 0,
                bytes: 6144,
                covers: vec!["/tmp/a.jpg".into()],
            }];
            app.album_selected = Some(1);
            app.album_set = app.items.iter().map(|f| f.id).collect();
            assert_palette(&mut app, &ctx, "albums", p);
            let mut app = calendar_app();
            app.selected = Some(1);
            app.viewer = Some(viewer_with(vec![1], 0));
            assert_palette(&mut app, &ctx, "full screen", p);
        }
    }

    /// The language choice lives in the DB (`settings.lang`), not in the process memory: after a
    /// restart the window opens in the language the owner chose.
    #[test]
    fn the_interface_language_is_saved_in_the_db() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "photocat-i18n-{}-{stamp}.db",
            std::process::id()
        ));
        {
            let c = db::open(&path).unwrap();
            let s = db::Settings {
                lang: i18n::Lang::Ru,
                ..Default::default()
            };
            db::save_settings(&c, &s).unwrap();
        }
        let app = App::new(path);
        assert_eq!(app.settings.lang, i18n::Lang::Ru, "the language is lost on a restart");
    }

    /// Runs a background pass to the result through window frames: that is how the writing of the
    /// outcome into the settings is checked, not just the thread itself.
    fn poll_integrity_to_end(app: &mut App) {
        let ctx = egui::Context::default();
        for _ in 0..300 {
            let _ = window_frame(app, &ctx);
            if app.integrity_rx.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the pass did not finish within 3 s");
    }

    /// M10: a successful manifest and check write the date, the outcome and the report into the
    /// settings and into `<cache>/photocat/verify-last.txt`; the reminder does not fire after that.
    #[test]
    fn a_successful_check_writes_the_result_and_clears_the_reminder() {
        let base = std::env::temp_dir().join(format!(
            "photocat-reminder-ok-{}",
            std::process::id()
        ));
        let dir = base.join("archive");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.jpg"), b"data").unwrap();
        let manifest = base.join("list.sha256");
        let db_path = base.join("photocat.db");
        {
            let c = db::open(&db_path).unwrap();
            let s = db::Settings {
                verify_root: dir.to_string_lossy().into_owned(),
                verify_manifest: manifest.to_string_lossy().into_owned(),
                verify_interval_days: 30,
                verify_last_at: (chrono::Utc::now() - chrono::Duration::days(31)).to_rfc3339(),
                // The report and its words are checked in Russian: it is the second language of the project.
                lang: i18n::Lang::Ru,
                ..Default::default()
            };
            db::save_settings(&c, &s).unwrap();
        }
        let mut app = App::new(db_path.clone());
        assert!(matches!(app.verify_due, db::VerifyDue::Due { .. }));
        app.integrity_a = dir.to_string_lossy().into_owned();
        app.integrity_manifest = manifest.to_string_lossy().into_owned();
        // A manifest is a full pass over the archive too: it sets the reference point of the term.
        app.integrity_start(IntegrityJob::Manifest);
        poll_integrity_to_end(&mut app);
        {
            let c = db::open(&db_path).unwrap();
            let s = db::load_settings(&c);
            assert!(!s.verify_last_at.is_empty(), "the pass date is written");
            assert!(s.verify_last_ok);
            assert!(s.verify_last_report.contains("слепок"), "{}", s.verify_last_report);
        }
        assert!(
            matches!(app.verify_due, db::VerifyDue::NotYet { .. }),
            "the due date has not passed after writing a manifest: {:?}",
            app.verify_due
        );
        // A check against this manifest writes its own outcome and the same report file.
        app.integrity_start(IntegrityJob::Check);
        poll_integrity_to_end(&mut app);
        let c = db::open(&db_path).unwrap();
        let s = db::load_settings(&c);
        assert!(s.verify_last_ok);
        assert!(
            s.verify_last_report.contains("каталог:"),
            "{}",
            s.verify_last_report
        );
        let file = db::cache_dir().join("verify-last.txt");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, s.verify_last_report, "the file and the settings hold one report");
        assert!(text.contains("совпал"), "{text}");
    }

    /// M10: a check error (a broken manifest) does not erase the previous successful report and date.
    #[test]
    fn a_failed_check_keeps_the_previous_report() {
        let base = std::env::temp_dir().join(format!(
            "photocat-reminder-error-{}",
            std::process::id()
        ));
        let dir = base.join("archive");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.jpg"), b"data").unwrap();
        let manifest = base.join("broken.sha256");
        std::fs::write(&manifest, b"not a sha256 line\n").unwrap();
        let db_path = base.join("photocat.db");
        let old_at = "2026-10-01T10:00:00+00:00";
        {
            let c = db::open(&db_path).unwrap();
            let s = db::Settings {
                verify_root: dir.to_string_lossy().into_owned(),
                verify_manifest: manifest.to_string_lossy().into_owned(),
                verify_interval_days: 30,
                verify_last_at: old_at.into(),
                verify_last_ok: true,
                verify_last_report: "старый успешный отчёт".into(),
                ..Default::default()
            };
            db::save_settings(&c, &s).unwrap();
        }
        let mut app = App::new(db_path.clone());
        app.integrity_a = dir.to_string_lossy().into_owned();
        app.integrity_manifest = manifest.to_string_lossy().into_owned();
        app.integrity_start(IntegrityJob::Check);
        let ctx = egui::Context::default();
        for _ in 0..200 {
            let _ = window_frame(&mut app, &ctx);
            if app.integrity_rx.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(app.integrity_rx.is_none(), "the pass has finished");
        assert!(
            !app.integrity_error.is_empty(),
            "a broken manifest is an error in the status"
        );
        let c = db::open(&db_path).unwrap();
        let s = db::load_settings(&c);
        assert_eq!(s.verify_last_report, "старый успешный отчёт");
        assert_eq!(s.verify_last_at, old_at);
        assert!(s.verify_last_ok);
    }
    fn album_node(id: i64, parent: i64, name: &str, files: i64, subs: i64) -> db::AlbumNode {
        db::AlbumNode {
            id,
            parent_id: parent,
            position: 0,
            name: name.into(),
            note: String::new(),
            updated_at: "1714557600".into(),
            depth: usize::from(parent != 0),
            files,
            trashed: 0,
            subalbums: subs,
            bytes: 2 * 1024 * 1024,
            covers: Vec::new(),
        }
    }

    /// M22.20: an album card is one model — the width from the "Tiles" slider, a 16:10 canvas
    /// cover with the mock-up's 10 px of air, the name at 13 px and the mono facts at 10 px.
    #[test]
    fn the_album_card_follows_the_tiles_slider() {
        let small = album_card_size(100.0);
        let big = album_card_size(260.0);
        assert_eq!(small.x, 100.0);
        assert_eq!(big.x, 260.0);
        // 10 px pad + a 50 px cover (80 × 10/16) + 8 + 18 (name) + 4 + 14 (facts) + 10 px pad.
        assert!((small.y - 114.0).abs() < 0.01, "{}", small.y);
        // 10 + a 150 px cover (240 × 10/16) + 8 + 18 + 4 + 14 + 10.
        assert!((big.y - 214.0).abs() < 0.01, "{}", big.y);
    }

    /// Draws one sub-album card in a frame without a window and returns the height it took: the
    /// card model is checked on the real drawing code, not on the formula alone.
    fn album_card_frame_height(tile: f32) -> f32 {
        let ctx = egui::Context::default();
        let node = album_node(2, 1, "May", 12, 0);
        let picked = BTreeSet::new();
        let mut textures = std::collections::HashMap::new();
        let mut missing = std::collections::HashSet::new();
        let mut cells = super::Cells {
            bg: egui::Color32::BLACK,
            cell_style: db::CellStyle::Tiles,
            textures: &mut textures,
            missing: &mut missing,
            thumbs_dir: std::path::Path::new("/nonexistent/thumbs"),
            selected: None,
            picked: &picked,
            clicked: None,
            open_clicked: None,
            show_keep: false,
            keep_clicked: None,
            trash_mode: false,
            restore_clicked: None,
            tile,
            lang: i18n::Lang::En,
            budget: 4,
            time_only: false,
        };
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 400.0),
            )),
            ..Default::default()
        };
        let mut used = 0.0;
        let out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            super::draw_album_cell(
                ui,
                &ctx,
                &mut cells,
                &node,
                &[],
                tile,
                false,
                i18n::Lang::En,
            );
            used = ui.min_rect().height();
        });
        out.drop_without_applying_deltas();
        used
    }

    /// M22.20: the card grows with the slider: a 114 px card at 100, a 214 px one at 260, and the
    /// drawn height is the model's.
    #[test]
    fn the_album_card_draws_at_the_model_height() {
        let small = album_card_frame_height(100.0);
        let big = album_card_frame_height(260.0);
        assert!((small - 114.0).abs() < 0.01, "a card at 100: {small}");
        assert!((big - 214.0).abs() < 0.01, "a card at 260: {big}");
    }

    /// M22.6: the cards scale with the slider, so twelve of them at 260 must not push the grid out
    /// of the window: the sub-albums scroll and the snapshots of the open album stay visible.
    #[test]
    fn many_sub_albums_keep_the_grid_visible() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.tile_size = 260.0;
        app.view = View::Albums;
        app.albums = vec![album_node(1, 0, "Summer 2024", 4, 12)];
        for i in 0..12 {
            app.albums
                .push(album_node(i as i64 + 2, 1, &format!("Month {}", i + 1), 3, 0));
        }
        app.album_selected = Some(1);
        app.album_set = app.items.iter().map(|f| f.id).collect();
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t.starts_with("may-")),
            "the snapshots of the album are pushed out by its sub-albums: {texts:?}"
        );
    }

    /// M22.6: the open album is a card header — the name at 14 px with "N files · M sub-albums ·
    /// size" next to it — and the heading of the view stays "Albums", so the name is printed once.
    #[test]
    fn the_open_album_gets_a_card_header() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        app.albums = vec![
            album_node(1, 0, "Summer 2024", 3, 1),
            album_node(2, 1, "May", 12, 0),
        ];
        app.album_selected = Some(1);
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(texts.iter().any(|t| t == "Albums"), "{texts:?}");
        assert!(
            !texts.iter().any(|t| t == "Album “Summer 2024”"),
            "the album name is printed twice: {texts:?}"
        );
        assert!(texts.iter().any(|t| t == "2 albums"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Summer 2024"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t == "3 files · 1 sub-album · 2.0 MiB"),
            "the card header lost its facts: {texts:?}"
        );
        // The sub-album card: the name, the count of files on the cover and the facts under it —
        // the size and the date of the last change (M22.20).
        assert!(texts.iter().any(|t| t == "May"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "12 files"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.starts_with("2.0 MiB · ")),
            "the card lost its facts: {texts:?}"
        );
    }

    /// M22.20: with no album open the screen is the mock-up's grid of album cards — the cover of
    /// the first snapshot, the counters on it, the name and "size · date" under it, and no actions
    /// of an album that is not open.
    #[test]
    fn the_root_of_the_albums_is_a_grid_of_cards() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        app.albums = vec![
            album_node(1, 0, "Summer 2024", 3, 0),
            album_node(2, 0, "Dacha", 0, 2),
        ];
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(texts.iter().any(|t| t == "Summer 2024"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Dacha"), "{texts:?}");
        // The counters of the mock-up on the cover: the files bottom right, the sub-albums top left.
        assert!(texts.iter().any(|t| t == "3 files"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "2 sub-albums"), "{texts:?}");
        assert!(
            texts.iter().any(|t| t.starts_with("2.0 MiB · ")),
            "the card carries the size and the date: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "Delete the album"),
            "the actions belong to the open album: {texts:?}"
        );
        // The heading of the view is not printed twice: "Albums" is the ribbon's, the cards are
        // named by the albums themselves.
        assert_eq!(
            texts.iter().filter(|t| t.as_str() == "Albums").count(),
            2,
            "the nav item, the card section of the file card"
        );
    }

    /// M22.20: the cards of one level are the children of that level only, filtered by a part of
    /// the name and ordered by the chosen look — the album order stays the data of the export.
    #[test]
    fn the_album_filter_and_order_keep_the_album_order_of_the_export() {
        let albums = vec![
            album_node(1, 0, "Май", 5, 0),
            album_node(2, 0, "Август", 9, 0),
            album_node(3, 1, "День 1", 2, 0),
        ];
        let names = |cards: Vec<db::AlbumNode>| {
            cards.into_iter().map(|n| n.name).collect::<Vec<_>>()
        };
        assert_eq!(
            names(super::album_cards_of(&albums, 0, "", db::AlbumSort::Position)),
            ["Май", "Август"]
        );
        assert_eq!(
            names(super::album_cards_of(&albums, 0, "АВГ", db::AlbumSort::Position)),
            ["Август"],
            "the filter ignores the case"
        );
        assert_eq!(
            names(super::album_cards_of(&albums, 0, "", db::AlbumSort::Count)),
            ["Август", "Май"]
        );
        assert_eq!(
            names(super::album_cards_of(&albums, 1, "", db::AlbumSort::Position)),
            ["День 1"],
            "a sub-album is a card of its own level"
        );
        assert!(names(super::album_cards_of(&albums, 0, "нет такого", db::AlbumSort::Position)).is_empty());
    }

    /// The date of a card comes from the unix seconds the DB keeps: a broken stamp prints nothing
    /// instead of a wrong date.
    #[test]
    fn the_album_date_is_dd_mm_yyyy_or_nothing() {
        let date = super::album_date("1714557600");
        assert_eq!(date.len(), 10, "dd.mm.yyyy: {date}");
        assert_eq!(&date[2..3], ".", "{date}");
        assert_eq!(&date[5..6], ".", "{date}");
        assert_eq!(super::album_date(""), "");
        assert_eq!(super::album_date("not a stamp"), "");
    }

    /// M22.20: "add photos to an album" is one dialog for the file card and for the selection: the
    /// open album is the target by default, a typed name makes a root album and fills it, and a
    /// repeat does not duplicate rows. Rows only — no file is created.
    #[test]
    fn the_album_picker_adds_the_photos_and_makes_a_new_album() {
        let path = std::env::temp_dir().join(format!(
            "photocat-album-pick-{}.db",
            std::process::id()
        ));
        let (album, files) = {
            let conn = db::open(&path).unwrap();
            db::insert(&conn, &file_row(0, "image", "pick-one.jpg")).unwrap();
            db::insert(&conn, &file_row(1, "image", "pick-two.jpg")).unwrap();
            let files: Vec<i64> = {
                let mut st = conn.prepare("SELECT id FROM files ORDER BY id").unwrap();
                let rows = st.query_map([], |r| r.get(0)).unwrap();
                rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
            };
            let album = db::create_album(&conn, 0, "May", "").unwrap();
            (album, files)
        };
        let mut app = App::new(path.clone());
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        app.album_open(album);
        // From the card of one photo: the open album is the target.
        app.album_pick_open(vec![files[0]]);
        assert_eq!(
            app.album_pick.as_ref().unwrap().target,
            album,
            "the open album is the target by default"
        );
        // From the selection of the grid: two photos into a new album in the same press.
        app.album_pick_open(vec![files[0], files[1]]);
        if let Some(pick) = app.album_pick.as_mut() {
            pick.new_name = "For printing".into();
        }
        app.album_pick_commit();
        assert!(app.album_pick.is_none(), "the dialog closes after the add");
        let conn = db::open(&path).unwrap();
        let made = app
            .albums
            .iter()
            .find(|n| n.name == "For printing")
            .expect("the new album is made by the same press")
            .id;
        assert_eq!(db::album_items(&conn, made).unwrap().len(), 2);
        assert!(db::album_items(&conn, album).unwrap().is_empty());
        // A repeat adds nothing twice.
        app.album_pick_open(vec![files[0]]);
        if let Some(pick) = app.album_pick.as_mut() {
            pick.target = made;
        }
        app.album_pick_commit();
        assert_eq!(db::album_items(&conn, made).unwrap().len(), 2);
        // The photos are rows only: nothing appears on disk.
        assert!(!std::path::Path::new("/tmp/pick-one.jpg").exists());
    }

    /// M22.20: the dialog itself — the facts of the selection, the tree with the paths, the field
    /// of a new album and the one accent button.
    #[test]
    fn the_album_picker_draws_the_tree_and_the_photos() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.albums = vec![
            album_node(1, 0, "Summer 2024", 3, 1),
            album_node(2, 1, "May", 12, 0),
        ];
        app.album_pick_open(vec![1, 2]);
        let ctx = egui::Context::default();
        let texts = modal_frame(&mut app, &ctx, App::album_pick_modal);
        assert!(texts.iter().any(|w| w == "Add to an album"), "{texts:?}");
        assert!(
            texts.iter().any(|w| w == "Add 2 photos"),
            "the primary button names the count: {texts:?}"
        );
        assert!(
            texts.iter().any(|w| w.starts_with("Summer 2024 / May · ")),
            "the nested album is offered with its path: {texts:?}"
        );
        assert!(texts.iter().any(|w| w == "or a new album:"), "{texts:?}");
        assert!(texts.iter().any(|w| w == "Cancel"), "{texts:?}");
    }

    /// M22.20: with albums around, the selection bar carries the way into them; without albums
    /// the word is not promised.
    #[test]
    fn the_selection_bar_offers_the_way_into_an_album() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.view = View::Grid;
        app.picked = app.items.iter().take(2).map(|f| f.id).collect();
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            !texts.iter().any(|t| t.starts_with("Add to an album…")),
            "no albums — no road into them: {texts:?}"
        );
        app.albums = vec![album_node(1, 0, "Summer 2024", 0, 0)];
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(
            texts.iter().any(|t| t == "Add to an album… (2)"),
            "the bar offers the way into an album: {texts:?}"
        );
    }

    /// M22.20: the control row of the albums screen — the filter, the order, the look and the main
    /// action — has to fit the content panel at the narrowest working window. A row that does not
    /// fit pushes its first word under the left panel, where nobody looks for it.
    #[test]
    fn the_album_control_row_fits_the_content_panel() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        app.albums = vec![album_node(1, 0, "Summer 2024", 3, 0)];
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let left = super::LEFT_W;
        let right = size.x - super::RIGHT_W;
        let words = window_word_rects_at(&mut app, &ctx, size);
        for name in ["Filter the albums", "+ New album", "Cards", "Sort"] {
            let found: Vec<&egui::Rect> = words
                .iter()
                .filter(|(w, _)| w == name)
                .map(|(_, r)| r)
                .collect();
            assert!(!found.is_empty(), "the control “{name}” is on screen: {words:?}");
            for r in found {
                assert!(
                    r.left() >= left - 0.5 && r.right() <= right + 0.5,
                    "“{name}” leaves the content panel: {r:?} in [{left}, {right}]"
                );
            }
        }
    }

    /// M22.23: the "Cards / List" switch of the Albums control row is the one look switch of the
    /// screen. Inside an album it changes the photos too — the owner pressed it and the snapshots
    /// stayed tiles — and it leaves the global cell view of the other screens as it was.
    #[test]
    fn the_album_look_switch_changes_the_photos() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-album-look-{}-{stamp}.db",
            std::process::id()
        ));
        let album;
        {
            let conn = db::open(&path).unwrap();
            let mut ids = Vec::new();
            for i in 0..2 {
                let name = format!("{i}.jpg");
                db::insert(&conn, &file_row(0, "image", &name)).unwrap();
                ids.push(
                    conn.query_row(
                        "SELECT id FROM files WHERE path=?1",
                        [format!("/tmp/{name}")],
                        |r| r.get::<_, i64>(0),
                    )
                    .unwrap(),
                );
            }
            album = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
            db::add_to_album(&conn, album, &ids).unwrap();
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::Ru;
        // The global view of the other screens stays what the owner chose for them.
        app.settings.cell_style = db::CellStyle::Rows;
        app.view = View::Albums;
        app.album_open(album);
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame(&mut app, &ctx);
        assert!(
            !app.settings.album_list,
            "the album opens on cards: {:?}",
            app.settings.album_list
        );
        assert_eq!(app.grid_cell_style(), db::CellStyle::Tiles, "the photos are tiles");
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "Все файлы"),
            "the album switch speaks Russian: {texts:?}"
        );
        assert!(
            !texts.iter().any(|t| t == "All files"),
            "no English “All files” in the Russian window: {texts:?}"
        );
        let at = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, r)| w == "Список" && r.center().y > 100.0)
            .expect("the List button of the album control row is on screen")
            .1;
        click_at(&mut app, &ctx, at.center());
        assert!(app.settings.album_list, "List is chosen by the click");
        assert_eq!(
            app.grid_cell_style(),
            db::CellStyle::List,
            "the photos of the album follow the switch"
        );
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t.contains("0.jpg")),
            "the snapshots are drawn: {texts:?}"
        );
        let at = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, r)| w == "Плитки" && r.center().y > 100.0)
            .expect("the Cards button is on screen")
            .1;
        click_at(&mut app, &ctx, at.center());
        assert!(!app.settings.album_list, "Cards is chosen by the click");
        assert_eq!(app.grid_cell_style(), db::CellStyle::Tiles, "the photos are tiles again");
        assert_eq!(
            app.settings.cell_style,
            db::CellStyle::Rows,
            "the album switch does not rewrite the global cell view"
        );
    }

    /// M22.23: the Albums screen has one look switch. The ribbon's "Tile / Rows / List" is hidden
    /// there — otherwise two "List" buttons stand above each other and the upper one does nothing.
    #[test]
    fn the_albums_view_holds_one_look_switch() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-album-ribbon-{}-{stamp}.db",
            std::process::id()
        ));
        let root;
        {
            let conn = db::open(&path).unwrap();
            root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
            db::create_album(&conn, root, "May", "").unwrap();
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::Ru;
        app.view = View::Albums;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let check = |app: &mut App, where_: &str| {
            let _ = window_frame(app, &ctx);
            let words = window_word_rects_at(app, &ctx, size);
            let lists: Vec<&egui::Rect> = words
                .iter()
                .filter(|(w, _)| w == "Список")
                .map(|(_, r)| r)
                .collect();
            assert_eq!(
                lists.len(),
                1,
                "{where_}: one List, the album control row's: {words:?}"
            );
            assert!(
                lists[0].center().y > 100.0,
                "{where_}: the List is the album look switch: {:?}",
                lists[0]
            );
            assert!(
                words
                    .iter()
                    .any(|(w, r)| w == "Плитки" && r.center().y > 100.0),
                "{where_}: the Cards button of the album row is drawn: {words:?}"
            );
            for name in ["Плитка", "Ряды"] {
                assert!(
                    !words.iter().any(|(w, _)| w == name),
                    "{where_}: the ribbon's “{name}” is hidden: {words:?}"
                );
            }
        };
        check(&mut app, "the root of the albums");
        app.album_open(root);
        check(&mut app, "inside an album");
    }

    /// M22.24: an album tree row carries a folder glyph, and the whole row — the glyph too — opens
    /// the album: the icon is not a dead spot next to the text.
    #[test]
    fn a_click_on_the_folder_glyph_of_a_tree_row_opens_the_album() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-album-glyph-{}-{stamp}.db",
            std::process::id()
        ));
        let child;
        {
            let conn = db::open(&path).unwrap();
            let root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
            child = db::create_album(&conn, root, "May", "").unwrap();
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        app.album_open(app.albums.iter().find(|n| n.parent_id == 0).map(|n| n.id).unwrap());
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame(&mut app, &ctx);
        let at = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .filter(|(w, _)| w == "May")
            .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
            .expect("the tree row of the sub-album is on screen")
            .1;
        // The glyph sits 12 px left of the name; the row, not only the word, answers the click.
        click_at(&mut app, &ctx, egui::pos2(at.left() - 12.0, at.center().y));
        assert_eq!(app.album_selected, Some(child), "the folder glyph opens the album");
    }

    /// M22.20: the breadcrumb is the way up from an open album — one press per level, and the
    /// root is the card grid again.
    #[test]
    fn the_breadcrumb_goes_back_to_the_root_of_the_albums() {
        let path = std::env::temp_dir().join(format!(
            "photocat-album-breadcrumb-{}.db",
            std::process::id()
        ));
        let child;
        {
            let conn = db::open(&path).unwrap();
            let root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
            child = db::create_album(&conn, root, "May", "").unwrap();
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        app.album_open(child);
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame(&mut app, &ctx);
        let r = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "All albums")
            .expect("the breadcrumb is on screen")
            .1;
        click_at(&mut app, &ctx, r.center());
        assert_eq!(app.album_selected, None, "the root of the albums");
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "Summer 2024"),
            "the root is the card grid of the top level: {texts:?}"
        );
    }

    /// M22.21: the root of the albums is the card grid, so a card there must open its album. The
    /// action used to be dropped at the root, where no album was open yet.
    #[test]
    fn a_click_on_an_album_card_opens_it_from_the_root() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-album-open-{}-{stamp}.db",
            std::process::id()
        ));
        let root;
        {
            let conn = db::open(&path).unwrap();
            root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
            db::create_album(&conn, root, "May", "").unwrap();
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::En;
        app.view = View::Albums;
        assert_eq!(app.album_selected, None, "the screen starts at the root");
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let _ = window_frame(&mut app, &ctx);
        let at = window_word_rects_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "Summer 2024")
            .expect("the album card is on screen")
            .1;
        click_at(&mut app, &ctx, at.center());
        assert_eq!(app.album_selected, Some(root), "the card opens the album");
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "May"),
            "the sub-albums of the opened album are shown: {texts:?}"
        );
    }

    /// M22.21: an album cover is a mosaic of at most four photos: one fills the frame, two split
    /// it into columns, three give the first a half and the others the right stack, four make a
    /// 2×2 grid. The cells never overlap, so no photo hides another.
    #[test]
    fn the_album_cover_is_a_mosaic_of_at_most_four_photos() {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 100.0));
        assert!(super::cover_cells(rect, 0).is_empty());
        assert_eq!(super::cover_cells(rect, 1), vec![rect]);
        assert_eq!(super::cover_cells(rect, 2).len(), 2);
        assert_eq!(super::cover_cells(rect, 3).len(), 3);
        let four = super::cover_cells(rect, 4);
        assert_eq!(four.len(), 4);
        assert_eq!(
            super::cover_cells(rect, 9).len(),
            4,
            "four photos are the maximum, however many the album has"
        );
        for cell in &four {
            assert!(
                cell.left() >= rect.left() - 0.01
                    && cell.top() >= rect.top() - 0.01
                    && cell.right() <= rect.right() + 0.01
                    && cell.bottom() <= rect.bottom() + 0.01,
                "the cell {cell:?} leaves the cover {rect:?}"
            );
        }
        assert!((four[0].width() - (rect.width() - 2.0) / 2.0).abs() < 0.01);
        assert!(!four[0].intersects(four[1]), "the columns overlap");
        assert!(!four[0].intersects(four[2]), "the rows overlap");
    }

    /// M22.21: the mosaic really paints four previews — a larger album is cut to four, not to one.
    #[test]
    fn the_album_cover_paints_four_previews() {
        let dir = std::env::temp_dir().join(format!(
            "photocat-album-mosaic-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut rows = Vec::new();
        for i in 0..6 {
            let name = format!("p{i}.png");
            image::RgbImage::from_pixel(160, 120, image::Rgb([40 * i as u8, 120, 60]))
                .save(dir.join(&name))
                .unwrap();
            let mut f = file_row(i as i64 + 1, "image", &name);
            f.thumb = Some(name);
            rows.push(f);
        }
        let covers: Vec<&db::FileRow> = rows.iter().collect();
        let mut textures = std::collections::HashMap::new();
        let mut missing = std::collections::HashSet::new();
        let picked = BTreeSet::new();
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 400.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| {
            let mut cs = super::Cells {
                bg: egui::Color32::BLACK,
                cell_style: db::CellStyle::Tiles,
                time_only: false,
                textures: &mut textures,
                missing: &mut missing,
                thumbs_dir: &dir,
                selected: None,
                picked: &picked,
                clicked: None,
                open_clicked: None,
                show_keep: false,
                keep_clicked: None,
                trash_mode: false,
                restore_clicked: None,
                tile: 150.0,
                lang: i18n::Lang::En,
                budget: 8,
            };
            let cover = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 100.0));
            let drawn =
                super::paint_cover_mosaic(ui, &ctx, &mut cs, &covers, cover, egui::Color32::BLACK);
            assert_eq!(drawn, 4, "four previews of the six are drawn");
        });
        let mut meshes = Vec::new();
        for c in &out.shapes {
            collect_meshes(&c.shape, &mut meshes);
        }
        out.drop_without_applying_deltas();
        assert_eq!(meshes.len(), 4, "the cover is a mosaic of four pictures: {meshes:?}");
        // M22.29: a cell has no margins — every preview covers its cell and is cut on the sides
        // that do not fit, so the `canvas` shows only through the seams.
        let cover = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 100.0));
        for (i, (mesh, cell)) in meshes
            .iter()
            .zip(super::cover_cells(cover, 4))
            .enumerate()
        {
            assert!(
                mesh.left() <= cell.left() + 0.01
                    && mesh.top() <= cell.top() + 0.01
                    && mesh.right() >= cell.right() - 0.01
                    && mesh.bottom() >= cell.bottom() - 0.01,
                "the preview {i} leaves a margin in its cell: {mesh:?} against {cell:?}"
            );
        }
    }

    /// M22.20: the album list row grows with the "Tiles" slider, like the file list.
    #[test]
    fn the_album_list_row_scales_with_the_slider() {
        assert!((super::album_row_height(100.0) - 38.0).abs() < 0.01);
        assert!((super::album_row_height(260.0) - 57.0).abs() < 0.01);
        // The clamps keep a row legible at both ends of the slider.
        assert!((super::album_row_height(20.0) - 36.0).abs() < 0.01);
        assert!((super::album_row_height(600.0) - 58.0).abs() < 0.01);
    }

    /// M22.20: the file card carries the mock-up's dashed "+ Add" even when the photo is in no
    /// album yet — otherwise the way into an album would be invisible.
    #[test]
    fn the_file_card_carries_the_dashed_add_to_an_album() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.selected = Some(app.items[0].id);
        app.file_albums_for = Some(app.items[0].id);
        let texts = window_frame(&mut app, &egui::Context::default());
        assert!(texts.iter().any(|t| t == "Albums"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "+ Add"), "{texts:?}");
    }

    /// The inventory of the icon set: every glyph paints inside its box. `Icon` has no `ALL` in the
    /// production code (the compiler would warn it is never read), so the list lives here and the
    /// test below compares it with the variants of the enum in the source: a new glyph cannot be
    /// added without being drawn by a test (M22.8).
    fn all_icons() -> Vec<super::Icon> {
        use super::Icon::*;
        vec![
            Search, Close, Settings, DockToRight, Folder, FolderSpecial, CreateNewFolder, Sync,
            Refresh, PhotoLibrary, Photo, Videocam, CollectionsBookmark, CalendarMonth,
            CalendarToday, Face, BurstMode, Verified, Apps, GridView, ViewAgenda, ViewList, Sort, Add,
            Remove, Edit, MoveTo, ContentCopy, Download, Upload, Check, CheckCircle, Pick, NotHim,
            Delete,
            Restore, Stop, ArrowUp, ArrowDown, ArrowBack, ChevronLeft, ChevronRight, ZoomIn,
            ZoomOut, FitScreen, OneToOne, Rotate, OpenInNew, Info, Warning, Location, Slideshow,
            TextFields,
            Preview, CompareArrows, Description, Psychology, Label, Inventory, Terminal,
            AutoAwesome, Calculate, Cleaning, Prev, Next, Play, Pause, Volume,
        ]
    }

    /// M22.8: every icon of the set is geometry, and the geometry stays inside the 2s box of the
    /// glyph. An empty arm would leave a button with a hole where the mock-up has a sign.
    #[test]
    fn every_icon_paints_inside_its_box() {
        let ctx = egui::Context::default();
        let centre = egui::pos2(100.0, 100.0);
        for icon in all_icons() {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 200.0),
                )),
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| {
                super::paint_icon(ui.painter(), centre, 6.0, icon, egui::Color32::WHITE);
            });
            let mut bounds = None;
            for c in &out.shapes {
                collect_bounds(&c.shape, &mut bounds);
            }
            out.drop_without_applying_deltas();
            let bounds = bounds.unwrap_or_else(|| panic!("{icon:?} paints nothing"));
            let glyph_box =
                egui::Rect::from_center_size(centre, egui::vec2(14.0, 14.0)).expand(1.0);
            assert!(
                glyph_box.contains_rect(bounds),
                "{icon:?} leaves its box: {bounds:?} outside {glyph_box:?}"
            );
        }
    }

    /// The list above is the whole enum: a variant added to `Icon` without a line here fails, so
    /// nobody can add an icon that no test ever paints.
    #[test]
    fn the_icon_inventory_covers_the_enum() {
        let src = include_str!("icon.rs");
        let head = src.find("enum Icon {").expect("the Icon enum is gone");
        let body = &src[head + "enum Icon {".len()..];
        let body = &body[..body.find("\n}").expect("an unterminated enum")];
        let mut declared = Vec::new();
        for line in body.lines() {
            let word = line.trim().trim_end_matches(',');
            if word.is_empty() || word.starts_with("//") || !word.starts_with(|c: char| c.is_ascii_uppercase()) {
                continue;
            }
            declared.push(word.to_string());
        }
        let mut drawn: Vec<String> = all_icons().iter().map(|i| format!("{i:?}")).collect();
        declared.sort();
        drawn.sort();
        assert_eq!(declared, drawn, "the icon inventory and the enum disagree");
    }

    /// M22.8: a button keeps its word and puts the icon before it — the icon never replaces the
    /// word, and the word is still drawn by the same call, so every frame test keeps reading it.
    #[test]
    fn a_word_button_draws_the_icon_before_the_word() {
        let ctx = egui::Context::default();
        super::style(&ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 120.0),
            )),
            ..Default::default()
        };
        let mut rect = egui::Rect::NOTHING;
        let out = ctx.run_ui(raw, |ui| {
            rect = ui
                .add(super::WordButton::new(super::Icon::Search, "Find"))
                .rect;
        });
        // The icon is every shape of the frame except the button's own background rect.
        fn icon_bounds(shape: &egui::Shape, frame: egui::Rect, out: &mut Option<egui::Rect>) {
            match shape {
                egui::Shape::Rect(r) if r.rect == frame => {}
                egui::Shape::Vec(v) => {
                    for s in v {
                        icon_bounds(s, frame, out);
                    }
                }
                s => collect_bounds(s, out),
            }
        }
        let mut texts = Vec::new();
        let mut icon = None;
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut texts);
            icon_bounds(&c.shape, rect, &mut icon);
        }
        out.drop_without_applying_deltas();
        let (word, pos) = texts
            .iter()
            .find(|(text, _)| text == "Find")
            .expect("the word of the button is not drawn");
        assert!(!word.is_empty());
        let icon = icon.expect("no icon next to the word");
        assert!(
            icon.left() >= rect.left() - 0.5 && icon.right() <= pos.x,
            "the icon is not left of the word: {icon:?} vs {pos:?}"
        );
        assert!(
            rect.width() > 40.0,
            "a button with an icon is wider than its word: {:?}",
            rect.width()
        );
        assert!(
            rect.contains_rect(icon),
            "the icon left the button: {icon:?} outside {rect:?}"
        );
    }

    /// M22.8: the section list of the settings dialog is a caps line over the sections, each with
    /// its icon, and the active row carries the 2 px accent edge of the mock-up.
    #[test]
    fn the_settings_sections_are_caps_with_icons_and_an_accent_edge() {
        let mut app = calendar_app();
        app.settings_open = true;
        app.settings_tab = SettingsTab::Interface;
        let ctx = egui::Context::default();
        // A modal does not know its size on the first frame, so the dialog is drawn twice.
        let _ = window_frame(&mut app, &ctx);
        let texts = window_frame(&mut app, &ctx);
        assert!(
            texts.iter().any(|t| t == "SETTINGS SECTIONS"),
            "no caps heading over the section list: {texts:?}"
        );
        for section in ["Interface", "AI model", "Storage", "External tools"] {
            assert!(
                texts.iter().any(|t| t == section),
                "section {section} is missing: {texts:?}"
            );
        }
        let _ = window_fills(&mut app, &ctx);
        let fills = window_fills(&mut app, &ctx);
        // The modal fades in, so the edge arrives with a multiplied alpha: the hue is what the
        // accent is, the alpha is the animation of the dialog.
        let accent = super::DARK.accent.to_srgba_unmultiplied();
        let same_hue = |c: egui::Color32| {
            let u = c.to_srgba_unmultiplied();
            (0..3).all(|i| (u[i] as i16 - accent[i] as i16).abs() <= 2)
        };
        // The left panel keeps an edge of its own on the active view (M22.11): it sits at the
        // panel's padding, so the section list of the dialog is found to the right of x = 100.
        let mut edges: Vec<egui::Rect> = fills
            .iter()
            .filter(|(r, c)| {
                (r.width() - 2.0).abs() < 0.01
                    && (r.height() - super::NAV_H).abs() < 0.01
                    && r.left() > 100.0
                    && same_hue(*c)
            })
            .map(|(r, _)| *r)
            .collect();
        edges.dedup();
        assert_eq!(edges.len(), 1, "the accent edge of the active section: {edges:?}");
        assert!(
            edges[0].left() > 200.0,
            "the edge is outside the section list: {:?}",
            edges[0]
        );
    }

    /// M22.8: every action of the window goes through `WordButton`, so every button carries an
    /// icon next to its word. The exceptions are named with their reason: a 20 px target inside a
    /// tile or a row cannot hold both, and the "×" of a chip is part of the chip.
    #[test]
    fn every_button_of_the_window_has_an_icon() {
        // The buttons live in four files since M27.6: a new screen, a widget and a helper are all
        // held to the same rule.
        let sources = [
            include_str!("app.rs"),
            include_str!("widgets.rs"),
            include_str!("buttons.rs"),
            include_str!("icon.rs"),
        ];
        // Only the production code: the test module constructs widgets of its own.
        let production: String = sources
            .iter()
            .map(|src| &src[..src.find("mod tests {").unwrap_or(src.len())])
            .collect();
        const ALLOWED: &[&str] = &[
            // The "×" of a filter chip is part of the chip word, not a button of its own.
            "format!(\"{text} ×\")",
            // The collapse triangle of the album tree: a glyph inside a 20 px row.
            "if open { \"▾\" } else { \"▸\" }",
            // "×" removes a row from an album: a 20 px target in the inspector.
            ".small_button(\"×\")",
            // Per-tile actions are placed into a fixed 20 px rect (`ui.place`): a word and an
            // icon do not fit there, so the word stays alone (the per-tile targets — the two of
            // M22.26 and the trash's restore of M22.27 — are icon-only circles drawn by
            // `tile_icon_target`, not buttons of egui). Since M26.20 the "keep" target is placed
            // by `keep_button`, which sizes the box to the word; it is still one 20 px row.
            "t(lang, \"keep\")",
        ];
        let mut offenders = Vec::new();
        for marker in [
            "egui::Button::new(",
            // A chained `.button(` is a button too; the old scan looked for `ui.button(` only and
            // missed "Open full screen", "Check now" and four more (M22.13).
            ".button(",
            ".small_button(",
            // The one menu of the window is a `WordButton` over `Popup::menu`; a plain
            // `menu_button` carries words only, which the mock-up does not do (M22.13).
            "ui.menu_button(",
            "primary_button(",
            "danger_button(",
        ] {
            let mut rest = production.as_str();
            while let Some(i) = rest.find(marker) {
                let line_start = rest[..i].rfind('\n').map_or(0, |n| n + 1);
                let line = &rest[line_start..];
                let line = &line[..line.find('\n').unwrap_or(line.len())];
                rest = &rest[i + marker.len()..];
                if line.trim_start().starts_with("//") {
                    continue;
                }
                let near = format!("{marker}{}", &rest[..rest.len().min(120)]);
                if !ALLOWED.iter().any(|a| near.contains(a)) {
                    offenders.push(line.to_string());
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "a button without an icon: {}",
            offenders.join(" | ")
        );
    }

    /// The settings dialog on the real DB: sixteen 1240×840 frames with the section list, the
    /// icons and the mono values. The numbers go to `docs/ARCHITECTURE.md` § Measurements (M22.8).
    /// `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored settings_measurement --nocapture`.
    #[test]
    #[ignore]
    fn settings_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        let mut app = App::new(std::path::PathBuf::from(path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        app.settings_open = true;
        for section in SettingsTab::ALL {
            app.settings_tab = section;
            let ctx = egui::Context::default();
            super::style(&ctx);
            let mut frame = eframe::Frame::_new_kittest();
            let size = egui::vec2(1240.0, 840.0);
            let mut drive = |app: &mut App, t: f64| -> f32 {
                let raw = egui::RawInput {
                    time: Some(t),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let start = Instant::now();
                let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
                let ms = start.elapsed().as_secs_f32() * 1000.0;
                out.drop_without_applying_deltas();
                ms
            };
            let mut t = 0.0_f64;
            // A modal knows its size on the second frame: three warm-up frames.
            for _ in 0..3 {
                drive(&mut app, t);
                t += 1.0 / 60.0;
            }
            let mut times = Vec::new();
            for _ in 0..16 {
                times.push(drive(&mut app, t));
                t += 1.0 / 60.0;
            }
            times.sort_by(|a, b| a.total_cmp(b));
            let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
            println!(
                "corpus {n} files, settings «{}»: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
                section.label(app.settings.lang),
                p(0.50),
                1000.0 / p(0.50),
                p(0.95),
                p(0.99)
            );
        }
        // The list keeps its width and the pane its 520 px: the dialog is 760×620 as the spec says.
        app.settings_tab = SettingsTab::Interface;
        let ctx = egui::Context::default();
        // A modal knows its size only on the second frame.
        let _ = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let _ = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let drawn = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let caps = i18n::t(app.settings.lang, "Settings sections").to_uppercase();
        let heading = drawn
            .iter()
            .find(|(text, _)| *text == caps)
            .map(|(_, pos)| *pos);
        println!("section list heading at {heading:?}");
    }
    /// One dictionary row of the M26.13 tests: a 47-character label and a 200-character prompt,
    /// the state that used to be able to resize the dialog.
    fn many_tag_defs(settings: &db::Settings, i: i64) -> db::TagDef {
        db::TagDef {
            model: embed::active_entry(settings).id.to_string(),
            id: format!("tag{i}"),
            label: "a very long label that no column can hold".into(),
            prompts: vec![
                "a photo of something that is described with a long sentence, written on one line                  and never wrapped by the editor, which is exactly the case that used to break the                  column of the dialog and push the whole window to the left"
                    .into(),
            ],
            enabled: true,
            position: i,
            min_percentile: 0,
        }
    }

    /// The frame of the settings dialog and the words it paints: two frames, because a modal knows
    /// its size only on the second one. The raw word rects are kept — a clipped word is a word the
    /// pane could not hold (M26.13).
    fn settings_card(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> (egui::Rect, Vec<(String, egui::Rect)>) {
        super::style(ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let first = ctx.run_ui(raw(), |ui| {
            let c = ui.ctx().clone();
            app.settings_modal(&c);
        });
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| {
            let c = ui.ctx().clone();
            app.settings_modal(&c);
        });
        let mut words = Vec::new();
        let mut rects = Vec::new();
        for c in &out.shapes {
            collect_text_rects(&c.shape, &mut words);
            collect_rect_styles(&c.shape, &mut rects);
        }
        out.drop_without_applying_deltas();
        let card = rects
            .iter()
            .filter(|(_, _, stroke, radius)| {
                stroke.width > 0.0 && radius.nw == super::RADIUS_CARD as u8
            })
            .map(|(r, _, _, _)| *r)
            .max_by(|a, b| a.width().total_cmp(&b.width()))
            .expect("the settings dialog is not a card");
        (card, words)
    }

    /// M26.13: the settings dialog keeps one size in every section. Seven sections × two languages
    /// × three window sizes give one rectangle per window size, and no word of a section reaches
    /// past its 520 px column — the row that did (the tag dictionary's five actions, 716 px) used
    /// to widen the whole dialog by 172 px and shift it 86 px to the left.
    #[test]
    fn the_settings_dialog_keeps_one_size_in_every_section() {
        for size in [
            egui::vec2(1240.0, 840.0),
            egui::vec2(900.0, 700.0),
            egui::vec2(700.0, 600.0),
        ] {
            for lang in i18n::Lang::ALL {
                let mut frames = Vec::new();
                for section in SettingsTab::ALL {
                    let mut app = calendar_app();
                    app.settings.lang = lang;
                    app.settings_open = true;
                    app.settings_tab = section;
                    let ctx = egui::Context::default();
                    let (card, words) = settings_card(&mut app, &ctx, size);
                    // The section list takes 200 px, the pane 520 at most: everything a section
                    // paints lies between the list and that right edge.
                    let pane_right = card.left() + 17.0 + 200.0 + 16.0 + 520.0;
                    for (text, r) in &words {
                        assert!(
                            r.right() <= pane_right + 0.5,
                            "$section «{}» at {size:?} with {lang:?} paints “{text}” past the pane \
                             (right {:.1} > {pane_right:.1})",
                            section.label(lang),
                            r.right()
                        );
                    }
                    frames.push((section, card));
                }
                let (_, first) = frames[0];
                for (section, card) in &frames[1..] {
                    assert!(
                        (card.width() - first.width()).abs() <= 0.5
                            && (card.height() - first.height()).abs() <= 0.5
                            && (card.left() - first.left()).abs() <= 0.5,
                        "«{}» at {size:?} with {lang:?} moves the dialog: {card:?} against {first:?}",
                        section.label(lang)
                    );
                }
            }
        }
    }

    /// M26.13: the state of a section is not the size of the dialog — a 40-character tag label and
    /// a 500-character prompt leave the frame where it was.
    #[test]
    fn a_long_tag_label_does_not_resize_the_settings_dialog() {
        let size = egui::vec2(1240.0, 840.0);
        let mut app = calendar_app();
        app.settings.lang = i18n::Lang::En;
        app.settings_open = true;
        app.settings_tab = SettingsTab::Interface;
        let ctx = egui::Context::default();
        let (want, _) = settings_card(&mut app, &ctx, size);
        app.tag_defs = (0..20).map(|i| many_tag_defs(&app.settings, i)).collect();
        app.settings_tab = SettingsTab::Tags;
        let (card, _) = settings_card(&mut app, &ctx, size);
        assert!(
            (card.width() - want.width()).abs() <= 0.5
                && (card.height() - want.height()).abs() <= 0.5
                && (card.left() - want.left()).abs() <= 0.5,
            "long tag data moved the dialog: {card:?} against {want:?}"
        );
    }

    /// M26.13: the scroll offset belongs to the section — a switch starts the new one at its top,
    /// instead of dropping the owner into the middle of the pane he never scrolled.
    #[test]
    fn a_section_switch_starts_the_pane_at_its_top() {
        let size = egui::vec2(1240.0, 840.0);
        let mut app = calendar_app();
        app.settings.lang = i18n::Lang::En;
        app.settings_open = true;
        // Twenty dictionary rows make the Tags pane taller than its 520 px, so it really scrolls.
        app.tag_defs = (0..20).map(|i| many_tag_defs(&app.settings, i)).collect();
        app.settings_tab = SettingsTab::Tags;
        let ctx = egui::Context::default();
        // Two frames to learn the size, then a deep scroll of the Tags pane.
        let _ = settings_card(&mut app, &ctx, size);
        let _ = settings_card(&mut app, &ctx, size);
        let over = egui::pos2(700.0, 400.0);
        for _ in 0..30 {
            window_frame_with(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(over),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -120.0),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        // The pane really scrolled: the first row of the section left the view.
        let (_, tags) = settings_card(&mut app, &ctx, size);
        assert!(
            !tags.iter().any(|(text, _)| text == "Tag filter threshold"),
            "the wheel did not scroll the Tags pane, so the test proves nothing"
        );
        // The next section starts at its own top: the offset leaked before M26.13.
        app.settings_tab = SettingsTab::Model;
        let (_, words) = settings_card(&mut app, &ctx, size);
        assert!(
            words.iter().any(|(text, _)| text == "Model"),
            "the next section does not start at its top — the offset leaked: {:?}",
            words.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
        );
    }

    /// M22.8: the section list of the settings dialog is translated in both languages, and the mono
    /// value of a section never touches its word: the widest label of the list makes the value be
    /// dropped when it does not fit.
    #[test]
    fn the_settings_section_list_holds_both_languages() {
        let ctx = egui::Context::default();
        for lang in i18n::Lang::ALL {
            let mut app = calendar_app();
            app.settings.lang = lang;
            app.settings_open = true;
            app.settings_tab = SettingsTab::Interface;
            let _ = window_frame(&mut app, &ctx);
            let drawn = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
            let words: Vec<&str> = drawn.iter().map(|(text, _)| text.as_str()).collect();
            for section in SettingsTab::ALL {
                let label = section.label(lang);
                // The list starts at the left edge of the 760 px dialog and the icon takes 30 px,
                // so a row's word lies past x 240; the same word in the left panel does not count.
                let pos = drawn
                    .iter()
                    .find(|(text, pos)| text == label && pos.x > 240.0)
                    .map(|(_, pos)| *pos)
                    .unwrap_or_else(|| panic!("section {label} is missing from the list: {words:?}"));
                assert!(
                    pos.x < 440.0,
                    "the word of {label} left the section list: {pos:?}"
                );
            }
            assert!(
                drawn
                    .iter()
                    .any(|(text, _)| *text == i18n::t(lang, "Settings sections").to_uppercase()),
                "the caps heading is missing under {lang:?}"
            );
        }
    }
    /// M22.19: the title, its facts and the controls of the view share one 44 px ribbon, as in
    /// `photocat_1`; the tile size moved into the top strip, so nothing is drawn over the title.
    #[test]
    fn the_content_controls_keep_their_own_row() {
        let mut app = m17_app();
        app.settings.lang = i18n::Lang::En;
        app.view = View::Grid;
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        let drawn = window_layout(&mut app, &ctx, size);
        let at = |word: &str| -> egui::Pos2 {
            drawn
                .iter()
                .find(|(text, _)| text == word)
                .map(|(_, pos)| *pos)
                .unwrap_or_else(|| panic!("“{word}” is not drawn"))
        };
        let title = drawn
            .iter()
            .find(|(text, pos)| text == "All files" && pos.x > super::LEFT_W)
            .map(|(_, pos)| *pos)
            .expect("the view title is not drawn");
        let tile = at("Tile");
        let rows = at("Rows");
        let list = at("List");
        let sort = at("Sort");
        let months = at("By months");
        // The ribbon is one row: the title and every control stand on the same line.
        for word in [tile, rows, list, sort, months] {
            assert!(
                (word.y - title.y).abs() <= 6.0,
                "the ribbon is not one row: {title:?} vs {word:?}"
            );
        }
        // Nothing reaches into the right panel (it starts at 1240 − 280), and the controls stay
        // right of the title.
        let widest = [tile, rows, list, sort, months]
            .iter()
            .map(|p| p.x)
            .fold(0.0f32, f32::max);
        assert!(
            widest < 950.0,
            "the controls run into the details panel: the last one starts at {widest}"
        );
        assert!(
            tile.x > title.x,
            "the controls start left of the title: {tile:?} vs {title:?}"
        );
        // The tile size moved to the top strip: the heading keeps the name and the facts.
        assert!(
            !drawn.iter().any(|(text, _)| text.starts_with("Tiles ")),
            "the size label is back in the content panel: {drawn:?}"
        );
    }

    /// An app with an album tree of two nodes, a root with two indexed files and one file outside
    /// it: the dialogs need albums, counted folders and a trash row (M22.10).
    fn dialog_app(name: &str) -> App {
        // A fresh DB per run: an album is unique among its siblings, and a test may not delete a
        // file (check.sh), so the name of the file carries the process and the moment.
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "photocat-dialogs-{}-{stamp}-{name}.db",
            std::process::id()
        ));
        let root = format!("/tmp/photocat-dialogs-archive-{stamp}-{name}");
        {
            let conn = db::open(&path).expect("a temporary DB");
            let mut a = file_row(0, "image", "a.jpg");
            a.path = format!("{root}/2024/a.jpg");
            let mut b = file_row(0, "image", "b.jpg");
            b.path = format!("{root}/2024/b.jpg");
            let mut outside = file_row(0, "image", "c.jpg");
            outside.path = "/tmp/photocat-dialogs-elsewhere/c.jpg".into();
            for row in [&a, &b, &outside] {
                db::insert(&conn, row).expect("a file row");
            }
            let id_of = |p: &str| -> i64 {
                conn.query_row("SELECT id FROM files WHERE path=?1", [p], |r| r.get(0))
                    .expect("a file id")
            };
            let (first, second) = (id_of(&a.path), id_of(&b.path));
            let parent = db::create_album(&conn, 0, "Dacha 2024", "").expect("an album");
            let child = db::create_album(&conn, parent, "May", "").expect("an album");
            db::add_to_album(&conn, parent, &[first]).expect("an album row");
            db::add_to_album(&conn, child, &[second]).expect("an album row");
        }
        let mut app = App::new(path);
        app.settings.lang = i18n::Lang::En;
        app.roots = vec![root.clone()];
        app.settings.roots = vec![root];
        app.refresh_root_counts();
        app
    }

    /// M24.4: the folder picker lists the folders of the current directory, not the files, shows the
    /// path in an editable field and walks into a folder on a click. The Windows drive row is built
    /// from `GetLogicalDrives`, so on this system it is empty.
    #[test]
    fn the_folder_picker_lists_folders_and_navigates() {
        let temp = std::env::temp_dir().join("photocat-picker-test");
        std::fs::create_dir_all(temp.join("alpha")).expect("the test folder");
        std::fs::create_dir_all(temp.join("beta")).expect("the test folder");
        std::fs::write(temp.join("x.txt"), b"x").expect("the test file");
        let mut app = App::new(std::env::temp_dir().join("photocat-picker-test.db"));
        app.settings.lang = i18n::Lang::En;
        app.picker_current = temp.clone();
        app.picker_open = true;
        app.refresh_picker();
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 900.0);
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
        for folder in ["alpha/", "beta/"] {
            assert!(
                texts.iter().any(|t| t == folder),
                "no folder “{folder}”: {texts:?}"
            );
        }
        assert!(
            !texts.iter().any(|t| t == "x.txt"),
            "the picker lists a file as a folder: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| *t == temp.display().to_string()),
            "the path field does not show the current folder: {texts:?}"
        );
        let rects = window_word_rects_at(&mut app, &ctx, size);
        let row = rects
            .iter()
            .find(|(text, _)| text == "alpha/")
            .expect("the folder row is drawn")
            .1;
        click_at(&mut app, &ctx, row.center());
        assert_eq!(
            app.picker_current,
            temp.join("alpha"),
            "a click does not open the folder"
        );
    }

    /// The same rule as a source guard: the picker must not ask for the available width at all —
    /// a content-sized dialog that does grows by its own padding on every frame, and the mouse's
    /// movement turns that into an endless widening (seen on Windows).
    #[test]
    fn the_folder_picker_never_uses_the_available_width() {
        let src = include_str!("app.rs");
        let start = src.find("fn picker_modal").expect("the picker exists");
        let end = src[start..]
            .find("    /// The confirmation of cleaning the cache")
            .map(|e| start + e)
            .unwrap_or(src.len());
        let body = &src[start..end];
        assert!(
            !body.contains("available_width"),
            "the folder picker sizes itself to the available width, and the dialog will grow on              every frame"
        );
    }

    /// The picker's width is fixed: a dialog that sizes itself to "available − N" grows by its own
    /// padding on every frame, and the mouse's movement makes that an endless widening.
    #[test]
    fn the_folder_picker_keeps_its_width_while_the_mouse_moves() {
        let temp = std::env::temp_dir().join("photocat-picker-width");
        for i in 0..30 {
            let name = format!("folder-{i:02}");
            std::fs::create_dir_all(temp.join(name)).expect("the test folder");
        }
        for name in ["alpha", "beta", "gamma", "delta"] {
            std::fs::create_dir_all(temp.join(name)).expect("the test folder");
        }
        let mut app = App::new(std::env::temp_dir().join("photocat-picker-width.db"));
        app.settings.lang = i18n::Lang::En;
        app.picker_current = temp;
        app.picker_open = true;
        app.refresh_picker();
        let ctx = egui::Context::default();
        // A modal knows its size only after a few frames; the measurement starts once it is drawn.
        for i in 0..8 {
            let at = egui::pos2(120.0 + i as f32 * 90.0, 200.0 + i as f32 * 40.0);
            let _ = window_frame_with(&mut app, &ctx, vec![egui::Event::PointerMoved(at)]);
        }
        let mut widths: Vec<f32> = Vec::new();
        for i in 0..8 {
            // In and out of the dialog and its folder list: the scrollbar shows and hides while
            // the pointer moves, and the dialog must not ratchet wider on every hover.
            let at = if i % 2 == 0 {
                egui::pos2(620.0, 600.0)
            } else {
                egui::pos2(60.0, 60.0)
            };
            let _ = window_frame_with(
                &mut app,
                &ctx,
                vec![egui::Event::PointerMoved(at)],
            );
            let fills = window_fills(&mut app, &ctx);
            let width = fills
                .iter()
                .filter(|(r, c)| {
                    *c == super::DARK.card && r.width() > 300.0 && r.height() > 150.0
                })
                .map(|(r, _)| r.width())
                .fold(0.0_f32, f32::max);
            widths.push(width);
        }
        // The first `window_fills` frame after a modal opens still shows the backdrop only.
        let first = widths[1];
        assert!(first > 0.0, "the dialog was not found: {widths:?}");
        for (i, w) in widths.iter().enumerate().skip(1) {
            assert!(
                (w - first).abs() < 0.5,
                "the dialog width changed on frame {i}: {widths:?}"
            );
        }
    }

    /// M22.10: every dialog of the window is a card — the `card` tone, a 1 px `border` line, the
    /// 8 px radius and its own air inside — with one accent button at most and no 16 px title: the
    /// type scale stops at 14. The trash confirmation is the one dialog whose button touches the
    /// disk, so it wears `danger` and no accent at all; the settings dialog has no primary action,
    /// because every change is saved at once.
    #[test]
    fn every_dialog_is_a_card_with_one_accent_button() {
        let ctx = egui::Context::default();
        let radius = egui::CornerRadius::same(super::RADIUS_CARD as u8);
        // Both themes: a dialog is a card in each of them, and the red of the OS-trash path has to
        // stay a token of the theme it is drawn in (M22.11).
        for (mode, th) in [
            (db::ThemeMode::Dark, super::DARK),
            (db::ThemeMode::Light, super::LIGHT),
        ] {
            let allowed = palette(th);
            for which in [
                Dialog::Roots,
                Dialog::Picker,
                Dialog::Storage,
                Dialog::Album,
                Dialog::Export,
                Dialog::Trash,
                Dialog::Settings,
                Dialog::Limited,
            ] {
                let mut app = dialog_app("cards");
                app.settings.theme = mode;
                let draw = open_dialog(&mut app, which);
                let parts = dialog_parts(&mut app, &ctx, draw);
                // The frame of the dialog: the card tone, a 1 px line, the 8 px radius.
                let card = parts
                    .rects
                    .iter()
                    .filter(|(_, fill, stroke, r)| {
                        *fill == th.card && stroke.color == th.border && *r == radius
                    })
                    .max_by(|a, b| a.0.width().total_cmp(&b.0.width()))
                    .cloned();
                let card = card.unwrap_or_else(|| {
                    panic!("{which:?}: the dialog is not a card: {:?}", parts.rects)
                });
                assert!(
                    card.0.width() > 400.0 && card.0.height() > 120.0,
                    "{which:?}: the card frame is too small to be the dialog: {:?}",
                    card.0
                );
                // One accent button: a pressed target at least 20 px high. A 2 px accent edge of a
                // picked row is a fill too, so the height and the width both have to be a button's.
                let accents: Vec<egui::Rect> = parts
                    .fills
                    .iter()
                    .filter(|(r, c)| {
                        *c == th.accent && r.width() > 20.0 && r.height() >= 20.0
                    })
                    .map(|(r, _)| *r)
                    .collect();
                if matches!(which, Dialog::Trash) {
                    assert!(
                        accents.is_empty(),
                        "{which:?}: the path to the OS trash must not wear the accent: {accents:?}"
                    );
                    assert!(
                        parts
                            .rects
                            .iter()
                            .any(|(_, _, s, _)| s.color == th.danger && s.width > 0.5),
                        "{which:?}: the danger border is missing: {:?}",
                        parts.rects
                    );
                } else if which == Dialog::Settings {
                    // Every change is saved at once: the settings dialog has no primary action.
                    assert!(
                        accents.is_empty(),
                        "{which:?}: the settings dialog has no main action: {accents:?}"
                    );
                } else {
                    assert_eq!(
                        accents.len(),
                        1,
                        "{which:?}: the dialog has {} accent buttons: {accents:?}",
                        accents.len()
                    );
                }
                // The type scale has no 16: a dialog's title is a 14 px subheading.
                assert!(
                    !parts.texts.iter().any(|(_, f, _)| f.size == 16.0),
                    "{which:?}: a 16 px word is outside the type scale: {:?}",
                    parts
                        .texts
                        .iter()
                        .filter(|(_, f, _)| f.size == 16.0)
                        .map(|(t, _, _)| t.clone())
                        .collect::<Vec<_>>()
                );
                // Nothing here is a colour of its own: every word, fill and line is a token.
                let ok = |c: &egui::Color32, what: &str| {
                    assert!(
                        allowed.iter().any(|p| p == c) || c.a() < 255,
                        "{which:?} paints {what} off the palette: {c:?}"
                    );
                };
                for (text, _, color) in &parts.texts {
                    ok(color, &format!("“{text}”"));
                }
                for (_, color) in &parts.fills {
                    ok(color, "a fill");
                }
                for (_, _, stroke, _) in &parts.rects {
                    if *stroke != egui::Stroke::NONE {
                        ok(&stroke.color, "a line");
                    }
                }
            }
        }
    }

    /// M22.10: the numbers of a dialog are in the numeric family — the files of a counted folder,
    /// the volume of the trash, the albums and rows of a delete, the export's progress and the
    /// report it wrote. A number inside a translated sentence cannot be turned monospace, so the
    /// dialogs carry a facts row of their own, exactly like the album header (M22.6).
    #[test]
    fn the_dialogs_put_their_numbers_in_the_numeric_family() {
        let ctx = egui::Context::default();
        let mono11 = egui::FontId::monospace(11.0);
        let find = |parts: &DialogParts, word: &str| -> (String, egui::FontId, egui::Color32) {
            parts
                .texts
                .iter()
                .find(|(t, _, _)| t == word)
                .cloned()
                .unwrap_or_else(|| panic!("no “{word}”: {:?}", parts.texts))
        };

        // The folder list: how many indexed files lie in each root.
        let mut app = dialog_app("numbers-roots");
        let draw = open_dialog(&mut app, Dialog::Roots);
        let parts = dialog_parts(&mut app, &ctx, draw);
        let (_, font, color) = find(&parts, "2 files");
        assert_eq!(font, mono11, "the count of a folder is mono 11");
        assert_eq!(color, super::DARK.text_med);

        // The album delete: the names stay words, the counters are a row of their own.
        let mut app = dialog_app("numbers-album");
        let draw = open_dialog(&mut app, Dialog::Album);
        let parts = dialog_parts(&mut app, &ctx, draw);
        let (_, font, _) = find(&parts, "2 albums · 2 files");
        assert_eq!(font, mono11, "the counters of a delete are mono 11");
        find(&parts, "The album rows are removed; the files stay on disk.");

        // The trash: the counted files and their volume.
        let mut app = dialog_app("numbers-trash");
        let draw = open_dialog(&mut app, Dialog::Trash);
        let parts = dialog_parts(&mut app, &ctx, draw);
        let (_, font, _) = find(&parts, "1 file · 1 B");
        assert_eq!(font, mono11, "the volume of the trash is mono 11");
        find(&parts, "Will be moved to the OS trash.");

        // The export: the progress of the copy and the report as it is written to a file.
        let mut app = dialog_app("numbers-export");
        let draw = open_dialog(&mut app, Dialog::Export);
        let progress = db::Progress::default();
        progress.set_total(8);
        for _ in 0..3 {
            progress.tick();
        }
        app.export_progress = Some(std::sync::Arc::new(progress));
        app.export_report = Some(crate::organize::ExportReport {
            copied: 2,
            bytes: 2048,
            lang: i18n::Lang::En,
            ..Default::default()
        });
        let parts = dialog_parts(&mut app, &ctx, draw);
        let (_, font, _) = find(&parts, "export: 3/8");
        assert_eq!(font, mono11, "the export progress is mono 11");
        let report = parts
            .texts
            .iter()
            .find(|(t, _, _)| t.starts_with("exported 2 files"))
            .unwrap_or_else(|| panic!("no report body: {:?}", parts.texts));
        assert_eq!(report.1, mono11, "the report body is mono 11");
        find(&parts, "Copy the report");
    }

    /// M22.10: the export dialog was the last surface of the Russian window that answered in
    /// English — "Close" and "Copy the report" were written past `t()`. Now the dialog speaks the
    /// chosen language like the folder list, the storage confirmation and the trash.
    #[test]
    fn the_export_dialog_speaks_the_chosen_language() {
        let ctx = egui::Context::default();
        let mut app = dialog_app("export-i18n");
        app.settings.lang = i18n::Lang::Ru;
        let draw = open_dialog(&mut app, Dialog::Export);
        app.export_report = Some(crate::organize::ExportReport {
            copied: 1,
            lang: i18n::Lang::Ru,
            ..Default::default()
        });
        let parts = dialog_parts(&mut app, &ctx, draw);
        let words: Vec<&str> = parts.texts.iter().map(|(t, _, _)| t.as_str()).collect();
        for want in ["Выгрузить альбом на диск", "Закрыть", "Скопировать отчёт"] {
            assert!(
                words.contains(&want),
                "missing “{want}” in the Russian window: {words:?}"
            );
        }
        for english in ["Close", "Copy the report", "Export the album to disk"] {
            assert!(
                !words.contains(&english),
                "the English word “{english}” is left in the Russian window: {words:?}"
            );
        }
    }


    /// The dialogs on the real DB: the folder list over 2234 files, the export with a 500-line
    /// plan, the album delete, the storage confirmation, the trash and the settings dialog.
    /// Sixteen frames of each after four warm-up frames; the modal has to find its size and finish
    /// fading first. `PHOTOCAT_BENCH_DB=<a copy of photocat.db> cargo test --release -- --ignored
    /// dialogs_measurement --nocapture`. The number goes to `docs/ARCHITECTURE.md` § Measurements.
    #[test]
    #[ignore]
    fn dialogs_measurement() {
        use std::time::Instant;
        let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
            eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
            return;
        };
        // An album with 500 files: the export dialog then draws a plan of 500 lines.
        let out = std::env::temp_dir().join("photocat-dialogs-measure-out");
        std::fs::create_dir_all(&out).expect("a target folder");
        let album = {
            let conn = db::open(std::path::Path::new(&path)).expect("the bench DB");
            let mut app = App::new(std::path::PathBuf::from(&path));
            let id = match app.albums.first().map(|n| n.id) {
                Some(id) => id,
                None => db::create_album(&conn, 0, "Measurement", "").expect("an album"),
            };
            let ids: Vec<i64> = app.items.iter().take(500).map(|f| f.id).collect();
            db::add_to_album(&conn, id, &ids).expect("the album rows");
            app.settings.roots = app.roots.clone();
            id
        };
        let mut app = App::new(std::path::PathBuf::from(&path));
        let n = app.items.len();
        assert!(n > 100, "{n} files in the index — that is not the corpus");
        app.export_out = out.to_string_lossy().to_string();
        app.export_plan_for = Some(app.export_plan_key());
        let ctx = egui::Context::default();
        let size = egui::vec2(1240.0, 840.0);
        for which in [
            Dialog::Roots,
            Dialog::Picker,
            Dialog::Storage,
            Dialog::Album,
            Dialog::Export,
            Dialog::Trash,
            Dialog::Settings,
        ] {
            let draw = open_dialog(&mut app, which);
            if which == Dialog::Export {
                app.export_out = out.to_string_lossy().to_string();
                app.export_dialog_open(album);
                app.export_show_plan();
                assert!(
                    app.export_plan.as_ref().is_some_and(|p| p.files() > 100),
                    "the plan of the export dialog is empty"
                );
            }
            let drive = |app: &mut App, t: f64| -> f32 {
                let raw = egui::RawInput {
                    time: Some(t),
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let start = Instant::now();
                let out = ctx.run_ui(raw, |ui| {
                    let ctx = ui.ctx().clone();
                    draw(app, &ctx);
                });
                let ms = start.elapsed().as_secs_f32() * 1000.0;
                out.drop_without_applying_deltas();
                ms
            };
            let mut t = 0.0_f64;
            for _ in 0..4 {
                drive(&mut app, t);
                t += 1.0 / 60.0;
            }
            let mut times = Vec::new();
            for _ in 0..16 {
                times.push(drive(&mut app, t));
                t += 1.0 / 60.0;
            }
            times.sort_by(|a, b| a.total_cmp(b));
            let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
            println!(
                "corpus {n} files, dialog {which:?}: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
                p(0.50),
                1000.0 / p(0.50),
                p(0.95),
                p(0.99)
            );
        }
    }


    thread_local! {
        /// Every interactive target of the last frame a layout check asked for (M26.6).
        static TARGETS: std::cell::RefCell<Option<Vec<(String, egui::Rect)>>> =
            const { std::cell::RefCell::new(None) };
    }

    /// Records one interactive target while a layout check runs (M26.6). A window without a GUI has
    /// no other way to say where a button landed, so the widgets report their own rects.
    pub(super) fn note_target(text: &str, rect: egui::Rect) {
        // Only the visible part of a target counts: a row scrolled out of its area is not there.
        if rect.width() < 0.5 || rect.height() < 0.5 {
            return;
        }
        TARGETS.with_borrow_mut(|t| {
            if let Some(v) = t {
                v.push((text.to_owned(), rect));
            }
        });
    }

    /// The boxes of the drawn words, cut to what the frame actually shows: a word scrolled out of
    /// its area is not painted, and a word cut by the edge of its panel is only as wide as shown.
    fn clipped_words_at(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(String, egui::Rect)> {
        super::style(ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        let mut words = Vec::new();
        for c in &out.shapes {
            let mut inner = Vec::new();
            collect_text_rects(&c.shape, &mut inner);
            for (text, r) in inner {
                let vis = r.intersect(c.clip_rect);
                if vis.width() > 0.5 && vis.height() > 0.5 {
                    words.push((text, vis));
                }
            }
        }
        out.drop_without_applying_deltas();
        words
    }

    fn strict_overlap(a: &(String, egui::Rect), b: &(String, egui::Rect)) -> bool {
        let i = a.1.intersect(b.1);
        i.width() > 1.0 && i.height() > 1.0
    }

    fn modal_card(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
        draw: impl Fn(&mut App, &egui::Context),
    ) -> (Option<egui::Rect>, Vec<(String, egui::Rect)>) {
        super::style(ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let first = ctx.run_ui(raw(), |ui| {
            let c = ui.ctx().clone();
            draw(app, &c);
        });
        first.drop_without_applying_deltas();
        let out = ctx.run_ui(raw(), |ui| {
            let c = ui.ctx().clone();
            draw(app, &c);
        });
        let mut words = Vec::new();
        let mut rects = Vec::new();
        for c in &out.shapes {
            let mut inner = Vec::new();
            collect_text_rects(&c.shape, &mut inner);
            for (text, r) in inner {
                let vis = r.intersect(c.clip_rect);
                if vis.width() > 0.5 && vis.height() > 0.5 {
                    words.push((text, vis));
                }
            }
            collect_rect_styles(&c.shape, &mut rects);
        }
        out.drop_without_applying_deltas();
        // The card: radius 8 and a 1 px line, the biggest of them.
        let card = rects
            .iter()
            .filter(|(_, _, stroke, radius)| {
                stroke.width > 0.0 && radius.nw == super::RADIUS_CARD as u8
            })
            .map(|(r, _, _, _)| *r)
            .next_back();
        (card, words)
    }


    /// Every interactive target of one frame at a given window size (M26.6): the widgets record
    /// themselves while the check runs, because a layout without a GUI has no other way to say
    /// where a button landed.
    fn targets_at(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> Vec<(String, egui::Rect)> {
        super::style(ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        first.drop_without_applying_deltas();
        TARGETS.with_borrow_mut(|t| *t = Some(Vec::new()));
        let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
        out.drop_without_applying_deltas();
        TARGETS.with_borrow_mut(|t| t.take().unwrap_or_default())
    }

    /// M26.6: the layout survives a narrow window — the owner's complaint that the whole layout
    /// drifts apart at a narrow window.
    /// Six sizes from 700×600 to 2539×1000 and every screen: no word and no target leaves the
    /// window, no two of them overlap, the ribbon is one row while it fits and two when it does not,
    /// the left panel scrolls instead of clipping its pinned part, and every dialog fits.
    #[test]
    fn the_layout_survives_a_narrow_window() {
        use super::{HEAD_ROW_H, LEFT_W};
        let sizes = [
            egui::vec2(700.0, 600.0),
            egui::vec2(900.0, 700.0),
            egui::vec2(1100.0, 800.0),
            egui::vec2(1240.0, 840.0),
            egui::vec2(1691.0, 1021.0),
            egui::vec2(2539.0, 1000.0),
        ];
        let views = [
            (View::Grid, "grid"),
            (View::Albums, "albums"),
            (View::Calendar, "calendar"),
            (View::Faces, "faces"),
            (View::Dupes, "dupes"),
            (View::Trash, "trash"),
            (View::Integrity, "integrity"),
        ];
        let ctx = egui::Context::default();
        for lang in [i18n::Lang::En, i18n::Lang::Ru] {
            let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-narrow.db"));
            fake_model_dir(&mut app);
            app.items = m17_rows();
            app.tags.insert(1, vec![("beach".into(), 0.9)]);
            app.tags.insert(3, vec![("cake".into(), 0.7)]);
            app.tag_dists = embed::tag_distributions(&app.tags);
            app.tag_filters = vec!["beach".into()];
            app.settings.lang = lang;
            app.details_open = true;
            for size in sizes {
                let win = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                for (view, name) in views {
                    app.view = view;
                    let words = clipped_words_at(&mut app, &ctx, size);
                    for (text, r) in &words {
                        assert!(
                            win.contains_rect(*r),
                            "{name} at {}×{} paints “{text}” outside the window: {r:?}",
                            size.x,
                            size.y
                        );
                    }
                    for i in 0..words.len() {
                        for j in (i + 1)..words.len() {
                            assert!(
                                !strict_overlap(&words[i], &words[j]),
                                "{name} at {}×{}: “{}” {:?} overlaps “{}” {:?}",
                                size.x,
                                size.y,
                                words[i].0,
                                words[i].1,
                                words[j].0,
                                words[j].1
                            );
                        }
                    }
                    let targets = targets_at(&mut app, &ctx, size);
                    for (text, r) in &targets {
                        assert!(
                            win.contains_rect(*r),
                            "{name} at {}×{} has a target outside the window: “{text}” {r:?}",
                            size.x,
                            size.y
                        );
                    }
                    for i in 0..targets.len() {
                        for j in (i + 1)..targets.len() {
                            assert!(
                                !strict_overlap(&targets[i], &targets[j]),
                                "{name} at {}×{}: the target “{}” {:?} overlaps “{}” {:?}",
                                size.x,
                                size.y,
                                targets[i].0,
                                targets[i].1,
                                targets[j].0,
                                targets[j].1
                            );
                        }
                    }
                }
            }
        }

        // The ribbon: the title on its own row under 900 px, next to the controls above it.
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-narrow-ribbon.db"));
        app.items = m17_rows();
        app.settings.lang = i18n::Lang::En;
        let ctx = egui::Context::default();
        for size in sizes {
            app.view = View::Grid;
            let targets = targets_at(&mut app, &ctx, size);
            let at = |needle: &str| {
                targets
                    .iter()
                    .find(|(text, _)| text == needle)
                    .map(|(_, r)| *r)
                    .unwrap_or_else(|| panic!("no “{needle}” at {}×{}: {targets:?}", size.x, size.y))
            };
            let title = clipped_words_at(&mut app, &ctx, size)
                .into_iter()
                .find(|(text, r)| text == "All files" && r.min.x >= LEFT_W)
                .map(|(_, r)| r)
                .expect("the view title is drawn");
            let tile = at("Tile");
            let sort = at("Sort");
            // The title and its facts never run under the controls of the ribbon.
            assert!(
                title.min.x >= LEFT_W && title.max.x <= size.x,
                "the title leaves the content panel at {}×{}: {title:?}",
                size.x,
                size.y
            );
            // The controls stand in the content panel: not under the left panel, not past the edge.
            for (what, r) in [("tile", tile), ("sort", sort)] {
                assert!(
                    r.min.x >= LEFT_W && r.max.x <= size.x,
                    "the ribbon's {what} left the content panel at {}×{}: {r:?}",
                    size.x,
                    size.y
                );
            }
            // One row while the title and the controls fit with `RIBBON_ROW_GAP` to spare: it
            // holds at every wide window and never at the narrowest one.
            let same_row = title.max.y > tile.min.y && title.min.y < tile.max.y;
            if size.x >= 1240.0 {
                assert!(
                    same_row,
                    "at {}×{} the ribbon must be one row: {title:?} {tile:?}",
                    size.x, size.y
                );
                assert!(
                    tile.min.x - title.max.x >= super::RIBBON_ROW_GAP - 40.0,
                    "the title runs into the controls at {}×{}: {title:?} {tile:?}",
                    size.x,
                    size.y
                );
            }
            // The layout switch ("Flat / By months") leaves the row for the "Sort" menu at the
            // narrowest window: the smaller group still fits, the full one does not.
            let flat = targets.iter().find(|(text, _)| text == "Flat");
            if size.x <= 700.0 {
                assert!(
                    flat.is_none(),
                    "at {}×{} the layout switch still takes the row",
                    size.x,
                    size.y
                );
            } else if size.x >= 1240.0 {
                assert!(
                    flat.is_some(),
                    "at {}×{} the layout switch disappeared",
                    size.x,
                    size.y
                );
            }
            // A longer title wraps the ribbon at the narrowest window: the controls take a second
            // row and the row of the title is the `HEAD_ROW_H` band.
            if size.x <= 700.0 {
                app.view = View::Dupes;
                let words = clipped_words_at(&mut app, &ctx, size);
                let dupes_targets = targets_at(&mut app, &ctx, size);
                let title = words
                    .iter()
                    .find(|(text, r)| text == "Duplicates & series" && r.min.x >= LEFT_W)
                    .map(|(_, r)| *r)
                    .expect("the title of the duplicates screen");
                let tile = dupes_targets
                    .iter()
                    .find(|(text, _)| text == "Tile")
                    .map(|(_, r)| *r)
                    .expect("the cell views of the duplicates screen");
                assert!(
                    title.max.y <= tile.min.y,
                    "at {}×{} the controls must take a second row: title {title:?}, tile {tile:?}",
                    size.x,
                    size.y
                );
                assert!(
                    tile.max.y - title.min.y <= HEAD_ROW_H + 32.0,
                    "the wrapped ribbon is taller than its two rows at {}×{}: {tile:?} {title:?}",
                    size.x,
                    size.y
                );
                app.view = View::Grid;
            }
            // The card keeps a panel of its own only above 1200 px: under it, the card moves into
            // the left panel, where it lies in the scrolling part of the panel.
            let card = clipped_words_at(&mut app, &ctx, size)
                .into_iter()
                .find(|(text, _)| text == "File details")
                .map(|(_, r)| r);
            match card {
                Some(r) => assert!(
                    size.x >= super::DETAILS_MIN_W && r.min.x > LEFT_W,
                    "at {}×{} the card is drawn outside the right panel: {r:?}",
                    size.x,
                    size.y
                ),
                None => assert!(
                    size.x < super::DETAILS_MIN_W,
                    "at {}×{} the right panel with the card disappeared: {size:?}",
                    size.x,
                    size.y
                ),
            }
        }

        // A 600 px window scrolls the whole left panel: the pinned part is reachable, not clipped.
        app.settings.lang = i18n::Lang::En;
        let short = egui::vec2(700.0, 600.0);
        let mut clock = 0.0;
        let top = scrolled_panel_at(&mut app, &ctx, &mut clock, 0.0, short);
        assert!(
            top.iter().any(|(text, _)| text == "WORKING CATALOG"),
            "the catalog block is not drawn at 700×600: {top:?}"
        );
        let down = scrolled_panel_at(&mut app, &ctx, &mut clock, 1.0, short);
        let words: Vec<&String> = down.iter().map(|(text, _)| text).collect();
        assert!(
            words.iter().any(|t| t.starts_with("No preview"))
                || words.iter().any(|t| t.starts_with("No date")),
            "the filter chips of the left panel are unreachable at 700×600: {down:?}"
        );
        assert!(
            !words.iter().any(|t| *t == "WORKING CATALOG"),
            "the panel did not scroll as a whole at 700×600: {down:?}"
        );

        // Every dialog fits the smallest window and keeps its words inside.
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-narrow-dialogs.db"));
        app.items = m17_rows();
        app.settings.lang = i18n::Lang::En;
        let size = egui::vec2(700.0, 600.0);
        app.settings_open = true;
        assert_dialog_fits(&mut app, size, "settings", |app, c| app.settings_modal(c));
        app.settings_open = false;
        app.roots_open = true;
        assert_dialog_fits(&mut app, size, "folders", |app, c| app.roots_modal(c));
        app.roots_open = false;
        app.picker_open = true;
        assert_dialog_fits(&mut app, size, "picker", |app, c| app.picker_modal(c));
        app.picker_open = false;
        app.storage_confirm = Some(StorageAction::Thumbs);
        assert_dialog_fits(&mut app, size, "storage", |app, c| app.storage_modal(c));
        app.storage_confirm = None;
        app.album_dialog = Some(AlbumDialog::New);
        assert_dialog_fits(&mut app, size, "album", |app, c| app.album_modal(c));
        app.album_dialog = None;
        app.export_open = true;
        assert_dialog_fits(&mut app, size, "export", |app, c| app.export_modal(c));
        app.export_open = false;
        app.trash_confirm = true;
        assert_dialog_fits(&mut app, size, "trash", |app, c| app.trash_modal(c));
        app.trash_confirm = false;
        app.album_pick = Some(super::AlbumPick {
            files: vec![1],
            target: 0,
            new_name: String::new(),
            filter: String::new(),
        });
        assert_dialog_fits(&mut app, size, "album pick", |app, c| app.album_pick_modal(c));
        app.album_pick = None;
        app.limited_open = true;
        app.tools_missing = vec![tools::Tool::Ffmpeg];
        assert_dialog_fits(&mut app, size, "limited feature", |app, c| app.limited_modal(c));
        app.limited_open = false;
    }

    /// A dialog is a card inside the window: at 700×600 it is at most the window minus the margins
    /// and every word of it stays within (M26.6).
    fn assert_dialog_fits(
        app: &mut App,
        size: egui::Vec2,
        what: &str,
        draw: impl Fn(&mut App, &egui::Context),
    ) {
        let ctx = egui::Context::default();
        let (card, words) = modal_card(app, &ctx, size, draw);
        let win = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let card = card.unwrap_or_else(|| panic!("the {what} dialog is not a card"));
        assert!(
            win.contains_rect(card),
            "the {what} dialog leaves the window: {card:?}"
        );
        assert!(
            card.width() <= size.x - super::DIALOG_MARGIN,
            "the {what} dialog is wider than the window minus the margins: {card:?}"
        );
        for (text, r) in &words {
            assert!(
                win.contains_rect(*r),
                "the {what} dialog paints “{text}” outside the window: {r:?}"
            );
        }
        for i in 0..words.len() {
            for j in (i + 1)..words.len() {
                assert!(
                    !strict_overlap(&words[i], &words[j]),
                    "the {what} dialog: “{}” {:?} overlaps “{}” {:?}",
                    words[i].0,
                    words[i].1,
                    words[j].0,
                    words[j].1
                );
            }
        }
    }

    /// M26.20: the left of the top bar carries the logo itself — a 24 px picture, not the drawn
    /// "photo library" glyph — and it is painted in the accent of the theme that is on: `#f59e0b`
    /// on the dark palette, `#b45309` on the light one. One asset, two colours.
    ///
    /// A textured picture is a `Rect` with a brush in this egui, and its tint is the rect's fill,
    /// so the theme's decision is read back from the shape itself.
    #[test]
    fn the_top_bar_carries_the_logo_in_the_accent_of_the_theme() {
        for (mode, accent) in [
            (db::ThemeMode::Dark, super::DARK.accent),
            (db::ThemeMode::Light, super::LIGHT.accent),
        ] {
            let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-mark.db"));
            app.settings.theme = mode;
            let ctx = egui::Context::default();
            super::style(&ctx);
            assert!(
                app.mark_texture(&ctx).is_some(),
                "{mode:?}: the 24 px mark does not decode"
            );
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1240.0, 840.0),
                )),
                ..Default::default()
            };
            let mut frame = eframe::Frame::_new_kittest();
            // The palette is applied to the context while the frame is already built, so the theme
            // of the first frame is the previous one: the second frame is the one that is drawn in
            // the colour the settings asked for.
            for _ in 0..2 {
                let out = ctx.run_ui(raw.clone(), |ui| eframe::App::ui(&mut app, ui, &mut frame));
                out.drop_without_applying_deltas();
            }
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut app, ui, &mut frame));
            let mut pictures = Vec::new();
            for c in &out.shapes {
                collect_pictures(&c.shape, &mut pictures);
            }
            out.drop_without_applying_deltas();
            let (mark, _texture, tint) = pictures
                .iter()
                .find(|(r, _, _)| {
                    (r.width() - super::BRAND_MARK).abs() < 0.5
                        && (r.height() - super::BRAND_MARK).abs() < 0.5
                        && r.left() < 40.0
                        && r.top() < super::TOP_H
                })
                .map(|(r, tex, tint)| (*r, *tex, *tint))
                .unwrap_or_else(|| panic!("{mode:?}: no {0} px picture in the top bar", super::BRAND_MARK));
            assert!(mark.left() < 12.0, "{mode:?}: the logo is not at the left: {mark:?}");
            assert_eq!(
                tint, accent,
                "{mode:?}: the logo is not painted in the accent of the theme"
            );
        }
    }

    /// Every drawn word with its box: a word that does not fit its button is a defect the strings
    /// alone cannot show (M26.20).
    fn text_rects(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_owned(),
                egui::Rect::from_min_size(t.pos, t.galley.size()),
            )),
            egui::Shape::Vec(v) => {
                for s in v {
                    text_rects(s, out);
                }
            }
            _ => {}
        }
    }

    /// One frame of the window with the box of every word and every rectangle.
    fn window_frame_rects(
        app: &mut App,
        ctx: &egui::Context,
        size: egui::Vec2,
    ) -> (Vec<(String, egui::Rect)>, Vec<egui::Rect>) {
        super::style(ctx);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let mut texts = Vec::new();
        let mut rects = Vec::new();
        for c in &out.shapes {
            text_rects(&c.shape, &mut texts);
            collect_rect_bounds(&c.shape, &mut rects);
        }
        out.drop_without_applying_deltas();
        (texts, rects)
    }

    /// M26.20: the "keep" target of a duplicate fits its word in both languages and in both cell
    /// views, and the digits at the right of a list row never land under it. Before the fix the
    /// Russian word wrapped onto two lines inside a 20 px button (45.6×30 px of text in a
    /// 70×20 px box) and "320×240" was drawn at 8 px from the edge, on top of the button's word.
    #[test]
    fn the_keep_target_fits_its_word_and_keeps_the_digits_clear() {
        for (lang, word) in [(i18n::Lang::En, "keep"), (i18n::Lang::Ru, "оставить")] {
            for style in [db::CellStyle::List, db::CellStyle::Tiles] {
                let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-keep.db"));
                let mut a = file_row(1, "image", "a.jpg");
                let mut b = file_row(2, "image", "b.jpg");
                a.sha256 = "same".into();
                b.sha256 = "same".into();
                app.items = vec![a, b];
                app.groups = crate::dupes::find_groups(&app.items, 6);
                app.settings.lang = lang;
                app.settings.cell_style = style;
                app.view = View::Dupes;
                let ctx = egui::Context::default();
                let (texts, rects) = window_frame_rects(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
                let keep: Vec<_> = texts.iter().filter(|(t, _)| t == word).map(|(_, r)| *r).collect();
                assert!(!keep.is_empty(), "{lang:?}/{style:?}: no “{word}” on the screen");
                for r in &keep {
                    // One line, and inside its own button: a box of 20 px cannot hold two.
                    assert!(r.height() <= 16.0, "{lang:?}/{style:?}: the word wraps: {r:?}");
                    let btn = rects
                        .iter()
                        .filter(|f| f.contains(r.center()) && (f.height() - 20.0).abs() < 1.0)
                        .max_by(|a, b| a.width().total_cmp(&b.width()))
                        .copied()
                        .unwrap_or_else(|| panic!("{lang:?}/{style:?}: no button under {r:?}"));
                    assert!(
                        r.width() < btn.width() && r.height() < btn.height(),
                        "{lang:?}/{style:?}: “{word}” {r:?} does not fit its button {btn:?}"
                    );
                }
                if style == db::CellStyle::List {
                    // The digits of the row keep to the left of the button's edge.
                    let left = keep.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
                    for (t, r) in texts.iter().filter(|(t, _)| t == "320×240") {
                        assert!(
                            r.right() <= left,
                            "{lang:?}: “{t}” {r:?} runs under the button that starts at {left}"
                        );
                    }
                }
            }
        }
    }

    /// The window carries the logo (M26.19): the embedded PNG is a square RGBA image, and a missing
    /// or broken asset would leave the window without an icon instead of failing the start.
    #[test]
    fn the_window_icon_is_the_embedded_logo() {
        let icon = super::window_icon().expect("the logo in assets/ decodes");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }
}
