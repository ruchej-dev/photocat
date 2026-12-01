//! The “About” card (M34.8): the mark, the version, the author and the licence, the files the
//! program keeps and the diagnostics one press puts on the clipboard.
//!
//! Nothing here reads the archive: the sizes are the database, the cache and the models folder, and
//! the diagnostics name no file of the owner's.

use photocat_core::i18n::{self, t};
use photocat_core::{tools, version};
use photocat_data::db;
use photocat_ml::{embed, faces};
use crate::app::{dialog_width, AboutFacts, App};
use crate::buttons::word_button;
use crate::icon::Icon;
use crate::theme::{dim, theme};
use crate::widgets::{dialog_frame, hairline};

/// The author and the copyright, from `NOTICE`. Not translated: a name and a copyright line read
/// the same in every language.
const AUTHOR: &str = "Alexander Grigoryevich Vinogradov";
const COPYRIGHT: &str = "Copyright 2026 Alexander Grigoryevich Vinogradov";

/// The licence text this binary carries, so the card needs no file and no network.
const LICENCE: &str = include_str!("../../../../LICENSE");

impl App {
    /// Measure the facts the card shows once, when it opens: the database file, the cache, the
    /// models folder, the schema version and the running binary. Read on open, dropped with the
    /// card — a second visit measures again.
    pub(crate) fn open_about(&mut self) {
        let db_bytes = std::fs::metadata(&self.db_path).map(|m| m.len()).unwrap_or(0);
        let schema = db::open(&self.db_path)
            .map(|c| db::schema_version(&c))
            .unwrap_or(0);
        self.about_facts = Some(AboutFacts {
            db_bytes,
            cache_bytes: folder_bytes(&db::cache_dir()),
            models_bytes: folder_bytes(&self.settings.models_dir),
            schema,
            binary: std::env::current_exe().unwrap_or_default(),
        });
        self.about_open = true;
    }

