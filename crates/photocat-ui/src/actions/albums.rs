//! The albums (M19): the tree, the open node, the dialogs, the export and the picker.

use photocat_data::db::{self, Progress};
use photocat_core::i18n::t;
use crate::app::*;
use crate::screens::calendar::{monday_of, parse_date};
use photocat_core::i18n;
use photocat_engine::organize;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc;

impl App {
    /// Open an album: show its files in album order and apply that order.
    pub(crate) fn album_open(&mut self, id: i64) {
        let lang = self.settings.lang;
        self.album_selected = Some(id);
        self.album_browse_all = false;
        // The parents are expanded, otherwise the selected node is not visible in the tree.
        let mut at = id;
        for _ in 0..256 {
            let Some(node) = self.albums.iter().find(|n| n.id == at) else {
                break;
            };
            if node.parent_id == 0 {
                break;
            }
            self.album_expanded.insert(node.parent_id);
            at = node.parent_id;
        }
        self.settings.grid_sort = db::GridSort::Album;
        self.save_settings();
        match db::open(&self.db_path).and_then(|c| db::album_items(&c, id)) {
            Ok(rows) => {
                let files = rows.iter().filter(|r| r.trashed_at.is_none()).count();
                let trashed = rows.len() - files;
                self.set_album_rows(rows);
                let path = self
                    .albums
                    .iter()
                    .find(|n| n.id == id)
                    .map(|n| n.name.clone())
                    .unwrap_or_default();
                self.status = i18n::fill(
                    lang,
                    "album “{}”: {}{} — album order",
                    &[
                        path.to_string(),
                        i18n::count(lang, files, "file"),
                        if trashed > 0 {
                            i18n::fill(lang, ", {} in the trash", &[trashed.to_string()])
                        } else {
                            String::new()
                        }
                        .to_string(),
                    ],
                );
            }
            Err(e) => self.fail(i18n::fill(
                lang,
                "the album is not open: {}",
                &[e.to_string()],
            )),
        }
    }

    /// Close the album: the tree stays, the grid dims, the order returns to the date.
    pub(crate) fn album_close(&mut self) {
        self.album_selected = None;
        self.album_browse_all = false;
        self.album_files.clear();
        self.album_set.clear();
        self.album_trashed = 0;
        if self.settings.grid_sort == db::GridSort::Album {
            self.settings.grid_sort = db::GridSort::DateDesc;
            self.save_settings();
        }
    }

    fn album_node(&self, id: i64) -> Option<&db::AlbumNode> {
        self.albums.iter().find(|n| n.id == id)
    }

    /// How many albums and file rows go away with the node: for the confirmation.
    pub(crate) fn album_subtree(&self, id: i64) -> Vec<&db::AlbumNode> {
        let mut out = Vec::new();
        let mut seen = vec![id];
        if let Some(node) = self.album_node(id) {
            out.push(node);
        }
        loop {
            let mut grown = false;
            for node in &self.albums {
                if seen.contains(&node.parent_id) && !seen.contains(&node.id) {
                    seen.push(node.id);
                    out.push(node);
                    grown = true;
                }
            }
            if !grown {
                break;
            }
        }
        out
    }

