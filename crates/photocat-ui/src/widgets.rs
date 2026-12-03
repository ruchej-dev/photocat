//! The widgets every screen is built of: chips, rows, blocks, dialog frames and progress rows.
//!
//! A screen composes these; it does not paint a chip or a block of its own. The geometry follows
//! `docs/UI.md` § Layout and the mock-up, and every word comes from the caller, already translated.

use photocat_data::db::Progress;
use crate::app::View;
use photocat_core::i18n::{t, Lang};
use crate::buttons::word_button;
use crate::icon::{paint_icon, Icon};
use crate::frame::{NAV_H, NAV_ICON};
use crate::text::num;
use crate::theme::{
    dim, selected_fill, theme, DARK, LIGHT, RADIUS_CARD, RADIUS_CTRL, RADIUS_ITEM,
};
use std::sync::Arc;

/// The 1 px border of a docked panel: a panel is separated by a line, not by a gap.
pub(crate) fn panel_edge(ui: &egui::Ui, left: bool) {
    let r = ui.max_rect();
    let x = if left { r.left() + 0.5 } else { r.right() - 0.5 };
    ui.painter()
        .vline(x, r.y_range(), egui::Stroke::new(1.0, theme(ui).border));
}


/// Cut the corners of a preview to the card radius: the picture is drawn rectangular, so the outer
/// corners are returned to the background under the card. A tile has a caption strip that closes
/// the bottom corners; a preview card has none, so it asks for all four.
pub(crate) fn round_preview(ui: &egui::Ui, rect: egui::Rect, radius: f32, bg: egui::Color32, bottom: bool) {
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0);
    if r < 0.5 {
        return;
    }
    let arc = |anchor: egui::Pos2, center: egui::Pos2, a0: f32, a1: f32| {
        let mut pts = Vec::with_capacity(6);
        pts.push(anchor);
        for i in 0..=4 {
            let th = a0 + (a1 - a0) * i as f32 / 4.0;
            pts.push(center + egui::vec2(r * th.cos(), r * th.sin()));
        }
        pts
    };
    let (l, t, rt, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let nw = arc(
        egui::pos2(l, t),
        egui::pos2(l + r, t + r),
        std::f32::consts::PI,
        1.5 * std::f32::consts::PI,
    );
    let ne = arc(
        egui::pos2(rt, t),
        egui::pos2(rt - r, t + r),
        1.5 * std::f32::consts::PI,
        2.0 * std::f32::consts::PI,
    );
    let mut corners = vec![nw, ne];
    if bottom {
        corners.push(arc(
            egui::pos2(l, b),
            egui::pos2(l + r, b - r),
            std::f32::consts::PI,
            0.5 * std::f32::consts::PI,
        ));
        corners.push(arc(
            egui::pos2(rt, b),
            egui::pos2(rt - r, b - r),
            0.5 * std::f32::consts::PI,
            0.0,
        ));
    }
    for pts in corners {
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, bg, egui::Stroke::NONE));
    }
}


/// A 1 px line across the whole panel width: depth is given by the line, not by a shadow.
pub(crate) fn hairline(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
}


/// A 1 × 16 px divider between the groups of one strip: a line, not an eyeballed gap.
pub(crate) fn hairline_vertical(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, 16.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
}


/// What a click on a chip of the file card asked for (M22.17): the word acts on the tag, the "×"
/// on its right edge removes it. One 20 px target with two zones, so a tag is never removed by a
/// click that meant "show me the others".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum ChipClick {
    #[default]
    None,
    /// The word: the caller shows the photos that carry the tag or opens the album.
    Body,
    /// The "×": the caller removes the tag from the photo, from the album or the own tag.
    Remove,
}


