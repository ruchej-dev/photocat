//! "Tags": the two thresholds of the card, the filter's own threshold and the dictionary editor
//! (M27.6, step 6). An edit of the dictionary recomputes the weights from the stored vectors and
//! never re-reads a photo.

use photocat_data::db::{self, Progress};
use photocat_ml::embed;
use photocat_core::i18n::{self, t};
use crate::app::App;
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::theme::{accent, dim};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;

impl App {
    pub(crate) fn settings_tags(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Tag filter threshold"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        self.tag_filter_slider(ui);
        let hits = self
            .tags
            .values()
            .filter(|scores| {
                scores
                    .iter()
                    .any(|(tag, score)| *score >= self.tag_threshold(tag))
            })
            .count();
        let above = if self.tags.is_empty() {
            t(lang, "tags are not computed yet").to_string()
        } else {
            match lang {
                i18n::Lang::En => format!(
                    "above the threshold: {hits} of {} files with tags; the percentile is \
                     computed per tag",
                    self.tags.len()
                ),
                i18n::Lang::Ru => i18n::fill(
                    lang,
                    "above the threshold: {} of {} files with tags; the percentile is counted per tag",
                    &[self.tags.len().to_string()]
                ),
            }
        };
        ui.label(egui::RichText::new(above).size(11.0).color(dim(ui)));
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t(lang, "Confident tag threshold (cosine)"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(
            egui::Slider::new(&mut self.settings.tag_show, 0.10..=0.50).step_by(0.01),
        );
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        ui.label(
            egui::RichText::new(t(
                lang,
                "This is about the card, OCR and the {tag} in the showcase, not the filter: a tag is highlighted only when it is above the threshold and clearly ahead of the second one.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t(lang, "Margin over the second tag"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(egui::Slider::new(&mut self.settings.tag_margin, 0.0..=0.10));
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "A lower threshold — more tags and more mistakes. “Remove” on a tag in the card hides it for one photo and survives a recompute.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        self.settings_tag_dictionary(ui);
    }

    /// The dictionary editor (M15.4): labels and prompts are stored in the DB per model.
    /// An edit does not recompute the photos: the image vectors do not depend on the prompts.
    fn settings_tag_dictionary(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Tag dictionary"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.label(
            egui::RichText::new(t(
                lang,
                "The label and the prompts live in the DB per model. Editing prompts does not re-read photos: the vectors are already stored, only the weights are recomputed.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if self.tag_defs.is_empty() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "the dictionary is not seeded yet — it appears after the first “Compute tags”",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        self.tag_dictionary_rows(ui);
        self.tag_dictionary_actions(ui);
    }

    /// The rows of the dictionary: a tick, the label, the percentile and the removal, then
    /// the prompts of the tag. An edit is saved at once; the label is the one the owner sees.
    fn tag_dictionary_rows(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let mut edited: Option<db::TagDef> = None;
        let mut removed: Option<String> = None;
        for d in self.tag_defs.iter_mut() {
            ui.add_space(6.0);
            // A wrapped row (M26.13): a tick, the label, the percentile and the removal are 420 px
            // wide together and a 402 px pane must not be widened by them.
            ui.horizontal_wrapped(|ui| {
                if ui
                    .checkbox(&mut d.enabled, "")
                    .on_hover_text(t(
                        lang,
                        "a disabled tag is not computed and not shown in the filter",
                    ))
                    .changed()
                {
                    edited = Some(d.clone());
                }
                if ui
                    .add(egui::TextEdit::singleline(&mut d.label).desired_width(130.0))
                    .on_hover_text(t(
                        lang,
                        "the label in Russian: it is shown in the filter and in the card",
                    ))
                    .changed()
                {
                    edited = Some(d.clone());
                }
                let mut pct = d.min_percentile;
                if ui
                    .add(
                        egui::DragValue::new(&mut pct)
                            .range(0..=100)
                            .speed(1)
                            .suffix("%"),
                    )
                    .on_hover_text(t(lang, "the minimum percentile for showing this tag"))
                    .changed()
                {
                    d.min_percentile = pct;
                    edited = Some(d.clone());
                }
                if word_button(ui, Icon::Delete, t(lang, "Remove from the dictionary")).clicked()
                {
                    removed = Some(d.id.clone());
                }
            });
            let mut text = d.prompts.join("\n");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(1)
                        .desired_width(f32::INFINITY)
                        .hint_text(t(
                            lang,
                            "prompts: one per line; 2–3 general templates",
                        )),
                )
                .changed()
            {
                d.prompts = text
                    .lines()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect();
                edited = Some(d.clone());
            }
        }
        if let Some(d) = edited {
            self.save_tag_def_row(&d);
        }
        if let Some(id) = removed {
            self.delete_tag_def_row(&id);
        }
    }

    /// The fields for a new label, the five actions and the JSON path (M15.4). The actions
    /// wrap: as one row they asked for 716 px inside the 520 px column (M26.13).
    fn tag_dictionary_actions(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_space(8.0);
        // The two fields wrap and the second one takes what is left (M26.13): 150 + 260 = 410 px
        // as one unwrapped row would widen the pane at a narrow window.
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.tag_new_label)
                    .desired_width(150.0)
                    .hint_text(t(lang, "a new label, e.g. “Wardrobe”")),
            );
            let prompt = (ui.available_width() - 8.0).clamp(120.0, 260.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.tag_new_prompts)
                    .desired_width(prompt)
                    .hint_text(t(lang, "prompt: “a photo of a wardrobe”")),
            );
        });
        let mut add = false;
        let mut retag = false;
        let mut export = false;
        let mut import = false;
        let mut reset = false;
        // The five actions wrap (M26.13): as one horizontal row they asked for 716 px inside the
        // 520 px column and widened the whole dialog by 172 px.
        ui.horizontal_wrapped(|ui| {
            add = ui
                .add_enabled(
                    !self.tag_new_label.trim().is_empty(),
                    WordButton::new(Icon::Add, t(lang, "Add to the dictionary")),
                )
                .on_hover_text(t(
                    lang,
                    "then “Recompute tags”: the weights are recomputed from the stored vectors",
                ))
                .clicked();
            let can = self.retag_rx.is_none() && embed::model_present(&self.settings);
            let title = if self.tag_dict_dirty {
                format!("{} •", t(lang, "Recompute tags"))
            } else {
                t(lang, "Recompute tags").to_string()
            };
            retag = ui
                .add_enabled(can, WordButton::new(Icon::Refresh, title))
                .on_hover_text(t(
                    lang,
                    "recompute the tag weights from the vectors already stored, without running CLIP over the photos again",
                ))
                .clicked();
            export = ui
                .add(WordButton::new(Icon::Download, t(lang, "Export JSON")))
                .on_hover_text(t(
                    lang,
                    "the dictionary without paths or photos — it can be moved to another machine",
                ))
                .clicked();
            import = ui
                .add(WordButton::new(Icon::Upload, t(lang, "Import JSON")))
                .on_hover_text(t(
                    lang,
                    "replace the model dictionary with a file; the old weights disappear after a recompute",
                ))
                .clicked();
            reset = ui
                .add(WordButton::new(Icon::Restore, t(lang, "Restore the defaults")))
                .on_hover_text(t(
                    lang,
                    "the 14 general tags from the code; your edits will be replaced",
                ))
                .clicked();
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.tag_json_path)
                .desired_width(f32::INFINITY)
                .hint_text(t(
                    lang,
                    "the JSON file for export/import; empty — <cache>/photocat/tags.json",
                )),
        );
        if self.tag_dict_dirty {
            ui.label(
                egui::RichText::new(t(lang, "the dictionary has changed — press “Recompute tags”"))
                    .size(11.0)
                    .color(accent(ui)),
            );
        }
        if add {
            self.add_tag_def();
        }
        if retag {
            self.start_retag();
        }
        if export {
            self.export_tag_defs();
        }
        if import {
            self.import_tag_defs();
        }
        if reset {
            self.reset_tag_defs();
        }
    }

