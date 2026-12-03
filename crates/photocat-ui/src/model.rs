//! The vocabulary of a window (M27.6, step 6g): what a screen shows — the view, the kind and the
//! year filters, the pick scope, the album dialog's payload, the settings tabs — and the reply
//! types the background passes send back. `app.rs` re-exports them, so no call site changed.

use photocat_data::db;
use photocat_ml::embed;
use photocat_ml::faces;
use photocat_core::i18n::{self, t};
use photocat_ml::ocr;
use photocat_data::recycle;
use crate::frame::PickClick;
use crate::icon::Icon;
use anyhow::Result;

pub(crate) type SearchReply = Result<(embed::Model, Vec<(i64, f32)>, f32)>;
pub(crate) type EmbedReply = Result<(embed::EmbedStats, embed::RetagStats)>;
pub(crate) type OcrReply = Result<ocr::Stats>;
pub(crate) type TrashReply = Result<recycle::Report>;
pub(crate) type PhotoReply = (i64, Result<(usize, usize, Vec<u8>)>);

/// The answer of the background save of a group's name (M29.3): the name that was sent and the
/// matching step that follows it in the same thread.
pub(crate) struct FaceNameReply {
    pub(crate) label: String,
    pub(crate) result: Result<faces::MatchReport>,
}

pub(crate) enum FaceReply {
    Scan(Result<faces::Stats>),
    Cluster(Result<faces::ClusterStats>),
    /// Only the matching step (M26.17): the proposals for the named people, no rebuild.
    Match(Result<faces::MatchReport>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum View {
    /// The window opens on the grid: the set `PickScope::default()` starts from.
    #[default]
    Grid,
    Albums,
    Dupes,
    Calendar,
    Faces,
    Trash,
    Integrity,
}

/// The format in the grid: everything, photos only, video only (M16). One notion of "filter"
/// lives in the "Filter" section of the left panel and is repeated by a chip above the grid.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum KindFilter {
    #[default]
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
pub(crate) enum StorageAction {
    /// The profile this install renders into (M33.1).
    Thumbs,
    /// Every profile of the preview cache.
    ThumbsAll,
    Faces,
    Index,
    Compact,
}

/// The passes the top strip reports, one row each (M29.4). The list is the order of the progress
/// rows, so a reason names the pass the owner sees first, and every pass has one place that names
/// it: the status bar, the progress row and a blocked action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PassKind {
    Index,
    Clip,
    Ocr,
    People,
    Trash,
    Export,
    Integrity,
    Compact,
}

impl PassKind {
    /// The word of the pass: the same string in the status bar, on its progress row and in the
    /// reason of an action it blocks.
    pub(crate) fn label(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                PassKind::Index => "Indexing",
                // The model names are not translated: they are the model's own words.
                PassKind::Clip => "CLIP",
                PassKind::Ocr => "OCR",
                PassKind::People => "People",
                PassKind::Trash => "Trash",
                PassKind::Export => "Export",
                PassKind::Integrity => "Integrity",
                PassKind::Compact => "Compact",
            },
        )
    }

    /// The noun its progress counts, so the reason of a blocked action reads like the pass row.
    /// `None` for the compaction: `VACUUM` reports no count.
    pub(crate) fn noun(self) -> Option<&'static str> {
        match self {
            PassKind::People => Some("photo"),
            PassKind::Compact => None,
            _ => Some("file"),
        }
    }

    /// Whether the top strip offers a "Stop" for this pass. `VACUUM` cannot be stopped once it
    /// started (M26.8), so a reason never promises it.
    pub(crate) fn stoppable(self) -> bool {
        self != PassKind::Compact
    }
}

/// An action a running pass makes unavailable (M29.4): the database is writable during a run since
/// M29.1, so this list is short and every item writes what a pass is writing at that moment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BusyAction {
    /// `VACUUM` rebuilds the database file: every pass holds it for the length of the run.
    Compact,
    /// The previews: the index writes them and their `thumb` column.
    ClearPreviews,
    /// The face crops and the face rows: the index wipes the rows of a changed file and the
    /// People pass writes them.
    ClearFaces,
    /// The groups: rebuilt from the faces the index and the People pass are changing.
    RebuildGroups,
}

impl StorageAction {
    /// The blocked action this confirmation would perform (M29.4): the compaction holds the file,
    /// the two cleanings write what a pass is writing. The reset of the index has no guard — it is
    /// not one of the four, and its own confirmation says what it drops.
    pub(crate) fn busy(self) -> Option<BusyAction> {
        match self {
            StorageAction::Compact => Some(BusyAction::Compact),
            StorageAction::Thumbs | StorageAction::ThumbsAll => Some(BusyAction::ClearPreviews),
            StorageAction::Faces => Some(BusyAction::ClearFaces),
            StorageAction::Index => None,
        }
    }
}

