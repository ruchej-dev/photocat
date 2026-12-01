//! The frame metrics and the borrow pattern of the grid (docs/UI.md § Layout).
//!
//! The numbers here are the contract of the window: a screen reads them, it never writes a
//! literal of its own. `Cells` is how a cell of the grid borrows the texture cache while it draws.

use photocat_data::db;
use photocat_core::i18n;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

/// The playback row under the frame in the full screen: 32 px of icon buttons and the 6 px egui
/// puts before the row.
pub(crate) const VIEWER_PLAYER_H: f32 = 38.0;


/// The series strip under the frame: the air, the caps label with the day and the 64×48 thumbnail
/// row (measured 80 px, the budget keeps 7 px for the label's line height).
pub(crate) const VIEWER_SERIES_H: f32 = 87.0;


/// The biggest scale of the full screen: "1:1" on a 1920 px frame asks for more than 100 %.
pub(crate) const MAX_ZOOM: f32 = 8.0;


/// How long the controls of the system full screen stay after a moving pointer or a key (M39.2):
/// the frame alone is the screen, so the transport goes away by itself.
pub(crate) const VIEWER_OVERLAY_S: std::time::Duration = std::time::Duration::from_millis(2500);


/// The thumbnail of the series strip: 64×48, the position in the corner.
pub(crate) const SERIES_THUMB_W: f32 = 64.0;


pub(crate) const SERIES_THUMB_H: f32 = 48.0;


/// How many neighbours the series strip holds: a window around the current file, so the strip
/// needs no scroll area of its own.
pub(crate) const SERIES_WINDOW: usize = 16;


/// Layout metrics: change only together with docs/UI.md.
pub(crate) const LEFT_W: f32 = 260.0;


/// The gap between tiles — 10 px from the mock-up (`gap-2.5`), not the former 2 px.
pub(crate) const TILE_GAP: f32 = 10.0;


/// The caption strip under a preview: the name and the date in monospaced digits.
pub(crate) const CELL_CAPTION_H: f32 = 22.0;


/// The height of a navigation item and of a filter row.
pub(crate) const NAV_H: f32 = 28.0;


/// The icon of a navigation row and of a settings section (M22.8).
pub(crate) const NAV_ICON: f32 = 14.0;


pub(crate) const RIGHT_W: f32 = 280.0;


/// The header band of the right panel and the air around the file card: the mock-up's 44 px
/// `h-11` row and its `p-3.5` (M22.16).
pub(crate) const PANEL_HEAD_H: f32 = 44.0;


pub(crate) const PANEL_PAD: f32 = 12.0;


/// The top bar is 32 px and the bottom one 28 px — mock-up metrics, not a matter of taste. The
/// strip is one row of exactly `TOP_H` logical points at every scale (M26.4): a pass row or the
/// reminder adds height under that row and never changes it.
pub(crate) const TOP_H: f32 = 32.0;


pub(crate) const STATUS_H: f32 = 28.0;


/// The search well of the top bar: 28 px inside the 32 px strip, so the row keeps 2 px of air
/// above and below it and nothing can grow the strip.
pub(crate) const SEARCH_H: f32 = 28.0;


/// The "Tiles" pill: 26 px — the height of an action button, a little shorter than the well.
pub(crate) const PILL_H: f32 = 26.0;


/// The search field of the top bar is never wider than the mock-up's `max-w-xl` (576 px);
/// below that it takes the room between the mark and the tools.
// The mock-up's `max-w-xl` gave the search field 576 px; the state pill left the top strip in
// M25.8 and its ~70 px went to the field, so the cap grew with it (measured with "Synced").
pub(crate) const SEARCH_MAX_W: f32 = 646.0;


/// The "Tiles" slider of the top bar: the mock-up's compact pill, not the whole panel width.
pub(crate) const TILE_SLIDER_W: f32 = 84.0;


/// The mark at the left of the top bar (M26.20): the logo itself, 24 px — the size the strokes of
/// `assets/photocat-mark-24.png` were tuned for. It was 20 px of a drawn glyph before.
pub(crate) const BRAND_MARK: f32 = 24.0;


/// The air between the mark and the word `photocat` beside it.
pub(crate) const BRAND_GAP: f32 = 6.0;


/// The row of the content panel above the grid: the mock-up's `h-11`.
pub(crate) const RIBBON_H: f32 = 44.0;


/// The height of a year chip in the left panel's cloud (M25.2): a tag chip is 20 px, a year is
/// 18 px, and the cloud stays dense enough to be seen without a scroll.
pub(crate) const YEARS_CHIP_H: f32 = 18.0;


/// Below this window width the details move into the left panel: the grid needs 4 columns.
pub(crate) const DETAILS_MIN_W: f32 = 1200.0;