/// A chip of the file card: the mock-up's tag and album chip — 20 px high, mono 11, an optional
/// 12 px glyph before the word (the album's folder, M22.16), the accent when it is the tag the grid
/// is filtered by. The word and the "×" on the right edge are two targets with their own hints
/// (M22.17).
pub(crate) fn card_chip(
    ui: &mut egui::Ui,
    text: &str,
    lead: Option<Icon>,
    selected: bool,
    body_hint: &str,
    remove_hint: &str,
) -> ChipClick {
    let th = theme(ui);
    let font = egui::FontId::monospace(11.0);
    let word = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), th.text_med);
    let cross = ui.painter().layout_no_wrap("×".to_owned(), font, th.text_med);
    let lead_w = if lead.is_some() { 12.0 + 5.0 } else { 0.0 };
    const PAD: f32 = 7.0;
    const GAP: f32 = 4.0;
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(
            PAD + lead_w + word.size().x + GAP + cross.size().x + PAD,
            20.0,
        ),
        egui::Sense::click(),
    );
    // The zone of the "×": the glyph, the gap before it and 2 px around it — 16 px of a 20 px chip,
    // so the two targets never overlap and the removal is not a mis-click away (M22.17).
    let cross_left = rect.right() - PAD - cross.size().x - 2.0;
    let over_cross = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|p| p.x >= cross_left && rect.contains(p));
    if ui.is_rect_visible(rect) {
        let (fill, border, color) = if selected {
            (th.accent_soft, th.accent, th.accent)
        } else if resp.hovered() {
            (th.card, th.border_strong, th.text)
        } else {
            (th.field, th.border, th.text_med)
        };
        let radius = egui::CornerRadius::same(RADIUS_CTRL as u8);
        ui.painter().rect_filled(rect, radius, fill);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        let word_x = rect.left() + PAD + lead_w;
        if let Some(icon) = lead {
            paint_icon(
                ui.painter(),
                egui::pos2(rect.left() + PAD + 6.0, rect.center().y),
                12.0 * 0.30,
                icon,
                color,
            );
        }
        let y = rect.center().y - word.size().y / 2.0;
        let word_w = word.size().x;
        ui.painter().galley(egui::pos2(word_x, y), word, color);
        // The "×" turns red under the pointer: the only target of the chip that removes something.
        let cross_color = if over_cross { th.danger } else { color };
        ui.painter()
            .galley(egui::pos2(word_x + word_w + GAP, y), cross, cross_color);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let hint = if over_cross { remove_hint } else { body_hint };
    let resp = resp.on_hover_text(hint);
    if !resp.clicked() {
        return ChipClick::None;
    }
    match resp.interact_pointer_pos() {
        Some(at) if at.x >= cross_left => ChipClick::Remove,
        _ => ChipClick::Body,
    }
}


/// A "caption on the left — number on the right" row: numbers always at the right edge of the column.
pub(crate) fn stat_row(ui: &mut egui::Ui, label: &str, value: &str) {
    // A pair of 11 px labels is not a button: `horizontal` assumes a 26 px interactive row, which
    // costs 12 px of air per line and 48 px in the four rows of the left panel summary (M22.3).
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 16.0;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(label).size(11.0).color(dim(ui)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // The number always has its unit and is always monospaced: the column does not twitch.
                ui.label(num(ui, value, 11.0));
            });
        });
    });
}


/// A card row: a caption of 11 px in a 72 px column, a value of 12 px on the right, wrapped.
/// The PhotoPrism inspector lives on such pairs, not on a "caption above value" column.
pub(crate) fn meta_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(72.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.label(egui::RichText::new(label).size(11.0).color(dim(ui)));
            },
        );
        ui.add(egui::Label::new(egui::RichText::new(value).size(12.0)).wrap());
    });
    ui.add_space(4.0);
}


/// A navigation item: the whole panel width, a selection highlight, the word on the left, the number on the right.
pub(crate) fn nav_item(
    ui: &mut egui::Ui,
    current: &mut View,
    view: View,
    icon: Icon,
    text: &str,
    count: Option<String>,
) -> egui::Response {
    let selected = *current == view;
    let th = theme(ui);
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), NAV_H), egui::Sense::click());
    #[cfg(test)]
    crate::app::note_target(text, rect.intersect(ui.clip_rect()), resp.enabled());
    if ui.is_rect_visible(rect) {
        // The active item: the card tone, the text in the accent and a 2 px accent edge on the
        // left, radius 6 px (M22.11). The field tone of the drawn screen reads 4.07:1 under the
        // light accent; the card tone is 5.02:1 in light and 7.60:1 in dark, and the same mark as
        // the section list of the settings dialog.
        let fill = if selected || resp.hovered() {
            th.card
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(RADIUS_ITEM as u8), fill);
        if selected {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
                0.0,
                th.accent,
            );
        }
        let color = if selected {
            th.accent
        } else if resp.hovered() {
            th.text
        } else {
            th.text_med
        };
        paint_icon(
            ui.painter(),
            rect.left_center() + egui::vec2(8.0 + NAV_ICON * 0.5, 0.0),
            NAV_ICON * 0.32,
            icon,
            color,
        );
        ui.painter().text(
            rect.left_center() + egui::vec2(8.0 + NAV_ICON + 6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(13.0),
            color,
        );
        if let Some(count) = count {
            ui.painter().text(
                rect.right_center() + egui::vec2(-8.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                count,
                egui::FontId::monospace(11.0),
                if selected { th.accent } else { th.text_dim },
            );
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *current = view;
    }
    resp
}


/// The heading of a navigation group: 10 px caps, the wide tracking of the mock-up (label-caps).
pub(crate) fn nav_section(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(10.0)
            .color(dim(ui)),
    );
    ui.add_space(2.0);
}


