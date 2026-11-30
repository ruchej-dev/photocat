//! "Storage": the facts of the cache and the database file, the compaction and the three
//! cleanings, each behind its own confirmation (M27.6, step 6). Nothing here touches the archive.

use photocat_data::db::{self, Progress};
use photocat_ml::embed;
use photocat_ml::faces;
use photocat_core::i18n::{self, t};
use photocat_data::storage;
use crate::app::{dialog_width, App, BusyAction, StorageAction};
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::theme::dim;
use crate::widgets::{dialog_frame, meta_row, stat_row};
use std::sync::Arc;
use std::sync::mpsc;

impl App {
    /// The confirmation of cleaning the cache or the index: the archive and the models are untouched.
    pub(crate) fn storage_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.storage_confirm else {
            return;
        };
        let lang = self.settings.lang;
        let (title, text, button) = match action {
            StorageAction::Thumbs => (
                t(lang, "Clear the previews?"),
                t(
                    lang,
                    "Only the files in <cache>/photocat/thumbs are deleted. The grid shows “no preview” until the folder is indexed again. The originals are unchanged.",
                ),
                t(lang, "Clear the previews"),
            ),
            StorageAction::Faces => (
                t(lang, "Clear the face crops?"),
                t(
                    lang,
                    "The crops and the face rows in the DB are deleted; the groups disappear. “Find faces” creates them again. The photos and originals are unchanged.",
                ),
                t(lang, "Clear the faces"),
            ),
            StorageAction::Index => (
                t(lang, "Reset the index?"),
                t(
                    lang,
                    "The DB rows are deleted: files, tags, text, vectors and faces. The settings, the models and every file on disk stay. Indexing is needed again afterwards.",
                ),
                t(lang, "Reset the index"),
            ),
            StorageAction::Compact => (
                t(lang, "Compact the database?"),
                t(
                    lang,
                    "The file is rebuilt in place: the free pages that deleted rows left go back to the filesystem. The archive, the previews, the faces and the models are untouched. The app does not read the database while it runs, the pass cannot be stopped once started, and it needs free disk space of about the file's size. It takes seconds for tens of megabytes.",
                ),
                t(lang, "Compact the database"),
            ),
        };
        let mut confirmed = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("photocat-storage"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 460.0));
            ui.label(egui::RichText::new(title).size(14.0));
            ui.add_space(4.0);
            ui.label(text);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let icon = match action {
                    StorageAction::Index => Icon::Delete,
                    StorageAction::Thumbs | StorageAction::Faces => Icon::Cleaning,
                    StorageAction::Compact => Icon::Inventory,
                };
                let b = WordButton::primary(icon, button);
                if ui.add(b).clicked() {
                    confirmed = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            cancel = true;
        }
        if cancel {
            self.storage_confirm = None;
        }
        if confirmed {
            self.storage_confirm = None;
            // The dialog can outlive the state it was opened in: a pass that started meanwhile
            // takes the action back rather than writing underneath it (M29.4).
            if let Some(reason) = action.busy().and_then(|a| self.busy_reason(a)) {
                self.fail(reason);
                return;
            }
            if action == StorageAction::Compact {
                // A rebuild of the file is a background pass (M26.8): the window stays live and
                // the top strip shows its row.
                self.start_compaction();
                return;
            }
            let res = match action {
                StorageAction::Thumbs => storage::clear_thumbs(&self.db_path),
                StorageAction::Faces => storage::clear_faces(&self.db_path),
                StorageAction::Index => {
                    storage::reset_index(&self.db_path).map(|()| storage::Cleared::default())
                }
                StorageAction::Compact => unreachable!(),
            };
            match res {
                Ok(c) => {
                    self.storage_usage = None;
                    // The rows that left the database left free pages behind: the facts of the
                    // compaction are read again the next time "Storage" is drawn (M26.8).
                    self.db_space = None;
                    self.selected = None;
                    self.groups.clear();
                    self.reload();
                    self.status = match action {
                        StorageAction::Index => {
                            t(lang, "index reset; index a folder now").into()
                        }
                        _ => format!("{}: {c}", t(lang, "cache cleared")),
                    };
                }
                Err(e) => {
                    self.fail(format!("{}: {e:#}", t(lang, "cleaning failed")))
                }
            }
        }
    }

    /// Rebuild the database file in a background thread (M26.8). The pass cannot be stopped, so
    /// its progress row has no "Stop"; the window reads nothing from the database until it ends.
    fn start_compaction(&mut self) {
        if self.compact_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        progress.set_msg(t(lang, "rebuilding the database file…"));
        self.compact_progress = Some(progress);
        let (tx, rx) = mpsc::channel();
        self.compact_rx = Some(rx);
        self.storage_usage = None;
        self.status = t(lang, "the database is being compacted…").into();
        std::thread::spawn(move || {
            let _ = tx.send(db::vacuum(&db_path));
        });
    }

    pub(crate) fn settings_storage(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        // M31.4: the numbers are measured when the pane opens and thrown away by the next reload
        // (the end of a pass, a cleaning, another catalogue), so a size that has moved is never
        // shown as the current one. The database is read once and the same number feeds both its
        // rows below — “Database” and “Database file” could disagree only because each was read
        // at its own moment. While the file is rebuilt it is not read at all (M26.8).
        if self.compact_rx.is_none() {
            if self.db_space.is_none() {
                self.db_space = db::db_space(&self.db_path).ok();
            }
            if self.storage_usage.is_none() {
                let space = self.db_space.unwrap_or_default();
                self.storage_usage =
                    Some(storage::usage(space.file_bytes, &self.settings.models_dir));
            }
        }
        let bytes: i64 = self.items.iter().map(|r| r.size).sum();
        let trashed = self.trash_items.len();
        let index = i18n::fill(
            lang,
            "{}, {} · {} in the trash",
            &[
                i18n::count(lang, self.items.len(), "file"),
                db::human_in(lang, bytes),
                trashed.to_string(),
            ],
        );
        meta_row(ui, t(lang, "Index"), &index);
        meta_row(ui, t(lang, "DB"), &self.db_path.display().to_string());
        meta_row(ui, t(lang, "Cache"), &db::cache_dir().display().to_string());
        meta_row(
            ui,
            t(lang, "Models"),
            &format!(
                "{} · {}",
                self.settings.models_dir.display(),
                db::human_in(
                    lang,
                    embed::model_bytes_in(
                        &self.settings.models_dir,
                        embed::active_entry(&self.settings)
                    )
                )
            ),
        );
        meta_row(
            ui,
            t(lang, "People"),
            &format!(
                "{} · {}",
                faces::MODEL_ID,
                db::human_in(lang, faces::model_bytes(&self.settings))
            ),
        );
        ui.add_space(8.0);
        if let Some(u) = &self.storage_usage {
            stat_row(ui, t(lang, "Database:"), &db::human_in(lang, u.db_bytes as i64));
            stat_row(ui, t(lang, "Previews:"), &db::human_in(lang, u.thumbs_bytes as i64));
            stat_row(ui, t(lang, "Face crops:"), &db::human_in(lang, u.faces_bytes as i64));
            stat_row(ui, t(lang, "Models:"), &db::human_in(lang, u.models_bytes as i64));
            stat_row(ui, t(lang, "Whole cache:"), &db::human_in(lang, u.total_bytes as i64));
        }
        ui.add_space(8.0);
        let space = self.db_space.unwrap_or_default();
        let facts = if space.file_bytes == 0 {
            t(lang, "the database is not created yet").to_string()
        } else {
            i18n::fill(
                lang,
                "{}, of which {} is free",
                &[
                    db::human_in(lang, space.file_bytes as i64),
                    db::human_in(lang, space.free_bytes as i64),
                ],
            )
        };
        stat_row(ui, t(lang, "Database file:"), &facts);
        // M31.2: the numbers above say how much room there is; the reports say what every pass
        // did to the file. The window opens over the grid — one dialog at a time.
        ui.add_space(6.0);
        if word_button(ui, Icon::Description, t(lang, "Open the pass reports"))
            .on_hover_text(t(
                lang,
                "what every pass did: how many files, how many bytes, how many seconds, where the time went",
            ))
            .clicked()
        {
            self.settings_open = false;
            self.db_space = None;
            self.storage_usage = None;
            self.open_reports();
        }
        ui.add_space(6.0);
        // A run of any pass holds the database for the length of its batches, so the file cannot be
        // rebuilt underneath it (M29.4): the button is disabled and says which pass and how much is
        // left. The ordinary hint stays for the other reason — nothing to reclaim (M26.8).
        let busy = self.busy_reason(BusyAction::Compact);
        let can_compact = space.worth_compacting() && self.compact_rx.is_none() && busy.is_none();
        let hint = if can_compact {
            t(
                lang,
                "rebuild the file in place: the free pages that deleted rows left go back to the filesystem; the archive, the previews, the faces and the models are untouched. Free pages are left by “Remove from the index”, a reset of the index, tags and faces wiped after a file changed and deleted album rows",
            )
        } else if self.compact_rx.is_some() {
            t(lang, "the database is being rebuilt")
        } else {
            t(
                lang,
                "nothing to reclaim — under 1 MiB or under 5 % of the file is free. Free pages are left by “Remove from the index”, a reset of the index, tags and faces wiped after a file changed and deleted album rows",
            )
        };
        let mut compact = ui
            .add_enabled(
                can_compact,
                WordButton::new(Icon::Inventory, t(lang, "Compact the database…")),
            )
            .on_hover_text(hint);
        if let Some(reason) = &busy {
            compact = compact.on_disabled_hover_text(reason);
        }
        if compact.clicked() {
            self.storage_confirm = Some(StorageAction::Compact);
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Cleaning the cache and the index"))
                .size(11.0)
                .color(dim(ui)),
        );
        let busy = self.busy_reason(BusyAction::ClearPreviews);
        let mut previews = ui
            .add_enabled(
                busy.is_none(),
                WordButton::new(Icon::Cleaning, t(lang, "Clear the previews…")),
            )
            .on_hover_text(t(lang, "only <cache>/photocat/thumbs; the archive is untouched"));
        if let Some(reason) = &busy {
            previews = previews.on_disabled_hover_text(reason);
        }
        if previews.clicked() {
            self.storage_confirm = Some(StorageAction::Thumbs);
        }
        let busy = self.busy_reason(BusyAction::ClearFaces);
        let mut crops = ui
            .add_enabled(
                busy.is_none(),
                WordButton::new(Icon::Cleaning, t(lang, "Clear the face crops…")),
            )
            .on_hover_text(t(
                lang,
                "the crops and the face rows; after that “Find faces” runs again",
            ));
        if let Some(reason) = &busy {
            crops = crops.on_disabled_hover_text(reason);
        }
        if crops.clicked() {
            self.storage_confirm = Some(StorageAction::Faces);
        }
        if ui
            .add(WordButton::new(Icon::Delete, t(lang, "Reset the index…")))
            .on_hover_text(t(
                lang,
                "DB rows: files, tags, OCR, vectors, faces; the originals are intact",
            ))
            .clicked()
        {
            self.storage_confirm = Some(StorageAction::Index);
        }
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "photocat never writes into the archive folder: only DB rows and previews in the cache. The date showcase is a separate command with an explicit confirmation.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }
}
