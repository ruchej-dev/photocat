//! "Settings → General" (M34.1, M34.3, M34.8): the version this build is, the “About” card that
//! names the rest, and the update check with its one-time question.

use photocat_core::i18n::{self, t};
use photocat_core::update;
use photocat_core::version;
use crate::app::App;
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::text::num;
use crate::theme::dim;
use crate::widgets::hairline;

impl App {
    pub(crate) fn settings_general(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(lang, "Version"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(num(ui, format!("{} · {}", version::line(), version::BUILD_DATE), 11.0));
            if word_button(ui, Icon::Info, t(lang, "About")).clicked() {
                self.open_about();
            }
        });
        ui.label(
            egui::RichText::new(i18n::fill(
                lang,
                "built from commit {} · {}",
                &[
                    version::COMMIT.to_string(),
                    version::REPOSITORY.to_string(),
                ],
            ))
            .size(11.0)
            .color(dim(ui)),
        );

        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Updates"))
                .size(12.0)
                .color(dim(ui)),
        );
        ui.add_space(2.0);
        if !self.settings.update_asked {
            // The one-time question (M34.3): no request is made until it is answered, and the
            // answer is remembered. “No” means `never` — no request at all, ever.
            ui.add(
                egui::Label::new(egui::RichText::new(t(
                    lang,
                    "Look for updates? The request goes to GitHub and carries nothing about your photos: no path, no name, no count. It reveals an IP, exactly as a manual download does.",
                )).size(11.0))
                .wrap(),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add(WordButton::primary(Icon::Check, t(lang, "Yes, look for updates")))
                    .clicked()
                {
                    self.settings.update_asked = true;
                    self.settings.update_consent = true;
                    self.save_settings_quiet();
                    self.start_update_check();
                    ui.ctx().request_repaint();
                }
                if word_button(ui, Icon::Close, t(lang, "No, never")).clicked() {
                    self.settings.update_asked = true;
                    self.settings.update_consent = false;
                    self.settings.update_check = update::Check::Never;
                    self.save_settings_quiet();
                }
            });
            return;
        }
        let mut mode = self.settings.update_check;
        let before = mode;
        egui::ComboBox::from_id_salt("update_check_pick")
            .width(200.0)
            .selected_text(check_label(lang, mode))
            .show_ui(ui, |ui| {
                for option in update::Check::ALL {
                    ui.selectable_value(&mut mode, option, check_label(lang, option));
                }
            });
        if mode != before {
            self.settings.update_check = mode;
            // “Never” is the same answer as “no” at the question above: no request at all.
            if mode == update::Check::Never {
                self.settings.update_consent = false;
            } else if self.settings.update_asked {
                self.settings.update_consent = true;
            }
            self.save_settings_quiet();
        }
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(t(
                lang,
                "One request a day (or a week) to api.github.com; the answer is cached with its ETag, so “no news” costs no rate limit. Nothing is sent about the archive.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(4.0);
        let last = self.settings.last_update_check();
        let last_line = match last {
            Some(at) => i18n::fill(
                lang,
                "last check: {}",
                &[at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()],
            ),
            None => t(lang, "never checked yet").to_string(),
        };
        ui.label(num(ui, last_line, 10.0).color(dim(ui)));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let button = WordButton::new(Icon::Refresh, t(lang, "Check now"));
            let button = if self.update_rx.is_some() {
                button.pending()
            } else {
                button
            };
            if ui.add(button).clicked() {
                self.start_update_check();
                ui.ctx().request_repaint();
            }
            if let Some(release) = self.available_update.clone()
                && ui
                    .add(WordButton::primary(
                        Icon::Download,
                        i18n::fill(lang, "What's new in {}", std::slice::from_ref(&release.version)),
                    ))
                    .clicked()
            {
                self.update_open = true;
            }
        });
    }
}

/// The word of a mode in the chooser: the settings file keeps the English key (`daily`), the
/// screen speaks the owner's language.
pub(crate) fn check_label(lang: i18n::Lang, mode: update::Check) -> &'static str {
    t(
        lang,
        match mode {
            update::Check::Never => "Never",
            update::Check::Daily => "Once a day",
            update::Check::Weekly => "Once a week",
            update::Check::Manual => "Only by hand",
        },
    )
}
