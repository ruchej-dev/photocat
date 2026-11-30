//! The People screen (M27.6, step 5): the settings of the face passes, the groups, the
//! quarantine of the automatic matches and the tiles of the faces.

use photocat_data::db;
use photocat_ml::faces;
use photocat_core::i18n::{self, t, Lang};
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::theme::{accent, dim};
use crate::widgets::{block, tuning_row};

/// What the owner pressed in the settings block of the People screen (M26.14). The block is drawn
/// inside the content panel, where the tiles already hold the textures, so it borrows its numbers
/// and the consent rather than the whole `App` and reports the press for the frame to apply.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum FaceSettingsPress {
    #[default]
    None,
    Save,
    Check,
    Download,
    StopDownload,
    FindFaces,
    Recluster,
    StopPass,
    /// The thresholds open and close (M26.16).
    Tune,
    /// Look for the named people only, without rebuilding the groups (M26.17).
    Match,
}

/// The settings of the People screen (M26.14, compact since M26.16): one line of state, one line of
/// counters, one row of actions and, on demand, the three thresholds with a count of what the
/// matching sliders would do. They were the block of the left panel since M26.5; the page that owns
/// the faces owns its settings, and the left panel stays the map of the application.
pub(crate) struct FaceSettings<'a> {
    pub(crate) lang: Lang,
    pub(crate) threshold: &'a mut f32,
    pub(crate) match_at: &'a mut f32,
    pub(crate) match_margin: &'a mut f32,
    pub(crate) consent: &'a mut bool,
    pub(crate) model_here: bool,
    pub(crate) model_bytes: i64,
    pub(crate) downloading: bool,
    pub(crate) download_progress: Option<&'a db::Progress>,
    pub(crate) pass_running: bool,
    pub(crate) pass_progress: Option<&'a db::Progress>,
    pub(crate) clusters: usize,
    pub(crate) faces: i64,
    pub(crate) photos: i64,
    pub(crate) todo: i64,
    pub(crate) images: i64,
    pub(crate) skipped: i64,
    /// Faces waiting in the quarantine (M26.17): named in the counters and counted by the list.
    pub(crate) quarantine: usize,
    /// The thresholds are open. The page spends the room only when the owner asks for it (M26.16).
    pub(crate) open: bool,
    /// What the matching step would propose at the openness and the lead shown (M26.16): counted in
    /// the background, never per frame.
    pub(crate) plan: Option<&'a faces::MatchReport>,
    /// The values the plan was counted at, so a stale count names its own numbers.
    pub(crate) plan_at: Option<(f32, f32)>,
    /// The count is running; the row says so instead of showing an older number as the new one.
    pub(crate) plan_counting: bool,
    /// Why "Rebuild groups" cannot start now (M29.4): a pass is writing the faces it reads. The
    /// reason comes from `App::busy_reason` and is the button's hint while it is disabled.
    pub(crate) recluster_reason: Option<String>,
}

