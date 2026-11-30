//! The AI model block of the left panel: the state, the pass and the tag filter (M25.6).
use photocat_data::db;
use photocat_ml::embed;
use photocat_core::i18n::{self, t};
use crate::app::App;
use crate::buttons::*;
use crate::icon::*;
use crate::theme::*;
use crate::widgets::*;

impl App {
    /// The model block: the state, "Compute tags", the filter by tag.
    pub(crate) fn model_block(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        block(ui, |ui| {
            ui.label(
                egui::RichText::new(t(lang, "AI model"))
                    .size(11.0)
                    .color(dim(ui)),
            );
            ui.add_space(2.0);
            if embed::model_present(&self.settings) {
                let entry = embed::active_entry(&self.settings);
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {}",
                        t(lang, entry.title),
                        db::human_in(lang, embed::model_bytes_in(&self.settings.models_dir, entry))
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
                let defs = self.tag_defs.iter().filter(|d| d.enabled).count().max(1);
                let hint = match lang {
                    i18n::Lang::En => format!(
                        "run CLIP locally over the previews: {defs} approximate categories; \
                         look for a specific thing with free-word semantic search; \
                         nothing is sent anywhere"
                    ),
                    i18n::Lang::Ru => i18n::fill(
                        lang,
                        "run CLIP locally over the previews: {} approximate categories; look for the thing you need with a word search; nothing is sent anywhere",
                        &[self.tag_defs.iter().filter(|d| d.enabled).count().to_string()],
                    ),
                };
                if ui
                    .add_enabled(
                        self.embed_rx.is_none(),
                        WordButton::new(Icon::AutoAwesome, t(lang, "Compute tags")),
                    )
                    .on_hover_text(hint)
                    .clicked()
                {
                    self.start_embed();
                }
                let tagged = self
                    .items
                    .iter()
                    .filter(|r| {
                        self.tags.get(&r.id).is_some_and(|t| {
                            embed::confident_tag_with(
                                t,
                                self.settings.tag_show,
                                self.settings.tag_margin,
                            )
                            .is_some()
                        })
                    })
                    .count();
                ui.label(
                    egui::RichText::new(format!(
                        "{} {tagged}",
                        t(lang, "with a confident tag:")
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
                let free = i18n::fill(
                    lang,
                    "a free word search understands any words, not only the {} tags",
                    &[defs.to_string()],
                );
                ui.label(
                    egui::RichText::new(free).size(11.0).color(dim(ui)),
                );
                if let Some(hits) = &self.semantic_hits {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            t(lang, "search"),
                            i18n::count(
                                lang,
                                hits.len(),"file")
                        ))
                        .size(11.0)
                        .color(dim(ui)),
                    );
                }
            } else {
                ui.label(
                    egui::RichText::new(t(lang, "model not downloaded"))
                        .size(11.0)
                        .color(dim(ui)),
                );
            }
            // The model's path, size limit and choice live in "Settings → AI model" only (M25.6):
            // the panel keeps the state and the pass, not a second settings screen.
        });
    }

}