    pub(crate) fn album_open_dialog(&mut self, dialog: AlbumDialog) {
        let lang = self.settings.lang;
        let id = match self.album_selected {
            Some(id) => id,
            None if dialog == AlbumDialog::New => 0,
            None => {
                self.fail(t(lang, "pick an album in the tree first").to_string());
                return;
            }
        };
        self.album_name_input = match dialog {
            AlbumDialog::Rename => self
                .album_node(id)
                .map(|n| n.name.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.album_move_parent = match dialog {
            AlbumDialog::Move => self.album_node(id).map(|n| n.parent_id).unwrap_or(0),
            _ => 0,
        };
        if dialog == AlbumDialog::Delete {
            let subtree = self.album_subtree(id);
            let rows: i64 = subtree.iter().map(|n| n.files).sum();
            let names = subtree
                .iter()
                .map(|n| format!("«{}»", n.name))
                .collect::<Vec<_>>()
                .join(", ");
            // The names and the caption stay words; the counters are a mono row of their own —
            // a number inside a translated sentence cannot be put into the numeric family (M22.10).
            let facts = format!(
                "{} · {}",
                i18n::count(lang, subtree.len(), "album"),
                i18n::count(lang, rows as usize, "file")
            );
            self.album_delete_text = i18n::fill(lang, "Will be deleted: {}", &[names]);
            self.album_delete_facts = facts;
        }
        self.album_dialog = Some(dialog);
    }

    /// The confirmed action of the dialog. Every operation is DB rows, not files.
    pub(crate) fn album_commit_dialog(&mut self, dialog: AlbumDialog) {
        let lang = self.settings.lang;
        let selected = self.album_selected;
        let result: Result<String> = (|| {
            let conn = db::open(&self.db_path)?;
            match dialog {
                AlbumDialog::New | AlbumDialog::Sub => {
                    let parent = if dialog == AlbumDialog::New {
                        0
                    } else {
                        selected.unwrap_or(0)
                    };
                    let id = db::create_album(&conn, parent, &self.album_name_input, "")?;
                    self.album_selected = Some(id);
                    Ok(i18n::fill(
                        lang,
                        "album created: {}",
                        &[db::album_path(&conn, id)?.to_string()],
                    ))
                }
                AlbumDialog::Rename => {
                    let id = selected.context(t(lang, "no album picked"))?;
                    db::rename_album(&conn, id, &self.album_name_input)?;
                    Ok(format!("album renamed: {}", db::album_path(&conn, id)?))
                }
                AlbumDialog::Move => {
                    let id = selected.context(t(lang, "no album picked"))?;
                    db::move_album(&conn, id, self.album_move_parent, None)?;
                    Ok(format!("album moved: {}", db::album_path(&conn, id)?))
                }
                AlbumDialog::Delete => {
                    let id = selected.context(t(lang, "no album picked"))?;
                    let albums = db::delete_album(&conn, id)?;
                    Ok(i18n::fill(
                        lang,
                        "{} albums deleted; the files on disk are untouched",
                        &[albums.to_string()],
                    ))
                }
            }
        })();
        self.album_dialog = None;
        match result {
            Ok(msg) => {
                if matches!(dialog, AlbumDialog::Delete) {
                    self.album_selected = None;
                }
                self.refresh_albums();
                if let Some(id) = self.album_selected
                    && matches!(
                        dialog,
                        AlbumDialog::New
                            | AlbumDialog::Sub
                            | AlbumDialog::Rename
                            | AlbumDialog::Move
                    )
                {
                    self.album_open(id);
                }
                self.status = msg;
            }
            Err(e) => {
                self.fail(i18n::fill(
                    lang,
                    "the album is not changed: {}",
                    &[e.to_string()],
                ))
            }
        }
    }

    /// The album export dialog (M20). The plan is built by a button, the copying happens in
    /// a background thread; nothing is written into the archive folder or past the copies in `--out`.
    pub(crate) fn export_dialog_open(&mut self, album_id: i64) {
        self.export_open = true;
        self.export_album = Some(album_id);
        self.export_error.clear();
        self.export_plan = None;
        self.export_plan_for = None;
        self.export_report = None;
        if self.export_name.trim().is_empty() {
            self.export_name = organize::EXPORT_TEMPLATE.to_string();
        }
    }

    /// The folder picker in its export role (M36.2): it starts where the chosen folder is, or next
    /// to the archive, or at the home folder — a person exporting an album is never sent to `/`.
    pub(crate) fn open_export_picker(&mut self) {
        let start = PathBuf::from(self.export_out.trim());
        self.picker_current = if start.is_dir() {
            start
        } else {
            self.settings
                .roots
                .first()
                .map(PathBuf::from)
                .and_then(|r| r.parent().map(PathBuf::from))
                .or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR.to_string()))
        };
        self.picker_role = crate::app::FolderPick::ExportTarget;
        self.picker_open = true;
        self.refresh_picker();
    }

