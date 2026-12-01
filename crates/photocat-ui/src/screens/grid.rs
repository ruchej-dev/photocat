//! The file grid (M27.6): the three cell views and the row layout that places them.
//!
//! `draw_files` is the one entry point a screen calls; the cell itself is drawn in `cards.rs`.

use photocat_data::db::{self, FileRow};
use photocat_core::i18n::{self, t};
use crate::app::{file_name, pick_kind};
use crate::buttons::{keep_button, keep_width};
use crate::frame::{Cells, TILE_GAP};
use crate::icon::restore_icon;
use crate::image::{paint_thumb, ThumbFit};
use crate::screens::cards::{draw_cell, file_menu};
use crate::text::mono_width;
use crate::theme::{theme, RADIUS_CTRL};

/// The frame proportion: it chooses the tile width in a row. The sizes live in the DB, so
/// the layout does not wait for textures; without a size (a broken file) — 4:3.
pub(crate) fn frame_aspect(f: &FileRow) -> f32 {
    if f.width > 0 && f.height > 0 {
        (f.width as f32 / f.height as f32).clamp(0.25, 4.0)
    } else {
        4.0 / 3.0
    }
}

/// How many frames fit in a row and how tall the row is. A pure function: the grid can be
/// checked without a window. The height does not exceed the target and does not drop below
/// 70% of it — otherwise one row of two frames would stretch over half the screen.
pub(crate) fn row_fit(aspects: &[f32], avail: f32, target: f32, gap: f32) -> (usize, f32) {
    let mut sum = 0.0f32;
    let mut n = 0usize;
    while n < aspects.len() {
        sum += aspects[n];
        n += 1;
        if sum * target + gap * (n - 1) as f32 >= avail {
            break;
        }
    }
    let gaps = gap * (n.saturating_sub(1)) as f32;
    let h = ((avail - gaps) / sum.max(0.01)).clamp(target * 0.7, target);
    (n.max(1), h)
}

/// One entry point for every file grid: `settings.cell_style` chooses the cell view.
pub(crate) fn draw_files(ui: &mut egui::Ui, ctx: &egui::Context, cs: &mut Cells, files: &[&FileRow]) {
    match cs.cell_style {
        db::CellStyle::Tiles => draw_tiles(ui, ctx, cs, files),
        db::CellStyle::Rows => draw_flow(ui, ctx, cs, files),
        db::CellStyle::List => draw_list(ui, ctx, cs, files),
    }
}

/// The main view from the mock-up: tiles of equal width, a 4:3 frame, the photo filling the
/// whole frame (the sides that do not fit are cut, never stretched), a caption strip under the
/// frame. The columns split the width of the area, as `grid-cols-6` does in the mock-up.
fn draw_tiles(ui: &mut egui::Ui, ctx: &egui::Context, cs: &mut Cells, files: &[&FileRow]) {
    if files.is_empty() {
        return;
    }
    let gap = TILE_GAP;
    let target = cs.tile.clamp(100.0, 260.0);
    let avail = ui.available_width().max(64.0);
    let per_row = (((avail + gap) / (target + gap)).floor() as usize).max(1);
    let w = ((avail - gap * (per_row.saturating_sub(1)) as f32) / per_row as f32)
        .floor()
        .max(24.0);
    // The 4:3 frame is the proportion of the mock-up tile; the photo fills it (M22.15).
    let h = (w * 0.75).round();
    for row in files.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
            for &f in row {
                draw_cell(ui, ctx, cs, f, w, h, ThumbFit::Filling);
            }
        });
        ui.add_space(gap);
    }
}


/// The row height from the "Tiles" slider: 24 + 0.16 × the value (40 px at 100, 66 px at 260).
/// One slider value for three cell views (M22.2a).
pub(crate) fn list_row_height(tile: f32) -> f32 {
    24.0 + 0.16 * tile.clamp(100.0, 260.0)
}

/// The font size of the name in a list row: 12 px at 100, 14 px at 260.
pub(crate) fn list_name_px(tile: f32) -> f32 {
    12.0 + 2.0 * ((tile.clamp(100.0, 260.0) - 100.0) / 160.0)
}

/// The font size of the monospaced digits (date, size, duration) in a list row: 10–12 px.
pub(crate) fn list_meta_px(tile: f32) -> f32 {
    10.0 + 2.0 * ((tile.clamp(100.0, 260.0) - 100.0) / 160.0)
}

/// The caption date of a file: `YYYY-MM-DD HH:MM`, or only `HH:MM` in a day strip of the
/// calendar, where the date is the same for every row (M22.5). A file without a time keeps its
/// date: an empty caption would say nothing.
pub(crate) fn caption_date(f: &FileRow, time_only: bool, lang: i18n::Lang) -> String {
    match f.taken_at.as_deref() {
        Some(raw) => {
            let text = raw.replace('T', " ");
            match text.get(11..16) {
                Some(time) if time_only => time.to_string(),
                _ => text.chars().take(16).collect(),
            }
        }
        None => t(lang, "no date").to_string(),
    }
}

