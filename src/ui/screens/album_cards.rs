//! The cards of the albums screen (M27.6): an album card and its list row.
//!
//! The cover is a mosaic of up to four previews; the counters, the facts and the date come from
//! the album node the DB returns.

use crate::db::{self, FileRow};
use crate::i18n::{self, t};
use crate::ui::frame::{Cells, TILE_GAP};
use crate::ui::icon::{paint_icon, Icon};
use crate::ui::image::{paint_thumb_as, ThumbFit};
use crate::ui::screens::grid::{list_meta_px, list_name_px};
use crate::ui::shell::chips::shorten;
use crate::ui::theme::{theme, RADIUS_CARD, RADIUS_CTRL};
use crate::ui::widgets::round_preview;
use std::collections::HashMap;

/// The date of an album card (M22.20): the day of the last change from the unix seconds the DB
/// keeps, "18.05.2024"; an empty or broken stamp prints nothing instead of a wrong date.
pub(crate) fn album_date(stamp: &str) -> String {
    stamp
        .trim()
        .parse::<i64>()
        .ok()
        .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
        .map(|t| t.with_timezone(&chrono::Local).format("%d.%m.%Y").to_string())
        .unwrap_or_default()
}

/// The size of an album card (M22.20, the mock-up's `photocat_3`): the width from the "Tiles"
/// slider, a 16:10 cover with 10 px of air, the name at 13 px and the facts in mono 10 — one card
/// model for every album and sub-album.
pub(crate) fn album_card_size(tile: f32) -> egui::Vec2 {
    const PAD: f32 = 10.0;
    let w = tile.clamp(100.0, 260.0);
    let cover = ((w - 2.0 * PAD) * 10.0 / 16.0).round();
    egui::vec2(w, PAD + cover + 8.0 + 18.0 + 4.0 + 14.0 + PAD)
}

/// A plate of text over a cover: the mock-up's badge. The background is a photograph, not the
/// theme, so the text keeps the one dimmed-frame tone of the window.
fn cover_badge(
    painter: &egui::Painter,
    anchor: egui::Pos2,
    align: egui::Align2,
    text: &str,
) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::monospace(10.0),
        egui::Color32::from_gray(235),
    );
    let size = galley.size() + egui::vec2(10.0, 4.0);
    let plate = align.anchor_size(anchor, size);
    painter.rect_filled(plate, RADIUS_CTRL, egui::Color32::from_black_alpha(150));
    painter.galley(
        egui::pos2(plate.left() + 5.0, plate.center().y - galley.size().y / 2.0),
        galley,
        egui::Color32::from_gray(235),
    );
}

/// The cells of an album cover (M22.21): one photo fills the frame, two split it into columns,
/// three give the first a half and the others the right stack, four a 2×2 mosaic. Never more than
/// `db::ALBUM_COVERS` cells, however many previews the album has.
pub(crate) fn cover_cells(rect: egui::Rect, n: usize) -> Vec<egui::Rect> {
    const GAP: f32 = 2.0;
    let n = n.min(db::ALBUM_COVERS);
    let half_w = (rect.width() - GAP) / 2.0;
    let half_h = (rect.height() - GAP) / 2.0;
    let left = rect.left();
    let right = left + half_w + GAP;
    let top = rect.top();
    let bottom = top + half_h + GAP;
    match n {
        0 => Vec::new(),
        1 => vec![rect],
        2 => vec![
            egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(half_w, rect.height())),
            egui::Rect::from_min_size(egui::pos2(right, top), egui::vec2(half_w, rect.height())),
        ],
        3 => vec![
            egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(half_w, rect.height())),
            egui::Rect::from_min_size(egui::pos2(right, top), egui::vec2(half_w, half_h)),
            egui::Rect::from_min_size(egui::pos2(right, bottom), egui::vec2(half_w, half_h)),
        ],
        _ => vec![
            egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(half_w, half_h)),
            egui::Rect::from_min_size(egui::pos2(right, top), egui::vec2(half_w, half_h)),
            egui::Rect::from_min_size(egui::pos2(left, bottom), egui::vec2(half_w, half_h)),
            egui::Rect::from_min_size(egui::pos2(right, bottom), egui::vec2(half_w, half_h)),
        ],
    }
}

/// The mosaic of an album cover (M22.21): up to four previews, each filling its cell whole (the
/// sides that do not fit are cut evenly, M22.29), the `canvas` showing through the 2 px seams and
/// the cut corners of the well, which `bg` restores. Returns how many previews were drawn.
pub(crate) fn paint_cover_mosaic(
    ui: &egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    covers: &[&FileRow],
    rect: egui::Rect,
    bg: egui::Color32,
) -> usize {
    let cells = cover_cells(rect, covers.len());
    let mut drawn = 0;
    for (f, cell) in covers.iter().zip(cells) {
        if paint_thumb_as(ui, ctx, cs, f, cell, ThumbFit::Filling) {
            drawn += 1;
        }
    }
    if drawn > 0 {
        round_preview(ui, rect, RADIUS_CTRL, bg, true);
    }
    drawn
}

