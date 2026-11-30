//! The drawn geometry of the interface (M22.8): the icons and the marks that paint them.
//!
//! photocat bundles no icon font and no image: a glyph is a few lines and circles of the painter,
//! so the binary does not grow and an icon always stands next to its word (docs/UI.md § Icons).

use photocat_data::db::FileRow;
use photocat_core::i18n::{self, t};
use crate::theme::theme;

mod brush;
mod files;
mod player;
mod shell;
mod views;

/// A geometric icon of the window (M22.8). The names are the mock-up's Material Symbols, the
/// shapes are drawn by the painter: photocat bundles no icon font and no image, the binary does
/// not grow, and an icon always stands next to its word (docs/UI.md § Icons). The playback signs
/// (`Play`, `Pause`, `Prev`, `Next`, `Volume`) were the first of them and keep their geometry.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    // Actions of the shell.
    Search,
    Close,
    Settings,
    DockToRight,
    Folder,
    FolderSpecial,
    CreateNewFolder,
    Sync,
    Refresh,
    // The map of the application.
    PhotoLibrary,
    Photo,
    Videocam,
    CollectionsBookmark,
    CalendarMonth,
    CalendarToday,
    Face,
    BurstMode,
    Verified,
    // Views and lists.
    Apps,
    GridView,
    ViewAgenda,
    ViewList,
    Sort,
    // Words that repeat everywhere.
    Add,
    Remove,
    Edit,
    MoveTo,
    ContentCopy,
    Download,
    Upload,
    Check,
    CheckCircle,
    // The face tile: an empty tick circle and a head with a slash (M22.26).
    Pick,
    NotHim,
    Delete,
    Restore,
    Stop,
    ArrowUp,
    ArrowDown,
    ArrowBack,
    ChevronLeft,
    ChevronRight,
    // The full screen and the files.
    ZoomIn,
    ZoomOut,
    FitScreen,
    OneToOne,
    Rotate,
    OpenInNew,
    Info,
    Warning,
    Location,
    Slideshow,
    TextFields,
    Preview,
    CompareArrows,
    Description,
    // Sections of the settings and the model.
    Psychology,
    Label,
    Inventory,
    Terminal,
    AutoAwesome,
    Calculate,
    Cleaning,
    // The player.
    Prev,
    Next,
    Play,
    Pause,
    Volume,
}


/// The stroke of a drawn icon. Not 1 px: a 1 px line of accent would be read as a selection
/// frame by the calendar check, and it is too thin to see at 14 px.
pub(crate) const ICON_W: f32 = 1.5;

/// An icon button of the playback bar: 32 px, the tooltip is mandatory.
pub(crate) fn icon_button(ui: &mut egui::Ui, icon: Icon, size: f32, hint: &str) -> egui::Response {
    icon_button_tone(ui, icon, size, None, hint)
}


/// The geometry of an icon: `s` is half the height of the shape, `c` its centre.
pub(crate) fn paint_icon(p: &egui::Painter, c: egui::Pos2, s: f32, icon: Icon, color: egui::Color32) {
    brush::Brush::new(p, c, s, color).paint(icon);
}

/// The big play button in the centre of a video frame: before the start it is visible that
/// this is a video and not a photo, and one click starts it.
pub(crate) fn paint_play_overlay(ui: &egui::Ui, area: egui::Rect, lang: i18n::Lang) {
    let center = area.center();
    let p = ui.painter();
    let plate = egui::Rect::from_center_size(center, egui::vec2(76.0, 76.0));
    p.rect_filled(plate, 4.0, egui::Color32::from_black_alpha(150));
    p.rect_stroke(
        plate,
        4.0,
        egui::Stroke::new(2.0, egui::Color32::from_gray(235)),
        egui::StrokeKind::Inside,
    );
    paint_icon(
        p,
        center + egui::vec2(2.0, 0.0),
        20.0,
        Icon::Play,
        egui::Color32::from_gray(235),
    );
    // A caption on a backing plate: over a light frame the text is unreadable otherwise.
    let galley = p.layout_no_wrap(
        t(lang, "video · press ▶ to play").into(),
        egui::FontId::proportional(12.0),
        egui::Color32::from_gray(235),
    );
    let pos = egui::pos2(area.left() + 8.0, area.bottom() - 8.0 - galley.size().y);
    let bg = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(4.0, 2.0));
    p.rect_filled(bg, 4.0, egui::Color32::from_black_alpha(130));
    p.galley(pos, galley, egui::Color32::from_gray(235));
}


/// The restore target of the trash: a round 24 px icon target on a tile or a row. The owner
/// asked for an icon instead of the word (M22.27, after the face targets of M22.26); the word
/// lives in the hint, so the action stays findable without a legend.
pub(crate) fn restore_icon(
    ui: &mut egui::Ui,
    f: &FileRow,
    rect: egui::Rect,
    lang: i18n::Lang,
) -> egui::Response {
    tile_icon_target(
        ui,
        egui::Id::unique(("restore", f.id)),
        rect,
        Icon::Restore,
        false,
        t(lang, "Restore: back into the usual views — the file was untouched on disk"),
    )
}

pub(crate) fn icon_button_tone(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    tone: Option<egui::Color32>,
    hint: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    #[cfg(test)]
    crate::app::note_target(hint, rect.intersect(ui.clip_rect()), resp.enabled());
    let resp = resp
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let visuals = ui.style().interact(&resp);
    ui.painter().rect_filled(rect, 4.0, visuals.bg_fill);
    paint_icon(
        ui.painter(),
        rect.center(),
        size * 0.30,
        icon,
        tone.unwrap_or(visuals.fg_stroke.color),
    );
    resp
}

/// A round icon target over a tile: the tick circle, the "not him" slash and the trash's restore
/// glyph. The scrim keeps the glyph readable on any crop; the picked state takes the accent fill
/// (M22.26).
pub(crate) fn tile_icon_target(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    icon: Icon,
    active: bool,
    hint: &str,
) -> egui::Response {
    let resp = ui
        .interact(rect, id, egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    if ui.is_rect_visible(rect) {
        let th = theme(ui);
        let bg = if active {
            th.accent
        } else if resp.hovered() {
            egui::Color32::from_black_alpha(200)
        } else {
            egui::Color32::from_black_alpha(150)
        };
        ui.painter()
            .circle_filled(rect.center(), rect.width() * 0.5, bg);
        let color = if active {
            th.on_accent
        } else {
            egui::Color32::WHITE
        };
        paint_icon(ui.painter(), rect.center(), rect.width() * 0.30, icon, color);
    }
    resp
}
