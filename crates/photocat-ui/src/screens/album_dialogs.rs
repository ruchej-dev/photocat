//! The album dialogs (M27.6, step 6): the name and parent of an album, the "add photos to an
//! album" chooser and the export plan. They change data only, never the files on disk.

use photocat_engine::organize;
use photocat_core::i18n::{self, t};
use crate::app::{App, dialog_width};
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::screens::album_tree::album_label;
use crate::screens::albums::AlbumDialog;
use crate::text::num;
use crate::theme::dim;
use crate::widgets::{dialog_frame, hairline};
use std::collections::HashSet;

impl App {
    /// The dialog itself: the tree of albums, a filter, and the field for a new album. A press on
    /// the primary button adds the photos to the chosen album (or to the new one).
    pub(crate) fn album_pick_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let Some(pick) = self.album_pick.as_ref() else {
            return;
        };
        let mut target = pick.target;
        let mut new_name = pick.new_name.clone();
        let mut filter = pick.filter.clone();
        let mut confirm = false;
        let mut cancel = false;
        let albums = self.albums.clone();
        let things = i18n::count(lang, pick.files.len(), "shot");
        let modal = egui::Modal::new(egui::Id::unique("photocat-album-pick"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 460.0));
            ui.label(egui::RichText::new(t(lang, "Add to an album")).size(14.0).strong());
            ui.label(num(ui, things.clone(), 11.0).color(dim(ui)));
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "The photos go to the end of the album. The files on disk stay untouched.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(6.0);
            if albums.is_empty() {
                ui.label(t(
                    lang,
                    "There are no albums yet: type a name and the album is made with these photos.",
                ));
            } else {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut filter)
                        .hint_text(t(lang, "Filter the albums"))
                        .desired_width(ui.available_width().min(300.0)),
                );
                field.on_hover_text(t(lang, "a part of the album name"));
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_salt("album-pick-list")
                    .max_height(220.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let needle = filter.trim().to_lowercase();
                        for node in &albums {
                            let path = album_label(&albums, node.id);
                            if !needle.is_empty() && !path.to_lowercase().contains(&needle) {
                                continue;
                            }
                            let picked = target == node.id;
                            let text = i18n::fill(
                                lang,
                                "{} · {}",
                                &[path, i18n::count(lang, node.files as usize, "file")],
                            );
                            let row = ui.selectable_label(picked, text);
                            if row.clicked() {
                                target = node.id;
                            }
                        }
                    });
            }
            ui.add_space(6.0);
            ui.label(t(lang, "or a new album:"));
            ui.add(
                egui::TextEdit::singleline(&mut new_name)
                    .hint_text(t(lang, "For printing, Summer 2024"))
                    .desired_width(ui.available_width().min(360.0)),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = i18n::fill(lang, "Add {}", std::slice::from_ref(&things));
                if ui
                    .add(WordButton::primary(Icon::Add, label))
                    .on_hover_text(t(
                        lang,
                        "add the photos to the chosen album or to a new one; a repeat does not duplicate rows",
                    ))
                    .clicked()
                {
                    confirm = true;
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
            self.album_pick = None;
            return;
        }
        if let Some(pick) = self.album_pick.as_mut() {
            pick.target = target;
            pick.new_name = new_name;
            pick.filter = filter;
        }
        if confirm {
            self.album_pick_commit();
        }
    }

    /// The album dialog (M19): the name, the parent choice or the delete confirmation.
    /// Not a single button here opens or changes files on disk.
    pub(crate) fn album_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let Some(dialog) = self.album_dialog else {
            return;
        };
        let mut name = self.album_name_input.clone();
        let mut parent = self.album_move_parent;
        let mut confirm = false;
        let mut cancel = false;
        let selected = self.album_selected;
        // Own descendants are unavailable in the parent list: a cycle is forbidden both in the DB and here.
        let banned: HashSet<i64> = selected
            .map(|id| self.album_subtree(id).iter().map(|n| n.id).collect())
            .unwrap_or_default();
        let parents: Vec<(i64, String)> = std::iter::once((0i64, t(lang, "Root").to_string()))
            .chain(
                self.albums
                    .iter()
                    .filter(|n| !banned.contains(&n.id))
                    .map(|n| (n.id, album_label(&self.albums, n.id))),
            )
            .collect();
        let delete_text = self.album_delete_text.clone();
        let delete_facts = self.album_delete_facts.clone();
        let modal = egui::Modal::new(egui::Id::unique("photocat-album"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 480.0));
            ui.label(egui::RichText::new(dialog.title(lang)).size(14.0));
            ui.add_space(6.0);
            match dialog {
                AlbumDialog::Delete => {
                    ui.label(&delete_text);
                    ui.label(num(ui, &delete_facts, 11.0).color(dim(ui)));
                    ui.label(
                        egui::RichText::new(t(
                            lang,
                            "The album rows are removed; the files stay on disk.",
                        ))
                        .size(12.0),
                    );
                }
                AlbumDialog::Move => {
                    ui.label(
                        t(lang, "A new parent. Own sub-albums are unavailable in the list — otherwise there would be a cycle."),
                    );
                    let current = parents
                        .iter()
                        .find(|(id, _)| *id == parent)
                        .map(|(_, label)| label.as_str())
                        .unwrap_or(t(lang, "Root"));
                    egui::ComboBox::from_id_salt("album-parent")
                        .selected_text(current)
                        .width(360.0)
                        .show_ui(ui, |ui| {
                            for (id, label) in &parents {
                                ui.selectable_value(&mut parent, *id, label);
                            }
                        });
                }
                _ => {
                    ui.label(t(lang, "The album name: up to 80 characters, unique among siblings regardless of case."));
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .hint_text(t(lang, "Dacha 2024, May, For printing"))
                            .desired_width(ui.available_width().min(360.0)),
                    );
                    field.request_focus();
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = match dialog {
                    AlbumDialog::New | AlbumDialog::Sub => t(lang, "Create"),
                    AlbumDialog::Rename => t(lang, "Save"),
                    AlbumDialog::Move => t(lang, "Move"),
                    AlbumDialog::Delete => t(lang, "Delete the album"),
                };
                let icon = match dialog {
                    AlbumDialog::New | AlbumDialog::Sub => Icon::CreateNewFolder,
                    AlbumDialog::Rename => Icon::Edit,
                    AlbumDialog::Move => Icon::MoveTo,
                    AlbumDialog::Delete => Icon::Delete,
                };
                let b = WordButton::primary(icon, label);
                if ui.add(b).clicked() {
                    confirm = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if resp.backdrop_response.clicked() {
            cancel = true;
        }
        self.album_name_input = name;
        self.album_move_parent = parent;
        if cancel {
            self.album_dialog = None;
        }
        if confirm {
            self.album_commit_dialog(dialog);
        }
    }
    /// The album export dialog (M20): the folder, the template, the plan tree and the report.
    /// Closing the window does not cancel a pass already started — "Stop" is in the top bar.
    pub(crate) fn export_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if !self.export_open {
            return;
        }
        let mut out = self.export_out.clone();
        let mut name = self.export_name.clone();
        let mut show_plan = false;
        let mut start = false;
        let mut pick = false;
        let mut close = false;
        let mut copy = false;
        let title = self
            .export_album
            .map(|id| album_label(&self.albums, id))
            .unwrap_or_else(|| t(lang, "no album picked").into());
        let plan = self.export_plan.clone();
        let report_text = self
            .export_report
            .as_ref()
            .map(|r| r.to_string())
            .unwrap_or_default();
        let errors: Vec<String> = self
            .export_report
            .as_ref()
            .map(|r| r.errors.clone())
            .unwrap_or_default();
        let running = self.export_rx.is_some();
        let progress_text = self.export_progress.as_ref().map(|p| {
            let (d, total) = (p.done(), p.total());
            if total > 0 {
                i18n::fill(lang, "export: {}/{}", &[d.to_string(), total.to_string()])
            } else {
                t(lang, "exporting…").to_string()
            }
        });
        let error = self.export_error.clone();
        let files = plan.as_ref().map(|p| p.files()).unwrap_or(0);
        let modal = egui::Modal::new(egui::Id::unique("photocat-export"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 640.0));
            ui.label(egui::RichText::new(t(lang, "Export the album to disk")).size(14.0));
            ui.label(i18n::fill(lang, "Album “{}”", std::slice::from_ref(&title)));
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "File copies: the structure and the order repeat the album. The originals and the archive folder do not change; nothing in the target is overwritten or deleted.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(6.0);
            egui::Grid::new("export-fields")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(t(lang, "Folder:"));
                    ui.horizontal(|ui| {
                        // The folder is chosen, not typed (M36.2): the picker of M24.4 knows the
                        // drives on Windows, and a Linux example in a hint was the owner's
                        // complaint — the field must say nothing rather than something wrong.
                        ui.add(
                            egui::TextEdit::singleline(&mut out)
                                .hint_text(t(lang, "not picked yet"))
                                .desired_width((ui.available_width() - 170.0).clamp(90.0, 400.0)),
                        );
                        if word_button(ui, Icon::Folder, t(lang, "Choose the folder…")).clicked() {
                            pick = true;
                        }
                    });
                    ui.end_row();
                    ui.label(t(lang, "File name:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut name)
                            .hint_text(organize::EXPORT_TEMPLATE)
                            .desired_width((ui.available_width() - 110.0).clamp(120.0, 440.0)),
                    );
                    ui.end_row();
                });
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "Placeholders: {n} {date} {time} {camera} {tag} {orig} {ext} {hash8}. {n} is the position in the album; sub-album folders carry no numbers.",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if word_button(ui, Icon::Preview, t(lang, "Show the plan")).clicked() {
                    show_plan = true;
                }
                if ui
                    .add_enabled(
                        !running,
                        WordButton::primary(
                            Icon::Download,
                            i18n::fill(lang, "Export {} files", &[files.to_string()]),
                        ),
                    )
                    .on_hover_text(t(lang, "copies, not links; a repeated pass duplicates nothing"))
                    .clicked()
                {
                    start = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                    close = true;
                }
            });
            if let Some(text) = &progress_text {
                ui.label(num(ui, text, 11.0).color(dim(ui)));
            }
            if !error.is_empty() {
                ui.label(
                    egui::RichText::new(&error)
                        .size(11.0)
                        .color(ui.visuals().error_fg_color),
                );
            }
            if let Some(plan) = &plan {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(plan.summary(self.settings.lang))
                        .size(11.0)
                        .color(dim(ui)),
                );
                egui::ScrollArea::both()
                    .id_salt("export-plan")
                    .max_height(240.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(plan.outline(160))
                                .monospace()
                                .size(11.0),
                        );
                    });
            }
            if !report_text.is_empty() {
                ui.add_space(6.0);
                hairline(ui);
                ui.add_space(6.0);
                // A report is read line by line and copied as is: the numeric family, 11 px (M22.10).
                egui::ScrollArea::both()
                    .id_salt("export-report")
                    .max_height(160.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.label(num(ui, &report_text, 11.0));
                    });
                for line in errors.iter().take(5) {
                    ui.label(num(ui, line, 11.0).color(dim(ui)));
                }
                if word_button(ui, Icon::ContentCopy, t(lang, "Copy the report")).clicked() {
                    copy = true;
                }
            }
        });
        if resp.backdrop_response.clicked() {
            close = true;
        }
        self.export_out = out;
        self.export_name = name;
        if pick {
            self.open_export_picker();
        }
        if show_plan {
            self.export_show_plan();
        }
        if start {
            self.export_start();
        }
        if copy {
            ctx.copy_text(report_text.clone());
            self.status = t(lang, "the export report is copied to the clipboard").into();
        }
        if close {
            self.export_open = false;
        }
    }
}
