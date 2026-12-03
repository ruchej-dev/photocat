//! The help card (M41): one dialog with the reference a person needs before the window is
//! familiar — the seven views, the search, the tags and the model, the faces, the albums, the
//! integrity pass, the keys and the two network uses — and the way into the tour.
//!
//! The words live in `photocat_core::i18n::terms::help`, so the card reads in the language of the
//! window; the topic list and the card itself use the same widgets as "Settings".

use photocat_core::i18n::t;
use crate::app::{dialog_height, dialog_width, App, HelpTopic};
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::theme::dim;
use crate::widgets::{dialog_frame, hairline, settings_nav_item};

impl App {
    /// The "Help" target of the top bar opens the card on its first section.
    pub(crate) fn open_help(&mut self) {
        self.help_open = true;
        self.help_topic = HelpTopic::Start;
    }

    pub(crate) fn help_modal(&mut self, ctx: &egui::Context) {
        if !self.help_open {
            return;
        }
        let lang = self.settings.lang;
        let mut close = false;
        let mut topic = self.help_topic;
        let mut tour = false;
        // One point is kept from the dialog's own measurement: the left topic list and the
        // scrolling column make the card a hair wider than the sum of their minimums.
        let width = (dialog_width(ctx, 760.0) - 1.0).max(320.0);
        let height = dialog_height(ctx, 620.0);
        let modal = egui::Modal::new(egui::Id::unique("photocat-help")).frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_size(egui::vec2(width, height));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new(t(lang, "Help")).size(14.0));
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.add_space(16.0);
                        ui.label(
                            egui::RichText::new(t(
                                lang,
                                "Read a section, or let the tour point at the controls in the window itself.",
                            ))
                            .size(11.0)
                            .color(dim(ui)),
                        );
                    });
                    ui.add_space(6.0);
                    hairline(ui);
                    // The footer owns the two actions of the card: the tour and "Close". It is
                    // built before the body because a `Panel::bottom` must come first.
                    egui::Panel::bottom("help-footer").show(ui, |ui| {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            if ui
                                .add(WordButton::primary(Icon::Play, t(lang, "Take the tour")))
                                .clicked()
                            {
                                tour = true;
                            }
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
                    egui::Panel::left("help-nav")
                        .exact_size(210.0)
                        .resizable(false)
                        .show(ui, |ui| {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(t(lang, "Help topics"))
                                    .size(10.0)
                                    .color(dim(ui)),
                            );
                            ui.add_space(4.0);
                            for section in HelpTopic::ALL {
                                if settings_nav_item(
                                    ui,
                                    topic == section,
                                    section.icon(),
                                    section.label(lang),
                                    None,
                                ) {
                                    topic = section;
                                }
                            }
                        });
                    // The section scrolls on its own, so a long topic never moves the list.
                    egui::ScrollArea::vertical()
                        .id_salt(("help-scroll", topic as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.vertical(|ui| {
                                    ui.set_max_width(ui.available_width().min(500.0));
                                    ui.label(
                                        egui::RichText::new(topic.label(lang)).size(18.0).strong(),
                                    );
                                    ui.add_space(6.0);
                                    for line in topic.body() {
                                        ui.horizontal_top(|ui| {
                                            ui.label(
                                                egui::RichText::new("•").size(12.0).color(dim(ui)),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(t(lang, line)).size(12.0),
                                                )
                                                .wrap(),
                                            );
                                        });
                                        ui.add_space(6.0);
                                    }
                                });
                            });
                        });
                },
            );
        });
        self.help_topic = topic;
        if tour {
            self.start_tour();
        }
        if close
            || resp.backdrop_response.clicked()
            || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.help_open = false;
        }
    }
}

