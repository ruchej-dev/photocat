//! "AI model": the catalogue, the folder of the weights, the download limit and the consent
//! (M27.6, step 6). The face model lives on the People screen (M26.5); this pane is the CLIP
//! tower only.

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
    pub(crate) fn settings_model(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let current = self.settings_model_pick(ui);
        self.settings_model_state(ui, current);
        ui.add_space(12.0);
        self.settings_model_folder(ui);
        ui.add_space(12.0);
        self.settings_model_download(ui);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "Tags and vectors belong to the model: after switching models they must be computed again.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }

    /// The catalogue: one model is active, switching it drops the vectors of the old one.
    fn settings_model_pick(&mut self, ui: &mut egui::Ui) -> &'static embed::ModelEntry {
        let lang = self.settings.lang;
        let current = embed::active_entry(&self.settings);
        let current_id = current.id;
        let mut chosen = current_id;
        ui.label(egui::RichText::new(t(lang, "Model")).size(12.0).color(dim(ui)));
        ui.add_space(2.0);
        egui::ComboBox::from_id_salt("model_pick")
            .width(380.0)
            .selected_text(format!(
                "{} — {} {} · {}",
                t(lang, current.title),
                current.dim,
                t(lang, "dims"),
                db::human_in(lang, current.bytes() as i64)
            ))
            .show_ui(ui, |ui| {
                for e in embed::catalog() {
                    ui.selectable_value(
                        &mut chosen,
                        e.id,
                        format!(
                            "{} — {} {} · {} · {} · {}",
                            t(lang, e.title),
                            e.dim,
                            t(lang, "dims"),
                            db::human_in(lang, e.bytes() as i64),
                            e.license,
                            t(lang, e.note)
                        ),
                    );
                }
            });
        if chosen != current_id {
            self.settings.model_id = chosen.to_string();
            self.ml_model = None;
            self.semantic_hits = None;
            self.save_settings();
            self.reload();
        }
        ui.add_space(8.0);
        embed::active_entry(&self.settings)
    }

    /// What lies on disk for the active model and the sha256 check of it (M26.5 keeps "Check the
    /// model" here as well as on the People page).
    fn settings_model_state(&mut self, ui: &mut egui::Ui, current: &embed::ModelEntry) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Model state"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let present = embed::model_present(&self.settings);
        let state = if present {
            format!(
                "{} · {}",
                t(lang, "Downloaded · verified"),
                db::human_in(
                    lang,
                    embed::model_bytes_in(&self.settings.models_dir, current)
                )
            )
        } else {
            t(lang, "Not downloaded").to_string()
        };
        ui.label(egui::RichText::new(state).size(12.0).color(if present {
            accent(ui)
        } else {
            dim(ui)
        }));
        if word_button(ui, Icon::CheckCircle, t(lang, "Check the model")).clicked() {
            match embed::check_model(&self.settings) {
                Ok(()) => {
                    self.status = i18n::fill(lang, "the model {} is verified: the sha256 matches", &[t(lang, embed::active_entry(&self.settings).title).to_string()])
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "the model is not ready")),
            }
        }
        ui.add_space(12.0);
    }

    /// The folder of the weights, the download limit and the whole catalogue with its state.
    fn settings_model_folder(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Model folder"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        // A wrapped row (M26.13): the field and its button never ask for more than the 520 px
        // column, so the dialog cannot be widened by a path.
        ui.horizontal_wrapped(|ui| {
            let field = (ui.available_width() - 150.0).clamp(120.0, 380.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.models_dir_input)
                    .hint_text(t(lang, "where to download the weights"))
                    .desired_width(field),
            );
            if word_button(ui, Icon::Check, t(lang, "Apply the path")).clicked() {
                let p = self.models_dir_input.trim();
                if p.is_empty() {
                    self.status = t(lang, "the model path is empty").into();
                } else {
                    self.settings.models_dir = PathBuf::from(p);
                    self.save_settings();
                    self.reload();
                }
            }
        });
        ui.label(
            egui::RichText::new(self.settings.models_dir.display().to_string())
                .size(11.0)
                .color(dim(ui)),
        );
        ui.add_space(12.0);

        ui.label(
            egui::RichText::new(t(lang, "Download limit"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::Slider::new(&mut self.settings.max_model_mb, 50..=2000)
                    .suffix(t(lang, " MiB"))
                    .step_by(10.0),
            );
            if r.drag_stopped() || r.lost_focus() {
                self.save_settings();
            }
        });
        ui.label(
            egui::RichText::new(t(
                lang,
                "A model over the limit is not downloaded. If the chosen one is unavailable, the downloader looks for a compatible one within the limit.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        for e in embed::catalog() {
            let present = embed::model_present_in(&self.settings.models_dir, e);
            let fits = e.fits(self.settings.max_model_mb);
            let state = if present {
                t(lang, "in place")
            } else if fits {
                t(lang, "not downloaded")
            } else {
                t(lang, "over the limit")
            };
            ui.label(
                egui::RichText::new(format!(
                    "{} — {} {} · {} · {} · {}",
                    t(lang, e.title),
                    e.dim,
                    t(lang, "dims"),
                    db::human_in(lang, e.bytes() as i64),
                    e.license,
                    state
                ))
                .size(12.0),
            );
        }
        ui.add_space(12.0);
    }

    /// The consent (AGENTS.md §1: no download without a click) and the two passes that must not
    /// run together.
    fn settings_model_download(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Network consent"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        ui.checkbox(
            &mut self.download_consent,
            t(
                lang,
                "I allow the model weights to be downloaded (photos, paths and queries are not sent)",
            ),
        );
        ui.label(
            egui::RichText::new(t(
                lang,
                "The network is used only when “Download the model” is pressed. No user data is sent.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        let busy = self.download_rx.is_some();
        ui.horizontal(|ui| {
            let b = WordButton::primary(Icon::Download, t(lang, "Download the model"));
            if ui
                .add_enabled(self.download_consent && !busy, b)
                .clicked()
            {
                self.start_download();
            }
            if ui
                .add_enabled(
                    self.embed_rx.is_none() && embed::model_present(&self.settings),
                    WordButton::new(Icon::AutoAwesome, t(lang, "Compute tags")),
                )
                .clicked()
            {
                self.start_embed();
            }
        });
        if !self.download_consent {
            ui.label(
                egui::RichText::new(t(lang, "the button is disabled: network consent is required"))
                    .size(11.0)
                    .color(dim(ui)),
            );
        }
        if let Some(p) = &self.download_progress {
            let (done, total) = (p.done(), p.total());
            let frac = if total > 0 {
                done as f32 / total as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(frac)
                    .desired_width(380.0)
                    .text(if total > 0 {
                        format!("{}: {done}/{total}", t(lang, "files:"))
                    } else {
                        p.msg()
                    }),
            );
            ui.label(egui::RichText::new(p.msg()).size(11.0).color(dim(ui)));
        }
    }

    fn start_download(&mut self) {
        let lang = self.settings.lang;
        if self.download_rx.is_some() || !self.download_consent {
            return;
        }
        let settings = self.settings.clone();
        let requested = settings.model_id.clone();
        let progress = Arc::new(Progress::default());
        self.download_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.download_rx = Some(rx);
        self.status = t(lang, "downloading a model: weights only, no user data").into();
        std::thread::spawn(move || {
            let r = embed::download_model(&settings, &requested, true, Some(progress));
            let _ = tx.send(r);
        });
    }
}