/// The list: a row of the height from the "Tiles" slider (`list_row_height`) — a 4:3
/// thumbnail as tall as `row − 8`, the name, the date and the size. A dense view of names
/// and dates when the photos are known already; the duplicate and trash decisions use the same buttons.
pub(crate) fn draw_list(ui: &mut egui::Ui, ctx: &egui::Context, cs: &mut Cells, files: &[&FileRow]) {
    // The list scales with the same slider as the tile and the rows: the row height, the 4:3
    // thumbnail as tall as `row − 8` and the font sizes of the name and the digits grow with it.
    let row_h = list_row_height(cs.tile);
    let name_px = list_name_px(cs.tile);
    let meta_px = list_meta_px(cs.tile);
    let thumb_h = (row_h - 8.0).max(16.0);
    let thumb = egui::vec2((thumb_h * 4.0 / 3.0).round(), thumb_h.round());
    for &f in files {
        // A click on the round restore target must not select the row as well.
        let mut restore = false;
        let (rect, resp) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), row_h),
            egui::Sense::click(),
        );
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let th = theme(ui);
        let chosen = cs.picked.contains(&f.id) || cs.selected == Some(f.id);
        let fill = if chosen {
            th.accent_soft
        } else if resp.hovered() {
            th.card
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(RADIUS_CTRL as u8), fill);
        if chosen {
            let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
            ui.painter().rect_filled(bar, 0.0, th.accent);
        }
        let tr = egui::Rect::from_min_size(
            rect.left_top() + egui::vec2(6.0, (row_h - thumb.y) / 2.0),
            thumb,
        );
        ui.painter().rect_filled(tr, 2.0, th.canvas);
        if !paint_thumb(ui, ctx, cs, f, tr) {
            ui.painter().text(
                tr.center(),
                egui::Align2::CENTER_CENTER,
                "—",
                egui::FontId::proportional(meta_px),
                th.text_dim,
            );
        }
        let name = file_name(&f.path);
        let date = caption_date(f, cs.time_only, cs.lang);
        let kind = if f.kind == "video" {
            match f.duration_s {
                Some(d) => format!("▶ {}", db::duration(d)),
                None => t(cs.lang, "▶ video").to_string(),
            }
        } else {
            match (f.width, f.height) {
                (w, h) if w > 0 && h > 0 => format!("{w}×{h}"),
                _ => String::new(),
            }
        };
        let meta = format!("{date} · {}", db::human_in(cs.lang, f.size));
        // The right rail of a row: the digits and, when the screen has one, the "keep" target or the
        // 24 px restore target. One width for the whole rail — before M26.20 the digits were drawn
        // at 8 px from the edge and the buttons started at 78 px, so "1920×1080" printed under the
        // button's word (the wider Russian caption made it obvious).
        let keep_w = if cs.show_keep {
            keep_width(ui, cs.lang)
        } else {
            0.0
        };
        let tail = if cs.show_keep {
            keep_w + 12.0
        } else if cs.trash_mode {
            24.0 + 12.0
        } else {
            0.0
        };
        let kind_w = mono_width(ui, &kind, meta_px);
        let right = if tail > 0.0 {
            tail + kind_w + 12.0
        } else {
            132.0
        };
        let clip = egui::Rect::from_min_max(
            tr.right_top() + egui::vec2(8.0, 0.0),
            egui::pos2(rect.right() - right, rect.bottom()),
        );
        // Two lines of text sit as a block in the centre of the row: at any font size they do not
        // leave its bounds and are not pressed against the edge.
        let name_top = rect.center().y - name_px - 1.0;
        let meta_top = name_top + name_px + 2.0;
        let painter = ui.painter().with_clip_rect(clip);
        painter.text(
            egui::pos2(clip.left(), name_top),
            egui::Align2::LEFT_TOP,
            &name,
            egui::FontId::proportional(name_px),
            if chosen { th.accent } else { th.text },
        );
        painter.text(
            egui::pos2(clip.left(), meta_top),
            egui::Align2::LEFT_TOP,
            &meta,
            egui::FontId::monospace(meta_px),
            th.text_dim,
        );
        ui.painter().text(
            egui::pos2(rect.right() - 8.0 - tail, name_top),
            egui::Align2::RIGHT_TOP,
            &kind,
            egui::FontId::monospace(meta_px),
            th.text_med,
        );
        if cs.show_keep && keep_button(ui, cs.lang, rect.right() - 8.0, rect.center().y) {
            cs.keep_clicked = Some(f.id);
        }
        if cs.trash_mode {
            let btn = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 20.0, rect.center().y),
                egui::vec2(24.0, 24.0),
            );
            if restore_icon(ui, f, btn, cs.lang).clicked() {
                cs.restore_clicked = Some(f.id);
                restore = true;
            }
        }
        if resp.clicked() && !restore {
            let mods = ui.input(|i| i.modifiers);
            cs.clicked = Some((f.id, pick_kind(&mods)));
        }
        if resp.double_clicked() && !restore {
            cs.open_clicked = Some(f.id);
        }
        let resp = resp.on_hover_text(&f.path);
        file_menu(&resp, cs, f);
    }
    ui.add_space(4.0);
}

/// One layout for every grid (docs/UI.md § Layout). The "by proportion" rows: the frame is
/// fitted into the tile without margins and without cropping, the row height is set by the
/// "Tiles" slider, the tile width follows the frame proportion, and the row takes the width.
fn draw_flow(ui: &mut egui::Ui, ctx: &egui::Context, cs: &mut Cells, files: &[&FileRow]) {
    if files.is_empty() {
        return;
    }
    let gap = TILE_GAP;
    let target = cs.tile.clamp(100.0, 260.0);
    let avail = ui.available_width().max(64.0);
    let aspects: Vec<f32> = files.iter().map(|f| frame_aspect(f)).collect();
    let mut i = 0usize;
    while i < aspects.len() {
        let (n, fitted) = row_fit(&aspects[i..], avail, target, gap);
        let n = n.min(aspects.len() - i);
        // An incomplete (last) row keeps the target height: it must not be filled by stretching
        // two or three frames.
        let h = if i + n >= files.len() { target } else { fitted };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
            for &f in &files[i..i + n] {
                let w = (h * frame_aspect(f)).round().clamp(24.0, avail);
                draw_cell(ui, ctx, cs, f, w, h, ThumbFit::Whole);
            }
        });
        ui.add_space(gap);
        i += n;
    }
}
