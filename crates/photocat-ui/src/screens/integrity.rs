//! The "Integrity" screen (M27.6, step 5): two folders, a sha256 manifest and the reminder.
//!
//! The form is drawn before the grid — it needs neither the tiles nor the thumbnail cache — and
//! every pass runs in the background with the same reports the CLI prints.

use photocat_data::db::{self, Progress};
use photocat_core::i18n::{self, t};
use crate::app::App;
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
pub(crate) use crate::screens::integrity_report::IntegrityOutcome;
use crate::text::num;
use crate::theme::{accent, dim, theme};
use photocat_engine::verify;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

pub(crate) type IntegrityReply = (IntegrityJob, Result<IntegrityOutcome>);

/// What the "Integrity" screen does: compare two copies, snapshot a folder, or check a
/// folder against a snapshot. Three buttons — three background passes over the same CLI functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum IntegrityJob {
    Verify,
    Manifest,
    Check,
}

impl IntegrityJob {
    pub(crate) fn title(self, lang: i18n::Lang) -> &'static str {
        t(
            lang,
            match self {
                IntegrityJob::Verify => "comparing copies",
                IntegrityJob::Manifest => "writing the manifest",
                IntegrityJob::Check => "checking against the manifest",
            },
        )
    }
}

/// What exactly to start after the fields are checked: the folders are parsed into `PathBuf`.
pub(crate) enum IntegrityPlan {
    Verify(PathBuf, PathBuf),
    Manifest(PathBuf, PathBuf),
    Check(PathBuf, PathBuf),
}

impl App {
    /// Check the fields of the "Integrity" screen and parse the paths. Read only: not a single
    /// file is created here — the manifest is written in the background by a button.
    pub(crate) fn integrity_plan(&self, job: IntegrityJob) -> Result<IntegrityPlan, String> {
        let lang = self.settings.lang;
        let dir = |s: &str, what: &str| -> Result<PathBuf, String> {
            let name = s.trim();
            if name.is_empty() {
                return Err(format!("{} {what}", t(lang, "please give")));
            }
            let p = PathBuf::from(name);
            if !p.is_dir() {
                return Err(format!("{what} {}: {name}", t(lang, "is not a folder")));
            }
            Ok(p)
        };
        let dir_a = t(lang, "folder A (archive)");
        let manifest_hint = t(lang, "manifest file");
        match job {
            IntegrityJob::Verify => {
                let a = dir(&self.integrity_a, dir_a)?;
                let b = dir(&self.integrity_b, t(lang, "folder B (copy)"))?;
                let ca = a.canonicalize().unwrap_or_else(|_| a.clone());
                let cb = b.canonicalize().unwrap_or_else(|_| b.clone());
                if ca == cb {
                    return Err(t(
                        lang,
                        "folder A and folder B are the same path; nothing to compare",
                    )
                    .into());
                }
                Ok(IntegrityPlan::Verify(a, b))
            }
            IntegrityJob::Manifest => {
                let a = dir(&self.integrity_a, dir_a)?;
                let m = self.integrity_manifest.trim();
                if m.is_empty() {
                    return Err(t(
                        lang,
                        "give the manifest file: the path it will be written to",
                    )
                    .into());
                }
                let out = PathBuf::from(m);
                if out.is_dir() {
                    return Err(format!(
                        "{manifest_hint} — {}: {m}",
                        t(lang, "that is a folder")
                    ));
                }
                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                    && !parent.is_dir()
                {
                    return Err(format!(
                        "{}: {}",
                        t(lang, "the folder for the manifest does not exist"),
                        parent.display()
                    ));
                }
                Ok(IntegrityPlan::Manifest(a, out))
            }
            IntegrityJob::Check => {
                let a = dir(&self.integrity_a, dir_a)?;
                let m = self.integrity_manifest.trim();
                if m.is_empty() {
                    return Err(t(lang, "give the manifest file to check against").into());
                }
                let file = PathBuf::from(m);
                if !file.is_file() {
                    return Err(format!("{}: {m}", t(lang, "manifest file not found")));
                }
                Ok(IntegrityPlan::Check(a, file))
            }
        }
    }