/// An album card (M22.20, the mock-up's `photocat_3`): a `card`-tone card with a 16:10 canvas
/// cover — a mosaic of up to four previews of its photos, each filling its cell without margins
/// (M22.29), the count of files in the corner, the count of sub-albums in the other one,
/// the name at 13 px and "size · date" in mono 10. A click opens the album; the open album keeps
/// the accent frame and the accent name.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_album_cell(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    node: &db::AlbumNode,
    covers: &[&FileRow],
    tile: f32,
    open: bool,
    lang: i18n::Lang,
) -> bool {
    const PAD: f32 = 10.0;
    let th = theme(ui);
    let size = album_card_size(tile);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, RADIUS_CARD, th.card);
        // A 1 px line on every card — the accent one for the open album, the hovered one as well.
        let line = if open || resp.hovered() {
            th.accent
        } else {
            th.border
        };
        painter.rect_stroke(
            rect,
            RADIUS_CARD,
            egui::Stroke::new(if open { 2.0 } else { 1.0 }, line),
            egui::StrokeKind::Inside,
        );
        let cover_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + PAD, rect.top() + PAD),
            egui::vec2(size.x - 2.0 * PAD, size.y - 2.0 * PAD - 44.0),
        );
        painter.rect_filled(cover_rect, RADIUS_CTRL, th.canvas);
        let drawn = paint_cover_mosaic(ui, ctx, cs, covers, cover_rect, th.card) > 0;
        if !drawn {
            // An album without a snapshot keeps the empty canvas and a folder mark, not a placeholder.
            paint_icon(
                painter,
                cover_rect.center(),
                18.0 * 0.34,
                Icon::Folder,
                th.text_dim,
            );
        }
        // The two counters of the mock-up sit on the cover: the sub-albums at the top left, the
        // files at the bottom right.
        if node.subalbums > 0 {
            cover_badge(
                painter,
                cover_rect.left_top() + egui::vec2(6.0, 6.0),
                egui::Align2::LEFT_TOP,
                &i18n::count(lang, node.subalbums as usize, "sub_album"),
            );
        }
        cover_badge(
            painter,
            cover_rect.right_bottom() - egui::vec2(6.0, 6.0),
            egui::Align2::RIGHT_BOTTOM,
            &i18n::count(lang, node.files as usize, "file"),
        );
        let inner = size.x - 2.0 * PAD;
        let name_top = cover_rect.bottom() + 8.0;
        let facts_top = name_top + 18.0;
        // The texts are clipped to the card: a long name is cut with an ellipsis, not spilling out.
        let clipped = painter.with_clip_rect(rect.shrink(1.0));
        clipped.text(
            egui::pos2(rect.left() + PAD, name_top),
            egui::Align2::LEFT_TOP,
            shorten(&node.name, (inner / 7.0).max(6.0) as usize),
            egui::FontId::proportional(13.0),
            if open { th.accent } else { th.text },
        );
        let facts = format!(
            "{} · {}",
            db::human_in(lang, node.bytes),
            album_date(&node.updated_at)
        );
        clipped.text(
            egui::pos2(rect.left() + PAD, facts_top),
            egui::Align2::LEFT_TOP,
            shorten(&facts, (inner / 6.0).max(8.0) as usize),
            egui::FontId::monospace(10.0),
            th.text_med,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    let hint = if !node.note.trim().is_empty() {
        node.note.clone()
    } else {
        i18n::fill(
            lang,
            "{} · {} · {} — open the album",
            &[
                i18n::count(lang, node.files as usize, "file"),
                i18n::count(lang, node.subalbums as usize, "sub_album"),
                db::human_in(lang, node.bytes).to_string(),
            ],
        )
    };
    resp.on_hover_text(hint).clicked()
}

/// The height of an album row in the list look (M22.20): a 16:10 cover 26 px high and text that
/// scales with the "Tiles" slider, the same as the file list.
pub(crate) fn album_row_height(tile: f32) -> f32 {
    (26.0 + tile * 0.12).round().clamp(36.0, 58.0)
}

