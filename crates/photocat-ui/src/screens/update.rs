//! The “What's new” card of a newer release (M34.4, M34.5): the version and its date, the notes of
//! the release as plain lines, the file for this system and one accent action.
//!
//! The app installs nothing: the press opens the release asset (or the release page) in the default
//! browser and the card names the last step of an install on this system. A browser that cannot be
//! started leaves the address on the card, where it can be copied by hand.

use photocat_core::i18n::{self, t};
use photocat_core::update;
use photocat_core::version;
use crate::app::{dialog_width, App};
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::theme::dim;
use crate::widgets::{dialog_frame, hairline};

impl App {
    pub(crate) fn update_modal(&mut self, ctx: &egui::Context) {
        if !self.update_open {
            return;
        }
        let lang = self.settings.lang;
        let Some(release) = self.settings.known_release() else {
            self.update_open = false;
            return;
        };
        let build = update::Build::this();
        let asset = release.preferred(build);
        let notes = release.notes(20);
        let width = dialog_width(ctx, 560.0);
        let mut close = false;
        let mut download = false;
        let mut page = false;
        let modal = egui::Modal::new(egui::Id::unique("photocat-update")).frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.horizontal(|ui| {
                crate::buttons::icon_mark_color(ui, Icon::Download, 18.0, crate::theme::theme(ui).accent);
                ui.label(
                    egui::RichText::new(i18n::fill(
                        lang,
                        "photocat {} is out",
                        std::slice::from_ref(&release.version),
                    ))
                    .size(14.0)
                    .strong(),
                );
            });
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(i18n::fill(
                    lang,
                    "this build is {} · the release is from {}",
                    &[version::VERSION.to_string(), release.date.clone()],
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            hairline(ui);
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t(lang, "What's new"))
                    .size(12.0)
                    .color(dim(ui)),
            );
            ui.add_space(2.0);
            if notes.is_empty() {
                ui.label(egui::RichText::new(t(lang, "the release has no notes")).size(11.0));
            }
            for line in &notes {
                ui.add(egui::Label::new(egui::RichText::new(line).size(12.0)).wrap());
            }
            ui.add_space(4.0);
            // The file for this system: its name and size as GitHub reports them, or one honest
            // sentence when the release has no file for this build.
            match asset {
                Some(a) => {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "{} · {}",
                                a.name,
                                photocat_data::db::human_in(lang, a.size as i64)
                            ))
                            .monospace()
                            .size(11.0),
                        )
                        .wrap(),
                    );
                }
                None => {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(t(
                                lang,
                                "this release has no file for this system — open the release page",
                            ))
                            .size(11.0),
                        )
                        .wrap(),
                    );
                }
            }
            // The other files of the release stand next to the preferred one (M34.2): the `.deb`
            // and the Arch package are what a person on Linux may prefer, and they are named, not
            // guessed. The preferred one is already above.
            let others: Vec<&str> = release
                .assets
                .iter()
                .filter(|a| asset.is_none_or(|p| p.name != a.name))
                .map(|a| a.name.as_str())
                .collect();
            if !others.is_empty() {
                ui.label(
                    egui::RichText::new(i18n::fill(
                        lang,
                        "also in the release: {}",
                        &[others.join(", ")],
                    ))
                    .size(10.0)
                    .color(dim(ui)),
                );
            }
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t(lang, build.install_step()))
                        .size(11.0)
                        .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let open_asset = asset.is_some();
                if ui
                    .add(WordButton::primary(
                        Icon::Download,
                        if open_asset {
                            t(lang, "Open the release file")
                        } else {
                            t(lang, "Open the release page")
                        },
                    ))
                    .clicked()
                {
                    download = true;
                }
                if word_button(ui, Icon::OpenInNew, t(lang, "Release page")).clicked() {
                    page = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if word_button(ui, Icon::Close, t(lang, "Later")).clicked() {
                        close = true;
                    }
                });
            });
        });
        if resp.backdrop_response.clicked() || close {
            self.update_open = false;
        }
        if download {
            match asset {
                Some(a) => {
                    let url = a.url.clone();
                    self.open_link(&url);
                }
                None => self.open_link(update::RELEASES_PAGE),
            }
            self.update_open = false;
        }
        if page {
            self.open_link(update::RELEASES_PAGE);
            self.update_open = false;
        }
    }
}