    /// Start a background pass. An existing manifest is not overwritten without a second
    /// press: returns `true` if a confirmation was asked for instead of starting.
    pub(crate) fn integrity_start(&mut self, job: IntegrityJob) {
        let lang = self.settings.lang;
        if self.integrity_rx.is_some() {
            self.fail(t(lang, "a pass is already running: wait for it or press “Stop”").to_string());
            return;
        }
        if job == IntegrityJob::Manifest && !self.integrity_overwrite {
            let path = Path::new(self.integrity_manifest.trim());
            if path.is_file() {
                self.integrity_overwrite = true;
                self.integrity_error = match lang {
                    i18n::Lang::En => format!(
                        "the manifest already exists: {}. Press “Overwrite the manifest” to replace \
                         it whole, or “Cancel”.",
                        path.display()
                    ),
                    i18n::Lang::Ru => i18n::fill(
                        lang,
                        "the manifest file exists already: {}. Press “Overwrite the manifest” to replace it whole, or “Cancel”.",
                        &[path.display().to_string()]
                    ),
                };
                self.fail(
                    t(lang, "manifest not written: the overwrite needs a confirmation").to_string(),
                );
                return;
            }
        }
        let plan = match self.integrity_plan(job) {
            Ok(plan) => plan,
            Err(e) => {
                self.integrity_error = e.clone();
                self.fail(format!("{}: {e}", job.title(lang)));
                return;
            }
        };
        // The manifest and the folder are remembered in the settings before the start (M10): if the
        // pass fails, the reminder still knows what to check and where.
        let remembered = match &plan {
            IntegrityPlan::Manifest(root, out) => Some((root.clone(), out.clone())),
            IntegrityPlan::Check(root, file) => Some((root.clone(), file.clone())),
            IntegrityPlan::Verify(..) => None,
        };
        if let Some((root, manifest)) = remembered {
            self.settings.verify_root = root.to_string_lossy().into_owned();
            self.settings.verify_manifest = manifest.to_string_lossy().into_owned();
            if let Err(e) =
                db::open(&self.db_path).and_then(|c| db::save_settings(&c, &self.settings))
            {
                self.integrity_error =
                    format!("{}: {e}", t(lang, "reminder settings not saved"));
            }
            self.verify_due = db::verify_due(&self.settings, chrono::Utc::now());
        }
        let jobs = self.settings.index_jobs;
        let progress = Arc::new(Progress::default());
        let worker = progress.clone();
        let (tx, rx) = mpsc::channel();
        let db_path = self.db_path.clone();
        std::thread::spawn(move || {
            let res = match plan {
                IntegrityPlan::Verify(a, b) => {
                    verify::verify(&a, &b, jobs, lang, Some(worker), Some(&db_path)).map(
                        |mut report| {
                            report.lang = lang;
                            IntegrityOutcome::Verify { a, b, report }
                        },
                    )
                }
                IntegrityPlan::Manifest(root, out) => verify::manifest(
                    &root,
                    Some(&out),
                    jobs,
                    lang,
                    Some(worker),
                    Some(&db_path),
                )
                .map(|mut stats| {
                    stats.lang = lang;
                    IntegrityOutcome::Manifest { root, out, stats }
                }),
                IntegrityPlan::Check(root, file) => verify::check_manifest(
                    &root,
                    &file,
                    jobs,
                    lang,
                    Some(worker),
                    Some(&db_path),
                )
                .map(|mut report| {
                    report.lang = lang;
                    IntegrityOutcome::Check { root, file, report }
                }),
            };
            let _ = tx.send((job, res));
        });
        self.integrity_progress = Some(progress);
        self.integrity_rx = Some(rx);
        self.integrity_result = None;
        self.integrity_error.clear();
        self.status = format!("{}: {}", job.title(lang), t(lang, "running in the background"));
    }