/// An album in the list look (M22.20): a mosaic cover (M22.21), the name, the path and "N files ·
/// M sub-albums · size · date" in mono 10, with the accent edge on the open album. A click opens
/// it.
#[allow(clippy::too_many_arguments)]
fn draw_album_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    node: &db::AlbumNode,
    covers: &[&FileRow],
    tile: f32,
    open: bool,
    lang: i18n::Lang,
) -> bool {
    let th = theme(ui);
    let h = album_row_height(tile);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), h),
        egui::Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        if open || resp.hovered() {
            let fill = if open { th.accent_soft } else { th.card };
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::same(RADIUS_CTRL as u8), fill);
        }
        if open {
            let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
            ui.painter().rect_filled(bar, 0.0, th.accent);
        }
        let thumb_h = (h - 10.0).max(16.0);
        let thumb = egui::vec2((thumb_h * 16.0 / 10.0).round(), thumb_h);
        let tr = egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(8.0, (h - thumb.y) / 2.0),
            thumb,
        );
        ui.painter().rect_filled(tr, RADIUS_CTRL, th.canvas);
        if paint_cover_mosaic(ui, ctx, cs, covers, tr, th.canvas) == 0 {
            paint_icon(
                ui.painter(),
                tr.center(),
                12.0 * 0.34,
                Icon::Folder,
                th.text_dim,
            );
        }
        let name_px = list_name_px(tile);
        let meta_px = list_meta_px(tile);
        let text_left = tr.right() + 10.0;
        let clip = egui::Rect::from_min_max(
            egui::pos2(text_left, rect.top()),
            egui::pos2(rect.right() - 10.0, rect.bottom()),
        );
        let painter = ui.painter().with_clip_rect(clip);
        let name_top = rect.center().y - name_px - 1.0;
        painter.text(
            egui::pos2(text_left, name_top),
            egui::Align2::LEFT_TOP,
            shorten(&node.name, ((clip.width() / name_px) * 1.6) as usize),
            egui::FontId::proportional(name_px),
            if open { th.accent } else { th.text },
        );
        let facts = i18n::fill(
            lang,
            "{} · {} · {} · {}",
            &[
                i18n::count(lang, node.files as usize, "file"),
                i18n::count(lang, node.subalbums as usize, "sub_album"),
                db::human_in(lang, node.bytes).to_string(),
                album_date(&node.updated_at),
            ],
        );
        painter.text(
            egui::pos2(text_left, name_top + name_px + 2.0),
            egui::Align2::LEFT_TOP,
            &facts,
            egui::FontId::monospace(meta_px),
            th.text_dim,
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    let hint = if !node.note.trim().is_empty() {
        node.note.clone()
    } else {
        t(lang, "open the album").to_string()
    };
    resp.on_hover_text(hint).clicked()
}

/// The words of the album order menu (M22.20).
pub(crate) fn album_sort_label(sort: db::AlbumSort, lang: i18n::Lang) -> &'static str {
    t(
        lang,
        match sort {
            db::AlbumSort::Position => "Album order",
            db::AlbumSort::Updated => "By update",
            db::AlbumSort::Name => "By name",
            db::AlbumSort::Count => "By file count",
            db::AlbumSort::Size => "By size",
        },
    )
}

/// The previews of an album card (M22.21): up to four files in the album order, looked up among
/// the loaded rows by their preview path. A file outside the loaded rows gets no cell — an album
/// never invents a placeholder.
fn album_covers<'a>(
    node: &db::AlbumNode,
    by_thumb: &HashMap<&str, &'a FileRow>,
) -> Vec<&'a FileRow> {
    node.covers
        .iter()
        .filter_map(|thumb| by_thumb.get(thumb.as_str()).copied())
        .take(db::ALBUM_COVERS)
        .collect()
}

/// The cards (or the rows) of one album level (M22.20): 10 px apart, wrapped to the panel. Returns
/// the album of a click — the caller opens it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_album_cards(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    cards: &[db::AlbumNode],
    items: &[FileRow],
    tile: f32,
    selected: Option<i64>,
    list: bool,
    lang: i18n::Lang,
) -> Option<i64> {
    let mut open = None;
    // The preview path of every loaded row once: a card looks its mosaic up by it, so a level of
    // albums does not scan the whole grid for every cell.
    let by_thumb: HashMap<&str, &FileRow> = items
        .iter()
        .filter_map(|f| f.thumb.as_deref().map(|thumb| (thumb, f)))
        .collect();
    if list {
        for node in cards {
            let covers = album_covers(node, &by_thumb);
            if draw_album_row(
                ui,
                ctx,
                cs,
                node,
                &covers,
                tile,
                selected == Some(node.id),
                lang,
            ) {
                open = Some(node.id);
            }
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(TILE_GAP, TILE_GAP);
            for node in cards {
                let covers = album_covers(node, &by_thumb);
                if draw_album_cell(
                    ui,
                    ctx,
                    cs,
                    node,
                    &covers,
                    tile,
                    selected == Some(node.id),
                    lang,
                ) {
                    open = Some(node.id);
                }
            }
        });
    }
    open
}

/// The albums of one level in the chosen order (M22.20): the children of `parent` whose name
/// contains `filter`, sorted by `sort`. The album order stays the data of the export.
pub(crate) fn album_cards_of(
    albums: &[db::AlbumNode],
    parent: i64,
    filter: &str,
    sort: db::AlbumSort,
) -> Vec<db::AlbumNode> {
    let needle = filter.trim().to_lowercase();
    let mut cards: Vec<db::AlbumNode> = albums
        .iter()
        .filter(|n| n.parent_id == parent)
        .filter(|n| needle.is_empty() || n.name.to_lowercase().contains(&needle))
        .cloned()
        .collect();
    cards.sort_by(|a, b| db::album_order(a, b, sort));
    cards
}