/// An item of the left list in the "Settings" dialog (M22.8): the icon and the word of the
/// section, the active row on the accent fill with a 2 px accent edge (`photocat_4`'s
/// `border-l-[3px]`, rounded down to the 2 px line of our layout), a mono value at the right edge —
/// the state of the section before a click, as the mock-up's "ViT-B/32" and "4.8 GB".
pub(crate) fn settings_nav_item(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Icon,
    text: &str,
    value: Option<&str>,
) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), NAV_H), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let th = theme(ui);
        let fill = if selected {
            selected_fill(ui)
        } else if resp.hovered() {
            ui.visuals().widgets.hovered.weak_bg_fill
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(RADIUS_ITEM as u8), fill);
        let color = if selected {
            th.accent
        } else if resp.hovered() {
            th.text
        } else {
            th.text_med
        };
        if selected {
            // The edge of the active row: a 2 px accent bar on the left, inside the fill.
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.left_top(), egui::vec2(2.0, rect.height())),
                0.0,
                th.accent,
            );
        }
        paint_icon(
            ui.painter(),
            rect.left_center() + egui::vec2(10.0 + NAV_ICON * 0.5, 0.0),
            NAV_ICON * 0.32,
            icon,
            color,
        );
        ui.painter().text(
            rect.left_center() + egui::vec2(10.0 + NAV_ICON + 6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(13.0),
            color,
        );
        // The value stands at the right edge only when it does not touch the word: a long section
        // name must not collide with its counter.
        if let Some(value) = value {
            let width = |text: &str, font: egui::FontId| {
                ui.painter()
                    .layout_no_wrap(text.to_string(), font, color)
                    .size()
                    .x
            };
            let label_w = width(text, egui::FontId::proportional(13.0));
            let value_w = width(value, egui::FontId::monospace(10.0));
            if 10.0 + NAV_ICON + 6.0 + label_w + 8.0 + value_w + 8.0 <= rect.width() {
                ui.painter().text(
                    rect.right_center() + egui::vec2(-8.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    value,
                    egui::FontId::monospace(10.0),
                    if selected { th.accent } else { th.text_dim },
                );
            }
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}


/// A flat section of a panel: no `Frame::group` border, the content across the whole width.
/// A frame inside a frame competes with the photo for attention (M16, docs/UI.md § Layout).
pub(crate) fn block(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.scope(|ui| {
        ui.set_width(w);
        add(ui);
    });
    ui.add_space(8.0);
}


/// A block of content on the card tone: an 8 px rounding, a 1 px border, 8 px of air inside.
/// The screens the mock-up has no layout for are built from the same parts as the main one
/// (M22.9, `plan/M22-ui-spec.md` §3), so a group of pictures is a card, not a `Frame::group`.
pub(crate) fn card_block(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let th = theme(ui);
    // The frame adds its 8 px inner margin and its 1 px line on each side to the content: without
    // them counted a block grew 2 px past the panel and the window (M22.12's rule, found again
    // while checking the file card in M22.14).
    let width = ui.available_width() - 2.0 * (8.0 + 1.0);
    egui::Frame::new()
        .fill(th.card)
        .stroke(egui::Stroke::new(1.0, th.border))
        .corner_radius(egui::CornerRadius::same(RADIUS_CARD as u8))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(width.max(0.0));
            add(ui);
        });
}


/// One threshold of the People screen (M26.16): the word on the left, the slider and its number on
/// the right, one 26 px row. `true` when the value should be saved — on release, not on every
/// frame of a drag.
pub(crate) fn tuning_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    hint: &str,
) -> bool {
    let mut save = false;
    // Wrapped, not a plain row: a 700 px window leaves ~400 px for the block, and a row that does
    // not fit must fold instead of painting past the window (M26.6's rule).
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.add_sized(
            [160.0, 18.0],
            egui::Label::new(egui::RichText::new(label).size(11.0)).truncate(),
        );
        let r = ui.add(egui::Slider::new(value, range).step_by(0.01));
        if r.drag_stopped() || r.lost_focus() {
            save = true;
        }
        r.on_hover_text(hint);
    });
    save
}