    pub(crate) fn about_modal(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let Some(facts) = self.about_facts.clone() else {
            self.about_open = false;
            return;
        };
        let lang = self.settings.lang;
        let mark = self.mark_texture(ctx);
        let mut close = false;
        let mut copy = false;
        let mut link: Option<&'static str> = None;
        let width = dialog_width(ctx, 620.0);
        let modal = egui::Modal::new(egui::Id::unique("photocat-about")).frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            let th = theme(ui);
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.horizontal(|ui| {
                if let Some(tex) = &mark {
                    ui.add(
                        egui::Image::new(tex)
                            .tint(th.accent)
                            .fit_to_exact_size(egui::vec2(32.0, 32.0)),
                    );
                }
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("photocat").size(18.0).strong());
                    ui.label(
                        egui::RichText::new(format!("{} · {}", version::line(), version::BUILD_DATE))
                            .size(12.0)
                            .color(dim(ui)),
                    );
                });
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(i18n::fill(
                    lang,
                    "commit {} · schema {} · {}",
                    &[
                        version::COMMIT.to_string(),
                        facts.schema.to_string(),
                        version::REPOSITORY.to_string(),
                    ],
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            hairline(ui);
            ui.add_space(6.0);
            ui.label(egui::RichText::new(AUTHOR).size(12.0));
            ui.label(egui::RichText::new(COPYRIGHT).size(11.0).color(dim(ui)));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(i18n::fill(
                    lang,
                    "Licence: {}",
                    &["Apache-2.0".to_string()],
                )).size(11.0));
                ui.label(
                    egui::RichText::new(t(lang, "the full text is in the card and in the package"))
                        .size(11.0)
                        .color(dim(ui)),
                );
            });
            ui.add_space(6.0);
            // The licence itself: a read-only block that scrolls inside the card, so the whole
            // text is available without a file, a browser or the repository.
            egui::Frame::new()
                .fill(th.field)
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("about-licence")
                        .max_height(90.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(LICENCE).monospace().size(10.0).color(dim(ui)),
                                )
                                .wrap(),
                            );
                        });
                });
            ui.add_space(8.0);
            hairline(ui);
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t(lang, "Where the files are"))
                    .size(12.0)
                    .color(dim(ui)),
            );
            ui.add_space(2.0);
            for (what, path, bytes) in [
                (t(lang, "Database"), &self.db_path, facts.db_bytes),
                (t(lang, "Cache"), &db::cache_dir(), facts.cache_bytes),
                (t(lang, "Models"), &self.settings.models_dir, facts.models_bytes),
            ] {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}: {} · {}",
                            what,
                            path.display(),
                            db::human_in(lang, bytes as i64)
                        ))
                        .monospace()
                        .size(10.0)
                        .color(dim(ui)),
                    )
                    .wrap(),
                );
            }
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "{}: {} · {}",
                        t(lang, "Program"),
                        facts.binary.display(),
                        version::COMMIT
                    ))
                    .monospace()
                    .size(10.0)
                    .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            hairline(ui);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(crate::buttons::WordButton::primary(
                        Icon::ContentCopy,
                        t(lang, "Copy the diagnostics"),
                    ))
                    .clicked()
                {
                    copy = true;
                }
                if word_button(ui, Icon::OpenInNew, t(lang, "Site")).clicked() {
                    link = Some(SITE);
                }
                if word_button(ui, Icon::OpenInNew, t(lang, "Repository")).clicked() {
                    link = Some(version::REPOSITORY);
                }
                if word_button(ui, Icon::OpenInNew, t(lang, "Changelog")).clicked() {
                    link = Some(CHANGELOG);
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                        close = true;
                    }
                });
            });
        });
        if resp.backdrop_response.clicked() || close {
            self.about_open = false;
            self.about_facts = None;
        }
        if copy {
            let text = self.diagnostics(&facts);
            ctx.copy_text(text);
            self.status = t(lang, "the diagnostics are copied to the clipboard").into();
        }
        if let Some(url) = link {
            self.open_link(url);
        }
    }

    /// The `doctor` report as plain text for the clipboard (M34.8): the version, the machine, the
    /// programs, the models and the files the app keeps. No path of the archive, no file name, no
    /// date of a photo — the test asserts it.
    pub(crate) fn diagnostics(&self, facts: &AboutFacts) -> String {
        let lang = self.settings.lang;
        let mut out = String::new();
        out.push_str(&format!(
            "{} · built {} · commit {}\n",
            version::line(),
            version::BUILD_DATE,
            version::COMMIT
        ));
        out.push_str(&format!(
            "platform: {} {}\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        out.push_str(&format!(
            "schema {} · language {} · theme {}\n",
            facts.schema,
            self.settings.lang.code(),
            self.settings.theme.as_str()
        ));
        let machine = photocat_core::sysinfo::MachineFacts::read();
        let budget = photocat_core::sysinfo::Budget::new(machine, Some(self.settings.index_jobs), None);
        out.push_str(&format!(
            "machine: {} cores · {} RAM · {} available · budget {} threads, {}\n",
            machine.cores,
            db::human_in(lang, machine.ram_total as i64),
            db::human_in(lang, machine.ram_available as i64),
            budget.threads(),
            db::human_in(lang, budget.mem_limit() as i64)
        ));
        out.push_str("programs:\n");
        for tool in tools::ALL {
            let i = tools::ALL.iter().position(|x| x == &tool).unwrap_or_default();
            let state = self.tool_states.get(i).map(String::as_str).unwrap_or("");
            out.push_str(&format!("  {:<10} {}\n", tool.name(), state));
        }
        out.push_str(&format!(
            "models: clip {} · faces {}\n",
            if embed::model_present(&self.settings) { "present" } else { "absent" },
            if faces::model_present(&self.settings) { "present" } else { "absent" }
        ));
        out.push_str(&format!(
            "database: {} · {}\ncache: {} · {}\nmodels: {} · {}\n",
            self.db_path.display(),
            db::human_in(lang, facts.db_bytes as i64),
            db::cache_dir().display(),
            db::human_in(lang, facts.cache_bytes as i64),
            self.settings.models_dir.display(),
            db::human_in(lang, facts.models_bytes as i64),
        ));
        out
    }
}

const SITE: &str = "https://ruchej-dev.github.io/photocat/";
const CHANGELOG: &str = "https://github.com/ruchej-dev/photocat/blob/main/CHANGELOG.md";

/// The size of every file under `dir`, recursively: the card's one measurement, and it is reading
/// only. A missing folder is 0, not an error.
fn folder_bytes(dir: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(path) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                stack.push(entry.path());
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}
