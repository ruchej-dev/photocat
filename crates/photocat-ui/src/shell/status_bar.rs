//! The 28 px status line: the state word, the warning mark, the counters and the selected file.
use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::app::{file_name, App};
use crate::buttons::word_button;
use crate::frame::*;
use crate::icon::*;
use crate::text::*;
use crate::theme::*;
use crate::widgets::*;

/// The hint of the state word in the status bar (M25.8): it names every pass the dot can report,
/// says where their progress rows live and — since M31.2 — that the word opens the reports.
pub(crate) const PASS_HINT: &str = "The dot and the word name a running background pass: Indexing, CLIP, OCR, People, Trash, Export, Integrity or Compact; two or more of them show “N passes”. Their progress rows and the Stop button are in the top strip, under the search field. A click opens the reports of the last runs. Nothing is sent anywhere.";

impl App {
    /// A message about a failed action (M29.2): it keeps the `danger` tone until the owner does
    /// something else or dismisses it. The tone belongs to the text, so any later message — a
    /// pass's report, a press — simply replaces it and the bar is back to the ordinary tone.
    pub(crate) fn fail(&mut self, text: impl Into<String>) {
        self.status = text.into();
        self.status_error = Some(self.status.clone());
    }

    /// Whether the message on the bar reports a failed action.
    pub(crate) fn status_failed(&self) -> bool {
        !self.status.is_empty() && self.status_error.as_deref() == Some(self.status.as_str())
    }

    /// The owner drops the message by hand (the "×" of the bar). No other action clears a failure.
    pub(crate) fn dismiss_status(&mut self) {
        self.status.clear();
        self.status_error = None;
    }

    /// The 28 px bottom bar: the dot and the last fact on the left, the counters of the index and
    /// the selected file (name · resolution · size) on the right — the mock-up's status line
    /// (M22.19). The numbers are monospaced, so a counter does not jostle its neighbours while
    /// indexing.
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let th = theme(ui);
        let top = ui.max_rect();
        ui.painter()
            .hline(top.x_range(), top.top() + 0.5, egui::Stroke::new(1.0, th.border));
        // Two slots (M29.2): the running pass and the last message. The word names the pass — one
        // pass by name, two or more as "N passes" — and the message stands right after it, so a
        // failure is never hidden by a pass that runs at the same time. The hint lists the eight
        // passes and points at their progress rows in the top strip.
        let state = self.state_word(lang);
        let failed = self.status_failed();
        // A clone: the dismiss target below takes `&mut self` while the text is on screen.
        let message = self.status.clone();
        let pass_hint = t(lang, PASS_HINT);
        // The dot and the word are one click target (M31.2): “how long did the index take?” is the
        // same question whether a pass runs or the last one ended, so a press opens its reports.
        // The word stays when the last pass is over — “Ready” with a message after it — because
        // the moment the report is wanted is exactly the moment the bar carries that message.
        let mut reports = false;
        ui.horizontal(|ui| {
            ui.set_min_height(STATUS_H - 6.0);
            let word = state
                .clone()
                .unwrap_or_else(|| t(lang, "Ready").to_string());
            let room = 12.0 + text_width(ui, &word, 11.0) + 4.0;
            let (slot, resp) = ui.allocate_exact_size(
                egui::vec2(room, STATUS_H - 10.0),
                egui::Sense::click(),
            );
            #[cfg(test)]
            crate::app::note_target(pass_hint, slot.intersect(ui.clip_rect()), resp.enabled());
            let word_color = if state.is_some() { th.text } else { th.text_med };
            let p = ui.painter();
            p.circle_filled(
                egui::pos2(slot.left() + 3.0, slot.center().y),
                3.0,
                th.accent,
            );
            p.text(
                egui::pos2(slot.left() + 12.0, slot.center().y),
                egui::Align2::LEFT_CENTER,
                &word,
                egui::FontId::proportional(11.0),
                word_color,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let resp = resp.on_hover_text(pass_hint);
            if resp.clicked() {
                reports = true;
            }
            // M26.2: a program that does not start limits its own work, and the mark says so
            // before the owner hunts for the reason. No mark when everything is found.
            if !self.tools_missing.is_empty() {
                ui.add_space(2.0);
                let hint = t(lang, "some features are limited — click for the details");
                if icon_button_tone(ui, Icon::Warning, 16.0, Some(th.accent), hint).clicked() {
                    self.limited_open = true;
                }
            }
            // A newer release is one discreet chip (M34.4): no banner over the grid, no modal,
            // and nothing at all when there is no news. The press opens its card.
            if let Some(release) = self.available_update.clone() {
                ui.add_space(4.0);
                let text = i18n::fill(
                    lang,
                    "Update {}",
                    std::slice::from_ref(&release.version),
                );
                if word_button(ui, Icon::Download, text).clicked() {
                    self.update_open = true;
                }
            }
            // The message: a failure in `danger`, a fact in the quiet tone. A long text is cut to
            // one line — the bar is 28 px — and the whole of it stays in the hint.
            if !message.is_empty() {
                if state.is_some() {
                    ui.label(egui::RichText::new("·").size(11.0).color(th.text_dim));
                }
                let color = if failed { th.danger } else { th.text_med };
                // The bar is one line: the message takes what the counters on the right leave and
                // is cut there — 260 px stay for the count of files and the selected file, a
                // wrapped message would raise the 28 px strip (M29.2).
                let room = (ui.available_width() - 260.0).max(120.0);
                ui.add_sized(
                    [room, STATUS_H - 10.0],
                    egui::Label::new(egui::RichText::new(&message).size(11.0).color(color))
                        .truncate(),
                )
                .on_hover_text(&message);
                if failed
                    && icon_button(ui, Icon::Close, 16.0, t(lang, "Dismiss the message")).clicked()
                {
                    self.dismiss_status();
                }
            }
            ui.add_space(4.0);
            hairline_vertical(ui);
            ui.add_space(4.0);
            let total = i18n::count(lang, self.items.len(), "file");
            let bytes: i64 = self.items.iter().map(|r| r.size).sum();
            let facts = format!("{total} · {}", db::human_in(lang, bytes));
            ui.label(num(ui, facts, 10.0).color(th.text_dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(f) = self
                    .selected
                    .and_then(|id| self.items.iter().find(|r| r.id == id))
                {
                    // The selected file: the name, the frame, the size — the three facts the
                    // mock-up puts in its footer.
                    let resolution = if f.width > 0 && f.height > 0 {
                        format!(" · {}×{}", f.width, f.height)
                    } else {
                        String::new()
                    };
                    let text = format!(
                        "{}{} · {}",
                        file_name(&f.path),
                        resolution,
                        db::human_in(lang, f.size)
                    );
                    ui.label(num(ui, text, 10.0).color(th.text_med));
                } else if !self.picked.is_empty() {
                    let picked: i64 = self
                        .items
                        .iter()
                        .filter(|r| self.picked.contains(&r.id))
                        .map(|r| r.size)
                        .sum();
                    let text = i18n::fill(
                        lang,
                        "{} selected · {}",
                        &[
                            self.picked.len().to_string(),
                            db::human_in(lang, picked).to_string(),
                        ],
                    );
                    ui.label(num(ui, text, 10.0).color(th.text_dim));
                }
            });
        });
        if reports {
            self.open_reports();
        }
    }

}