/// The least air between the title of the view and the controls of the ribbon (M26.6): while the
/// two fit with it, the ribbon keeps one row; without it the controls take a second row. Measured:
/// the title and the full group keep one row down to an 836 px window in English and 984 px in
/// Russian; without the layout switch — down to 675 and 793 px.
pub(crate) const RIBBON_ROW_GAP: f32 = 24.0;


/// The first row of a wrapped ribbon: the name of the view and its facts (M26.6).
pub(crate) const HEAD_ROW_H: f32 = 24.0;


/// What a dialog must leave of the window: the margin of the modal on both sides (`DIALOG_MARGIN`)
/// and the padding its card adds — the 16 px of `dialog_frame` and its 1 px line, both sides.
pub(crate) const DIALOG_MARGIN: f32 = 48.0;


pub(crate) const DIALOG_FRAME_PAD: f32 = 34.0;


/// The part of the left panel that is pinned above its scroll (the catalog pill, navigation, the two
/// filter rows and the threshold). Below it the whole panel scrolls, so a short window never clips
/// it (M26.6): the threshold's block ends at 627 px on the corpus (M26.7, the pill took 33 px less
/// than the old field and its two buttons).
pub(crate) const LEFT_PIN_H: f32 = 670.0;


/// The catalog pill of the left panel (M26.7, after `photocat_1`): the 28 px icon well in the
/// mock-up's `p-2` — 6 px of air keeps it on the 4 px grid.
pub(crate) const CATALOG_WELL: f32 = 28.0;


pub(crate) const CATALOG_PAD: f32 = 6.0;


pub(crate) const CATALOG_H: f32 = CATALOG_WELL + 2.0 * CATALOG_PAD;


/// The gap inside the calendar grids: between the month cards of the year layer and between the
/// day cells of the month and week layers (the mock-up's `gap-1.5` / `gap-2`).
pub(crate) const CAL_GAP: f32 = 6.0;


/// A month card of the year layer: the header, the cover and the footer with the volume and the size.
pub(crate) const CAL_CARD_H: f32 = 92.0;


/// A day cell of the month layer: the number, the counter, up to three previews and the volume bar.
#[allow(dead_code)] // the day and week layers of M25.11.
pub(crate) const CAL_DAY_H: f32 = 96.0;


/// The kind of a click on a tile (M18): Ctrl adds or removes, Shift takes a range in grid order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickClick {
    Plain,
    Toggle,
    Range,
}


pub(crate) struct Cells<'a> {
    /// The background of the parent under a tile (the grid canvas or a duplicate-group card).
    pub(crate) bg: egui::Color32,
    /// How the files are shown: the mock-up tile, rows by proportion or a list (M22).
    pub(crate) cell_style: db::CellStyle,
    /// A day strip in the calendar: every row falls on one date, so the caption shows the time
    /// instead of the date — the only thing that tells the snapshots of a day apart (M22.5).
    pub(crate) time_only: bool,
    pub(crate) textures: &'a mut HashMap<i64, egui::TextureHandle>,
    pub(crate) missing: &'a mut HashSet<i64>,
    pub(crate) thumbs_dir: &'a Path,
    pub(crate) selected: Option<i64>,
    /// The multi-select (M18): the marked tiles get an outline and a check mark without hovering.
    pub(crate) picked: &'a BTreeSet<i64>,
    /// A click on a tile with the kind of the click (Ctrl/Shift) — `App` decides.
    pub(crate) clicked: Option<(i64, PickClick)>,
    /// A double click is the full-screen viewer.
    pub(crate) open_clicked: Option<i64>,
    /// Show the "keep" button on the tile (the "Duplicates" view).
    pub(crate) show_keep: bool,
    /// "Keep" was pressed on a file — apply the decision to its group.
    pub(crate) keep_clicked: Option<i64>,
    /// The "Trash" view: a "restore" button and a "in the trash" mark on the tile.
    pub(crate) trash_mode: bool,
    pub(crate) restore_clicked: Option<i64>,
    /// The tile size, px: set by the slider in the left panel.
    pub(crate) tile: f32,
    /// The interface language: the captions on a tile ("no date", "spare") go through `t()`.
    pub(crate) lang: i18n::Lang,
    /// How many new textures to decode per frame: the rest on the next frame, otherwise fast
    /// scrolling runs into JPEG decoding on the UI thread.
    pub(crate) budget: usize,
    /// Whether hovering a tile shows its large preview and the path (M38.2, `settings.hover_preview`).
    /// Off by default: the preview covered the neighbours.
    pub(crate) hover_preview: bool,
    /// A word the tile's context menu put in the status line, or the failure of a press (M38.2):
    /// `true` means the danger tone. `App` applies it after the frame, like every other press.
    pub(crate) notice: Option<(bool, String)>,
}
