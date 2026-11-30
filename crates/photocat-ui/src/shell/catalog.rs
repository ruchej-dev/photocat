//! The catalog pill and its menu: the scope of the window and the storage actions (M26.7).
use photocat_data::db;
use photocat_core::i18n::{self, t, Lang};
use crate::app::{caption_name, App, INDEX_HINT};
use super::chips::shorten;
use crate::buttons::*;
use crate::frame::*;
use crate::icon::*;
use crate::text::*;
use crate::theme::*;
use crate::widgets::*;
use std::path::Path;

/// The name of a catalog: its last path segment, the whole path when there is none (`/`, `C:\\`).
pub(crate) fn catalog_name(root: &str) -> String {
    Path::new(root)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| root.to_string())
}

/// What a catalog holds: "86.4 GiB · 7 370 files" — the second line of the catalog pill and of a
/// row in its menu (M26.7). The unit and the plural follow the interface language.
pub(crate) fn catalog_facts_line(lang: Lang, files: usize, bytes: i64) -> String {
    format!(
        "{} · {}",
        db::human_in(lang, bytes),
        i18n::count(lang, files, "file")
    )
}

/// What a press in the catalog menu asks for (M26.7). The menu only reads the state; the actions
/// are applied by `App::catalog_block` after it is drawn.
#[derive(Default)]
pub(crate) struct CatalogAction {
    /// The scope to set: another root, or "All catalogs" (`Some(None)`).
    pick: Option<Option<String>>,
    /// Open the "Folders" dialog on this root.
    focus: Option<String>,
    /// Switch a catalog back on from the menu.
    switched: Option<(String, bool)>,
    connect: bool,
    reindex: bool,
}

impl CatalogAction {
    /// Whether the menu asked for anything: then it closes, as a menu does after a choice.
    pub(crate) fn any(&self) -> bool {
        self.pick.is_some()
            || self.focus.is_some()
            || self.switched.is_some()
            || self.connect
            || self.reindex
    }
}

/// What one row of the catalog menu reported.
#[derive(Default)]
pub(crate) struct CatalogRow {
    clicked: bool,
    /// The gear: open the "Folders" dialog on this root.
    settings: Option<String>,
    /// A switched-off catalog's "switch it on" target.
    switched_on: Option<String>,
}

/// What one row of the catalog menu says (M26.7).
pub(crate) struct CatalogRowInfo<'a> {
    /// The last path segment, or "All catalogs".
    name: String,
    /// "86.4 GiB · 7 370 files", or the word "off".
    facts: String,
    /// A switched-off catalog: dimmed, with a way back on.
    off: bool,
    /// `None` for "All catalogs": it has no settings and no switch.
    root: Option<&'a str>,
}

/// One row of the catalog menu (M26.7): the check of the scope, the folder glyph, the name, the
/// count and — for a catalog — its settings and, while it is switched off, the way back on. The
/// name is its own target, so the count and the icons never take a click meant for the scope.
pub(crate) fn catalog_row(
    ui: &mut egui::Ui,
    selected: bool,
    info: &CatalogRowInfo,
    hint: &str,
    lang: Lang,
) -> CatalogRow {
    let th = theme(ui);
    let mut out = CatalogRow::default();
    ui.horizontal(|ui| {
        if selected {
            icon_mark_color(ui, Icon::Check, 14.0, th.accent);
        } else {
            ui.add_space(14.0);
        }
        icon_mark_color(
            ui,
            Icon::FolderSpecial,
            14.0,
            if info.off { th.text_dim } else { th.text_med },
        );
        // The count keeps its room on the right; the name takes what the icons leave.
        let facts_w = mono_width(ui, &info.facts, 10.0);
        let icons = if info.root.is_some() {
            1.0 + if info.off { 1.0 } else { 0.0 }
        } else {
            0.0
        };
        let room = (ui.available_width() - facts_w - 8.0 - icons * 24.0).max(40.0);
        let color = if info.off { th.text_dim } else { th.text_med };
        let text = egui::RichText::new(shorten(&info.name, 18))
            .monospace()
            .size(11.0)
            .color(color);
        // A catalog row is a select, not an action button: it chooses the scope and carries the
        // folder glyph as its mark, like the `<select>` of the mock-up (docs/UI.md § Icons).
        let resp = ui
            .add_sized([room, 22.0], egui::Button::selectable(selected, text))
            .on_hover_text(hint);
        #[cfg(test)]
        crate::app::note_target(
            &format!("catalog row: {}", info.name),
            resp.rect.intersect(ui.clip_rect()),
            resp.enabled(),
        );
        if resp.clicked() {
            out.clicked = true;
        }
        ui.label(num(ui, &info.facts, 10.0).color(th.text_dim));
        if let Some(root) = info.root {
            if info.off
                && icon_button(
                    ui,
                    Icon::CheckCircle,
                    20.0,
                    t(
                        lang,
                        "switch this catalog on again: the rows are back, nothing is read from disk",
                    ),
                )
                .clicked()
            {
                out.switched_on = Some(root.to_string());
            }
            if icon_button(
                ui,
                Icon::Settings,
                20.0,
                t(
                    lang,
                    "catalog settings: its box, “Remove from the index” and “Index this catalog”",
                ),
            )
            .clicked()
            {
                out.settings = Some(root.to_string());
            }
        }
    });
    out
}

