//! The archive folders and the built-in picker (M27.6, step 6c): the list that switches a catalog
//! on and off, its three passes per folder, the "Forget…" confirmation and the folder picker with
//! its path field and drive list. The list deletes DB rows only — never a file on disk.

use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::app::{dialog_width, App, FolderPick};
use crate::buttons::{word_button, WordButton};
use crate::icon::{icon_button, Icon};
use crate::text::num;
use crate::theme::{accent, dim, theme};
use crate::widgets::dialog_frame;
use std::path::PathBuf;

/// The "Refresh" button of the folder list: a re-read, not an index pass (M25.7).
pub(crate) const REFRESH_HINT: &str = "Re-read the database into the window: reads no file, indexes nothing and changes nothing. Use it after a change made by the CLI or in another window.";

/// What the owner pressed in the folder list. The rows are drawn inside the modal, where the
/// folders and their counts are already borrowed, so the presses are collected and applied after
/// the dialog closes — the rule the screens follow since M26.18.
#[derive(Default)]
struct RootsPress {
    close: bool,
    add: bool,
    index_all: bool,
    refresh: bool,
    index_one: Option<String>,
    remove: Option<String>,
    /// A folder switched on or off: the path and the new state of the tick.
    toggle: Option<(String, bool)>,
    /// One of the three passes of a catalog switched on or off (M26.9).
    pass_toggle: Option<(String, db::Pass, bool)>,
    /// "Forget…" pressed on this folder: the confirmation opens under the row.
    forget_open: Option<String>,
    forget_now: Option<String>,
    forget_cancel: bool,
}

