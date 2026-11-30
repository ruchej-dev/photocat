//! The album tree (M27.6, step 5): the label of a path, the rows of the tree and the header of
//! an open album.

use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::icon::{paint_icon, Icon};
use crate::shell::chips::shorten;
use crate::text::num;
use crate::theme::{theme, RADIUS_CTRL};
use std::collections::BTreeSet;

pub(crate) fn album_label(albums: &[db::AlbumNode], id: i64) -> String {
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
pub(crate) fn album_visible(albums: &[db::AlbumNode], node: &db::AlbumNode, expanded: &BTreeSet<i64>) -> bool {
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
pub(crate) fn album_tree_row(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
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
pub(crate) fn draw_album_tree(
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
pub(crate) fn album_header(ui: &mut egui::Ui, node: &db::AlbumNode, lang: i18n::Lang) {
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