impl App {
    /// The catalog pill and its menu (M26.7, after `photocat_1`): one pill names the working
    /// catalog and shows what it holds; a click opens the menu of the storage — every catalog, the
    /// way to connect one and "Re-index". A click outside closes it, so the menu is reachable
    /// without a pointer hovering in the right place.
    pub(crate) fn catalog_block(&mut self, ui: &mut egui::Ui) {
        let th = theme(ui);
        let lang = self.settings.lang;
        let name = match &self.catalog_scope {
            Some(root) => catalog_name(root),
            None => t(lang, "All catalogs").to_string(),
        };
        let (files, bytes) = self.catalog_facts_for(self.catalog_scope.as_deref());
        let facts = catalog_facts_line(lang, files, bytes);
        let width = ui.available_width();
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(width, CATALOG_H), egui::Sense::click());
        #[cfg(test)]
        crate::app::note_target(
            &i18n::fill(lang, "catalog: {}", std::slice::from_ref(&name)),
            rect.intersect(ui.clip_rect()),
            resp.enabled(),
        );
        let hint = match &self.catalog_scope {
            Some(root) => i18n::fill(
                lang,
                "the working catalog: {} — a click opens the menu of the storage",
                std::slice::from_ref(root),
            ),
            None => t(
                lang,
                "the whole visible index — a click opens the menu of the storage",
            )
            .to_string(),
        };
        let resp = resp
            .on_hover_text(hint)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if ui.is_rect_visible(rect) {
            let (fill, border) = if resp.hovered() {
                (th.field, th.border_strong)
            } else {
                (th.card, th.border)
            };
            let radius = egui::CornerRadius::same(RADIUS_CARD as u8);
            ui.painter().rect_filled(rect, radius, fill);
            ui.painter().rect_stroke(
                rect,
                radius,
                egui::Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
            // The 28 px icon well: `folder_special` in the accent, as in the mock-up.
            let well = egui::Rect::from_min_size(
                rect.left_top() + egui::vec2(CATALOG_PAD, CATALOG_PAD),
                egui::vec2(CATALOG_WELL, CATALOG_WELL),
            );
            let well_radius = egui::CornerRadius::same(RADIUS_CTRL as u8);
            // The well is a step below the pill's own tone, so it stays visible while the pill
            // lightens under the pointer.
            ui.painter().rect_filled(well, well_radius, th.panel);
            ui.painter().rect_stroke(
                well,
                well_radius,
                egui::Stroke::new(1.0, th.border),
                egui::StrokeKind::Inside,
            );
            paint_icon(ui.painter(), well.center(), 7.0, Icon::FolderSpecial, th.accent);
            let text_x = well.right() + 8.0;
            let chevron = egui::pos2(rect.right() - CATALOG_PAD - 7.0, rect.center().y);
            let max_w = (chevron.x - 8.0 - text_x).max(10.0);
            let name_line = caption_name(ui, &name, egui::FontId::monospace(12.0), th.text, max_w);
            let facts_line =
                caption_name(ui, &facts, egui::FontId::monospace(10.0), th.text_dim, max_w);
            let top = rect.center().y - 14.0;
            ui.painter()
                .galley(egui::pos2(text_x, top), name_line, th.text);
            ui.painter()
                .galley(egui::pos2(text_x, top + 15.0), facts_line, th.text_dim);
            paint_icon(ui.painter(), chevron, 5.0, Icon::ArrowDown, th.text_med);
        }
        let action = egui::Popup::menu(&resp)
            .width(width)
            .show(|ui| self.catalog_menu(ui))
            .map(|r| r.inner)
            .unwrap_or_default();
        if action.any() {
            // A chosen row closes the menu: it is a choice, not a panel to leave open.
            egui::Popup::close_all(ui.ctx());
        }
        if let Some(scope) = action.pick {
            self.set_catalog_scope(scope);
        }
        if let Some(root) = action.focus {
            self.roots_focus = Some(root);
            self.roots_open = true;
        }
        if let Some((root, on)) = action.switched {
            self.switch_root(&root, on);
        }
        if action.connect {
            self.roots_focus = None;
            self.picker_open = true;
            self.refresh_picker();
        }
        if action.reindex {
            self.start_index();
        }
    }