    /// The outcome of a finished pass for the reminder (M10): the date, "ok" and the full report.
    /// Written only for a manifest and a check — comparing two copies is not tied to a term;
    /// a cancel does not count as a pass, and the previous successful report stays intact.
    /// The report goes to `<cache>/photocat/verify-last.txt` (nothing is written into the archive).
    pub(crate) fn note_integrity(&mut self, outcome: &IntegrityOutcome) -> Option<String> {
        if outcome.job() == IntegrityJob::Verify || outcome.cancelled() {
            return None;
        }
        let now = chrono::Utc::now();
        let report = outcome.report(true);
        self.settings.verify_root = self.integrity_a.trim().to_string();
        self.settings.verify_manifest = self.integrity_manifest.trim().to_string();
        self.settings.verify_last_at = now.to_rfc3339();
        self.settings.verify_last_ok = outcome.identical();
        self.settings.verify_last_report = report.clone();
        self.verify_due = db::verify_due(&self.settings, now);
        let mut warn = None;
        if let Err(e) = db::open(&self.db_path).and_then(|c| db::save_settings(&c, &self.settings))
        {
            warn = Some(format!(
                "{}: {e}",
                t(self.settings.lang, "the outcome was not saved in the settings")
            ));
        }
        let path = db::cache_dir().join("verify-last.txt");
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(&path, &report) {
            warn = Some(format!(
                "{} {}: {e}",
                t(self.settings.lang, "report not written to"),
                path.display()
            ));
        }
        warn
    }

    /// The "Integrity" screen: the fields, three buttons, progress in the top bar and the report.
    /// Drawn before the grid: it needs neither the tiles nor the preview cache.
    fn integrity_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_space(6.0);
        ui.label(egui::RichText::new(t(lang, "Integrity")).size(18.0));
        ui.label(
            num(ui, t(lang, "comparing copies and a sha256 manifest"), 12.0).color(dim(ui)),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "The comparison only reads: sizes first, sha256 only for files of the same size. The manifest is a sha256sum file for future checks; it is written by a button only. Nothing is written into the archive folder.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        self.integrity_fields(ui);
        self.integrity_reminder(ui);
        self.integrity_result(ui);
    }

