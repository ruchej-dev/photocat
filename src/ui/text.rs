//! The words of the interface: mono numbers, caps headings and width measuring.
//!
//! A screen never writes a font size of its own: the scale of the mock-up (10 — a service caps
//! caption, 11 — mono numbers, 12 — body, 13 — dense text, 14 — subheading, 18 — a view heading)
//! lives in `theme::apply_theme`, and these helpers name the two uses that repeat.

use crate::ui::theme::{accent, dim};

/// Monospaced digits: sizes, counters, dates, frame sizes (mock-up: mono-numeric).
pub(crate) fn num(ui: &egui::Ui, text: impl Into<String>, size: f32) -> egui::RichText {
    let family = ui
        .style()
        .text_styles
        .get(&egui::TextStyle::Monospace)
        .map(|f| f.family.clone())
        .unwrap_or(egui::FontFamily::Monospace);
    egui::RichText::new(text.into()).family(family).size(size)
}

/// A service caption of a section: 10 px, upper case, secondary colour.
pub(crate) fn caps_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(10.0)
            .color(dim(ui)),
    );
}

/// A caps heading of a card block with a mono value at the right edge — "ALBUMS 2",
/// "AI TAGS CLIP 84%" (the mock-up's section rows).
pub(crate) fn caps_row(ui: &mut egui::Ui, text: &str, right: &str, accent_word: bool) {
    ui.horizontal(|ui| {
        caps_label(ui, text);
        if !right.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let color = if accent_word { accent(ui) } else { dim(ui) };
                ui.label(num(ui, right, 10.0).color(color));
            });
        }
    });
}

/// The width of a mono word: the selection bar, the status line and the digits at the right of a
/// list row ("▶ 1:23", "1920×1080") are built of numbers.
pub(crate) fn mono_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            egui::FontId::monospace(size),
            egui::Color32::WHITE,
        )
        .size()
        .x
}

/// The width of a word in the UI family: the top bar centres the search between the mark and
/// the tools, and the widths depend on the language.
pub(crate) fn text_width(ui: &egui::Ui, text: &str, size: f32) -> f32 {
    ui.painter()
        .layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(size),
            egui::Color32::WHITE,
        )
        .size()
        .x
}