    /// The menu of the catalog pill: the header, "All catalogs" with the total, one row per root
    /// with its count, a divider, "Connect a catalog…" and "Re-index" (M26.7). Every root row also
    /// carries its settings: the gear opens the "Folders" dialog on that root, and a switched-off
    /// catalog is turned on right here. It reads the state and returns what was pressed — the
    /// actions are applied by `catalog_block`, after the menu is drawn.
    pub(crate) fn catalog_menu(&self, ui: &mut egui::Ui) -> CatalogAction {
        let lang = self.settings.lang;
        let mut action = CatalogAction::default();
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        ui.add_space(2.0);
        caps_label(ui, t(lang, "Storage catalogs"));
        ui.add_space(2.0);
        hairline(ui);
        ui.add_space(2.0);
        let (files, bytes) = self.catalog_visible;
        let all_facts = catalog_facts_line(lang, files, bytes);
        let hint = i18n::fill(
            lang,
            "the whole visible index: {} — drop the scope",
            std::slice::from_ref(&all_facts),
        );
        let all = CatalogRowInfo {
            name: t(lang, "All catalogs").to_string(),
            facts: all_facts.clone(),
            off: false,
            root: None,
        };
        if catalog_row(ui, self.catalog_scope.is_none(), &all, &hint, lang).clicked {
            action.pick = Some(None);
        }
        for (root, files, bytes) in &self.catalog_facts {
            let off = self.settings.root_off(root);
            let facts = if off {
                t(lang, "off").to_string()
            } else {
                catalog_facts_line(lang, *files, *bytes)
            };
            let mut hint = format!("{} · {}", root, facts);
            if !Path::new(root).is_dir() {
                hint.push_str(&i18n::fill(
                    lang,
                    " · this folder is not on disk: the rows stay until the index is cleaned",
                    &[],
                ));
            }
            hint.push_str(&i18n::fill(
                lang,
                " · a click shows this catalog alone; the gear opens its settings",
                &[],
            ));
            let info = CatalogRowInfo {
                name: catalog_name(root),
                facts: facts.clone(),
                off,
                root: Some(root),
            };
            let row = catalog_row(
                ui,
                self.catalog_scope.as_deref() == Some(root.as_str()),
                &info,
                &hint,
                lang,
            );
            if row.clicked {
                action.pick = Some(Some(root.clone()));
            }
            if let Some(root) = row.settings {
                action.focus = Some(root);
            }
            if let Some(root) = row.switched_on {
                action.switched = Some((root, true));
            }
        }
        ui.add_space(2.0);
        hairline(ui);
        ui.add_space(2.0);
        if word_button(ui, Icon::CreateNewFolder, t(lang, "Connect a catalog…")).clicked() {
            action.connect = true;
        }
        if word_button(ui, Icon::Sync, t(lang, "Re-index"))
            .on_hover_text(t(lang, INDEX_HINT))
            .clicked()
        {
            action.reindex = true;
        }
        action
    }

    /// The facts of one catalog or of the whole visible index: "86.4 GiB · 7 370 files" — the
    /// second line of the pill and of every row of its menu (M26.7).
    pub(crate) fn catalog_facts_for(&self, scope: Option<&str>) -> (usize, i64) {
        match scope {
            None => self.catalog_visible,
            Some(root) => self
                .catalog_facts
                .iter()
                .find(|(r, _, _)| r == root)
                .map(|(_, n, b)| (*n, *b))
                .unwrap_or((0, 0)),
        }
    }

    /// A choice in the catalog menu (M26.7): the scope is a filter of the window, not a change of
    /// the DB. The rows of the other roots leave the grid, the calendar, the trash, the faces and
    /// every counter; a selection that no longer fits is cleared with the reason in the status.
    pub(crate) fn set_catalog_scope(&mut self, scope: Option<String>) {
        let scope = scope.filter(|s| self.roots.iter().any(|r| r == s));
        if self.catalog_scope == scope {
            return;
        }
        let had_pick = !self.picked.is_empty();
        self.catalog_scope = scope;
        self.reload();
        let lang = self.settings.lang;
        let (files, bytes) = self.catalog_facts_for(self.catalog_scope.as_deref());
        let facts = catalog_facts_line(lang, files, bytes);
        self.status = match &self.catalog_scope {
            Some(root) => i18n::fill(
                lang,
                "catalog “{}”: {} — the DB is untouched",
                &[catalog_name(root), facts],
            ),
            None => i18n::fill(lang, "all catalogs: {} — the DB is untouched", &[facts]),
        };
        if had_pick {
            self.picked.clear();
            self.pick_anchor = None;
            let reason = t(lang, "the selection is cleared: the catalog changed");
            self.status
                .push_str(&i18n::fill(lang, " · {}", &[reason.to_string()]));
        }
        self.pick_scope = self.pick_scope_now();
    }

    /// Switch a catalog on or off from the menu (M26.1, M26.7): the same setting the folder list's
    /// box writes. Switching off the catalog that is in scope clears the scope — an empty scope
    /// would hide the whole window behind a switch that is about showing, not deleting.
    pub(crate) fn switch_root(&mut self, root: &str, on: bool) {
        let lang = self.settings.lang;
        self.settings.set_root_off(root, !on);
        self.save_settings();
        if !on && self.catalog_scope.as_deref() == Some(root) {
            self.catalog_scope = None;
        }
        self.reload();
        let lang = if on { lang } else { self.settings.lang };
        self.status = if on {
            i18n::fill(
                lang,
                "{} is switched on again: the rows are back, nothing was read from disk",
                &[root.to_string()],
            )
        } else {
            i18n::fill(
                lang,
                "{} is switched off: its files are hidden from every view, the rows stay",
                &[root.to_string()],
            )
        };
    }

}