impl BusyAction {
    /// Which passes make this action wait. The reason names the first of them that runs, in the
    /// order of the progress rows.
    pub(crate) fn blocked_by(self, pass: PassKind) -> bool {
        // The compaction holds the whole database file, so it stands in the way of every one of
        // the four; the rest names the pass that writes the same rows.
        match self {
            BusyAction::Compact => true,
            BusyAction::ClearPreviews => {
                matches!(pass, PassKind::Index | PassKind::Compact)
            }
            BusyAction::ClearFaces | BusyAction::RebuildGroups => {
                matches!(pass, PassKind::Index | PassKind::People | PassKind::Compact)
            }
        }
    }
}

/// The textures for the full screen: the current frame, the thumbnail and the previous sharp frame.
pub(crate) struct ViewerTextures<'a> {
    pub(crate) full: Option<&'a (i64, egui::TextureHandle)>,
    pub(crate) preview: Option<&'a egui::TextureHandle>,
    pub(crate) stale: Option<&'a egui::TextureHandle>,
    /// A frame of the built-in player: while it exists it matters more than the still photo.
    pub(crate) video: Option<&'a egui::TextureHandle>,
    /// Video on pause: the frame is there, but the centre needs a ▶ button.
    pub(crate) paused: bool,
}

/// What the full screen draws this frame: the frame itself, the turn of the view and the faces
/// over it (M22.7).
pub(crate) struct ViewerFrame<'a> {
    pub(crate) textures: ViewerTextures<'a>,
    /// The turn of the view by 90° steps: 0, 90, 180 or 270 degrees clockwise.
    pub(crate) rot: u8,
    /// The faces of the file; empty until the face model has seen it.
    pub(crate) faces: &'a [db::FaceBox],
}

/// The full-screen viewer: one photo over the whole grid, with a slideshow and text.
#[derive(Clone)]
pub(crate) struct Viewer {
    pub(crate) ids: Vec<i64>,
    pub(crate) idx: usize,
    pub(crate) zoom: f32,
    /// The offset of the zoomed frame from the centre, in screen points. On a file change and
    /// at the "fit" scale it is zero, the frame is centred (docs/UI.md).
    pub(crate) pan: egui::Vec2,
    /// The view turned by 90° steps (M22.7): only the view turns, the file on disk is unchanged.
    pub(crate) rotation: u8,
    /// The file card next to the frame: off by default, the frame gets the whole width.
    pub(crate) inspector: bool,
    /// The boxes of the found faces are drawn only on demand: the "Show faces" tool (M22.28).
    pub(crate) show_faces: bool,
    /// The face picked in the frame: its photos are listed in the right panel. `None` — the
    /// panel is closed, and a click on the empty part of the frame closes it (M22.28).
    pub(crate) face_focus: Option<FaceFocus>,
    /// The day of the current file and its neighbours: the series strip under the frame. Computed
    /// on a file change, not every frame — it walks the whole list (M22.7).
    pub(crate) day: Option<String>,
    pub(crate) series: Vec<StripItem>,
    pub(crate) show_text: bool,
    pub(crate) slideshow: bool,
    pub(crate) interval_s: u64,
    /// The window is in the system full-screen mode while the viewer is open (M38.2): the frame
    /// covers the whole screen and the controls lie over its bottom edge (M39.2).
    pub(crate) fullscreen: bool,
    /// The controls of the system full screen are drawn until this moment (M39.2): a moving
    /// pointer, a key press or a pointer resting on them brings them back.
    pub(crate) overlay_until: std::time::Instant,
    /// Where the controls lay in the last drawn frame: the pointer resting on them keeps them.
    pub(crate) overlay_rect: Option<egui::Rect>,
    pub(crate) last_advance: std::time::Instant,
}

/// The face picked in the full screen (M22.28): its group and every photo that carries it. The
/// list is built once, on the click, and ordered by date — the panel is the story of one face.
#[derive(Clone)]
pub(crate) struct FaceFocus {
    /// The name of the group; empty while the group has no name.
    pub(crate) label: String,
    /// `None` while the face is not grouped yet: only the frame on screen is listed.
    pub(crate) cluster_id: Option<i64>,
    pub(crate) file_ids: Vec<i64>,
}

/// A neighbour in the series strip of the full screen: where it sits in the viewer order, the
/// file itself and its position inside its day (M22.7).
#[derive(Clone)]
pub(crate) struct StripItem {
    pub(crate) idx: usize,
    pub(crate) id: i64,
    pub(crate) thumb: Option<String>,
    pub(crate) video: bool,
    pub(crate) pos: usize,
}

/// The facts the “About” card reads once when it opens (M34.8): the sizes of the files the app
/// keeps, the schema version and the running binary. Dropped with the card, so a second visit
/// measures again; no archive folder is named here.
#[derive(Clone, Default)]
pub(crate) struct AboutFacts {
    /// The database file.
    pub(crate) db_bytes: u64,
    /// The whole cache folder (previews, faces, the models live inside it by default).
    pub(crate) cache_bytes: u64,
    /// The models folder, wherever it points.
    pub(crate) models_bytes: u64,
    pub(crate) schema: i64,
    pub(crate) binary: std::path::PathBuf,
}

/// A section of the "Settings" dialog: rare settings do not take the screen from the grid.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SettingsTab {
    General,
    Interface,
    Model,
    Index,
    Tags,
    Storage,
    Text,
    Tools,
}