impl App {
    /// The list of folders: switch a folder off without losing its rows, add a new one, remove from
    /// the index (not from disk), index them all.
    pub(crate) fn roots_modal(&mut self, ctx: &egui::Context) {
        if !self.roots_open {
            return;
        }
        let lang = self.settings.lang;
        let mut press = RootsPress::default();
        let roots = self.roots.clone();
        let off: Vec<bool> = roots
            .iter()
            .map(|root| self.settings.root_off(root))
            .collect();
        // How many indexed files lie in each root: the folder list says where the archive is.
        let counts: Vec<usize> = roots
            .iter()
            .map(|root| self.root_counts.get(root).copied().unwrap_or(0))
            .collect();
        let modal = egui::Modal::new(egui::Id::unique("photocat-roots"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            // A fixed width, never the available one: a content-sized dialog that asks for
            // "available − 90" grows by its own padding on every frame, which the mouse's
            // movement makes visible as an endless widening.
            ui.set_width(560.0);
            ui.label(egui::RichText::new(t(lang, "Archive folders")).size(14.0));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "You can index several folders. The box switches a folder off: its files leave every view while the rows, the previews and the files on disk stay. “Add a folder…” offers indexing straight away; “Remove from the index” deletes DB rows only — the files on disk are untouched.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            if roots.is_empty() {
                ui.label(t(lang, "No folders yet — add one with the button below."));
            }
            egui::ScrollArea::vertical()
                .id_salt("roots-list")
                .max_height(260.0)
                .show(ui, |ui| {
                    for (i, root) in roots.iter().enumerate() {
                        let shown = !off.get(i).copied().unwrap_or(false);
                        let count = counts.get(i).copied().unwrap_or(0);
                        self.root_row(ui, root, shown, count, &mut press);
                        self.root_passes(ui, root, &mut press);
                        if self.forget_root.as_deref() == Some(root.as_str()) {
                            root_forget_row(ui, lang, root, &mut press);
                        }
                    }
                });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "The three boxes switch the expensive analysis for a catalog: faces, CLIP tags and text. Indexing, previews, duplicates and the calendar are not part of the switch. Off is not a deletion — what was computed before stays, and the pass comes back with the box.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            self.roots_footer(ui, roots.is_empty(), &mut press);
        });
        if resp.backdrop_response.clicked() {
            press.close = true;
        }
        self.apply_roots_press(press);
    }

    /// One folder: the tick that shows or hides it, its name and the three actions on the right.
    fn root_row(
        &self,
        ui: &mut egui::Ui,
        root: &str,
        shown: bool,
        count: usize,
        press: &mut RootsPress,
    ) {
        let lang = self.settings.lang;
        ui.horizontal(|ui| {
            let mut on = shown;
            if ui
                .checkbox(&mut on, "")
                .on_hover_text(t(
                    lang,
                    "off: its files are hidden from every view; the rows, the previews and the files on disk stay",
                ))
                .changed()
            {
                press.toggle = Some((root.to_string(), on));
            }
            // The catalog the menu sent here is marked: the owner sees which row
            // the gear of the catalog pill meant (M26.7).
            let focused = self.roots_focus.as_deref() == Some(root);
            let mut name = egui::RichText::new(root);
            if focused {
                name = name.color(accent(ui)).strong();
            } else if !shown {
                name = name.color(dim(ui));
            }
            let label = ui.label(name);
            if focused {
                label.on_hover_text(t(
                    lang,
                    "this catalog was opened from the catalog menu",
                ));
            }
            if !shown {
                ui.label(
                    egui::RichText::new(t(lang, "off"))
                        .size(11.0)
                        .color(dim(ui)),
                );
            }
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if ui
                        .add(WordButton::small(
                            Icon::Remove,
                            t(lang, "Remove from the index"),
                        ))
                        .on_hover_text(t(lang, "files on disk are not deleted"))
                        .clicked()
                    {
                        press.remove = Some(root.to_string());
                    }
                    if icon_button(
                        ui,
                        Icon::Sync,
                        20.0,
                        t(
                            lang,
                            "index this catalog: reads only the new and changed files and writes to the cache",
                        ),
                    )
                    .clicked()
                    {
                        press.index_one = Some(root.to_string());
                    }
                    ui.label(num(ui, i18n::count(lang, count, "file"), 11.0).color(dim(ui)));
                },
            );
        });
    }

    /// The three passes of a catalog (M26.9) and the "Forget…" that clears what they produced.
    fn root_passes(&self, ui: &mut egui::Ui, root: &str, press: &mut RootsPress) {
        let lang = self.settings.lang;
        ui.horizontal(|ui| {
            ui.add_space(22.0);
            for pass in db::Pass::ALL {
                let mut on = self.settings.root_pass(root, pass);
                let (label, hint) = match pass {
                    db::Pass::Faces => (
                        t(lang, "Faces"),
                        t(
                            lang,
                            "run the face pass over this catalog: find people, group them and keep the face vectors. Off: no new groups and no new faces here; the faces found before stay",
                        ),
                    ),
                    db::Pass::Tags => (
                        t(lang, "Tags"),
                        t(
                            lang,
                            "compute CLIP tags over this catalog: the tag cloud and the semantic search. Off: no new tags and no search hits from this folder; the tags computed before stay",
                        ),
                    ),
                    db::Pass::Text => (
                        t(lang, "Text on photos"),
                        t(
                            lang,
                            "recognize text on the photos of this catalog: documents and screenshots. Off: no new text and no “By text” hits here; the text recognized before stays",
                        ),
                    ),
                };
                if ui
                    .checkbox(&mut on, label)
                    .on_hover_text(hint)
                    .changed()
                {
                    press.pass_toggle = Some((root.to_string(), pass, on));
                }
            }
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    if ui
                        .add(WordButton::small(Icon::Delete, t(lang, "Forget…")))
                        .on_hover_text(t(
                            lang,
                            "forget the faces, tags and text of this catalog…",
                        ))
                        .clicked()
                    {
                        press.forget_open = Some(root.to_string());
                    }
                },
            );
        });
    }

    /// The footer: "Add a folder…", the pass over every folder, the re-read and the close.
    fn roots_footer(&self, ui: &mut egui::Ui, empty: bool, press: &mut RootsPress) {
        let lang = self.settings.lang;
        ui.horizontal(|ui| {
            if word_button(ui, Icon::CreateNewFolder, t(lang, "Add a folder…")).clicked() {
                press.add = true;
            }
            let b = WordButton::primary(Icon::Sync, t(lang, "Index all"));
            if ui.add_enabled(!empty, b).clicked() {
                press.index_all = true;
            }
            // Re-read the DB without walking a folder (M25.7): the folder list owns the
            // archive, so the button lives here now that the left panel has the catalog menu.
            if word_button(ui, Icon::Refresh, t(lang, "Refresh"))
                .on_hover_text(t(lang, REFRESH_HINT))
                .clicked()
            {
                press.refresh = true;
            }
            if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                press.close = true;
            }
        });
    }

    /// What the presses of the folder list mean: each one writes a setting or a row, and the
    /// status line says what happened — a switched-off catalog is not a deletion.
    fn apply_roots_press(&mut self, press: RootsPress) {
        let lang = self.settings.lang;
        if press.close {
            self.roots_open = false;
            self.roots_focus = None;
            self.forget_root = None;
        }
        if press.forget_cancel {
            self.forget_root = None;
        }
        if let Some(root) = press.forget_open {
            self.forget_root = Some(root);
        }
        if let Some((root, pass, on)) = press.pass_toggle {
            self.settings.set_root_pass(&root, pass, on);
            self.save_settings();
            self.reload();
            let lang = self.settings.lang;
            self.status = if on {
                i18n::fill(
                    lang,
                    "{}: the pass is on again — the next run fills what is missing",
                    &[root],
                )
            } else {
                i18n::fill(
                    lang,
                    "{}: the pass is off — nothing computed before is deleted",
                    &[root],
                )
            };
        }
        if let Some(root) = press.forget_now {
            self.forget_root = None;
            let lang = self.settings.lang;
            match db::open(&self.db_path)
                .and_then(|conn| db::forget_catalog_derived(&conn, &root))
            {
                Ok(f) if f.is_empty() => {
                    self.reload();
                    self.status = i18n::fill(
                        lang,
                        "{}: nothing to forget — this catalog has no faces, tags or text",
                        &[root],
                    );
                }
                Ok(f) => {
                    self.reload();
                    self.status = i18n::fill(
                        lang,
                        "{}: analysis forgotten — {} faces, {} tags, {} vectors, {} texts; the files and your own tags stay",
                        &[
                            root,
                            f.faces.to_string(),
                            f.tags.to_string(),
                            f.vectors.to_string(),
                            f.ocr.to_string(),
                        ],
                    );
                }
                Err(e) => {
                    self.fail(format!(
                        "{}: {e:#}",
                        t(lang, "the analysis was not forgotten")
                    ))
                }
            }
        }
        if press.refresh {
            self.reload();
        }
        if let Some(root) = press.index_one {
            self.roots_open = false;
            self.roots_focus = None;
            self.index_roots(vec![root]);
        }
        if press.add {
            self.roots_open = false;
            self.roots_focus = None;
            self.picker_open = true;
            self.refresh_picker();
        }
        if press.index_all {
            self.roots_open = false;
            self.roots_focus = None;
            self.start_index();
        }
        if let Some((root, on)) = press.toggle {
            self.settings.set_root_off(&root, !on);
            self.save_settings();
            // Switching off the catalog in scope clears the scope: an empty window behind a switch
            // that is about showing, not deleting, would read as a bug (M26.7).
            if !on && self.catalog_scope.as_deref() == Some(root.as_str()) {
                self.catalog_scope = None;
            }
            self.reload();
            let lang = self.settings.lang;
            self.status = if on {
                i18n::fill(
                    lang,
                    "{} is switched on again: the rows are back, nothing was read from disk",
                    &[root],
                )
            } else {
                i18n::fill(
                    lang,
                    "{} is switched off: its files are hidden from every view, the rows stay",
                    &[root],
                )
            };
        }
        if let Some(root) = press.remove {
            match db::remove_root(&self.db_path, &root) {
                Ok(n) => {
                    self.roots.retain(|r| r != &root);
                    self.settings.roots = self.roots.clone();
                    self.settings.set_root_off(&root, false);
                    self.save_settings();
                    self.reload();
                    self.status = format!(
                        "{}: {} {n}; {}",
                        t(lang, "folder removed from the index"),
                        t(lang, "rows deleted"),
                        t(lang, "the files on disk are intact")
                    );
                }
                Err(e) => {
                    self.fail(format!(
                        "{}: {e}",
                        t(lang, "the folder was not removed from the index")
                    ))
                }
            }
        }
    }

    pub(crate) fn refresh_picker(&mut self) {
        self.picker_entries.clear();
        self.picker_error.clear();
        self.picker_path_input = self.picker_current.display().to_string();
        match std::fs::read_dir(&self.picker_current) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let p = e.path();
                    if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        self.picker_entries.push(p);
                    }
                }
                self.picker_entries.sort();
            }
            Err(e) => {
                self.picker_error = format!(
                    "{} {}: {e}",
                    t(self.settings.lang, "cannot read"),
                    self.picker_current.display()
                )
            }
        }
    }

    /// The drive roots of a Windows machine (`C:\`, `D:\`, …); empty on every other system.
    /// `GetLogicalDrives` is one bit per letter — no crate and no shell.
    #[cfg(windows)]
    fn drive_roots() -> Vec<PathBuf> {
        unsafe extern "system" {
            fn GetLogicalDrives() -> u32;
        }
        let mask = unsafe { GetLogicalDrives() };
        (0..26u32)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i as u8) as char)))
            .collect()
    }

    #[cfg(not(windows))]
    fn drive_roots() -> Vec<PathBuf> {
        Vec::new()
    }

    /// The built-in folder picker: no dependency on the system dialog. The path field and the drive
    /// list make every folder reachable — the parent of a Windows drive root is `None`.
    pub(crate) fn picker_modal(&mut self, ctx: &egui::Context) {
        if !self.picker_open {
            return;
        }
        let lang = self.settings.lang;
        let mut close = false;
        let mut nav: Option<PathBuf> = None;
        let mut add = false;
        let mut add_and_index = false;
        let mut choose = false;
        let mut path = self.picker_path_input.clone();
        let mut go = false;
        let current = self.picker_current.clone();
        let entries = self.picker_entries.clone();
        let drives = Self::drive_roots();
        let error = self.picker_error.clone();
        let modal = egui::Modal::new(egui::Id::unique("photocat-picker"))
            .frame(dialog_frame(ctx));
        // The role decides the title and the ending: the same picker fills a catalog list and an
        // album's export folder (M36.2).
        let export = self.picker_role == FolderPick::ExportTarget;
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 520.0));
            ui.label(
                egui::RichText::new(if export {
                    t(lang, "The folder to export into")
                } else {
                    t(lang, "Add a folder")
                })
                .size(14.0),
            );
            ui.label(
                egui::RichText::new(current.display().to_string())
                    .size(11.0)
                    .color(dim(ui)),
            );
            if !error.is_empty() {
                ui.label(egui::RichText::new(error).size(12.0).color(dim(ui)));
            }
            // The path: type or paste it and press Enter (or "Go"). On Windows this is also the way
            // back from a drive root, whose parent does not exist.
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut path)
                        .hint_text(t(lang, "path to a folder"))
                        .desired_width(440.0),
                );
                go = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if word_button(ui, Icon::Next, t(lang, "Go")).clicked() {
                    go = true;
                }
            });
            if drives.len() > 1 || (drives.len() == 1 && drives[0] != current) {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for d in &drives {
                        let label = d.display().to_string();
                        if ui
                            .add(WordButton::new(Icon::Inventory, label.clone()).compact())
                            .clicked()
                        {
                            nav = Some(d.clone());
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(parent) = current.parent()
                    && word_button(ui, Icon::ArrowUp, t(lang, "Up")).clicked()
                {
                    nav = Some(parent.to_path_buf());
                }
                if export {
                    // An export never connects a catalog: "Choose" takes the folder on screen and
                    // closes, nothing else happens.
                    if ui
                        .add(WordButton::primary(Icon::Check, t(lang, "Choose this folder")))
                        .clicked()
                    {
                        choose = true;
                    }
                } else {
                    if ui
                        .add(WordButton::primary(Icon::Add, t(lang, "Add and index")))
                        .clicked()
                    {
                        add = true;
                        add_and_index = true;
                    }
                    if word_button(ui, Icon::Add, t(lang, "Add without indexing")).clicked() {
                        add = true;
                    }
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    close = true;
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("picker-list")
                .max_height(320.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if entries.is_empty() {
                        ui.label(t(lang, "No subfolders."));
                    }
                    for p in &entries {
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("?");
                        if word_button(ui, Icon::Folder, format!("{name}/")).clicked() {
                            nav = Some(p.clone());
                        }
                    }
                });
        });
        if resp.backdrop_response.clicked() {
            close = true;
        }
        if close {
            self.picker_open = false;
            self.picker_role = FolderPick::AddRoot;
        }
        if go {
            let typed = PathBuf::from(path.trim());
            if typed.is_dir() {
                nav = Some(typed);
            } else {
                self.picker_error = format!(
                    "{}: {}",
                    t(lang, "not a folder"),
                    typed.display()
                );
            }
        }
        if let Some(p) = nav {
            self.picker_current = p;
            self.refresh_picker();
        }
        if choose {
            self.picker_choose();
        }
        if add {
            self.picker_add(add_and_index);
        }
    }

    /// The export role's ending (M36.2): the folder on screen becomes the album export's target and
    /// nothing else happens — this role never adds a catalog.
    pub(crate) fn picker_choose(&mut self) {
        self.export_out = self.picker_current.to_string_lossy().to_string();
        self.picker_open = false;
        self.picker_role = FolderPick::AddRoot;
    }

    /// The catalog role's ending (M24.4): the folder joins the list, and optionally starts indexing
    /// — only the folder just connected, not the others (M26.7).
    pub(crate) fn picker_add(&mut self, index: bool) {
        let lang = self.settings.lang;
        let path = self.picker_current.to_string_lossy().to_string();
        if !self.roots.iter().any(|r| r == &path) {
            self.roots.push(path.clone());
            self.settings.roots = self.roots.clone();
            self.refresh_root_counts();
            self.save_settings();
            self.status = format!("{}: {path}", t(lang, "folder added"));
        }
        self.picker_open = false;
        self.picker_role = FolderPick::AddRoot;
        if index {
            self.index_roots(vec![path]);
        }
    }
}

/// The "Forget the faces, tags and text" confirmation under one folder (M26.9): DB rows only.
fn root_forget_row(
    ui: &mut egui::Ui,
    lang: i18n::Lang,
    root: &str,
    press: &mut RootsPress,
) {
    ui.horizontal(|ui| {
        ui.add_space(22.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "Forget the faces, tags and text of this catalog?",
            ))
            .size(11.0)
            .color(theme(ui).danger),
        );
        if ui
            .add(WordButton::danger(
                Icon::Delete,
                t(lang, "Forget the faces, tags and text"),
            ))
            .on_hover_text(t(
                lang,
                "DB rows only: faces, CLIP tags, vectors and recognized text of these files. The photos, the previews, your own tags and every file on disk stay",
            ))
            .clicked()
        {
            press.forget_now = Some(root.to_string());
        }
        if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
            press.forget_cancel = true;
        }
    });
}
