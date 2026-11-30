//! The faces a screen starts or answers: the pass, the groups, the quarantine.

use photocat_data::db::Progress;
use photocat_core::i18n::t;
use crate::app::*;
use photocat_ml::faces;
use photocat_core::i18n;
use std::sync::Arc;
use std::sync::mpsc;

impl App {
    pub(crate) fn start_faces(&mut self) {
        if self.face_rx.is_some() || !faces::model_present(&self.settings) {
            return;
        }
        let db_path = self.db_path.clone();
        let threshold = self.settings.face_threshold;
        let progress = Arc::new(Progress::default());
        self.face_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.face_rx = Some(rx);
        let lang = self.settings.lang;
        self.status = i18n::fill(
            lang,
            "faces: {} models, the threshold {}…",
            &[faces::MODEL_ID.to_string(), format!("{threshold:.2}")],
        );
        std::thread::spawn(move || {
            let jobs = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .clamp(2, 8);
            let r = faces::run(&db_path, jobs, threshold, Some(progress));
            let _ = tx.send(FaceReply::Scan(r));
        });
    }

    pub(crate) fn start_face_clusters(&mut self) {
        if self.face_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let threshold = self.settings.face_threshold;
        let (tx, rx) = mpsc::channel();
        self.face_rx = Some(rx);
        self.status = t(self.settings.lang, "people: rebuilding groups…").into();
        std::thread::spawn(move || {
            let r = faces::recluster(&db_path, threshold);
            let _ = tx.send(FaceReply::Cluster(r));
        });
    }

    /// The name of a face group is saved, and the free faces are matched to it at once (M26.11):
    /// the status names both ends (M29.2) — the saved name and, if any, how many joined.
    pub(crate) fn save_face_name(&mut self, id: i64, label: &str) {
        let lang = self.settings.lang;
        match faces::label(&self.db_path, id, label) {
            Ok(matched) => {
                // The proposals have just been rewritten: the count of the thresholds is stale.
                self.face_plan_at = None;
                let mut line = if label.is_empty() {
                    t(lang, "group name removed").to_string()
                } else {
                    i18n::fill(lang, "the group is named: “{}”", &[label.to_string()])
                };
                if matched.worth_telling() {
                    line.push_str(&format!("; {matched}"));
                }
                // The reload writes the count line, so the answer goes after it (M29.2): the owner
                // reads what happened, not how many files the index holds. A reload that fails
                // keeps its own failure instead.
                self.reload();
                if !self.status_failed() {
                    self.status = line;
                }
            }
            Err(e) => self.fail(format!("{}: {e:#}", t(lang, "name not saved"))),
        }
    }

    /// One face leaves the open group into a new one (M26.10). The screen stays where it was:
    /// the open group is never switched to the new one, and a group the split left empty simply
    /// disappears from the list. `open` is the selection at the moment of the click.
    pub(crate) fn split_face_keeping_view(&mut self, face_id: i64, open: Option<i64>) {
        let lang = self.settings.lang;
        match faces::split(&self.db_path, face_id) {
            Ok(_cid) => {
                self.reload();
                self.status = if open.is_some() && self.face_selected_cluster.is_none() {
                    t(lang, "the face is in a new group; the group was left empty").into()
                } else {
                    t(lang, "the face is in a new group; the screen stays here").into()
                };
            }
            Err(e) => self.fail(format!("{}: {e:#}", t(lang, "face not split off"))),
        }
    }

    /// Count what the matching sliders would propose (M26.16): the same step as a rebuild's last
    /// phase, in dry-run mode, off the UI thread. It reads the DB and writes nothing.
    pub(crate) fn start_face_plan(&mut self) {
        if self.face_plan_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::channel();
        self.face_plan_rx = Some(rx);
        self.face_plan = None;
        self.face_plan_at = Some((settings.face_match, settings.face_match_margin));
        std::thread::spawn(move || {
            let _ = tx.send(faces::plan_named(&db_path, &settings));
        });
    }

    /// Look for the named people only (M26.17): the cheap half of a rebuild, it rewrites the
    /// quarantine and moves no face. The groups stay as they are.
    pub(crate) fn start_face_match(&mut self) {
        if self.face_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let settings = self.settings.clone();
        let lang = self.settings.lang;
        let (tx, rx) = mpsc::channel();
        self.face_rx = Some(rx);
        self.status = t(lang, "looking for the named people…").into();
        std::thread::spawn(move || {
            let _ = tx.send(FaceReply::Match(faces::match_named(&db_path, &settings)));
        });
    }

    /// The owner answered the quarantine (M26.17): confirmed faces join the person they resemble
    /// and are pinned, turned-down ones stay where they are and are pinned too. Rows only.
    pub(crate) fn answer_quarantine(&mut self, face_ids: &[i64], confirm: bool) {
        let lang = self.settings.lang;
        let result = if confirm {
            faces::confirm_matches(&self.db_path, face_ids)
        } else {
            faces::reject_matches(&self.db_path, face_ids)
        };
        match result {
            Ok(n) => {
                self.face_plan_at = None;
                self.reload();
                self.status = faces::answer_report(lang, n, confirm);
            }
            Err(e) => {
                self.fail(format!(
                    "{}: {e:#}",
                    t(
                        lang,
                        if confirm {
                            "the faces are not confirmed"
                        } else {
                            "the faces are not turned down"
                        }
                    )
                ));
            }
        }
    }

    /// Every ticked face leaves the open group into its own new one, in one DB action (M26.10):
    /// the ticks clear, the group stays open and the status says how many left.
    pub(crate) fn split_picked_keeping_view(&mut self, open: Option<i64>) {
        let ids: Vec<i64> = self.face_picked.iter().copied().collect();
        let lang = self.settings.lang;
        match faces::split_many(&self.db_path, &ids) {
            Ok(out) => {
                self.face_picked.clear();
                self.reload();
                let stayed = open.is_none() || self.face_selected_cluster == open;
                self.status = if out.missing > 0 {
                    i18n::fill(
                        lang,
                        "{} faces are in new groups; {} not found",
                        &[out.moved.to_string(), out.missing.to_string()],
                    )
                } else if stayed {
                    i18n::fill(
                        lang,
                        "{} faces left the group; the screen stays here",
                        &[out.moved.to_string()],
                    )
                } else {
                    i18n::fill(
                        lang,
                        "{} faces left the group and it was left empty",
                        &[out.moved.to_string()],
                    )
                };
            }
            Err(e) => self.fail(format!("{}: {e:#}", t(lang, "faces not split off"))),
        }
    }

    pub(crate) fn start_face_download(&mut self) {
        if self.face_download_rx.is_some() || !self.face_download_consent {
            return;
        }
        let settings = self.settings.clone();
        let progress = Arc::new(Progress::default());
        self.face_download_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.face_download_rx = Some(rx);
        self.status = t(
            self.settings.lang,
            "downloading the face model: weights only, no photos",
        )
        .into();
        std::thread::spawn(move || {
            let r = faces::download_model(&settings, true, Some(progress));
            let _ = tx.send(r);
        });
    }
}
