//! The tag cloud, its threshold slider and the counts behind the filter (M25.1, M25.6).
use crate::embed;
use crate::i18n::{self, t};
use crate::ui::app::{score_percentile, App};
use crate::ui::icon::*;
use crate::ui::text::*;
use crate::ui::theme::*;
use super::chips::tag_chip;
use std::collections::HashMap;

impl App {
    /// The tag threshold, pinned in the left panel above the scroll (M25.6): the slider, its
    /// percentage and the two notes about it. It cuts the tag cloud that scrolls below, so the two
    /// must not leave each other.
    pub(crate) fn threshold_block(&mut self, ui: &mut egui::Ui, counts: &[usize]) {
        let lang = self.settings.lang;
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(t(lang, "Filter threshold"))
                .size(11.0)
                .color(dim(ui)),
        );
        self.tag_filter_slider(ui);
        if !self.tags.is_empty() && counts.iter().all(|n| *n == 0) {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "no tag passes the threshold — lower the slider",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
        }
        ui.add_space(4.0);
    }

    /// Whether the tag filter holds this tag (M25.1).
    pub(crate) fn tag_picked(&self, tag: &str) -> bool {
        self.tag_filters.iter().any(|t| t == tag)
    }

    /// A click on a tag: it joins the filter, a second click removes it. The set stays sorted, so
    /// the chips row and the panel draw the picked tags in one order (M25.1).
    pub(crate) fn toggle_tag(&mut self, tag: &str) {
        match self.tag_filters.iter().position(|t| t == tag) {
            Some(i) => {
                self.tag_filters.remove(i);
            }
            None => {
                self.tag_filters.push(tag.to_string());
                self.tag_filters.sort();
                self.tag_filters.dedup();
            }
        }
    }

    pub(crate) fn clear_tag_filters(&mut self) {
        self.tag_filters.clear();
    }

    /// The "Tags" heading of the cloud and the reset beside it (M25.1): the bare 20 px target
    /// stands where the filter is set and is drawn only while something is picked — the folder
    /// block's "+" pattern, so an empty filter spends no room on a reset.
    pub(crate) fn tags_heading(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let mut reset = false;
        ui.horizontal(|ui| {
            caps_label(ui, t(lang, "Tags"));
            if !self.tag_filters.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Close, 20.0, t(lang, "reset the tag filter")).clicked()
                    {
                        reset = true;
                    }
                });
            }
        });
        if reset {
            self.clear_tag_filters();
        }
    }

    /// The tags as chips (M22.3): the word with the count of photos after a middle dot, the
    /// picked one in the accent, a click adds the tag to the filter and a second click removes it
    /// (M25.1). The dictionary does not need a menu; the count next to a word honestly says
    /// "zero" before a click. The counts come from the caller, so one frame computes them once.
    pub(crate) fn tag_chips(&mut self, ui: &mut egui::Ui, counts: &[usize]) {
        let lang = self.settings.lang;
        let labels = self.tag_labels();
        let mut own_tags: Vec<String> = self.user_tags.values().flatten().cloned().collect();
        own_tags.sort();
        own_tags.dedup();
        let mut clicked: Vec<String> = Vec::new();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            for (label, n) in labels.iter().zip(counts) {
                let chosen = self.tag_filters.iter().any(|t| t == label);
                let text = format!("{} · {n}", i18n::word(lang, label));
                if tag_chip(ui, &text, chosen) {
                    clicked.push(label.clone());
                }
            }
            for label in &own_tags {
                let chosen = self.tag_filters.iter().any(|t| t == label);
                let n = self
                    .user_tags
                    .values()
                    .filter(|tags| tags.iter().any(|t| t == label))
                    .count();
                let text = format!("{}: {label} · {n}", t(lang, "mine"));
                if tag_chip(ui, &text, chosen) {
                    clicked.push(label.clone());
                }
            }
        });
        for tag in clicked {
            self.toggle_tag(&tag);
        }
    }

    /// The cut-off threshold in the filter is a percentile over the chosen tag (ADR 0032).
    /// 100% is the strongest photo of this tag, 0% all of them, 70% the top 30%.
    pub(crate) fn tag_filter_slider(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        if self.tags.is_empty() {
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "tags are not computed yet — press “Compute tags”",
                ))
                .size(11.0)
                .color(dim(ui)),
            );
            return;
        }
        let mut pct = self.settings.tag_show_pct;
        let r = ui
            .add(
                egui::Slider::new(&mut pct, 0..=100)
                    .custom_formatter(|v, _| format!("{v:.0}%")),
            )
            .on_hover_text(t(
                lang,
                "100% — the strongest photo of this tag, 0% — all; 70% — the top 30%. The cloud below counts the photos that pass this cut, tag by tag",
            ));
        if r.changed() {
            self.settings.tag_show_pct = pct;
        }
        if r.drag_stopped() || r.lost_focus() {
            self.save_settings();
        }
        if self.tags.len() < 100 {
            let few = i18n::fill(lang, "few tags ({} files) — the percentile is noisy, the raw threshold {} is used", &[self.tags.len().to_string(), format!("{:.2}", self.settings.tag_show)]);
            ui.label(egui::RichText::new(few).size(11.0).color(dim(ui)));
        }
    }

    /// The raw threshold for a tag at the current percentile. On a small folder the
    /// percentile is noisy, so the raw confident-tag threshold applies there.
    /// The dictionary may set a minimum percentile for a single tag (M15.4).
    pub(crate) fn tag_threshold(&self, tag: &str) -> f32 {
        if self.tags.len() < 100 {
            return self.settings.tag_show;
        }
        let pct = self
            .tag_defs
            .iter()
            .find(|d| d.label == tag)
            .map(|d| self.settings.tag_show_pct.max(d.min_percentile))
            .unwrap_or(self.settings.tag_show_pct);
        self.tag_dists
            .get(tag)
            .and_then(|d| embed::percentile_threshold(d, pct))
            .unwrap_or(self.settings.tag_show)
    }

    /// The percentile of a tag weight in the index: 100 is the strongest photo of this tag.
    /// Not shown on a small folder (it is noisy there), only the weight remains.
    pub(crate) fn tag_percentile(&self, tag: &str, score: f32) -> Option<u32> {
        if self.tags.len() < 100 {
            return None;
        }
        let d = self.tag_dists.get(tag)?;
        score_percentile(d, score)
    }

    /// The labels for the filter: the enabled tags of the dictionary in order, then the old
    /// labels that are no longer in the dictionary — so computed tags do not disappear.
    pub(crate) fn tag_labels(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .tag_defs
            .iter()
            .filter(|d| d.enabled)
            .map(|d| d.label.clone())
            .collect();
        for scores in self.tags.values() {
            for (tag, _) in scores {
                if !out.iter().any(|l| l == tag) {
                    out.push(tag.clone());
                }
            }
        }
        out
    }

    /// How many photos per tag of the dictionary at its percentile threshold: the number next
    /// to a tag honestly says "zero" instead of surprising after a click.
    pub(crate) fn tag_counts(&self) -> Vec<usize> {
        let labels = self.tag_labels();
        let mut counts = vec![0usize; labels.len()];
        // One threshold per label, computed once: `tag_threshold` is not free, and the counts are
        // read every frame by the pinned threshold and the cloud.
        let index: HashMap<&str, (usize, f32)> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| (label.as_str(), (i, self.tag_threshold(label))))
            .collect();
        for scores in self.tags.values() {
            for (tag, score) in scores {
                if let Some(&(i, threshold)) = index.get(tag.as_str())
                    && *score >= threshold
                {
                    counts[i] += 1;
                }
            }
        }
        counts
    }

}
