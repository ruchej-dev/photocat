//! The pumps of the background passes (M27.6): one frame reads what a thread sent and writes the
//! status line, the counters or the fresh rows. The work itself runs off the UI thread; nothing
//! here blocks the frame for longer than reading one message.

use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::app::{App, FaceReply, IntegrityJob};
use crate::theme::apply_theme;
use std::sync::mpsc;

impl App {
    /// The prologue of a frame: the palette (M22), the scroll of a touchpad coast (M22.2b) and the
    /// selection, which lives inside one set of files (M18).
    pub(crate) fn begin_frame(&mut self, ctx: &egui::Context) {
        // The tour reads the rects of the widgets this frame draws (M41): the previous frame's
        // positions are stale after a language change or a narrow window.
        self.tour_rects.clear();
        // The screen scale is what `Auto` previews are sized by (M33.1).
        self.note_scale(ctx.pixels_per_point());
        // M22: the palette is applied before the first shape of the frame and only on a theme change.
        // "System" is read from the OS, so a theme change in the system is visible without a restart.
        let resolved = match self.settings.theme {
            db::ThemeMode::Dark => egui::Theme::Dark,
            db::ThemeMode::Light => egui::Theme::Light,
            db::ThemeMode::System => ctx.system_theme().unwrap_or(egui::Theme::Dark),
        };
        if self.theme_key != Some(resolved) {
            apply_theme(ctx, self.settings.theme);
            self.theme_key = Some(resolved);
        }
        // M22.2b: scrolling is carried through to every area at once — before the frame draws them.
        // While the touchpad coast runs the frames are requested by themselves; at rest they are not.
        if self.scroll.pump(ctx) {
            ctx.request_repaint();
        }
        // M18: the selection lives inside one set of files; a change of the view, filter, search or
        // order clears it and says why. Esc and Ctrl+A work on the same grid.
        self.sync_pick_scope();
        self.pick_keys(ctx);
    }

    /// Every pass that reports into the frame, in the order the frame reads them.
    pub(crate) fn pump_passes(&mut self, ctx: &egui::Context) {
        // M29.2: the end of a pass never talks over a failure the owner has not answered yet. A
        // pass that fails itself has already replaced the message with a new failure, so the old
        // one is restored only when nothing failed in this frame.
        let kept = self.status_failed().then(|| self.status.clone());
        // The update check (M34.3): a due look starts here, once per session, and this reads the
        // answer. It is the second and last network use of the program and it sends nothing.
        if self.update_due() {
            self.start_update_check();
        }
        self.pump_update(ctx);
        self.pump_index_passes(ctx);
        self.pump_text_passes(ctx);
        self.pump_face_passes(ctx);
        self.pump_file_passes(ctx);
        if let Some(kept) = kept
            && !self.status_failed()
        {
            self.status = kept;
        }
    }

