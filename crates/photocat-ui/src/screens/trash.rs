//! The "Trash" screen (M27.6, step 5): the app trash — rows only, the files untouched on disk —
//! the confirmation of emptying it, and the one path that moves a file to the OS trash.

use photocat_data::db::{self, FileRow, Progress};
use photocat_core::i18n::{self, t, Lang};
use photocat_data::recycle;
use crate::app::{App, dialog_width};
use crate::buttons::{word_button, WordButton};
use crate::frame::Cells;
use crate::icon::Icon;
use crate::screens::grid::draw_files;
use crate::text::num;
use crate::theme::dim;
use crate::widgets::dialog_frame;
use std::sync::Arc;
use std::sync::mpsc;

/// What the trash screen asked for this frame: apply after the tiles release their borrows.
#[derive(Default)]
pub(crate) struct TrashPress {
    pub clear: bool,
    pub restore_all: bool,
}

/// The body of the screen: the facts, the two actions and the tiles of the trashed files.
pub(crate) fn trash_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    items: &[FileRow],
    cells: &mut Cells,
    lang: Lang,
) -> TrashPress {
    let mut press = TrashPress::default();
    ui.label(t(
        lang,
        "Files in the app trash: untouched on disk. “Restore” brings them back to the archive, “Empty the trash” moves them to the OS trash after a confirmation.",
    ));
    if items.is_empty() {
        ui.add_space(12.0);
        ui.label(t(lang, "The trash is empty."));
        return press;
    }
    ui.horizontal(|ui| {
        let bytes: i64 = items.iter().map(|r| r.size).sum();
        let facts = format!(
            "{} · {}",
            i18n::count(lang, items.len(), "file"),
            db::human_in(lang, bytes)
        );
        ui.label(num(ui, facts, 11.0).color(dim(ui)));
        if word_button(ui, Icon::Restore, t(lang, "Restore all")).clicked() {
            press.restore_all = true;
        }
        // The only red word in the window: this is the one path that changes the
        // disk, and it asks for a confirmation (M22.9).
        let b = WordButton::danger(
            Icon::Delete,
            format!("{} ({})", t(lang, "Empty the trash"), items.len()),
        );
        if ui
            .add(b)
            .on_hover_text(t(lang, "moved to the OS trash; nothing is deleted for good"))
            .clicked()
        {
            press.clear = true;
        }
    });
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let row: Vec<&FileRow> = items.iter().collect();
            draw_files(ui, ctx, cells, &row);
        });
    press
}

impl App {
    /// The confirmation of emptying the trash: nothing goes to the OS trash without it.
    pub(crate) fn trash_modal(&mut self, ctx: &egui::Context) {
        if !self.trash_confirm {
            return;
        }
        let mut confirmed = false;
        let mut cancel = false;
        let n = self.trash_items.len();
        let bytes: i64 = self.trash_items.iter().map(|r| r.size).sum();
        let lang = self.settings.lang;
        let facts = format!("{} · {}", i18n::count(lang, n, "file"), db::human_in(lang, bytes));
        let modal = egui::Modal::new(egui::Id::unique("photocat-trash"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 460.0));
            ui.label(egui::RichText::new(t(lang, "Empty the trash?")).size(14.0));
            ui.add_space(4.0);
            ui.label(num(ui, &facts, 11.0).color(dim(ui)));
            ui.label(t(lang, "Will be moved to the OS trash."));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "Nothing is deleted for good inside the app: the files stay in the OS trash until you empty it yourself. The originals will disappear from their folders in the archive — the app cannot undo that.",
                ))
                .size(12.0),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                // The one path that touches the disk wears the danger border, not the accent (M22.9).
                let b = WordButton::danger(Icon::Delete, t(lang, "Move to the OS trash"));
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
            self.trash_confirm = false;
        }
        if confirmed {
            self.trash_confirm = false;
            self.start_trash();
        }
    }

    /// Move one file from the usual views to the app trash (M29.2): the row changes, the file on
    /// disk is untouched. A failure keeps the danger tone in the status bar.
    pub(crate) fn move_to_trash(&mut self, id: i64) {
        let lang = self.settings.lang;
        match db::mark_trashed(&self.db_path, id) {
            Ok(()) => {
                self.selected = None;
                self.reload();
                self.status = t(lang, "file moved to the app trash; untouched on disk").into();
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "file not moved to the trash"))),
        }
    }

    /// Move every row of the app trash to the OS trash, in the background.
    pub(crate) fn start_trash(&mut self) {
        if self.trash_rx.is_some() {
            return;
        }
        let items: Vec<(i64, String, i64)> = self
            .trash_items
            .iter()
            .map(|r| (r.id, r.path.clone(), r.size))
            .collect();
        if items.is_empty() {
            return;
        }
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.trash_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.trash_rx = Some(rx);
        let lang = self.settings.lang;
        self.status = i18n::fill(
            lang,
            "trash: moving {} files to the OS trash…",
            &[items.len().to_string()],
        );
        std::thread::spawn(move || {
            let r = recycle::empty(&db_path, &items, lang, Some(progress));
            let _ = tx.send(r);
        });
    }
}