    fn save_tag_def_row(&mut self, d: &db::TagDef) {
        let lang = self.settings.lang;
        let r = db::open(&self.db_path).and_then(|c| db::save_tag_def(&c, d));
        match r {
            Ok(()) => {
                self.tag_dict_dirty = true;
                self.status = i18n::fill(lang, "dictionary: “{}” saved", std::slice::from_ref(&d.label));
            }
            Err(e) => {
                // The label may have collided with a taken one: show the dictionary from the DB, not our copy.
                if let Ok(c) = db::open(&self.db_path)
                    && let Ok(defs) =
                        db::load_tag_defs(&c, embed::active_entry(&self.settings).id)
                {
                    self.tag_defs = defs;
                }
                self.fail(i18n::fill(lang, "the dictionary is not saved: {}", &[e.to_string()]));
            }
        }
    }

    fn add_tag_def(&mut self) {
        let lang = self.settings.lang;
        let label = self.tag_new_label.trim().to_string();
        if label.is_empty() {
            return;
        }
        if self.tag_defs.iter().any(|d| d.label == label) {
            self.fail(i18n::fill(
                lang,
                "the tag “{}” is in the dictionary already",
                std::slice::from_ref(&label),
            ));
            return;
        }
        let n = self
            .tag_defs
            .iter()
            .filter_map(|d| d.id.strip_prefix("custom-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        let prompts: Vec<String> = self
            .tag_new_prompts
            .lines()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect();
        let d = db::TagDef {
            model: embed::active_entry(&self.settings).id.to_string(),
            id: format!("custom-{n}"),
            label,
            prompts,
            enabled: true,
            position: self.tag_defs.iter().map(|d| d.position).max().unwrap_or(0) + 1,
            min_percentile: 0,
        };
        let r = db::open(&self.db_path).and_then(|c| db::save_tag_def(&c, &d));
        match r {
            Ok(()) => {
                self.tag_new_label.clear();
                self.tag_new_prompts.clear();
                self.tag_defs.push(d.clone());
                self.tag_dict_dirty = true;
                self.status = i18n::fill(
                    lang,
                    "the tag “{}” is added — press “Recompute the tags”",
                    std::slice::from_ref(&d.label),
                );
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "tag not added"))),
        }
    }

