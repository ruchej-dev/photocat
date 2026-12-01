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
use crate::widgets::{dialog_frame, hairline, meta_row, stat_row};
use std::sync::Arc;
use std::sync::mpsc;

/// How many photos the estimate of a preview profile is measured on (M33.1).
const PREVIEW_SAMPLE: usize = 20;

impl App {
    /// The confirmation of cleaning the cache or the index: the archive and the models are untouched.
    pub(crate) fn storage_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.storage_confirm else {
            return;
        };
        let lang = self.settings.lang;
        // The profile named here is the one the press will remove: a size or quality changed since
        // the dialog opened would name one folder and clear another (M33.1).
        let profile = self.settings.preview_profile().name();
        let (title, text, button) = match action {
            StorageAction::Thumbs => (
                i18n::fill(lang, "Clear the previews of {}?", std::slice::from_ref(&profile)),
                i18n::fill(
                    lang,
                    "Only the files in <cache>/photocat/thumbs/{} are deleted. Their rows lose the preview name, so the next index builds them again in this profile. The other profiles, the faces, the models and the originals are unchanged.",
                    std::slice::from_ref(&profile),
                ),
                i18n::fill(lang, "Clear the previews of {}", std::slice::from_ref(&profile)),
            ),
            StorageAction::ThumbsAll => (
                t(lang, "Clear every preview?").to_string(),
                t(
                    lang,
                    "Only the files in <cache>/photocat/thumbs are deleted, every profile at once. The grid shows “no preview” until the folder is indexed again. The originals are unchanged.",
                )
                .to_string(),
                t(lang, "Clear every preview").to_string(),
            ),
            StorageAction::Faces => (
                t(lang, "Clear the face crops?").to_string(),
                t(
                    lang,
                    "The crops and the face rows in the DB are deleted; the groups disappear. “Find faces” creates them again. The photos and originals are unchanged.",
                )
                .to_string(),
                t(lang, "Clear the faces").to_string(),
            ),
            StorageAction::Index => (
                t(lang, "Reset the index?").to_string(),
                t(
                    lang,
                    "The DB rows are deleted: files, tags, text, vectors and faces. The settings, the models and every file on disk stay. Indexing is needed again afterwards.",
                )
                .to_string(),
                t(lang, "Reset the index").to_string(),
            ),
            StorageAction::Compact => (
                t(lang, "Compact the database?").to_string(),
                t(
                    lang,
                    "The file is rebuilt in place — or, when it already has the 8 KiB page layout, only trimmed: the free pages that deleted rows left go back to the filesystem, and an older layout is converted to 8 KiB pages with incremental auto-vacuum (M33.6). The archive, the previews, the faces and the models are untouched. The app does not read the database while it runs, the pass cannot be stopped once started, and a rebuild needs free disk space of about the file's size. It takes seconds for tens of megabytes.",
                )
                .to_string(),
                t(lang, "Compact the database").to_string(),
            ),
        };
        let mut confirmed = false;
        let mut cancel = false;
        // The one cleaning covers two scopes (M33.1): the profile this install renders into, or
        // every profile at once. The choice is a second button of the same confirmation.
        let mut every_profile = false;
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
                    StorageAction::Thumbs | StorageAction::ThumbsAll | StorageAction::Faces => {
                        Icon::Cleaning
                    }
                    StorageAction::Compact => Icon::Inventory,
                };
                let b = WordButton::primary(icon, button);
                if ui.add(b).clicked() {
                    confirmed = true;
                }
                if action == StorageAction::Thumbs
                    && word_button(ui, Icon::Cleaning, t(lang, "Clear every preview…")).clicked()
                {
                    every_profile = true;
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
        if every_profile {
            // The next confirmation names every profile and drops nothing by itself.
            self.storage_confirm = Some(StorageAction::ThumbsAll);
            return;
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
                StorageAction::Thumbs => {
                    storage::clear_thumbs_profile(&self.db_path, self.settings.preview_profile())
                }
                StorageAction::ThumbsAll => storage::clear_thumbs(&self.db_path),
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
        self.storage_file(ui);
        self.storage_compaction(ui);
        self.storage_cleaning(ui);
        self.settings_previews(ui);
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

    /// The database file: its size and its free pages, and the way to the pass reports
    /// (M31.2, M31.4).
    fn storage_file(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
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
        // The page layout is a property of the file, not of the schema (M33.6): it is shown next
        // to the size it explains, and an older layout is the one reason a rebuild is offered
        // while there is nothing to reclaim.
        if space.file_bytes > 0 {
            stat_row(
                ui,
                t(lang, "Layout:"),
                &i18n::fill(
                    lang,
                    "{} pages, auto-vacuum {}",
                    &[
                        db::human_in(lang, space.page_size),
                        t(lang, auto_vacuum_name(space.auto_vacuum)).to_string(),
                    ],
                ),
            );
        }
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
    }

    /// The compaction of the file itself (M26.8), with the reason it is unavailable (M29.4).
    fn storage_compaction(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let space = self.db_space.unwrap_or_default();
        // A run of any pass holds the database for the length of its batches, so the file cannot be
        // rebuilt underneath it (M29.4): the button is disabled and says which pass and how much is
        // left. The ordinary hint stays for the other reason — nothing to reclaim (M26.8).
        let busy = self.busy_reason(BusyAction::Compact);
        let can_compact = space.worth_rebuilding() && self.compact_rx.is_none() && busy.is_none();
        let hint = if can_compact && space.layout_stale() {
            // M33.6: the file keeps the page size it was built with, and only a rebuild changes
            // it. This is the one-time offer the migration ends with.
            t(
                lang,
                "the file keeps the page size it was built with: “Compact” rebuilds it with 8 KiB pages and incremental auto-vacuum, and gives back the free pages that deleted rows left; the archive, the previews, the faces and the models are untouched",
            )
        } else if can_compact {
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
    }

    /// The three cleanings, each behind its own confirmation (M25.4, M26.8).
    fn storage_cleaning(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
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
            .on_hover_text(t(
                lang,
                "one profile of <cache>/photocat/thumbs or all of them; the archive is untouched",
            ));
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
    }

    /// The preview cache is a profile (M33.1): a size and a quality that name one folder of
    /// `thumbs/`, so a change never rewrites a picture the rows still point at — and the line says
    /// what this profile would cost for this index, measured on twenty photos in the background.
    fn settings_previews(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.add_space(10.0);
        hairline(ui);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Previews"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let mut size = self.settings.preview_size;
        ui.horizontal_wrapped(|ui| {
            ui.label(t(lang, "Preview size"));
            for value in db::PreviewSize::ALL {
                let label = match value {
                    db::PreviewSize::Auto => t(lang, "Auto").to_string(),
                    other => format!("{} px", other.side(1.0)),
                };
                ui.selectable_value(&mut size, value, label);
            }
        });
        if size != self.settings.preview_size {
            self.settings.preview_size = size;
            self.save_settings();
            self.preview_estimate = None;
        }
        let mut quality = self.settings.preview_quality;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(t(lang, "Quality"));
            let r = ui.add(egui::Slider::new(&mut quality, 60..=90));
            if r.drag_stopped() || r.lost_focus() {
                if quality != self.settings.preview_quality {
                    self.settings.preview_quality = quality;
                    self.save_settings();
                }
                self.preview_estimate = None;
            }
        });
        let profile = self.settings.preview_profile();
        // What this profile would cost for this index, measured on twenty photos in the background
        // (the pane stays live): the same JPEG encoder the cache is written with, so the estimate
        // and the cache cannot disagree.
        if self.preview_estimate.is_some_and(|e| e.profile != profile) {
            self.preview_estimate = None;
        }
        if let Some(rx) = &self.preview_estimate_rx {
            match rx.try_recv() {
                Ok(e) => {
                    self.preview_estimate = Some(e);
                    self.preview_estimate_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => ui.ctx().request_repaint(),
                Err(mpsc::TryRecvError::Disconnected) => self.preview_estimate_rx = None,
            }
        }
        if self.preview_estimate.is_none()
            && self.preview_estimate_rx.is_none()
            && self.compact_rx.is_none()
        {
            let (tx, rx) = mpsc::channel();
            self.preview_estimate_rx = Some(rx);
            let db_path = self.db_path.clone();
            std::thread::spawn(move || {
                let estimate = storage::preview_estimate(&db_path, profile, PREVIEW_SAMPLE)
                    .unwrap_or(storage::PreviewEstimate {
                        profile,
                        ..Default::default()
                    });
                let _ = tx.send(estimate);
            });
        }
        ui.add_space(4.0);
        let name = profile.name();
        let line = match &self.preview_estimate {
            Some(e) if e.sampled > 0 => i18n::fill(
                lang,
                "≈ {} each → ≈ {} for {} (measured on {} photos) · {}",
                &[
                    db::human_in(lang, e.per_file() as i64),
                    db::human_in(lang, e.total() as i64),
                    i18n::count(lang, e.files, "file"),
                    e.sampled.to_string(),
                    name.clone(),
                ],
            ),
            Some(_) => i18n::fill(
                lang,
                "not measured: the index has no photo to try · {}",
                std::slice::from_ref(&name),
            ),
            None => i18n::fill(lang, "measuring {} photos…", &[PREVIEW_SAMPLE.to_string()]),
        };
        ui.label(egui::RichText::new(line).size(11.0).color(dim(ui)));
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "A new size or quality starts a new set of previews beside the old one: the next index renders it, the rows keep showing the old previews meanwhile, and the old folder stays on disk until you clear it.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }
}

/// The name of `PRAGMA auto_vacuum`'s three values (M33.6), translated where it is shown.
fn auto_vacuum_name(value: i64) -> &'static str {
    match value {
        1 => "full",
        2 => "incremental",
        _ => "none",
    }
}