    /// Build the plan from the current fields. DB reads and a `--out` check only.
    pub(crate) fn export_build(&self) -> Result<organize::ExportPlan> {
        let lang = self.settings.lang;
        let album = self.export_album.context(t(lang, "no album picked"))?;
        let out = self.export_out.trim();
        if out.is_empty() {
            anyhow::bail!(t(lang, "give the target folder — it must exist already"));
        }
        let out = PathBuf::from(out);
        organize::check_out_dir(&out, &self.settings.roots)?;
        let template = {
            let t = self.export_name.trim();
            if t.is_empty() {
                organize::EXPORT_TEMPLATE.to_string()
            } else {
                t.to_string()
            }
        };
        organize::validate_export_template(&template)?;
        let conn = db::open(&self.db_path)?;
        let data = db::album_export_data(&conn, album)?;
        let tags = if template.contains("{tag}") {
            db::load_visible_tags(&conn)?
        } else {
            HashMap::new()
        };
        let mut opts = organize::ExportOptions::new(&out);
        opts.name = template;
        opts.tags = tags;
        opts.tag_show = self.settings.tag_show;
        opts.tag_margin = self.settings.tag_margin;
        organize::plan_album(&organize::export_albums(data), &opts)
    }

    pub(crate) fn export_plan_key(&self) -> (i64, String, String) {
        (
            self.export_album.unwrap_or(0),
            self.export_out.trim().to_string(),
            self.export_name.trim().to_string(),
        )
    }

    pub(crate) fn export_show_plan(&mut self) {
        match self.export_build() {
            Ok(plan) => {
                self.export_plan = Some(plan);
                self.export_plan_for = Some(self.export_plan_key());
                self.export_error.clear();
            }
            Err(e) => {
                self.export_plan = None;
                self.export_plan_for = None;
                self.export_error = format!("{e:#}");
            }
        }
    }

    /// Start the copying: the plan is rebuilt if the fields changed after it.
    pub(crate) fn export_start(&mut self) {
        let lang = self.settings.lang;
        if self.export_rx.is_some() {
            return;
        }
        if self.export_plan.is_none()
            || self.export_plan_for.as_ref() != Some(&self.export_plan_key())
        {
            self.export_show_plan();
        }
        let Some(plan) = self.export_plan.clone() else {
            if self.export_error.is_empty() {
                self.export_error = t(lang, "build the plan first").into();
            }
            return;
        };
        let progress = Arc::new(Progress::default());
        let worker = progress.clone();
        let (tx, rx) = mpsc::channel();
        let lang = self.settings.lang;
        let db_path = self.db_path.clone();
        std::thread::spawn(move || {
            let report = organize::apply_export(&plan, lang, Some(&worker), Some(&db_path));
            let _ = tx.send(report);
        });
        self.export_progress = Some(progress);
        self.export_rx = Some(rx);
        self.export_report = None;
        self.export_error.clear();
        self.status = t(lang, "the album export runs in the background").into();
    }