    fn delete_tag_def_row(&mut self, id: &str) {
        let lang = self.settings.lang;
        let model = embed::active_entry(&self.settings).id.to_string();
        let r = db::open(&self.db_path)
            .and_then(|c| db::delete_tag_def(&c, &model, id));
        match r {
            Ok(_) => {
                self.tag_defs.retain(|d| d.id != id);
                self.tag_dict_dirty = true;
                self.status = t(
                    lang,
                    "the tag is removed from the dictionary — its weights disappear after “Recompute tags”",
                )
                .into();
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "tag not removed"))),
        }
    }

    fn reset_tag_defs(&mut self) {
        let lang = self.settings.lang;
        let entry = embed::active_entry(&self.settings);
        let r = embed::reset_to_defaults(&self.db_path, entry).map(|defs| {
            self.tag_defs = defs;
        });
        match r {
            Ok(()) => {
                self.tag_dict_dirty = true;
                self.status = t(
                    lang,
                    "the dictionary is back to the default — press “Recompute tags”",
                )
                .into();
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "dictionary not reset"))),
        }
    }

    fn tag_json_file(&self) -> PathBuf {
        let p = self.tag_json_path.trim();
        if p.is_empty() {
            db::cache_dir().join("tags.json")
        } else {
            PathBuf::from(p)
        }
    }

    fn export_tag_defs(&mut self) {
        let lang = self.settings.lang;
        let path = self.tag_json_file();
        let json = embed::tag_defs_to_json(&self.tag_defs);
        match std::fs::write(&path, json) {
            Ok(()) => {
                self.tag_json_path = path.to_string_lossy().to_string();
                self.status = match lang {
                    i18n::Lang::En => format!(
                        "dictionary exported: {} ({})",
                        path.display(),
                        i18n::count(
                            lang,
                            self.tag_defs.len(),"tag")
                    ),
                    i18n::Lang::Ru => format!(
                        "dictionary exported: {} ({} tags)",
                        path.display(),
                        self.tag_defs.len()
                    ),
                };
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "dictionary not exported"))),
        }
    }

    fn import_tag_defs(&mut self) {
        let lang = self.settings.lang;
        let path = self.tag_json_file();
        let model = embed::active_entry(&self.settings).id.to_string();
        let r = std::fs::read_to_string(&path)
            .map_err(|e| {
                anyhow::anyhow!(
                    "{} {}: {e}",
                    t(lang, "cannot read"),
                    path.display()
                )
            })
            .and_then(|text| embed::tag_defs_from_json(&model, &text))
            .and_then(|defs| {
                embed::import_defs(&self.db_path, &model, &defs)?;
                Ok(defs)
            });
        match r {
            Ok(defs) => {
                self.tag_json_path = path.to_string_lossy().to_string();
                self.tag_defs = defs;
                self.tag_dict_dirty = true;
                self.status = i18n::fill(lang, "the dictionary is loaded: {} tags — press “Recompute the tags”", &[self.tag_defs.len().to_string()]);
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "dictionary not loaded"))),
        }
    }

    fn start_retag(&mut self) {
        if self.retag_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.embed_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.retag_rx = Some(rx);
        self.status = t(lang, "CLIP: recomputing tags from the stored vectors…").into();
        std::thread::spawn(move || {
            let r = embed::retag(&db_path, 8, Some(progress));
            let _ = tx.send(r);
        });
    }
}