impl SettingsTab {
    pub(crate) const ALL: [SettingsTab; 8] = [
        SettingsTab::General,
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
    pub(crate) fn icon(self) -> Icon {
        match self {
            SettingsTab::General => Icon::Info,
            SettingsTab::Interface => Icon::Settings,
            SettingsTab::Model => Icon::Psychology,
            SettingsTab::Index => Icon::FolderSpecial,
            SettingsTab::Tags => Icon::Label,
            SettingsTab::Storage => Icon::Inventory,
            SettingsTab::Text => Icon::TextFields,
            SettingsTab::Tools => Icon::Terminal,
        }
    }

    pub(crate) fn label(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                SettingsTab::General => "General",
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

/// The "add photos to an album" dialog (M22.20). It is the one path for adding a photo: from the
/// file card (one photo), from the selection of the grid (N photos) and from inside an album.
/// Nothing here opens a file: rows only.
pub(crate) struct AlbumPick {
    /// The files to add, in the order they were picked.
    pub(crate) files: Vec<i64>,
    /// The chosen target: 0 means "nothing chosen yet".
    pub(crate) target: i64,
    /// A new album at the root, made and filled by the same press. Empty means "use `target`".
    pub(crate) new_name: String,
    /// The filter of the album list inside the dialog.
    pub(crate) filter: String,
}

/// The vocabulary of the help card and the tour (M41), re-exported so a screen has one door.
pub(crate) use crate::model_help::*;

/// Which click means which action. Ctrl and Cmd are the same action: the owner is on Linux,
/// but the code does not lean on the OS.
pub(crate) fn pick_kind(mods: &egui::Modifiers) -> PickClick {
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
    pub(crate) fn matches(&self, taken_at: Option<&str>) -> bool {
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
pub(crate) struct VideoError {
    pub(crate) file_id: i64,
    pub(crate) path: String,
    pub(crate) reason: String,
}

/// The set of files the selection was made in: the view, the filter, the search, the order.
/// While it stays the same the selection lives; a change of any field clears it (M18), so
/// that an action does not touch files that are no longer on the screen.
/// The initial value is the state before the first frame: the grid, nothing filtered — the same
/// set `App::pick_scope_now` builds, so the literal of `App::new` stays one line.
#[derive(Clone, PartialEq, Default)]
pub(crate) struct PickScope {
    pub(crate) view: View,
    pub(crate) query: String,
    /// The catalog scope (M26.7): another catalog means another set of files.
    pub(crate) catalog: Option<String>,
    pub(crate) kind: KindFilter,
    pub(crate) tags: Vec<String>,
    pub(crate) year: Option<YearPick>,
    /// The two "missing" filters (M25.4): no date, no preview.
    pub(crate) no_date: bool,
    pub(crate) no_preview: bool,
    pub(crate) hits: Option<usize>,
    pub(crate) sort: db::GridSort,
    pub(crate) layout: db::GridLayout,
    /// The open album and the "All files" mode inside it (M19).
    pub(crate) album: Option<i64>,
    pub(crate) browse_all: bool,
}

/// The tooltip of the path/date field (M25.3): the filter is literal, and the content search lives
/// in another field. One source for the hint and the test.
pub(crate) const PATH_DATE_HINT: &str = "The field is literal: a case-insensitive part of the path or of the ISO date — “2024-05” finds May 2024, “vacation” finds a folder or a file with that word. A search by what is on the photo is in the top bar: “Semantic / By text”.";
/// The hint of the location row (M25.9): what the file knows and why half of the mock-up's row is
/// absent. A place name is not in a photograph.
pub(crate) const LOCATION_HINT: &str = "EXIF carries the coordinates only — a place name is not in the file. A name needs a reverse geocoder: the network is forbidden by §1 of AGENTS.md, and an offline data set is a new dependency and an ADR (docs/DECISIONS.md). The button copies the coordinates.";
/// The tooltips of the two archive buttons (M25.7): what a pass does and what it never touches. One
/// source for the window and the test.
pub(crate) const INDEX_HINT: &str = "Walk the folders and read only the new and changed files — the path, the size and the modification time decide. The pass computes the hash, the date, the dimensions, the sharpness and a preview of the chosen profile, and gives a video its cover through ffmpeg. It writes to the cache only — the database and the previews, never the archive — and it can be stopped and resumed.";

/// The tile order options and their words on the screen (M17). "Album order" is M19.
pub(crate) const GRID_SORTS: [(db::GridSort, &str); 4] = [
    (db::GridSort::DateDesc, "Date: newest first"),
    (db::GridSort::DateAsc, "Date: oldest first"),
    (db::GridSort::Name, "Name"),
    (db::GridSort::SizeDesc, "Size: largest first"),
];

pub(crate) fn sort_label(sort: db::GridSort, lang: i18n::Lang) -> &'static str {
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
pub(crate) fn cmp_date_none_last(
    a: Option<&str>,
    b: Option<&str>,
    desc: bool,
) -> std::cmp::Ordering {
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