    /// The actions of the "Albums" panel. Errors go to the status bar, no data is lost.
    pub(crate) fn album_apply(&mut self, action: AlbumAction) {
        let lang = self.settings.lang;
        // Opening an album and going back to the root need no open album: the root of the albums is
        // the card grid, and a card there must open its album (M22.21).
        match action {
            AlbumAction::Select(id) => {
                self.album_open(id);
                return;
            }
            AlbumAction::Root => {
                self.album_close();
                return;
            }
            _ => {}
        }
        let Some(id) = self.album_selected else {
            return;
        };
        let res: Result<String> = (|| {
            let conn = db::open(&self.db_path)?;
            match action {
                AlbumAction::Select(_) | AlbumAction::Root => unreachable!(),
                AlbumAction::Up | AlbumAction::Down => {
                    let node = self
                        .album_node(id)
                        .cloned()
                        .context(t(lang, "there is no album"))?;
                    let position = if action == AlbumAction::Up {
                        (node.position - 1).max(0)
                    } else {
                        node.position + 1
                    };
                    db::move_album(&conn, id, node.parent_id, Some(position))?;
                    Ok(i18n::fill(
                        lang,
                        "album moved: {}",
                        &[db::album_path(&conn, id)?.to_string()],
                    ))
                }
                AlbumAction::AddPicked => {
                    let ids: Vec<i64> = self.picked.iter().copied().collect();
                    if ids.is_empty() {
                        return Ok(t(lang, "nothing is picked").into());
                    }
                    let (added, already) = db::add_to_album(&conn, id, &ids)?;
                    Ok(i18n::fill(
                        lang,
                        "{} added to the album, {} were there already; {} files now",
                        &[
                            added.to_string(),
                            already.to_string(),
                            db::album_items(&conn, id)?.len().to_string(),
                        ],
                    ))
                }
                AlbumAction::RemovePicked => {
                    let ids: Vec<i64> = self
                        .picked
                        .iter()
                        .copied()
                        .filter(|file| self.album_set.contains(file))
                        .collect();
                    if ids.is_empty() {
                        return Ok(t(lang, "there is nothing to remove from the album").into());
                    }
                    let removed = db::remove_from_album(&conn, id, &ids)?;
                    Ok(i18n::fill(
                        lang,
                        "{} removed from the album; {} left",
                        &[
                            removed.to_string(),
                            db::album_items(&conn, id)?.len().to_string(),
                        ],
                    ))
                }
                AlbumAction::FileUp | AlbumAction::FileDown => {
                    let Some(file) = self.selected else {
                        return Ok(t(lang, "pick a photo in the grid first").into());
                    };
                    let delta = if action == AlbumAction::FileUp { -1 } else { 1 };
                    let moved = db::move_in_album(&conn, id, file, delta)?;
                    Ok(if moved {
                        t(lang, "the album order is changed").into()
                    } else {
                        t(lang, "the file is at the edge already").into()
                    })
                }
            }
        })();
        match res {
            Ok(msg) => {
                if !msg.is_empty() {
                    self.status = msg;
                }
                self.refresh_albums();
            }
            Err(e) => {
                self.fail(i18n::fill(
                    lang,
                    "the album is not changed: {}",
                    &[e.to_string()],
                ))
            }
        }
    }

    /// Open the "add photos to an album" dialog for a set of files (M22.20). The target starts at
    /// the open album when there is one: inside an album the owner adds photos to that album in
    /// most cases. An empty set does nothing.
    pub(crate) fn album_pick_open(&mut self, files: Vec<i64>) {
        if files.is_empty() {
            return;
        }
        let target = self.album_selected.unwrap_or(0);
        self.album_pick = Some(AlbumPick {
            files,
            target,
            new_name: String::new(),
            filter: String::new(),
        });
    }

    /// The confirmed add: rows in `album_files` only, the files on disk are untouched. A typed
    /// name makes a new root album and fills it in the same press, so "collect into a new album"
    /// is one step.
    pub(crate) fn album_pick_commit(&mut self) {
        let lang = self.settings.lang;
        let Some(pick) = self.album_pick.take() else {
            return;
        };
        let res: Result<String> = (|| {
            let conn = db::open(&self.db_path)?;
            let target = if pick.new_name.trim().is_empty() {
                pick.target
            } else {
                db::create_album(&conn, 0, &pick.new_name, "")?
            };
            if target == 0 {
                anyhow::bail!(t(lang, "pick an album or type a name for a new one"));
            }
            let (added, already) = db::add_to_album(&conn, target, &pick.files)?;
            let path = db::album_path(&conn, target)?;
            Ok(i18n::fill(
                lang,
                "{} added to “{}”, {} were there already",
                &[added.to_string(), path, already.to_string()],
            ))
        })();
        match res {
            Ok(msg) => self.status = msg,
            Err(e) => {
                self.fail(i18n::fill(
                    lang,
                    "the album is not changed: {}",
                    &[e.to_string()],
                ))
            }
        }
        self.file_albums_for = None;
        self.refresh_albums();
    }

    /// Open the calendar on the month of the freshest file.
    pub(crate) fn init_calendar(&mut self) {
        if self.cal_year != 0 {
            return;
        }
        let date = self
            .items
            .iter()
            .filter_map(|r| r.taken_at.as_deref())
            .max();
        if let Some(date) = date {
            let y = date.get(0..4).and_then(|v| v.parse().ok()).unwrap_or(2024);
            let m = date.get(5..7).and_then(|v| v.parse().ok()).unwrap_or(1);
            self.cal_year = y;
            self.cal_month = m;
            if let Some(d) = parse_date(date) {
                self.cal_week = monday_of(d);
            }
        } else {
            self.cal_year = 2024;
            self.cal_month = 1;
            self.cal_week = monday_of(chrono::Local::now().date_naive());
        }
    }
}