impl FaceSettings<'_> {
    pub(crate) fn draw(&mut self, ui: &mut egui::Ui) -> FaceSettingsPress {
        let mut press = FaceSettingsPress::None;
        block(ui, |ui| {
            press = self.draw_model(ui);
            self.draw_counters(ui);
            let actions = self.draw_actions(ui);
            if actions != FaceSettingsPress::None {
                press = actions;
            }
            let tune = self.draw_tuning(ui);
            if tune != FaceSettingsPress::None {
                press = tune;
            }
        });
        press
    }

    /// The model, its size and its licence, and the consent with the download.
    fn draw_model(&mut self, ui: &mut egui::Ui) -> FaceSettingsPress {
        let lang = self.lang;
        let mut press = FaceSettingsPress::None;
            // The model, its size and its licence: the weights come by the owner's press only and
            // never leave the machine afterwards. The one action of the line rides next to it, so
            // with the weights in place the block opens with two facts and no button of its own.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {} · {}",
                        faces::MODEL_ID,
                        db::human_in(lang, self.model_bytes),
                        if self.model_here {
                            t(lang, "in place")
                        } else {
                            t(lang, "not downloaded")
                        }
                    ))
                    .size(11.0)
                    .color(if self.model_here { accent(ui) } else { dim(ui) }),
                );
                if self.model_here
                    && !self.downloading
                    && word_button(ui, Icon::CheckCircle, t(lang, "Check the face model")).clicked()
                {
                    press = FaceSettingsPress::Check;
                }
            });
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use",
                ))
                .size(10.0)
                .color(dim(ui)),
            );
            // The consent and the download stand here only while the weights are missing or coming:
            // with the model in place the block keeps its room for the pass (M26.5).
            if !self.model_here || self.downloading {
                ui.add_space(4.0);
                ui.checkbox(
                    self.consent,
                    t(lang, "I allow the face weights to be downloaded (photos are not sent)"),
                );
                if ui
                    .add_enabled(
                        *self.consent && !self.downloading,
                        WordButton::primary(Icon::Download, t(lang, "Download the face model")),
                    )
                    .clicked()
                {
                    press = FaceSettingsPress::Download;
                }
                if !*self.consent {
                    ui.label(
                        egui::RichText::new(t(
                            lang,
                            "the button is disabled: network consent is required",
                        ))
                        .size(10.0)
                        .color(dim(ui)),
                    );
                }
                if let Some(p) = self.download_progress {
                    let (done, total) = (p.done(), p.total());
                    let frac = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width(ui.available_width())
                            .text(if total > 0 {
                                format!("{} {done}/{total}", t(lang, "face files:"))
                            } else {
                                p.msg()
                            }),
                    );
                    ui.label(egui::RichText::new(p.msg()).size(10.0).color(dim(ui)));
                    if word_button(ui, Icon::Stop, t(lang, "Stop")).clicked() {
                        press = FaceSettingsPress::StopDownload;
                    }
                }
            }
        press
    }

    /// The counters: one line, and the quarantine while it is not empty.
    fn draw_counters(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
            // The counters: one line, and the quarantine is named inside it while it is not empty
            // (M26.17) — a proposal nobody sees would be a proposal nobody answers.
            let mut facts = format!(
                "{} · {}",
                i18n::fill(lang, "{} faces in {} photos, {} groups", &[self.faces.to_string(), self.photos.to_string(), self.clusters.to_string()]),
                i18n::fill(lang, "{} of {} photos have no faces yet", &[self.todo.to_string(), self.images.to_string()])
            );
            if self.skipped > 0 {
                facts.push_str(&format!(
                    " · {}",
                    i18n::fill(
                        lang,
                        "{} photos skipped — their folders have faces off",
                        &[self.skipped.to_string()],
                    )
                ));
            }
            ui.label(egui::RichText::new(facts).size(11.0).color(dim(ui)));
            if self.quarantine > 0 {
                ui.label(
                    egui::RichText::new(i18n::fill(
                        lang,
                        "in quarantine: {} — open the group list to confirm them",
                        &[i18n::count(lang, self.quarantine, "proposal")],
                    ))
                    .size(11.0)
                    .color(accent(ui)),
                );
            }
    }

    /// The passes and the switch of the thresholds.
    fn draw_actions(&self, ui: &mut egui::Ui) -> FaceSettingsPress {
        let lang = self.lang;
        let mut press = FaceSettingsPress::None;
            // The passes and the switch of the thresholds: one row, so the crops start high on the
            // page (M26.16). The values stand on the switch, and its hint says what they do not do.
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if self.pass_running {
                    ui.label(t(lang, "reclustering…"));
                    if self.pass_progress.is_some()
                        && word_button(ui, Icon::Stop, t(lang, "Stop")).clicked()
                    {
                        press = FaceSettingsPress::StopPass;
                    }
                } else {
                    let scan_label = if self.todo < self.images {
                        format!("{} ({})", t(lang, "Resume"), self.todo)
                    } else {
                        format!("{} ({})", t(lang, "Find faces"), self.todo)
                    };
                    if ui
                        .add_enabled(
                            self.model_here && self.todo > 0,
                            WordButton::new(
                                if self.todo < self.images {
                                    Icon::Play
                                } else {
                                    Icon::Face
                                },
                                scan_label,
                            ),
                        )
                        .on_hover_text(t(
                            lang,
                            "a long pass: detection and embeddings run locally, no network; photos already scanned are skipped by sha256",
                        ))
                        .clicked()
                    {
                        press = FaceSettingsPress::FindFaces;
                    }
                    // Why it is unavailable, if it is: a pass writes the faces it would group,
                    // or there is nothing to group yet (M29.4). An enabled button gets no
                    // hint of this kind, so the string is made only when it is needed.
                    let reason = match (&self.recluster_reason, self.faces) {
                        (Some(reason), _) => Some(reason.clone()),
                        (None, 0) => Some(
                            t(lang, "there are no faces to group yet — run “Find faces” first")
                                .to_string(),
                        ),
                        (None, _) => None,
                    };
                    let mut rebuild = ui
                        .add_enabled(
                            reason.is_none(),
                            WordButton::new(Icon::Refresh, t(lang, "Rebuild groups")),
                        )
                        .on_hover_text(t(
                            lang,
                            "the threshold applies to faces; manual names and splits are kept",
                        ));
                    if let Some(reason) = &reason {
                        rebuild = rebuild.on_disabled_hover_text(reason);
                    }
                    if rebuild.clicked() {
                        press = FaceSettingsPress::Recluster;
                    }
                }
                if ui
                    .add(WordButton::picked(
                        Icon::Settings,
                        format!(
                            "{} · {:.2} / {:.2} / {:.2}",
                            t(lang, "Tuning"),
                            self.threshold,
                            self.match_at,
                            self.match_margin
                        ),
                        self.open,
                    ))
                    .on_hover_text(t(
                        lang,
                        "the merge threshold and the two sliders of the matching step; they decide the next pass, not the group on screen",
                    ))
                    .clicked()
                {
                    press = FaceSettingsPress::Tune;
                }
            });
        press
    }

    /// The three thresholds on demand and what the matching sliders would propose.
    fn draw_tuning(&mut self, ui: &mut egui::Ui) -> FaceSettingsPress {
        let lang = self.lang;
        let mut press = FaceSettingsPress::None;
            if self.open {
                ui.add_space(4.0);
                // The three values, one 26 px row each: the word on the left, the slider and its
                // number on the right. Stacked, no label has to wrap and no row moves on a click
                // (M26.16).
                let mut save = false;
                ui.scope(|ui| {
                    ui.spacing_mut().slider_width = 150.0;
                    ui.spacing_mut().item_spacing = egui::vec2(10.0, 4.0);
                    save |= tuning_row(
                        ui,
                        t(lang, "Merge threshold"),
                        self.threshold,
                        0.20..=0.70,
                        t(
                            lang,
                            "A higher threshold — fewer false merges, but one person may split into groups. The SCRFD and ArcFace models are ONNX, local.",
                        ),
                    );
                    save |= tuning_row(
                        ui,
                        t(lang, "Closeness to a named person"),
                        self.match_at,
                        0.30..=0.80,
                        t(lang, "how close a free face must be to a named person to be offered to you"),
                    );
                    save |= tuning_row(
                        ui,
                        t(lang, "Lead over the next person"),
                        self.match_margin,
                        0.00..=0.10,
                        t(
                            lang,
                            "a face is offered only when it is at least that close and leads the next person by this much; a wrong match is turned down on its tile",
                        ),
                    );
                });
                if save {
                    press = FaceSettingsPress::Save;
                }
                ui.label(
                    egui::RichText::new(t(
                        lang,
                        "These values decide the next pass — not the group on screen. “Rebuild groups” applies the merge threshold and looks for the named people; a name is checked as soon as it is saved.",
                    ))
                    .size(10.0)
                    .color(dim(ui)),
                );
                // What the matching sliders would do right now (M26.16): the count runs in the
                // background when the block opens and after a value changes. A stale count names
                // the values it was counted at, so the sentence can never lie.
                if self.plan_counting {
                    ui.label(
                        egui::RichText::new(i18n::fill(
                            lang,
                            "counting the free faces at {} / {}…",
                            &[
                                format!("{:.2}", self.match_at),
                                format!("{:.2}", self.match_margin),
                            ],
                        ))
                        .size(10.0)
                        .color(dim(ui)),
                    );
                } else if let (Some(plan), Some((at, margin))) = (self.plan, self.plan_at) {
                    let total = plan.matched + plan.left_small + plan.left_far;
                    let line = if plan.named == 0 {
                        t(
                            lang,
                            "No named people yet: name a group and the free faces that resemble it will be offered here.",
                        )
                        .to_string()
                    } else if plan.matched == 0 {
                        i18n::fill(
                            lang,
                            "At {} / {}: 0 of {} free faces would join a named person ({} close but ambiguous, {} farther)",
                            &[
                                format!("{at:.2}"),
                                format!("{margin:.2}"),
                                total.to_string(),
                                plan.left_small.to_string(),
                                plan.left_far.to_string(),
                            ],
                        )
                    } else {
                        i18n::fill(
                            lang,
                            "At {} / {}: {} of {} free faces would join a named person ({} close but ambiguous, {} farther)",
                            &[
                                format!("{at:.2}"),
                                format!("{margin:.2}"),
                                plan.matched.to_string(),
                                total.to_string(),
                                plan.left_small.to_string(),
                                plan.left_far.to_string(),
                            ],
                        )
                    };
                    ui.label(egui::RichText::new(line).size(10.0).color(dim(ui)));
                    if ui
                        .add_enabled(
                            plan.named > 0,
                            WordButton::new(Icon::Face, t(lang, "Look for the named people")),
                        )
                        .on_hover_text(t(
                            lang,
                            "compares the free faces with the named people and puts the close ones into the quarantine; no group changes until you confirm a face",
                        ))
                        .clicked()
                    {
                        press = FaceSettingsPress::Match;
                    }
                }
            }
        press
    }
}
