//! The tag blocks of the file card (M27.6): the model tags with their weight, the owner's own
//! tags and the field that adds one. A click on the word of a chip filters the grid, the "×"
//! removes the tag from this photo only; nothing on disk changes (M22.17).

use photocat_data::db;
use photocat_ml::embed;
use photocat_core::i18n::{self, t};
use crate::app::App;
use crate::buttons::*;
use crate::icon::*;
use crate::text::*;
use crate::theme::*;
use crate::widgets::*;

impl App {
    /// The model tags of the file: the confidence from the margin of the first tag over the
    /// second, the chips with their weight and the hidden ones behind the "restore" button.
    pub(crate) fn card_ai_tags(&mut self, ui: &mut egui::Ui, id: i64) {
        let lang = self.settings.lang;
        // Confidence comes from the margin of the first tag over the second (threshold and margin
        // in the settings). The mock-up's section row: the caps heading on the left, "CLIP" and the
        // weight of the leading tag on the right; the tags themselves are chips.
        let confident = self.tags.get(&id).and_then(|tags| {
            embed::confident_tag_with(tags, self.settings.tag_show, self.settings.tag_margin)
                .map(|(tag, _)| tag.to_string())
        });
        let mut hide: Option<String> = None;
        if let Some(tags) = self.tags.get(&id).cloned() {
            let lead = tags.first().map(|(_, s)| *s).unwrap_or(0.0);
            let clip = if confident.is_some() {
                format!("CLIP {:.0}%", lead * 100.0)
            } else {
                "CLIP".to_string()
            };
            ui.add_space(8.0);
            caps_row(ui, t(lang, "AI tags"), &clip, confident.is_some());
            match &confident {
                Some(tag) => {
                    ui.label(
                        egui::RichText::new(format!("{} {tag}", t(lang, "tag:")))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                }
                None if !tags.is_empty() => {
                    ui.label(
                        egui::RichText::new(t(lang, "tag: not sure — the top weights are close"))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                }
                None => {}
            }
            ui.add_space(2.0);
            let remove_hint = t(
                lang,
                "remove the tag from this photo; the original does not change",
            );
            // A click on the word filters the grid by the tag; the accent marks the tags the grid
            // is filtered by, not "the confident one" (M22.17).
            let mut toggle: Option<String> = None;
            let body_hint = |chosen: bool| {
                if chosen {
                    t(lang, "remove this tag from the filter")
                } else {
                    t(lang, "add this tag to the filter")
                }
            };
            let top = if confident.is_some() { tags.len() } else { 3.min(tags.len()) };
            ui.horizontal_wrapped(|ui| {
                for (tag, score) in tags.iter().take(top) {
                    let pct = self.tag_percentile(tag, *score);
                    let label = format!(
                        "{} {:.0}%",
                        i18n::word(lang, tag),
                        score * 100.0
                    );
                    let chosen = self.tag_picked(tag);
                    let body = body_hint(chosen);
                    let (body, remove) = match pct {
                        Some(p) => (
                            format!("{body} · {score:.2} · {p}%"),
                            format!("{remove_hint} · {score:.2} · {p}%"),
                        ),
                        None => (
                            format!("{body} · {score:.2}"),
                            format!("{remove_hint} · {score:.2}"),
                        ),
                    };
                    match card_chip(ui, &label, None, chosen, &body, &remove) {
                        ChipClick::Body => toggle = Some(tag.clone()),
                        ChipClick::Remove => hide = Some(tag.clone()),
                        ChipClick::None => {}
                    }
                }
            });
            if confident.is_none() && tags.len() > top {
                egui::CollapsingHeader::new(format!("{} ({})", t(lang, "all tags"), tags.len()))
                    .id_salt(("card_tags", id))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (tag, score) in tags.iter().skip(top) {
                                let pct = self.tag_percentile(tag, *score);
                                let label = format!(
                                    "{} {:.0}%",
                                    i18n::word(lang, tag),
                                    score * 100.0
                                );
                                let chosen = self.tag_picked(tag);
                                let body = body_hint(chosen);
                                let (body, remove) = match pct {
                                    Some(p) => (
                                        format!("{body} · {score:.2} · {p}%"),
                                        format!("{remove_hint} · {score:.2} · {p}%"),
                                    ),
                                    None => (
                                        format!("{body} · {score:.2}"),
                                        format!("{remove_hint} · {score:.2}"),
                                    ),
                                };
                                match card_chip(ui, &label, None, chosen, &body, &remove) {
                                    ChipClick::Body => toggle = Some(tag.clone()),
                                    ChipClick::Remove => hide = Some(tag.clone()),
                                    ChipClick::None => {}
                                }
                            }
                        });
                    });
            }
            if let Some(tag) = toggle {
                self.toggle_tag(&tag);
            }
        } else {
            ui.add_space(8.0);
            caps_row(ui, t(lang, "AI tags"), "CLIP", false);
            ui.label(
                egui::RichText::new(t(lang, "tag: not computed"))
                    .size(11.0)
                    .color(dim(ui)),
            );
        }
        if let Some(tag) = hide {
            match db::hide_tag(&self.db_path, id, &tag) {
                Ok(()) => {
                    if let Some(tags) = self.tags.get_mut(&id) {
                        tags.retain(|(t, _)| t != &tag);
                    }
                    *self.hidden_tags.entry(id).or_insert(0) += 1;
                    self.status =
                        format!("{}: «{tag}»", t(lang, "tag removed from this photo"));
                }
                Err(e) => self.fail(format!("{}: {e}", t(lang, "tag not removed"))),
            }
        }
        let hidden = self.hidden_tags.get(&id).copied().unwrap_or(0);
        if hidden > 0
            && ui
                .add(WordButton::new(
                    Icon::Restore,
                    format!("{} ({hidden})", t(lang, "restore hidden tags")),
                ))
                .clicked()
        {
            match db::unhide_tags(&self.db_path, id) {
                Ok(_) => {
                    self.reload();
                    self.status = t(lang, "hidden tags restored").into();
                }
                Err(e) => self.fail(format!("{}: {e}", t(lang, "tags not restored"))),
            }
        }
    }

    /// The owner's own tags and the framed field that adds one (M22.16–M22.18).
    pub(crate) fn card_own_tags(&mut self, ui: &mut egui::Ui, id: i64) {
        let lang = self.settings.lang;
        let th = theme(ui);
        ui.add_space(8.0);
        let own = self.user_tags.get(&id).cloned().unwrap_or_default();
        caps_row(ui, t(lang, "My tags"), &own.len().to_string(), false);
        if own.is_empty() {
            ui.label(
                egui::RichText::new(t(lang, "none yet"))
                    .size(11.0)
                    .color(dim(ui)),
            );
        }
        let mut remove_own: Option<String> = None;
        let remove_hint = t(lang, "remove");
        let mut own_toggle: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for tag in &own {
                let chosen = self.tag_picked(tag);
                let body = if chosen {
                    t(lang, "remove this tag from the filter")
                } else {
                    t(lang, "add this tag to the filter")
                };
                match card_chip(ui, tag, None, chosen, body, remove_hint) {
                    ChipClick::Body => own_toggle = Some(tag.clone()),
                    ChipClick::Remove => remove_own = Some(tag.clone()),
                    ChipClick::None => {}
                }
            }
        });
        if let Some(tag) = own_toggle {
            self.toggle_tag(&tag);
        }
        if let Some(tag) = remove_own {
            match db::remove_user_tag(&self.db_path, id, &tag) {
                Ok(()) => {
                    if let Some(tags) = self.user_tags.get_mut(&id) {
                        tags.retain(|t| t != &tag);
                    }
                    self.status = format!("{}: «{tag}»", t(lang, "own tag removed"));
                }
                Err(e) => self.fail(format!("{}: {e}", t(lang, "tag not removed"))),
            }
        }
        // The mock-up's inline field: the "#", the tag and a compact "+" in one framed row
        // (M22.16). The row has to fit the 280 px panel: the field takes what the button leaves.
        // The button is an icon-only 22 px square since M22.18 — a word took 140 px of the row and
        // left the field short.
        let mut add_tag = false;
        egui::Frame::new()
            .fill(th.field)
            .stroke(egui::Stroke::new(1.0, th.border))
            .corner_radius(egui::CornerRadius::same(RADIUS_CTRL as u8))
            // 22 px of content, 2 px above and below and the 1 px line on each side: the
            // mock-up's `h-7` (28 px) exactly (M22.18).
            .inner_margin(egui::Margin::symmetric(8, 2))
            .show(ui, |ui| {
                // A frame hugs its content: the row has to take the whole card, or the field is
                // narrower than the block above it.
                let w = ui.available_width();
                ui.set_width(w);
                // The "#" glyph and the 8 px that egui puts before the field, the "+" and the gap
                // before it: the field takes what is left and never widens the panel (M22.12).
                const ADD_W: f32 = 22.0;
                const HASH_W: f32 = 16.0;
                const GAP: f32 = 8.0;
                // The theme gives a text edit the height of a button (26 px) and aligns its text
                // to the top: inside the framed row the text stuck to the upper edge and the
                // field looked short and crooked (M22.18). The row sets its own floor and centres
                // the text, so "#", the tag and the "+" share one line.
                ui.spacing_mut().interact_size.y = ADD_W;
                let width = (w - HASH_W - ADD_W - GAP).max(40.0);
                ui.horizontal(|ui| {
                    ui.label(num(ui, "#", 12.0).color(dim(ui)));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.user_tag_input)
                            .frame(egui::Frame::NONE)
                            .align(egui::Align2::LEFT_CENTER)
                            .hint_text(t(lang, "your own tag, e.g. furniture"))
                            .desired_width(width),
                    );
                    add_tag = icon_button(ui, Icon::Add, ADD_W, t(lang, "Add tag")).clicked();
                });
            });
        if add_tag {
            let tag = self.user_tag_input.trim().to_string();
            if !tag.is_empty() {
                self.add_own_tag(id, &tag);
            }
        }
    }

    /// One of the owner's own tags is saved for a file (M22.16): the chip appears at once and the
    /// status names it — or keeps the failure in the danger tone (M29.2).
    pub(crate) fn add_own_tag(&mut self, id: i64, tag: &str) {
        let lang = self.settings.lang;
        match db::add_user_tag(&self.db_path, id, tag) {
            Ok(()) => {
                let tags = self.user_tags.entry(id).or_default();
                tags.push(tag.to_string());
                tags.sort();
                self.user_tag_input.clear();
                self.status = format!("{}: «{tag}»", t(lang, "own tag added"));
            }
            Err(e) => self.fail(format!("{}: {e}", t(lang, "tag not added"))),
        }
    }
}
