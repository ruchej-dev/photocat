//! "External programs" and "Text on photos" (M27.6, step 6): the path of each program, its
//! version, the search for it and the install hint, plus the warning dialog of a limited feature
//! (M26.2). The app installs and downloads nothing: the commands are copied to the clipboard.

use photocat_core::i18n::{self, t};
use photocat_core::tools::{self, Tool};
use crate::app::{dialog_width, App};
use crate::buttons::{icon_mark_color, word_button, WordButton};
use crate::icon::Icon;
use crate::text::num;
use crate::theme::{dim, theme};
use crate::widgets::dialog_frame;
use std::sync::mpsc;

impl App {
    /// The confirmation of emptying the trash: the only action that removes a file from disk.
    /// M26.2: the dialog behind the warning mark of the status bar. One row per program that does
    /// not start — what is lost without it — and the commands that install it on the running
    /// system. The app installs and downloads nothing and opens no browser (AGENTS.md §1): the
    /// commands are copied to the clipboard, the download pages are only named.
    pub(crate) fn limited_modal(&mut self, ctx: &egui::Context) {
        if !self.limited_open {
            return;
        }
        // The programs came back while the dialog was open: the mark is gone, the dialog follows.
        if self.tools_missing.is_empty() {
            self.limited_open = false;
            return;
        }
        let lang = self.settings.lang;
        let missing = self.tools_missing.clone();
        let states = self.tool_states.clone();
        let commands = tools::installer().commands();
        let mut close = false;
        let mut copy = false;
        let modal = egui::Modal::new(egui::Id::unique("photocat-limited")).frame(dialog_frame(ctx));
        let resp = modal.show(ctx, |ui| {
            ui.set_min_width(dialog_width(ctx, 560.0));
            // The widest form, but never past the window (M26.6): the commands and the page
            // addresses wrap inside it.
            ui.set_max_width(dialog_width(ctx, 640.0));
            ui.horizontal(|ui| {
                icon_mark_color(ui, Icon::Warning, 18.0, theme(ui).accent);
                ui.label(
                    egui::RichText::new(t(lang, "Some features are limited"))
                        .size(14.0)
                        .strong(),
                );
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "photocat works without them: only their own work is off, everything else works as before.",
                ))
                .size(12.0)
                .color(dim(ui)),
            );
            ui.add_space(8.0);
            // One row per program: its name, the honest state line of "Settings" (the version or
            // the error, the file found, why it is needed) and what is lost without it.
            for tool in &missing {
                let i = tools::ALL.iter().position(|t| t == tool).unwrap_or_default();
                ui.label(
                    egui::RichText::new(tool.name())
                        .monospace()
                        .size(12.0)
                        .strong(),
                );
                let state = states.get(i).map(String::as_str).unwrap_or("");
                ui.add(egui::Label::new(num(ui, state, 10.0).color(dim(ui))).wrap());
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{}: {}",
                            t(lang, "without it"),
                            tool.without(lang)
                        ))
                        .size(11.0),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
            }
            ui.add_space(6.0);
            self.install_hint(ui);
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t(
                        lang,
                        "photocat installs and downloads nothing itself and opens no browser: copy the command and run it in a terminal.",
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(t(
                        lang,
                        "After installing, press “Find the programs” in “Settings → External programs” (“Text on photos” for tesseract) — or leave the field empty, and photocat finds the program in PATH.",
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if !commands.is_empty()
                    && ui
                        .add(WordButton::primary(
                            Icon::ContentCopy,
                            t(lang, "Copy the commands"),
                        ))
                        .clicked()
                {
                    copy = true;
                }
                if word_button(ui, Icon::Close, t(lang, "Close")).clicked() {
                    close = true;
                }
            });
        });
        if resp.backdrop_response.clicked() || close {
            self.limited_open = false;
        }
        if copy {
            ctx.copy_text(commands.join("\n"));
            self.status = t(lang, "the commands are copied to the clipboard").into();
        }
    }

    /// The install block (M26.2, reused by the report of M26.3): the heading with the system, the
    /// commands on the `field` tone, the language-pack note, and the pages when the system has no
    /// package manager. Nothing is installed and nothing is opened: the words are for the owner's
    /// terminal.
    fn install_hint(&self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let installer = tools::installer();
        let commands = installer.commands();
        ui.label(
            egui::RichText::new(i18n::fill(
                lang,
                "How to install on {}:",
                &[installer.system().to_string()],
            ))
            .size(12.0)
            .strong(),
        );
        if !commands.is_empty() {
            let th = theme(ui);
            egui::Frame::new()
                .fill(th.field)
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    for command in commands {
                        ui.add(egui::Label::new(num(ui, *command, 11.0).color(th.text)).wrap());
                    }
                });
            let note = installer.note(lang);
            if !note.is_empty() {
                ui.label(egui::RichText::new(note).size(11.0).color(dim(ui)));
            }
        }
        let pages = installer.pages();
        if !pages.is_empty() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "The pages the programs come from — named here only, nothing is opened:",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            for page in pages {
                ui.add(egui::Label::new(num(ui, *page, 11.0).color(dim(ui))).wrap());
            }
        }
    }

    pub(crate) fn settings_tools(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(
                lang,
                "Empty — the program is looked up in PATH. A path is checked by running it when saved; without the program only its part is disabled.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        // tesseract moved to "Text on photos" (M25.13); the two programs that read the files stay.
        for tool in [tools::Tool::Ffmpeg, tools::Tool::Ffprobe] {
            self.tool_row(ui, tool);
        }
        self.find_tools_row(ui);
        ui.add_space(6.0);
        if ui
            .add(WordButton::new(
                Icon::CheckCircle,
                t(lang, "Check and save the programs"),
            ))
            .clicked()
        {
            self.apply_tools();
        }
    }

    /// A row of an external program: the name, the path field, the version and what is lost
    /// without it. Shared by "External tools" (ffmpeg, ffprobe) and "Text on photos" (tesseract,
    /// M25.13).
    fn tool_row(&mut self, ui: &mut egui::Ui, tool: tools::Tool) {
        let lang = self.settings.lang;
        let i = tools::ALL
            .iter()
            .position(|t| *t == tool)
            .unwrap_or_default();
        ui.label(egui::RichText::new(tool.name()).size(12.0).color(dim(ui)));
        ui.add_space(2.0);
        let input = self.tools_input.get_mut(tool);
        ui.add(
            egui::TextEdit::singleline(input)
                .hint_text(t(lang, "empty — from PATH"))
                .desired_width(380.0),
        );
        ui.label(
            egui::RichText::new(self.tool_states.get(i).map(String::as_str).unwrap_or(""))
                .size(11.0)
                .color(dim(ui)),
        );
        ui.label(
            egui::RichText::new(format!(
                "{}: {}",
                t(lang, "without it"),
                tool.without(lang)
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
    }

    /// The "Text on photos" pane (M25.13): the tesseract program, the state of the recognized text and
    /// the pass itself — the left panel stopped carrying a feature used once a month.
    pub(crate) fn settings_text(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        ui.label(
            egui::RichText::new(t(
                lang,
                "The pass walks over the documents and screenshots without a camera and over the photos with a confident “document” or “screenshot” tag; a single photo is recognized with the button in the file card. The text goes to the database and is searched by the top bar's “By text”.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.add_space(8.0);
        self.tool_row(ui, tools::Tool::Tesseract);
        self.find_tools_row(ui);
        ui.add_space(6.0);
        if ui
            .add(WordButton::new(
                Icon::CheckCircle,
                t(lang, "Check and save the programs"),
            ))
            .clicked()
        {
            self.apply_tools();
        }
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(t(lang, "Text on the photo"))
                .size(12.0)
                .strong(),
        );
        ui.add_space(2.0);
        if self.tesseract.is_none() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "tesseract does not start — set its path above",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        let images = self.items.iter().filter(|r| r.kind == "image").count();
        let with_text = i18n::fill(
            lang,
            "with text: {} of {} photos",
            &[self.ocr_files.to_string(), images.to_string()],
        );
        ui.label(egui::RichText::new(with_text).size(11.0).color(dim(ui)));
        let candidates = i18n::fill(
            lang,
            "{} candidates, {} left",
            &[self.ocr_candidates.to_string(), self.ocr_remaining.to_string()],
        );
        ui.label(
            egui::RichText::new(candidates).size(11.0).color(dim(ui)),
        );
        if self.ocr_skipped > 0 {
            let skipped = i18n::fill(
                lang,
                "{} candidates skipped — their folders have text off",
                &[self.ocr_skipped.to_string()],
            );
            ui.label(egui::RichText::new(skipped).size(11.0).color(dim(ui)));
        }
        ui.add_space(4.0);
        if self.ocr_rx.is_some() {
            if word_button(ui, Icon::Stop, t(lang, "Stop")).clicked()
                && let Some(p) = &self.ocr_progress
            {
                p.cancel();
                self.status = t(lang, "OCR: stopping after the current files…").into();
            }
        } else {
            let label = if self.ocr_remaining < self.ocr_candidates {
                format!("{} ({})", t(lang, "Resume"), self.ocr_remaining)
            } else {
                format!(
                    "{} ({})",
                    t(lang, "Recognize documents"),
                    self.ocr_candidates
                )
            };
            let hover = t(
                lang,
                "a long pass: documents and screenshots without a camera and with a confident tag; a single photo — with the button in the file card",
            );
            if ui
                .add_enabled(
                    self.tesseract.is_some() && self.ocr_remaining > 0,
                    WordButton::new(
                        if self.ocr_remaining < self.ocr_candidates {
                            Icon::Play
                        } else {
                            Icon::TextFields
                        },
                        label,
                    ),
                )
                .on_hover_text(hover)
                .clicked()
            {
                self.start_ocr(None);
            }
        }
    }

    /// One pass over the programs: the version, the file found, the source. Run on reload and on save.
    /// The same pass fills `tools_missing` (M26.2), so the warning mark of the status bar costs no
    /// second launch of the programs: a register that does not start is missing.
    pub(crate) fn refresh_tool_states(&mut self) {
        let lang = self.settings.lang;
        let mut missing = Vec::new();
        self.tool_states = tools::ALL.iter().map(|&tool| {
            let where_ = match self.settings.tools.locate(tool) {
                Some(p) => format!(
                    "{} ({})",
                    p.display(),
                    self.settings.tools.source(tool, lang)
                ),
                None => format!(
                    "{} ({})",
                    self.settings.tools.program(tool),
                    self.settings.tools.source(tool, lang)
                ),
            };
            match self.settings.tools.version(tool) {
                Ok(v) => format!(
                    "{} · {where_} · {}",
                    short_version(&v),
                    tool.purpose(lang)
                ),
                Err(e) => {
                    missing.push(tool);
                    format!(
                        "{}: {e:#} · {where_} · {}",
                        t(lang, "does not work"),
                        tool.purpose(lang)
                    )
                }
            }
        }).collect();
        self.tools_missing = missing;
    }

    /// The path to a program is saved only after a successful version launch.
    /// The error stays in the status bar (at the bottom of the window), not in the console.
    fn apply_tools(&mut self) {
        let lang = self.settings.lang;
        let mut problems = Vec::new();
        let mut checked = Vec::new();
        for tool in tools::ALL {
            if !self.tools_input.configured(tool) {
                continue;
            }
            match self.tools_input.version(tool) {
                Ok(v) => checked.push(format!("{} {}", tool.name(), short_version(&v))),
                Err(e) => problems.push(format!("{e:#}")),
            }
        }
        if !problems.is_empty() {
            self.fail(format!(
                "{}: {}",
                t(lang, "programs not saved"),
                problems.join("; ")
            ));
            return;
        }
        self.settings.tools = self.tools_input.clone();
        self.save_settings();
        self.tesseract = self.settings.tools.probe(Tool::Tesseract);
        self.refresh_tool_states();
        self.status = if checked.is_empty() {
            t(lang, "programs: all taken from PATH").into()
        } else {
            format!(
                "{}: {}",
                t(lang, "programs saved and checked"),
                checked.join(", ")
            )
        };
    }

    /// "Find the programs" (M26.3): one press instead of typing paths. The search and the version
    /// launches run off the UI thread, because each candidate is a started process; nothing is
    /// installed or downloaded, and a missing program does not stop the others.
    fn start_find_tools(&mut self) {
        if self.tool_search_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        self.status = t(lang, "looking for the programs…").into();
        let input = self.tools_input.clone();
        let (tx, rx) = mpsc::channel();
        self.tool_search_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(tools::find_all(&input));
        });
    }

    /// The outcome of the search: the paths are saved and checked as "Check and save" saves them,
    /// so the found programs work in the same frame. The per-program report stays for the pane, and
    /// the warning mark of the status bar follows the same verdict.
    pub(crate) fn apply_tool_search(&mut self, found: tools::Search) {
        let lang = self.settings.lang;
        self.tools_input = found.tools.clone();
        self.settings.tools = found.tools.clone();
        self.save_settings();
        self.tesseract = found.rows.iter().find_map(|row| match row {
            tools::Found::Works {
                tool: Tool::Tesseract,
                version,
                ..
            } => Some(version.clone()),
            _ => None,
        });
        self.refresh_tool_states();
        let missing = found.missing();
        if missing.is_empty() {
            self.status = i18n::fill(
                lang,
                "the programs are found: {} of {}",
                &[found.works().to_string(), found.rows.len().to_string()],
            );
        } else {
            self.fail(i18n::fill(lang, "not found: {}", &[missing.join(", ")]));
        }
        self.tool_search = Some(found);
    }

    /// The "Find the programs" button with the report of the last press (M26.3). Shared by
    /// "External programs" and "Text on photos": one search covers all three programs.
    fn find_tools_row(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let running = self.tool_search_rx.is_some();
        let pressed = ui
            .add_enabled(
                !running,
                WordButton::new(Icon::Search, t(lang, "Find the programs")),
            )
            .on_hover_text(t(
                lang,
                "looks in PATH and in the usual places of the system; an empty field is filled, a path you set is checked and never overwritten",
            ))
            .clicked();
        if pressed {
            self.start_find_tools();
        }
        let Some(found) = self.tool_search.clone() else {
            return;
        };
        if running {
            return;
        }
        ui.add_space(4.0);
        for row in &found.rows {
            let (text, ok) = match row {
                tools::Found::Works { tool, version, path } => (
                    i18n::fill(
                        lang,
                        "found {} {} at {}",
                        &[
                            tool.name().to_string(),
                            version_number(version, *tool),
                            path.display().to_string(),
                        ],
                    ),
                    true,
                ),
                tools::Found::Broken { tool, path, error } => (
                    i18n::fill(
                        lang,
                        "found {} at {}, but it does not start: {}",
                        &[
                            tool.name().to_string(),
                            path.display().to_string(),
                            error.clone(),
                        ],
                    ),
                    false,
                ),
                tools::Found::Missing { tool } => (
                    i18n::fill(lang, "not found: {}", &[tool.name().to_string()]),
                    false,
                ),
            };
            let colour = if ok { dim(ui) } else { theme(ui).danger };
            ui.add(egui::Label::new(egui::RichText::new(text).size(11.0).color(colour)).wrap());
        }
        if found.works() == found.rows.len() {
            return;
        }
        // Nothing is installed by the app: the command of the running system is named, the same
        // lines the warning dialog of M26.2 shows, and the press repeats after the install.
        ui.add_space(4.0);
        self.install_hint(ui);
        ui.label(
            egui::RichText::new(t(
                lang,
                "press “Find the programs” again after installing",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
    }
}

/// A short version caption: the first line and the first three words ("ffmpeg version 9.0.2").
fn short_version(line: &str) -> String {
    line.split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The version alone, for the report of "Find the programs" (M26.3): the first line of the
/// program's report without its own name and the word "version" — `ffmpeg version 6.1.2
/// Copyright …` becomes `6.1.2` and `tesseract 5.3.4-1` becomes `5.3.4-1`.
fn version_number(line: &str, tool: tools::Tool) -> String {
    let short = short_version(line);
    let rest = short.strip_prefix(tool.name()).unwrap_or(&short).trim();
    rest.strip_prefix("version").unwrap_or(rest).trim().to_string()
}
