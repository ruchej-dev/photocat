//! The 28 px status line: the state word, the warning mark, the counters and the selected file.
use crate::db;
use crate::i18n::{self, t};
use crate::ui::app::{file_name, App};
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::text::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;

/// The hint of the state word in the status bar (M25.8): it names every pass the dot can report and
/// says where their progress rows live.
pub(crate) const PASS_HINT: &str = "The dot and the word name a running background pass: Indexing, CLIP, OCR, People, Trash, Export, Integrity or Compact; two or more of them show “N passes”. Their progress rows and the Stop button are in the top strip, under the search field. Nothing is sent anywhere.";

impl App {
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
        // The state word (M25.8): a running pass names itself, two or more say "N passes", and the
        // last status message stays while nothing runs. The hint lists the eight passes and points
        // at their progress rows in the top strip.
        let state = self.state_word(lang);
        let word = match &state {
            Some(word) => word.as_str(),
            None if self.status.is_empty() => t(lang, "Ready"),
            None => self.status.as_str(),
        };
        let pass_hint = t(lang, PASS_HINT);
        ui.horizontal(|ui| {
            ui.set_min_height(STATUS_H - 6.0);
            let (dot, dot_resp) =
                ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.0, th.accent);
            dot_resp.on_hover_text(pass_hint);
            ui.label(
                egui::RichText::new(word)
                    .size(11.0)
                    .color(if state.is_some() { th.text } else { th.text_med }),
            )
            .on_hover_text(pass_hint);
            // M26.2: a program that does not start limits its own work, and the mark says so
            // before the owner hunts for the reason. No mark when everything is found.
            if !self.tools_missing.is_empty() {
                ui.add_space(2.0);
                let hint = t(lang, "some features are limited — click for the details");
                if icon_button_tone(ui, Icon::Warning, 16.0, Some(th.accent), hint).clicked() {
                    self.limited_open = true;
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
    }

}
