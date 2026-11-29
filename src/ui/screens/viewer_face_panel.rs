//! The right panel of the full screen (M27.6): every photo that carries the face picked in the
//! frame, oldest first (M22.28).

use crate::db;
use crate::i18n::{self, t};
use crate::ui::app::{file_name, App, FaceFocus};
use crate::ui::buttons::*;
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::image::*;
use crate::ui::text::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;

impl App {
    /// The right panel of the full screen: every photo that carries the picked face, oldest
    /// first (M22.28). A click on a row opens that photo; the "×" in the band closes the panel.
    /// Returns the photo picked in the list and whether the band asked to close.
    pub(crate) fn viewer_face_panel(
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

}