    /// The three paths and the three buttons of the pass.
    fn integrity_fields(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let mut a_changed = false;
        let mut manifest_changed = false;
        egui::Grid::new("integrity-fields")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label(format!("{}:", t(lang, "Folder A (archive)")));
                a_changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.integrity_a)
                            .font(egui::TextStyle::Monospace)
                            .hint_text(t(lang, "/home/…/Photos from the phone"))
                            .desired_width(460.0),
                    )
                    .changed();
                ui.end_row();
                ui.label(format!("{}:", t(lang, "Folder B (copy)")));
                ui.add(
                    egui::TextEdit::singleline(&mut self.integrity_b)
                        .font(egui::TextStyle::Monospace)
                        .hint_text(t(lang, "/mnt/backup/Photos from the phone"))
                        .desired_width(460.0),
                );
                ui.end_row();
                ui.label(format!("{}:", t(lang, "Manifest file")));
                manifest_changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.integrity_manifest)
                            .font(egui::TextStyle::Monospace)
                            .hint_text(t(lang, "<cache>/photocat/manifest.sha256"))
                            .desired_width(460.0),
                    )
                    .changed();
                ui.end_row();
            });
        if a_changed {
            // A new folder — a new report: the old verdict does not apply to it.
            self.integrity_result = None;
        }
        if manifest_changed {
            // The confirmation referred to the old path — reset it so as not to overwrite someone
            // else's file at the new one.
            self.integrity_overwrite = false;
            self.integrity_error.clear();
            self.integrity_result = None;
        }
        ui.add_space(4.0);
        ui.checkbox(&mut self.integrity_show_all, t(lang, "Show all paths"));
        ui.add_space(4.0);
        let running = self.integrity_rx.is_some();
        let manifest_label = t(
            lang,
            if self.integrity_overwrite {
                "Overwrite the manifest"
            } else {
                "Write the manifest"
            },
        );
        let mut verify_clicked = false;
        let mut manifest_clicked = false;
        let mut check_clicked = false;
        let mut cancel_overwrite = false;
        ui.horizontal(|ui| {
            let b = WordButton::primary(Icon::CompareArrows, t(lang, "Compare the copies"));
            if ui
                .add_enabled(!running, b)
                .on_hover_text(t(lang, "compare folder A and folder B byte by byte"))
                .clicked()
            {
                verify_clicked = true;
            }
            if ui
                .add_enabled(!running, WordButton::new(Icon::Description, manifest_label))
                .on_hover_text(t(lang, "sha256 of every file in folder A into the manifest"))
                .clicked()
            {
                manifest_clicked = true;
            }
            if ui
                .add_enabled(
                    !running,
                    WordButton::new(Icon::Verified, t(lang, "Check against the manifest")),
                )
                .on_hover_text(t(lang, "compare folder A with the saved manifest"))
                .clicked()
            {
                check_clicked = true;
            }
            if self.integrity_overwrite
                && word_button(ui, Icon::Close, t(lang, "Cancel")).clicked()
            {
                cancel_overwrite = true;
            }
        });
        if running {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "the pass is running: progress and “Stop” are in the top bar",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        if cancel_overwrite {
            self.integrity_overwrite = false;
            self.integrity_error.clear();
            self.status = t(lang, "manifest overwrite cancelled").into();
        }
        if verify_clicked {
            self.integrity_start(IntegrityJob::Verify);
        }
        if manifest_clicked {
            self.integrity_start(IntegrityJob::Manifest);
        }
        if check_clicked {
            self.integrity_start(IntegrityJob::Check);
        }
    }

    /// The reminder (M10): the term, the last pass and what is due.
    fn integrity_reminder(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        // The term lives in the settings, the check is started only by a button or by the "Check"
        // button at the banner. 0 days means deliberately off.
        ui.add_space(4.0);
        let mut interval_changed = false;
        ui.horizontal(|ui| {
            ui.label(t(lang, "Remind me to check every"));
            interval_changed = ui
                .add(
                    egui::DragValue::new(&mut self.settings.verify_interval_days)
                        .range(0..=3650)
                        .suffix(t(lang, " days")),
                )
                .on_hover_text(t(
                    lang,
                    "the term counts from the last complete pass over the archive",
                ))
                .changed();
            ui.label(
                egui::RichText::new(t(lang, "0 — do not remind"))
                    .size(11.0)
                    .color(dim(ui)),
            );
        });
        if interval_changed {
            let value = self.settings.verify_interval_days.to_string();
            if let Err(e) = db::open(&self.db_path)
                .and_then(|c| db::set_setting(&c, "verify_interval_days", &value))
            {
                self.integrity_error =
                    format!("{}: {e}", t(lang, "reminder interval not saved"));
            }
            self.verify_due = db::verify_due(&self.settings, chrono::Utc::now());
        }
        let last = if self.settings.verify_manifest.trim().is_empty() {
            t(lang, "no manifest set — the reminder stays quiet").to_string()
        } else if self.settings.verify_last_at.trim().is_empty() {
            t(lang, "no pass has happened yet").to_string()
        } else if let Some(stamp) = db::parse_stamp(&self.settings.verify_last_at) {
            let when = stamp
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string();
            let outcome = t(
                lang,
                if self.settings.verify_last_ok {
                    "matched"
                } else {
                    "there were differences"
                },
            );
            i18n::fill(lang, "the last pass: {} · {}", &[when.to_string(), outcome.to_string()])
        } else {
            t(lang, "the date of the last pass is unclear — we will remind on launch").to_string()
        };
        ui.label(egui::RichText::new(last).size(11.0).color(dim(ui)));
        let (next, urgent) = match self.verify_due {
            db::VerifyDue::NoManifest => {
                (t(lang, "reminder: no manifest set").to_string(), false)
            }
            db::VerifyDue::Disabled => {
                (t(lang, "reminder disabled (interval 0)").to_string(), false)
            }
            db::VerifyDue::NotYet { days_left } => (
                format!(
                    "{} {days_left} {}",
                    t(lang, "next check in"),
                    t(lang, "days")
                ),
                false,
            ),
            db::VerifyDue::Due { days_over: 0 } => {
                (t(lang, "time to check: overdue").to_string(), true)
            }
            db::VerifyDue::Due { days_over } => (
                format!(
                    "{} {days_over} {}",
                    t(lang, "time to check: overdue"),
                    t(lang, "days ago")
                ),
                true,
            ),
        };
        ui.label(
            egui::RichText::new(next)
                .size(11.0)
                .color(if urgent { accent(ui) } else { dim(ui) }),
        );
        let mut copy_last = false;
        if !self.settings.verify_last_report.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}",
                        t(lang, "report of the last pass"),
                        db::cache_dir().join("verify-last.txt").display()
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
                if word_button(ui, Icon::ContentCopy, t(lang, "Copy the last report")).clicked() {
                    copy_last = true;
                }
            });
        }
        if copy_last && !self.settings.verify_last_report.is_empty() {
            ui.ctx().copy_text(self.settings.verify_last_report.clone());
            self.status = t(lang, "the last pass report was copied to the clipboard").into();
        }
    }

    /// The error of the last press and the report of the last pass.
    fn integrity_result(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        if !self.integrity_error.is_empty() {
            ui.label(
                egui::RichText::new(&self.integrity_error)
                    .size(11.0)
                    .color(ui.visuals().error_fg_color),
            );
        }
        let verdict = self.integrity_result.as_ref().map(|r| {
            (
                r.verdict(lang),
                r.identical(),
                r.cancelled(),
                r.report(self.integrity_show_all),
                r.job().title(lang),
            )
        });
        let Some((verdict, ok, cancelled, report, job)) = verdict else {
            return;
        };
        ui.add_space(6.0);
        ui.separator();
        let color = if cancelled {
            dim(ui)
        } else if ok {
            accent(ui)
        } else {
            ui.visuals().error_fg_color
        };
        ui.label(egui::RichText::new(&verdict).size(14.0).color(color));
        let mut copy = false;
        ui.horizontal(|ui| {
            if word_button(ui, Icon::ContentCopy, t(lang, "Copy the report")).clicked() {
                copy = true;
            }
            ui.label(
                egui::RichText::new(format!(
                    "{job}: {}",
                    t(lang, "the same report the CLI prints; nothing was written into the archive")
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        });
        ui.add_space(4.0);
        let h = (ui.available_height() - 12.0).max(160.0);
        egui::ScrollArea::both()
            .id_salt("integrity-report")
            .max_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(&report).monospace().size(11.0));
            });
        if copy {
            if let Some(r) = &self.integrity_result {
                ui.ctx().copy_text(r.report(self.integrity_show_all));
            }
            self.status = t(lang, "report copied to the clipboard").into();
        }
    }

    /// The screen of the window: the canvas tone and the 12/6 margin of the content panel, so
    /// the title stands where the title of the grid stands (M22.9).
    pub(crate) fn integrity_screen(&mut self, ui: &mut egui::Ui) {
        let canvas = theme(ui).canvas;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::Frame::new()
                .fill(canvas)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| self.integrity_panel(ui));
        });
    }
}