    /// The archive and the model: indexing, CLIP tags, a recompute of the tags, the compaction, a word search and the download of the weights.
    pub(crate) fn pump_index_passes(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        // the end of the background indexing
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(res) => {
                    match res {
                        Ok(mut s) => {
                            s.lang = self.settings.lang;
                            self.status = s.to_string();
                        }
                        Err(e) => self.fail(i18n::fill(
                            lang,
                            "the indexing failed: {}",
                            &[e.to_string()],
                        )),
                    }
                    self.rx = None;
                    self.progress = None;
                    self.reload();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.progress = None;
                }
            }
        }

        if let Some(rx) = &self.embed_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.embed_rx = None;
                    self.embed_progress = None;
                    match res {
                        Ok((mut embed, mut tags)) => {
                            self.reload();
                            embed.lang = self.settings.lang;
                            tags.lang = self.settings.lang;
                            self.status = format!("{embed}; {tags}");
                        }
                        Err(e) => self.fail(i18n::fill(
                            lang,
                            "CLIP is not computed: {}",
                            &[e.to_string()],
                        )),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.embed_rx = None;
                    self.embed_progress = None;
                }
            }
        }

        if let Some(rx) = &self.retag_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.retag_rx = None;
                    self.embed_progress = None;
                    match res {
                        Ok(mut stats) => {
                            self.tag_dict_dirty = false;
                            self.reload();
                            stats.lang = self.settings.lang;
                            self.status = stats.to_string();
                        }
                        Err(e) => self.fail(i18n::fill(
                            lang,
                            "the tags are not recomputed: {}",
                            &[e.to_string()],
                        )),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.retag_rx = None;
                    self.embed_progress = None;
                }
            }
        }

        if let Some(rx) = &self.compact_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.compact_rx = None;
                    self.compact_progress = None;
                    match res {
                        Ok(c) => {
                            let after = c.after;
                            self.status = i18n::fill(
                                lang,
                                "database compacted: {} → {}",
                                &[
                                    db::human_in(lang, c.before.file_bytes as i64),
                                    db::human_in(lang, after.file_bytes as i64),
                                ],
                            );
                            self.reload();
                            // The reload drops the facts of the file (M31.4); the pass that just
                            // measured them puts its own answer back, so the pane needs no read.
                            self.db_space = Some(after);
                        }
                        Err(e) => {
                            self.fail(i18n::fill(
                                lang,
                                "the database is not compacted: {}",
                                &[e.to_string()],
                            ))
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.compact_rx = None;
                    self.compact_progress = None;
                }
            }
        }

        if let Some(rx) = &self.search_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.search_rx = None;
                    match res {
                        Ok((model, hits, ms)) => {
                            self.ml_model = Some(model);
                            self.status =
                                i18n::fill(
                                    lang,
                                    "word search: {} files in {} ms",
                                    // Whole milliseconds: the status line is read, not measured.
                                    &[hits.len().to_string(), format!("{ms:.0}")],
                                );
                            self.semantic_hits = Some(hits.into_iter().map(|(id, _)| id).collect());
                        }
                        Err(e) => self.fail(i18n::fill(
                            lang,
                            "the search failed: {}",
                            &[e.to_string()],
                        )),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.search_rx = None;
                }
            }
        }

        self.pump_model_check(ctx);

        if let Some(rx) = &self.download_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.download_rx = None;
                    self.download_progress = None;
                    match res {
                        Ok(mut report) => {
                            self.settings.model_id = report.model.to_string();
                            self.ml_model = None;
                            self.semantic_hits = None;
                            self.save_settings();
                            self.reload();
                            report.lang = self.settings.lang;
                            self.status = report.to_string();
                        }
                        Err(e) => self.fail(i18n::fill(
                        lang,
                        "the model is not downloaded: {}",
                        &[e.to_string()],
                    )),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.download_rx = None;
                    self.download_progress = None;
                }
            }
        }
    }

    /// The one check of the weight sets (M35.2): the answer of the background thread lands in the
    /// settings, on the pane that asked and in the status bar, and the button stops spinning.
    pub(crate) fn pump_model_check(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.model_check_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(report) => {
                self.model_check_rx = None;
                self.apply_model_check(report);
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.model_check_rx = None;
            }
        }
    }

    /// The text passes: OCR over the candidates and the search for the external programs.
    pub(crate) fn pump_text_passes(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if let Some(rx) = &self.ocr_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.ocr_rx = None;
                    self.ocr_progress = None;
                    match res {
                        Ok(mut stats) => {
                            self.reload();
                            stats.lang = self.settings.lang;
                            self.status = if stats.cancelled {
                                stats.to_string()
                            } else if stats.candidates == 1 {
                                if stats.chars > 0 {
                                    i18n::fill(lang, "the text is recognized: {} characters", &[stats.chars.to_string()])
                                } else {
                                    t(lang, "no text is found on this photo").into()
                                }
                            } else {
                                stats.to_string()
                            };
                        }
                        Err(e) => self.fail(i18n::fill(
                            lang,
                            "the text is not recognized: {}",
                            &[format!("{:#}", e)],
                        )),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.ocr_rx = None;
                    self.ocr_progress = None;
                }
            }
        }

        if let Some(rx) = &self.tool_search_rx {
            match rx.try_recv() {
                Ok(found) => {
                    self.tool_search_rx = None;
                    self.apply_tool_search(found);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.tool_search_rx = None;
                }
            }
        }
    }

    /// The faces: detection and grouping, a saved name, the count of the matching sliders and the download of the face weights.
    pub(crate) fn pump_face_passes(&mut self, ctx: &egui::Context) {
        // The name of a group is saved off the frame (M29.3): the button spins until this reads
        // the answer, and the status names both ends.
        if let Some(rx) = &self.face_name_rx {
            match rx.try_recv() {
                Ok(reply) => {
                    self.face_name_rx = None;
                    self.apply_face_name(reply);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_name_rx = None;
                }
            }
        }

        if let Some(rx) = &self.face_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.face_rx = None;
                    self.face_progress = None;
                    match res {
                        FaceReply::Scan(Ok(mut stats)) => {
                            self.reload();
                            // The groups and the quarantine moved: count them again (M26.16).
                            self.face_plan_at = None;
                            stats.lang = self.settings.lang;
                            self.status = stats.to_string();
                        }
                        FaceReply::Scan(Err(e)) => {
                            let lang = self.settings.lang;
                            self.fail(format!("{}: {e:#}", t(lang, "no faces found")))
                        }
                        FaceReply::Cluster(Ok(mut stats)) => {
                            self.reload();
                            self.face_plan_at = None;
                            stats.lang = self.settings.lang;
                            self.status = stats.to_string();
                        }
                        FaceReply::Cluster(Err(e)) => {
                            let lang = self.settings.lang;
                            self.fail(format!("{}: {e:#}", t(lang, "groups not built")))
                        }
                        FaceReply::Match(Ok(mut report)) => {
                            self.reload();
                            self.face_plan_at = None;
                            report.lang = self.settings.lang;
                            self.status = report.to_string();
                        }
                        FaceReply::Match(Err(e)) => {
                            let lang = self.settings.lang;
                            self.fail(format!(
                                "{}: {e:#}",
                                t(lang, "the named people are not looked for")
                            ))
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_rx = None;
                    self.face_progress = None;
                }
            }
        }

        // The count of what the matching sliders would propose (M26.16): a background dry run,
        // never per frame. A stale count names the values it was counted at, so this only has to
        // store the result.
        if let Some(rx) = &self.face_plan_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.face_plan_rx = None;
                    match res {
                        // A count asked for before a face moved is not the count of now: the
                        // frame that changed the faces cleared `face_plan_at`, so the answer is
                        // dropped and the next frame asks again (M26.16).
                        Ok(report) => {
                            if self.face_plan_at.is_some() {
                                self.face_plan = Some(report);
                            }
                        }
                        Err(e) => {
                            let lang = self.settings.lang;
                            self.fail(format!("{}: {e:#}", t(lang, "the free faces are not counted")));
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_plan_rx = None;
                }
            }
        }

        if let Some(rx) = &self.face_download_rx {
            match rx.try_recv() {
                Ok(res) => {
                    // A stop is not a failure: the transfer ends with an error, and the owner is
                    // told what he asked for (M26.5).
                    let stopped = self
                        .face_download_progress
                        .as_ref()
                        .is_some_and(|p| p.cancelled());
                    self.face_download_rx = None;
                    self.face_download_progress = None;
                    match res {
                        Ok(mut report) => {
                            report.lang = self.settings.lang;
                            self.status = report.to_string();
                            self.reload();
                        }
                        Err(e) => {
                            let lang = self.settings.lang;
                            if stopped {
                                self.status = t(lang, "the face model download is stopped: the pass can be started again").into();
                            } else {
                                self.fail(format!("{}: {e:#}", t(lang, "face model not downloaded")));
                            }
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.face_download_rx = None;
                    self.face_download_progress = None;
                }
            }
        }
    }

    /// The file passes: emptying the trash, the album export and the integrity check.
    pub(crate) fn pump_file_passes(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if let Some(rx) = &self.trash_rx {
            match rx.try_recv() {
                Ok(res) => {
                    self.trash_rx = None;
                    self.trash_progress = None;
                    match res {
                        Ok(report) => {
                            self.reload();
                            self.status = report.to_string();
                        }
                        Err(e) => {
                            self.fail(format!("{}: {e:#}", t(lang, "trash not emptied")))
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.trash_rx = None;
                    self.trash_progress = None;
                }
            }
        }

        if let Some(rx) = &self.export_rx {
            match rx.try_recv() {
                Ok(mut report) => {
                    self.export_rx = None;
                    self.export_progress = None;
                    report.lang = self.settings.lang;
                    self.status = report.to_string();
                    self.export_report = Some(report);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.export_rx = None;
                    self.export_progress = None;
                    self.fail(t(lang, "the export was interrupted without a report").to_string());
                }
            }
        }

        if let Some(rx) = &self.integrity_rx {
            match rx.try_recv() {
                Ok((job, res)) => {
                    self.integrity_rx = None;
                    self.integrity_progress = None;
                    // The next record of the manifest will ask for a confirmation again.
                    if job == IntegrityJob::Manifest {
                        self.integrity_overwrite = false;
                    }
                    match res {
                        Ok(outcome) => {
                            self.integrity_error.clear();
                            let warn = self.note_integrity(&outcome);
                            let lang = self.settings.lang;
                            let done = outcome.status(lang);
                            self.status = match warn {
                                Some(w) => format!("{done}; {w}"),
                                None => done,
                            };
                            self.integrity_result = Some(outcome);
                        }
                        Err(e) => {
                            // A failed pass does not touch the previous successful report and date: the reminder keeps
                            // counting from it.
                            self.integrity_error = format!("{e:#}");
                            let lang = self.settings.lang;
                            self.fail(format!(
                                "{}: {}",
                                job.title(lang),
                                t(lang, "error")
                            ));
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.integrity_rx = None;
                    self.integrity_progress = None;
                    self.fail(t(lang, "the check was interrupted without a report").to_string());
                }
            }
        }
    }
}
