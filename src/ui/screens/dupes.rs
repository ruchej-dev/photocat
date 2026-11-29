//! The "Duplicates & series" screen (M27.6, step 5): the threshold, the pass and the plan above
//! the groups they act on, and the groups themselves as cards of tiles.

use crate::db::{self, FileRow};
use crate::dupes::{self, Group};
use crate::i18n::{self, t, Lang};
use crate::ui::buttons::WordButton;
use crate::ui::frame::Cells;
use crate::ui::icon::Icon;
use crate::ui::screens::grid::draw_files;
use crate::ui::text::num;
use crate::ui::theme::dim;
use crate::ui::widgets::{block, card_block};
use std::path::Path;

/// What the owner pressed in the settings block of the duplicates screen (M26.18). The block is
/// drawn inside the content panel, where the rows and the groups are already borrowed, so it holds
/// the threshold and the counted facts and reports the press for the frame to apply.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum DupesPress {
    #[default]
    None,
    /// The threshold was released: the settings file takes the new value, not every frame of a drag.
    Save,
    FindGroups,
    ExportPlan,
    CopyPlan,
}

/// The settings of the duplicates screen (M26.18): the threshold, the pass and the plan. They were
/// the block of the left panel since M21.4; the page that owns the groups owns its settings, and
/// the left panel stays the map of the application — the rule of M26.14, applied to the second
/// screen that carried its own drawer.
pub(crate) struct DupesSettings<'a> {
    lang: Lang,
    /// The threshold the screen works at; the settings file takes it on release.
    threshold: &'a mut u32,
    /// What the groups hold, counted from the rows the page already borrowed.
    summary: dupes::Summary,
    /// Photos without a sharpness value: the "keep" advice of a similar group cannot name the
    /// better frame for them.
    missing_sharpness: usize,
}

impl DupesSettings<'_> {
    fn draw(&mut self, ui: &mut egui::Ui) -> DupesPress {
        let mut press = DupesPress::None;
        block(ui, |ui| {
            press = self.draw_threshold(ui);
            let actions = self.draw_actions(ui);
            if actions != DupesPress::None {
                press = actions;
            }
            self.draw_facts(ui);
        });
        press
    }

    /// The threshold as one sentence with its slider: the number sits in the words, so a drag
    /// moves the slider and never re-wraps the line.
    fn draw_threshold(&mut self, ui: &mut egui::Ui) -> DupesPress {
        let lang = self.lang;
        let mut press = DupesPress::None;
        ui.label(egui::RichText::new(i18n::fill(
            lang,
            "Similarity threshold: {} bits out of 64",
            &[self.threshold.to_string()],
        )));
        let r = ui.add(egui::Slider::new(&mut *self.threshold, 0..=16).show_value(false));
        if r.drag_stopped() || r.lost_focus() {
            press = DupesPress::Save;
        }
        r.on_hover_text(t(
            lang,
            "More bits — more similar photos in a group. Exact copies are found at any threshold.",
        ));
        press
    }

    /// The one action of the screen and the plan, on one wrapping row: the room under them
    /// belongs to the groups (the lesson of M26.16).
    fn draw_actions(&self, ui: &mut egui::Ui) -> DupesPress {
        let lang = self.lang;
        let mut press = DupesPress::None;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add(WordButton::primary(Icon::BurstMode, t(lang, "Find groups")))
                .clicked()
            {
                press = DupesPress::FindGroups;
            }
            let has_groups = self.summary.groups > 0;
            if ui
                .add_enabled(
                    has_groups,
                    WordButton::new(Icon::Download, t(lang, "Export the plan")),
                )
                .on_hover_text(t(
                    lang,
                    "write a CSV into the app cache: group, keep_path, drop_path, reason, \
                     wasted_bytes; a list to review, not a deletion",
                ))
                .clicked()
            {
                press = DupesPress::ExportPlan;
            }
            if ui
                .add_enabled(
                    has_groups,
                    WordButton::new(Icon::ContentCopy, t(lang, "Copy the list")),
                )
                .on_hover_text(t(lang, "the whole CSV plan to the clipboard"))
                .clicked()
            {
                press = DupesPress::CopyPlan;
            }
        });
        press
    }

    /// What the groups hold and the two hints under the actions.
    fn draw_facts(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let summary = i18n::fill(
            lang,
            "{} in the groups, {} marked spare, {} will be freed",
            &[
                self.summary.groups.to_string(),
                self.summary.marked_drop.to_string(),
                db::human_in(lang, self.summary.freed),
            ],
        );
        ui.label(egui::RichText::new(summary).size(11.0).color(dim(ui)));
        ui.label(
            egui::RichText::new(t(
                lang,
                "“keep” picks the best frame of the group: it stays, the rest are marked spare. \
                 No file is deleted; the decision lives in the DB and lands in the plan.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        ui.label(
            egui::RichText::new(t(
                lang,
                "“Export the plan” writes a CSV into the app cache — a report to review, not a deletion.",
            ))
            .size(11.0)
            .color(dim(ui)),
        );
        if self.missing_sharpness > 0 {
            ui.label(
                egui::RichText::new(i18n::fill(
                    lang,
                    "the sharpness is not computed for {} photos — index the folder",
                    &[self.missing_sharpness.to_string()],
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
    }
}

/// The body of the screen: the settings block, then the groups as cards of tiles.
pub(crate) fn dupes_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    items: &[FileRow],
    groups: &[Group],
    threshold: &mut u32,
    cells: &mut Cells,
    lang: Lang,
) -> DupesPress {
    let press = DupesSettings {
        lang,
        threshold,
        summary: dupes::summary(items, groups),
        missing_sharpness: items
            .iter()
            .filter(|r| r.kind == "image" && r.sharpness.is_none())
            .count(),
    }
    .draw(ui);
    if groups.is_empty() {
        ui.label(t(lang, "No groups yet: press “Find groups” above."));
    }
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (n, g) in groups.iter().enumerate() {
                // A group is a card of the palette, the same tone a tile lies on (M22.9).
                card_block(ui, |ui| {
                    let reason = g.reason.label(lang);
                    let advice_text = g.advice.label(lang);
                    let facts = i18n::fill(
                        lang,
                        "{} files · {} spare",
                        &[g.members.len().to_string(), db::human_in(lang, g.waste)],
                    );
                    ui.horizontal(|ui| {
                        ui.label(num(ui, format!("#{}", n + 1), 11.0).color(dim(ui)));
                        ui.label(egui::RichText::new(reason).size(13.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(num(ui, facts, 11.0).color(dim(ui)));
                        });
                    });
                    let keep = dupes::keep_of(items, g);
                    let name = Path::new(&items[keep].path)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or(&items[keep].path);
                    let decided = g
                        .members
                        .iter()
                        .any(|&i| items[i].decision.as_deref() == Some("keep"));
                    let advice = i18n::fill(
                        lang,
                        "{}: keep {} — {}",
                        &[
                            if decided { "decision" } else { "advice" }.to_string(),
                            name.to_string(),
                            advice_text.to_string(),
                        ],
                    );
                    ui.label(egui::RichText::new(advice).size(11.0).color(dim(ui)));
                    ui.add_space(4.0);
                    let row: Vec<&FileRow> = g.members.iter().map(|&i| &items[i]).collect();
                    draw_files(ui, ctx, cells, &row);
                });
            }
        });
    press
}
