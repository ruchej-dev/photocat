//! The group list of the People screen: the right panel and the narrow window's left panel (M22.26).
use crate::db;
use crate::i18n::{self, t};
use crate::ui::app::App;
use crate::ui::buttons::*;
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::image::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;
use std::collections::HashMap;

impl App {
    /// The list of groups as a block: a wide window draws it in the right panel, a narrow one keeps
    /// it here, in the left panel (M22.26, M26.14).
    pub(crate) fn face_groups_block(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        block(ui, |ui| {
            ui.label(
                egui::RichText::new(t(lang, "Groups"))
                    .size(11.0)
                    .color(dim(ui)),
            );
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt("face-clusters")
                .max_height(220.0)
                .show(ui, |ui| self.face_list_rows(ui));
        });
    }

    /// The rows of the group list: "All people", then every group with a tick for the "all
    /// together" search and the best face of the group as its icon (M22.26).
    pub(crate) fn face_list_rows(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        // The "all together" search needs two groups: with fewer marked it is simply off, so the
        // switch can never claim a search that is not there (M26.14).
        if self.face_picked_clusters.len() < 2 {
            self.face_together = false;
        }
        let clusters = self.face_clusters.clone();
        // The faces are ordered by quality, so the first one of a group is its icon.
        let mut best: HashMap<i64, (i64, Option<String>)> = HashMap::new();
        for f in &self.face_views {
            if let Some(cid) = f.cluster_id {
                best.entry(cid).or_insert((f.id, f.thumb.clone()));
            }
        }
        // The quarantine stands above the groups (M26.17): the proposals need an answer, and a
        // face that waits here is not in any group yet. The row is always there — zero is a number
        // too, and the empty list explains how proposals appear.
        let quarantine = self.face_proposals.len();
        if ui
            .selectable_label(
                self.face_quarantine,
                format!("{} · {}", t(lang, "Quarantine"), quarantine),
            )
            .on_hover_text(t(
                lang,
                "faces that resemble a person you named; nothing has joined a group until you confirm",
            ))
            .clicked()
        {
            self.face_quarantine = true;
            self.face_selected_cluster = None;
            self.face_label_input.clear();
        }
        if ui
            .selectable_label(
                !self.face_quarantine && self.face_selected_cluster.is_none(),
                format!("{} · {}", t(lang, "All people"), self.face_faces),
            )
            .clicked()
        {
            self.face_quarantine = false;
            self.face_selected_cluster = None;
            self.face_label_input.clear();
        }
        for c in clusters {
            let label = if c.label.is_empty() {
                t(lang, "no name").to_string()
            } else {
                c.label.clone()
            };
            ui.horizontal(|ui| {
                let mut mark = self.face_picked_clusters.contains(&c.id);
                if ui
                    .checkbox(&mut mark, "")
                    .on_hover_text(t(lang, "mark the group for the “all together” search"))
                    .changed()
                {
                    if mark {
                        self.face_picked_clusters.insert(c.id);
                    } else {
                        self.face_picked_clusters.remove(&c.id);
                    }
                }
                let (face_id, thumb) = best
                    .get(&c.id)
                    .map(|(id, thumb)| (Some(*id), thumb.as_deref()))
                    .unwrap_or((None, None));
                self.face_avatar(ui, face_id, thumb, 20.0);
                let line = format!(
                    "{label} · {}",
                    i18n::count(lang, c.photos as usize, "photo")
                );
                if ui
                    .selectable_label(
                        !self.face_quarantine && self.face_selected_cluster == Some(c.id),
                        line,
                    )
                    .clicked()
                {
                    self.face_quarantine = false;
                    self.face_selected_cluster = Some(c.id);
                    self.face_label_input = c.label;
                }
            });
        }
    }

    /// The icon of a group row: its best face. The texture goes to the same cache the tiles use;
    /// a group without a crop keeps the face glyph (M22.26).
    pub(crate) fn face_avatar(
        &mut self,
        ui: &mut egui::Ui,
        face_id: Option<i64>,
        thumb: Option<&str>,
        size: f32,
    ) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let Some(face_id) = face_id else {
            paint_icon(ui.painter(), rect.center(), size * 0.30, Icon::Face, dim(ui));
            return;
        };
        if !self.face_textures.contains_key(&face_id) && !self.face_missing.contains(&face_id) {
            let dir = db::cache_dir().join("faces");
            match thumb.and_then(|rel| {
                load_texture(ui.ctx(), &dir.join(rel), &format!("face{face_id}"))
            }) {
                Some(t) => {
                    self.face_textures.insert(face_id, t);
                }
                None => {
                    self.face_missing.insert(face_id);
                }
            }
        }
        match self.face_textures.get(&face_id) {
            Some(t) => {
                ui.painter().with_clip_rect(rect).image(
                    t.id(),
                    fit_rect(rect, t.size_vec2()),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            None => paint_icon(ui.painter(), rect.center(), size * 0.30, Icon::Face, dim(ui)),
        }
    }

    /// The right panel of the "People" screen: the list of groups, not the card of a file (M22.26).
    pub(crate) fn faces_panel(&mut self, ui: &mut egui::Ui) {
        panel_edge(ui, true);
        let lang = self.settings.lang;
        let th = theme(ui);
        // The same 44 px header band as the details panel, with the face glyph instead of "File
        // details" and no "×": this list is the screen's content, it does not open or close.
        let w = ui.available_width();
        let (band, _) = ui.allocate_exact_size(egui::vec2(w, PANEL_HEAD_H), egui::Sense::hover());
        ui.painter().rect_filled(band, 0.0, th.card);
        ui.painter().hline(
            band.x_range(),
            band.bottom() - 0.5,
            egui::Stroke::new(1.0, th.border),
        );
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(band.shrink2(egui::vec2(PANEL_PAD, 0.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    icon_mark(ui, Icon::Face, 14.0);
                    ui.label(
                        egui::RichText::new(t(lang, "Groups"))
                            .size(12.0)
                            .strong(),
                    );
                });
            },
        );
        egui::ScrollArea::vertical()
            .id_salt("face-groups")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::same(PANEL_PAD as i8))
                    .show(ui, |ui| self.face_list_rows(ui));
            });
    }

}