/// The frame of a dialog (M22.10): the card tone, a 1 px line and the 8 px radius of a card, with
/// 16 px of air inside. `egui::Modal` defaults to `Frame::popup`, which is the frame of a menu — a
/// 6 px radius and 6 px of air — so without this a dialog would look like a dropdown.
pub(crate) fn dialog_frame(ctx: &egui::Context) -> egui::Frame {
    let th = if ctx.theme() == egui::Theme::Light {
        LIGHT
    } else {
        DARK
    };
    egui::Frame::new()
        .fill(th.card)
        .stroke(egui::Stroke::new(1.0, th.border))
        .corner_radius(egui::CornerRadius::same(RADIUS_CARD as u8))
        .inner_margin(egui::Margin::same(16))
}


/// The chip of an active filter: the word with "×"; a click removes only this filter (M16).
pub(crate) fn filter_chip(ui: &mut egui::Ui, text: &str, lang: Lang) -> bool {
    let resp = ui
        .add(egui::Button::new(egui::RichText::new(format!("{text} ×")).size(12.0)).small())
        .on_hover_text(t(lang, "remove the filter"));
    #[cfg(test)]
    crate::app::note_target(text, resp.rect.intersect(ui.clip_rect()), resp.enabled());
    resp.clicked()
}


/// A toggle chip of the filter block (M25.4): the 20 px chip of a tag with the word and the count
/// after a middle dot, the picked one on the accent, dimmed and dead at zero files, the reason in
/// the hint. Returns whether it was clicked while enabled.
pub(crate) fn toggle_chip(
    ui: &mut egui::Ui,
    text: &str,
    selected: bool,
    enabled: bool,
    hint: &str,
) -> bool {
    let th = theme(ui);
    let font = egui::FontId::monospace(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, th.text_med);
    let size = egui::vec2(galley.size().x + 14.0, 20.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    #[cfg(test)]
    // A chip drawn as dead is dead: `enabled` is what a pass switched off, not the sense.
    crate::app::note_target(text, rect.intersect(ui.clip_rect()), enabled && resp.enabled());
    if ui.is_rect_visible(rect) {
        let (fill, border, color) = if !enabled {
            (th.field, th.border, th.text_dim)
        } else if selected {
            (th.accent_soft, th.accent, th.accent)
        } else if resp.hovered() {
            (th.card, th.border_strong, th.text)
        } else {
            (th.field, th.border, th.text_med)
        };
        let radius = egui::CornerRadius::same(RADIUS_CTRL as u8);
        ui.painter().rect_filled(rect, radius, fill);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(hint);
    enabled && resp.clicked()
}


/// The mock-up's dashed "+ Add" chip (M22.20): the one path that puts a photo into an album from
/// the file card. A dashed line says "a place to fill" without the weight of a button.
pub(crate) fn dashed_add_chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let th = theme(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::monospace(11.0),
        th.text_med,
    );
    let size = egui::vec2(galley.size().x + 16.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let color = if resp.hovered() {
            th.accent
        } else {
            th.border_strong
        };
        let st = egui::Stroke::new(1.0, color);
        let r = rect.shrink(0.5);
        let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        for i in 0..4 {
            ui.painter().extend(egui::Shape::dashed_line(
                &[corners[i], corners[(i + 1) % 4]],
                st,
                4.0,
                3.0,
            ));
        }
        ui.painter().galley(
            egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
            galley,
            if resp.hovered() {
                th.accent
            } else {
                th.text_med
            },
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    resp
}


/// The progress row of a background pass: `done/total`, "Stop" next to it.
/// Returns `true` if "Stop" was pressed.
pub(crate) fn progress_row(ui: &mut egui::Ui, name: &str, p: &Arc<Progress>, running: bool) -> bool {
    // A pass with phases shows the phase's own counters next to its name (M32.2):
    // “indexing: Photos 1/2 · 1 972/1 972”; the bar keeps the run's own share of the work.
    let (d, t) = (p.done(), p.total());
    let phase = p.phase();
    let (pd, pt) = match &phase {
        Some(ph) => (ph.done, ph.total),
        None => (d, t),
    };
    let frac = if t > 0 { d as f32 / t as f32 } else { 0.0 };
    let mut stop = false;
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.add(
            egui::ProgressBar::new(frac)
                .desired_width(320.0)
                .text(match (pt > 0, &phase) {
                    (true, Some(ph)) => format!("{name}: {} · {pd}/{pt}", ph.label),
                    (true, None) => format!("{name}: {pd}/{pt}"),
                    _ => p.msg(),
                }),
        );
        if running && word_button(ui, Icon::Stop, "Stop").clicked() {
            stop = true;
        }
    });
    stop
}
