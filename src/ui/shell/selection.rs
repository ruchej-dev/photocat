//! The floating selection bar at the foot of the grid (M22.19, M22.20): the count, the volume and
//! the actions of the multi-select.
use crate::db;
use crate::i18n::{self, t, Lang};
use crate::ui::buttons::*;
use crate::ui::icon::*;
use crate::ui::text::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;
use super::chips::Chips;

/// What the selection bar asked for in one frame. The bar is drawn inside the grid's borrow of
/// `App`, so the presses are applied after the frame.
#[derive(Default)]
pub(crate) struct SelectionPress {
    pub(crate) add_album: bool,
    pub(crate) pick_all: bool,
    pub(crate) clear_pick: bool,
}

/// The floating pill of the mock-up: the count and the volume on the left, "Add to an album…",
/// "Select all" and "Clear selection" on the right. `None` while nothing is picked.
pub(crate) fn selection_bar(
    ui: &mut egui::Ui,
    lang: Lang,
    chips: &Chips,
    visible_len: usize,
    albums_empty: bool,
) -> Option<SelectionPress> {
    if !chips.pickable || chips.picked == 0 {
        return None;
    }
    let picked_text = i18n::fill(
        lang,
        "{} selected · {}",
        &[
            chips.picked.to_string(),
            db::human_in(lang, chips.picked_bytes).to_string(),
        ],
    );
    let all = WordButton::small(Icon::Check, i18n::select_all(lang, visible_len));
    let clear = WordButton::small(Icon::Close, t(lang, "Clear selection"));
    // M22.20: with albums around, the bar also carries the way into them — the one action of the
    // bar that changes data, and it changes rows only.
    let add = WordButton::small(
        Icon::Add,
        i18n::fill(
            lang,
            "Add to an album… ({})",
            &[chips.picked.to_string()],
        ),
    );
    let add_w = if albums_empty {
        0.0
    } else {
        add.size(ui).0 + 6.0
    };
    let w = 12.0 + 6.0 + 6.0 + mono_width(ui, &picked_text, 11.0) + 12.0 + 1.0 + 12.0
        + add_w
        + all.size(ui).0
        + 6.0
        + clear.size(ui).0
        + 12.0;
    let view_rect = ui.max_rect();
    let pos = egui::pos2(
        view_rect.center().x - w * 0.5,
        view_rect.bottom() - 12.0 - 32.0,
    );
    let bar = egui::Rect::from_min_size(pos, egui::vec2(w, 32.0));
    let mut press = SelectionPress::default();
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
        egui::Frame::new()
            .fill(theme(ui).card)
            .stroke(egui::Stroke::new(1.0, theme(ui).border_strong))
            .corner_radius(egui::CornerRadius::same(RADIUS_CARD as u8))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (dot, _) =
                        ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(dot.center(), 3.0, theme(ui).accent);
                    ui.label(num(ui, picked_text, 11.0).color(theme(ui).accent));
                    ui.add_space(6.0);
                    hairline_vertical(ui);
                    ui.add_space(6.0);
                    if !albums_empty
                        && ui
                            .add(add)
                            .on_hover_text(t(
                                lang,
                                "put the marked photos into an album; the files on disk stay untouched",
                            ))
                            .clicked()
                    {
                        press.add_album = true;
                    }
                    if ui
                        .add(all)
                        .on_hover_text(t(
                            lang,
                            "marks everything visible now; Ctrl+A does the same",
                        ))
                        .clicked()
                    {
                        press.pick_all = true;
                    }
                    if ui
                        .add(clear)
                        .on_hover_text(t(
                            lang,
                            "clears the selection in this grid; Esc does the same",
                        ))
                        .clicked()
                    {
                        press.clear_pick = true;
                    }
                });
            });
    });
    Some(press)
}
