//! The "Settings" dialog (M27.6, step 6): the modal, its section list and the panes that own a
//! rarely touched setting — the interface, the model, the index, the tags, the storage, the text
//! on photos and the external programs. Every section edits `settings` and saves it at once.

use photocat_data::db;
use photocat_ml::embed;
use photocat_core::i18n::{self, t};
use photocat_core::tools;
use crate::app::{dialog_height, dialog_width, App, SettingsTab};
use crate::buttons::word_button;
use crate::icon::Icon;
use crate::text::caps_label;
use crate::theme::dim;
use crate::widgets::{dialog_frame, hairline, settings_nav_item};

mod general;
mod model;
mod storage;
mod tags;
mod programs;

impl App {
    /// The "Settings" dialog: rarely needed, but always one click away from the top bar.
    pub(crate) fn settings_modal(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if !self.settings_open {
            return;
        }
        let mut close = false;
        let mut tab = self.settings_tab;
        // What every section holds right now — the mono value at the right edge of its row.
        let mut section_notes: std::collections::BTreeMap<SettingsTab, String> =
            std::collections::BTreeMap::new();
        section_notes.insert(
            SettingsTab::General,
            photocat_core::version::VERSION.to_string(),
        );
        section_notes.insert(
            SettingsTab::Interface,
            self.settings.lang.code().to_uppercase(),
        );
        let entry = embed::active_entry(&self.settings);
        section_notes.insert(
            SettingsTab::Model,
            format!("{} {}", entry.dim, t(lang, "dims")),
        );
        section_notes.insert(SettingsTab::Index, self.items.len().to_string());
        section_notes.insert(
            SettingsTab::Tags,
            self.tag_defs.iter().filter(|d| d.enabled).count().to_string(),
        );
        section_notes.insert(
            SettingsTab::Tools,
            format!(
                "{}/{}",
                self.tool_states.iter().filter(|s| !s.is_empty()).count(),
                tools::ALL.len()
            ),
        );
        let modal = egui::Modal::new(egui::Id::unique("photocat-settings"))
            .frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(dialog_width(ctx, 760.0), dialog_height(ctx, 620.0)),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(
                        dialog_width(ctx, 760.0),
                        dialog_height(ctx, 620.0),
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new(t(lang, "Settings")).size(14.0));
                    });
                    ui.add_space(8.0);
                    egui::Panel::bottom("settings-footer").show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(t(
                                    lang,
                                    "Changes are saved immediately; originals are never modified.",
                                ))
                                .size(11.0)
                                .color(dim(ui)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(12.0);
                                    if word_button(ui, Icon::Close, t(lang, "Close")).clicked()
                                    {
                                        close = true;
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);
                    });
                    egui::Panel::left("settings-nav")
                        .exact_size(200.0)
                        .resizable(false)
                        .show(ui, |ui| {
                            ui.add_space(8.0);
                            caps_label(ui, t(lang, "Settings sections"));
                            ui.add_space(4.0);
                            for section in SettingsTab::ALL {
                                if settings_nav_item(
                                    ui,
                                    tab == section,
                                    section.icon(),
                                    section.label(lang),
                                    section_notes.get(&section).map(String::as_str),
                                ) {
                                    tab = section;
                                }
                            }
                        });
                    // The scroll offset belongs to the section (M26.13): one shared id salt let a
                    // long pane scroll the next one, so a switch dropped the owner into the middle
                    // of a section he had not touched.
                    egui::ScrollArea::vertical()
                        .id_salt(("settings-scroll", tab as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.vertical(|ui| {
                                    ui.set_max_width(ui.available_width().min(520.0));
                                    self.settings_section(ui, tab);
                                });
                            });
                        });
                },
            );
        });
        if self.settings_tab != tab {
            self.settings_tab = tab;
            // The sizes and the facts of the database file are measured once per visit to
            // "Storage" (M26.8, M31.4): a second visit measures again rather than showing the
            // numbers of the first.
            self.db_space = None;
            self.storage_usage = None;
        }
        if close
            || resp.backdrop_response.clicked()
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.settings_open = false;
            self.db_space = None;
            self.storage_usage = None;
        }
    }

    pub(crate) fn settings_section(&mut self, ui: &mut egui::Ui, tab: SettingsTab) {
        let lang = self.settings.lang;
        ui.label(egui::RichText::new(tab.label(lang)).size(14.0));
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(8.0);
        match tab {
            SettingsTab::General => self.settings_general(ui),
            SettingsTab::Interface => self.settings_interface(ui),
            SettingsTab::Model => self.settings_model(ui),
            SettingsTab::Index => self.settings_index(ui),
            SettingsTab::Tags => self.settings_tags(ui),
            SettingsTab::Storage => self.settings_storage(ui),
            SettingsTab::Text => self.settings_text(ui),
            SettingsTab::Tools => self.settings_tools(ui),
        }
    }

    /// The "Interface" section: the only place where the language is chosen (M21, ADR 0040).
    /// The choice applies at once and is saved in `settings.lang`, without an "Apply" button:
    /// to change one's mind it is enough to pick another language in the same list.
    fn settings_interface(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Interface language"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let mut chosen = self.settings.lang;
        egui::ComboBox::from_id_salt("lang_pick")
            .width(240.0)
            .selected_text(chosen.label())
            .show_ui(ui, |ui| {
                for l in i18n::Lang::ALL {
                    ui.selectable_value(&mut chosen, l, l.label());
                }
            });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "The choice is saved immediately. English is the project's main language, Russian stays second; screens not translated yet fall back to Russian.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if chosen != self.settings.lang {
            self.settings.lang = chosen;
            self.save_settings();
        }
        // The theme (M22): the two palettes of the mock-up and following the OS theme. The choice is visible in the same frame.
        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Interface theme"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let mut mode = self.settings.theme;
        ui.horizontal(|ui| {
            for (value, label) in [
                (db::ThemeMode::Dark, t(lang, "Dark")),
                (db::ThemeMode::Light, t(lang, "Light")),
                (db::ThemeMode::System, t(lang, "Follow the system")),
            ] {
                ui.selectable_value(&mut mode, value, label);
            }
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "Dark is the main one: snapshots are looked at in the evening. Light is the same grid on white, for daytime work. The theme changes neither files nor the database.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if mode != self.settings.theme {
            self.settings.theme = mode;
            self.save_settings();
            self.theme_key = None;
        }
        // The preview on hover (M38.2): the owner's own request — the large frame under the
        // pointer covered its neighbours. Off by default, and every tile is still one click.
        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(8.0);
        let mut hover = self.settings.hover_preview;
        if ui
            .checkbox(&mut hover, t(lang, "Preview on hover"))
            .changed()
        {
            self.settings.hover_preview = hover;
            self.save_settings();
        }
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "A large preview and the path under the pointer over a tile. Off is the default: the preview hides the neighbouring photos, and the path is in the file card.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }

    fn settings_index(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Indexing threads"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(
            egui::DragValue::new(&mut self.settings.index_jobs)
                .range(1..=64)
                .suffix(format!(" {}", t(lang, "threads"))),
        );
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(t(lang, "Duplicate threshold"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        let r = ui.add(
            egui::Slider::new(&mut self.settings.max_dist, 0..=16)
                .text(t(lang, "bits out of 64")),
        );
        if r.drag_stopped() || r.lost_focus() {
            self.max_dist = self.settings.max_dist;
            self.save_settings();
        }
        ui.label(
            egui::RichText::new(t(
                lang,
                "More bits — more similar photos in a group. Exact copies are found at any threshold.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }
}
