//! The presses the content of a frame recorded (M27.6, step 6e): applied after the tiles released
//! the texture cache and the rows went back into `App`.

use super::ContentState;
use photocat_data::db;
use photocat_engine::dupes;
use photocat_ml::faces;
use photocat_core::i18n::{self, t};
use crate::app::{App, KindFilter};
use crate::screens::dupes::DupesPress;
use crate::screens::faces::FaceSettingsPress;
use std::collections::HashSet;
use std::path::Path;

impl App {
    /// Applies everything the frame's content pressed, after the tiles released the texture cache.
    pub(super) fn apply_content(&mut self, ctx: &egui::Context, state: &mut ContentState) {
        self.return_rows(state);
        self.apply_dupes_press(ctx, state.dupes_press);
        self.apply_view_settings(state);
        self.apply_album_requests(state);
        self.apply_chip_presses(state);
        self.apply_file_presses(state);
        self.apply_face_actions(state);
        self.apply_face_quarantine(state);
        self.apply_face_groups(state);
        if state.reset {
            self.reset_filters();
        }
        self.viewer_modal(ctx);
        if self.photo_rx.is_some() || !self.photo_jobs.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// The rows the frame took out go back first: everything below reads and writes `App`. The
    /// move is a `mem::take`, not a clone — a frame never copies the whole archive.
    fn return_rows(&mut self, state: &mut ContentState) {
        self.items = std::mem::take(&mut state.items);
        self.groups = std::mem::take(&mut state.groups);
        self.trash_items = std::mem::take(&mut state.trash_items);
        self.albums = std::mem::take(&mut state.albums);
        self.album_expanded = std::mem::take(&mut state.album_expanded);
        self.album_browse_all = state.album_browse;
        self.face_clusters = std::mem::take(&mut state.face_clusters);
        self.face_views = std::mem::take(&mut state.face_views);
        self.face_proposals = std::mem::take(&mut state.face_proposals);
        self.face_label_input = std::mem::take(&mut state.face_label_input);
        let picked = std::mem::take(&mut state.face_cells.picked);
        self.face_picked = if state.clear_picked {
            HashSet::new()
        } else {
            picked
        };
        self.face_group_input = std::mem::take(&mut state.face_group_input);
        self.cal_year = state.cal_year;
        self.cal_month = state.cal_month;
        self.cal_day = std::mem::take(&mut state.cal_day);
        self.cal_scale = state.cal_scale;
        self.cal_week = state.cal_week;
    }

    /// The settings of the duplicates screen (M26.18): the rows and the groups are back in `App`,
    /// so the threshold is saved and the pass or the plan runs over them.
    fn apply_dupes_press(&mut self, ctx: &egui::Context, press: DupesPress) {
        if press == DupesPress::None {
            return;
        }
        let lang = self.settings.lang;
        match press {
            DupesPress::None => {}
            DupesPress::Save => {
                self.settings.max_dist = self.max_dist;
                self.save_settings();
            }
            DupesPress::FindGroups => {
                let t0 = std::time::Instant::now();
                self.groups = dupes::find_groups(&self.items, self.max_dist);
                let waste: i64 = self.groups.iter().map(|g| g.waste).sum();
                self.status = i18n::fill(
                    lang,
                    "{}, {} duplicates, in {} s",
                    &[
                        i18n::count(lang, self.groups.len(), "group"),
                        db::human_in(lang, waste),
                        format!("{:.1}", t0.elapsed().as_secs_f32()),
                    ],
                );
            }
            DupesPress::ExportPlan => {
                let path = db::cache_dir().join("plan.csv");
                let csv = dupes::plan_csv(&self.items, &self.groups, lang);
                let rows = csv.lines().count().saturating_sub(1);
                match std::fs::write(&path, &csv) {
                    Ok(()) => {
                        self.status = i18n::fill(
                            lang,
                            "the plan is written: {} ({} rows)",
                            &[path.display().to_string(), rows.to_string()],
                        )
                    }
                    Err(e) => {
                        self.status = format!("{}: {e}", t(lang, "plan not written"));
                    }
                }
            }
            DupesPress::CopyPlan => {
                ctx.copy_text(dupes::plan_csv(&self.items, &self.groups, lang));
                self.status = t(lang, "plan copied to the clipboard").into();
            }
        }
    }

    /// The ribbon's copy of the look of the grid reaches the settings once the frame is over.
    fn apply_view_settings(&mut self, state: &ContentState) {
        let mut view_save = state.view_save;
        if state.ribbon_state.changed {
            self.settings.cell_style = state.ribbon_state.cell_style;
            self.settings.grid_sort = state.ribbon_state.sort;
            self.settings.grid_layout = state.ribbon_state.layout;
            view_save = true;
        }
        if view_save {
            self.save_settings();
        }
    }

    /// The album dialogs open after the grid borrows are released (M19).
    fn apply_album_requests(&mut self, state: &ContentState) {
        if let Some(dialog) = state.album_dialog_request {
            self.album_open_dialog(dialog);
        }
        if let Some(action) = state.album_action {
            self.album_apply(action);
        }
        if let Some(id) = state.album_export_request {
            self.export_dialog_open(id);
        }
        // The "add to an album" dialog takes the selection as it was at the click (M22.20).
        if state.album_pick_request {
            let files: Vec<i64> = self.picked.iter().copied().collect();
            self.album_pick_open(files);
        }
    }

    /// A chip removes exactly its own filter; the grid is recomputed on the next frame.
    fn apply_chip_presses(&mut self, state: &ContentState) {
        let clear_chips = &state.clear_chips;
        if clear_chips.query {
            self.query.clear();
        }
        if clear_chips.catalog {
            self.set_catalog_scope(None);
        }
        if let Some(i) = clear_chips.tag_at
            && i < self.tag_filters.len()
        {
            self.tag_filters.remove(i);
        }
        if clear_chips.tags {
            self.tag_filters.clear();
        }
        if clear_chips.year {
            self.year_filter = None;
        }
        if clear_chips.no_date {
            self.only_no_date = false;
        }
        if clear_chips.no_preview {
            self.only_no_preview = false;
        }
        if clear_chips.kind {
            self.kind_filter = KindFilter::All;
        }
        if clear_chips.hits {
            self.semantic_hits = None;
            self.ocr_snippets.clear();
        }
        if clear_chips.album {
            self.album_close();
        }
        if clear_chips.pick_all {
            self.pick_all();
        } else if clear_chips.clear_pick {
            let lang = self.settings.lang;
            self.clear_picked(t(lang, "the selection is cleared"));
        }
    }

    /// A click on a tile, an empty place, the trash and the "keep" button of a duplicate group.
    fn apply_file_presses(&mut self, state: &ContentState) {
        let lang = self.settings.lang;
        if let Some(id) = state.cell_open {
            self.open_viewer(id);
        } else if let Some((id, kind)) = state.cell_click {
            self.pick_clicked(id, kind, &state.pick_order);
            self.prefetch_photo(id);
        }
        if state.empty_click && state.cell_click.is_none() {
            self.clear_picked(t(lang, "the selection is cleared"));
        }
        if let Some(file_id) = state.face_viewer {
            self.open_viewer(file_id);
        }
        if state.trash_restore_all {
            let mut n = 0usize;
            for r in &self.trash_items {
                if db::untrash(&self.db_path, r.id).is_ok() {
                    n += 1;
                }
            }
            self.reload();
            let lang = self.settings.lang;
            self.status = format!("{}: {n}", t(lang, "restored from the trash"));
        }
        if let Some(id) = state.restore_click {
            let lang = self.settings.lang;
            match db::untrash(&self.db_path, id) {
                Ok(()) => {
                    self.reload();
                    self.status = t(lang, "file restored from the trash").into();
                }
                Err(e) => self.status = format!("{}: {e}", t(lang, "file not restored")),
            }
        }
        if state.trash_clear {
            self.trash_confirm = true;
        }
        if let Some(keep_id) = state.keep_click {
            self.keep_duplicate(keep_id);
        }
    }

    /// The "keep" button of a duplicate group: the file stays, the rest are marked spare.
    fn keep_duplicate(&mut self, keep_id: i64) {
        let lang = self.settings.lang;
        self.select_one(keep_id);
        if let Some(gi) = self
            .groups
            .iter()
            .position(|g| g.members.iter().any(|&i| self.items[i].id == keep_id))
        {
            let members = self.groups[gi].members.clone();
            let mut drops = Vec::new();
            for &i in &members {
                if self.items[i].id == keep_id {
                    self.items[i].decision = Some("keep".into());
                } else {
                    self.items[i].decision = Some("drop".into());
                    drops.push(self.items[i].id);
                }
            }
            let name = self
                .items
                .iter()
                .find(|r| r.id == keep_id)
                .and_then(|r| Path::new(&r.path).file_name().and_then(|s| s.to_str()))
                .unwrap_or(t(lang, "file"))
                .to_string();
            match db::mark_keep(&self.db_path, keep_id, &drops) {
                Ok(()) => {
                    self.status = match self.settings.lang {
                        i18n::Lang::En => format!("kept {name}, {} marked spare", drops.len()),
                        i18n::Lang::Ru => i18n::fill(
                            lang,
                            "kept {}, {} marked spare",
                            &[name.to_string(), drops.len().to_string()],
                        ),
                    }
                }
                Err(e) => {
                    self.status = format!("{}: {e}", t(self.settings.lang, "decision not saved"))
                }
            }
        }
    }

    /// The People screen's own presses: a name saved, the thresholds, the pass buttons.
    fn apply_face_actions(&mut self, state: &ContentState) {
        let lang = self.settings.lang;
        if let Some(label) = state.face_save_label.as_ref()
            && let Some(id) = state.face_selected
        {
            // The name is the last decision (M26.11): the step matches the free faces at once and
            // the status says how many joined the person.
            match faces::label(&self.db_path, id, label) {
                Ok(matched) => {
                    // The proposals have just been rewritten: the count of the thresholds is stale.
                    self.face_plan_at = None;
                    let mut line = if label.is_empty() {
                        t(lang, "group name removed").to_string()
                    } else {
                        i18n::fill(lang, "the group is named: “{}”", std::slice::from_ref(label))
                    };
                    if matched.worth_telling() {
                        line.push_str(&format!("; {matched}"));
                    }
                    self.status = line;
                    self.reload();
                }
                Err(e) => self.status = format!("{}: {e:#}", t(lang, "name not saved")),
            }
        }
        if state.face_together_toggle {
            self.face_together = !self.face_together;
        }
        if state.face_press != FaceSettingsPress::None {
            match state.face_press {
                FaceSettingsPress::None => {}
                FaceSettingsPress::Save => {
                    self.save_settings();
                    // A new closeness or lead: count what it would propose (M26.16).
                    self.face_plan_at = None;
                }
                FaceSettingsPress::Tune => {
                    self.face_tuning_open = !self.face_tuning_open;
                    self.face_plan_at = None;
                }
                FaceSettingsPress::Match => self.start_face_match(),
                FaceSettingsPress::Check => match faces::check_model(&self.settings) {
                    Ok(()) => {
                        self.status = t(lang, "the face model is checked: sha256 matched").into()
                    }
                    Err(e) => {
                        self.status = format!("{}: {e:#}", t(lang, "the face model is not ready"))
                    }
                },
                FaceSettingsPress::Download => self.start_face_download(),
                FaceSettingsPress::StopDownload => {
                    if let Some(p) = &self.face_download_progress {
                        p.cancel();
                        self.status = t(lang, "the face model download: stopping…").into();
                    }
                }
                FaceSettingsPress::FindFaces => self.start_faces(),
                FaceSettingsPress::Recluster => self.start_face_clusters(),
                FaceSettingsPress::StopPass => {
                    if let Some(p) = &self.face_progress {
                        p.cancel();
                        self.status =
                            t(lang, "people: stopping after the current photos…").into();
                    }
                }
            }
        }
    }

    /// The quarantine's answers (M26.17): a confirmed face joins the person it resembles, a
    /// turned-down one stays where it is and is pinned. A bulk confirmation asks nothing more —
    /// the list was on the screen — and a wrong one is split off on its tile afterwards.
    fn apply_face_quarantine(&mut self, state: &ContentState) {
        if state.face_confirm_all {
            let ids: Vec<i64> = self.face_proposals.iter().map(|p| p.face.id).collect();
            if !ids.is_empty() {
                self.answer_quarantine(&ids, true);
            }
        }
        if !state.face_confirm.is_empty() {
            self.answer_quarantine(&state.face_confirm, true);
        }
        if !state.face_reject.is_empty() {
            self.answer_quarantine(&state.face_reject, false);
        }
        // The count of the matching sliders is started after the presses of the block: a value
        // that was just saved is counted once, with the new number (M26.16).
        if state.face_plan_request {
            self.start_face_plan();
        }
    }

    /// Splitting faces out of a group and gathering the picked ones into a new one (M26.10).
    fn apply_face_groups(&mut self, state: &ContentState) {
        let lang = self.settings.lang;
        if let Some(face_id) = state.face_split {
            let open = self.face_selected_cluster;
            self.split_face_keeping_view(face_id, open);
        }
        if state.face_split_picked {
            let open = self.face_selected_cluster;
            self.split_picked_keeping_view(open);
        }
        if state.face_split.is_none()
            && state.face_viewer.is_none()
            && let Some(file_id) = state.face_open
        {
            self.open_from_faces(file_id);
        }
        if let Some(label) = state.face_assign.as_ref() {
            let ids: Vec<i64> = self.face_picked.iter().copied().collect();
            if !ids.is_empty() {
                match faces::group_picked(&self.db_path, &ids, label) {
                    Ok(cid) => {
                        self.face_selected_cluster = Some(cid);
                        self.face_picked.clear();
                        self.reload();
                        self.status = if label.trim().is_empty() {
                            i18n::fill(
                                lang,
                                "{} faces are gathered into a new group; give it a name",
                                &[ids.len().to_string()],
                            )
                        } else {
                            i18n::fill(
                                lang,
                                "{} faces are assigned to the group “{}”",
                                &[ids.len().to_string(), label.trim().to_string()],
                            )
                        };
                    }
                    Err(e) => self.status = format!("{}: {e:#}", t(lang, "faces not assigned")),
                }
            }
        }
    }
}
