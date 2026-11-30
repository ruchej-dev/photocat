//! The year cloud of the left panel (M25.2).
use photocat_core::i18n::{self, t};
use crate::app::{App, YearPick};
use std::collections::BTreeMap;
use super::chips::year_chip;

/// "2004–2019": the range of the years the "…" chip filters, or the only old year when there is
/// one (M25.2). `skip` is how many of the newest years the cloud already draws.
pub(crate) fn years_range(years: &[(String, usize)], skip: usize) -> String {
    let Some((newest_old, _)) = years.get(skip) else {
        return String::new();
    };
    let oldest = &years[years.len() - 1].0;
    if oldest == newest_old {
        oldest.clone()
    } else {
        format!("{oldest}–{newest_old}")
    }
}

impl App {
    /// The years of the archive as a wrapped cloud (M25.2): the five newest as 18 px chips and,
    /// when the index holds older years, a sixth "…" chip that filters exactly those older years.
    /// No number is drawn inside a chip — the count lives in the hint — and "All years" is the way
    /// back, drawn only while a pick is on, so the panel spends no room on an empty filter.
    pub(crate) fn years_block(&mut self, ui: &mut egui::Ui, years: &[(String, usize)]) {
        let lang = self.settings.lang;
        const CLOUD: usize = 5;
        let cloud = &years[..years.len().min(CLOUD)];
        let older = (years.len() > CLOUD).then(|| {
            let bound = years[CLOUD - 1].0.clone();
            let count: usize = years[CLOUD..].iter().map(|(_, n)| *n).sum();
            (bound, count)
        });
        let mut set: Option<Option<YearPick>> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            if self.year_filter.is_some()
                && year_chip(ui, t(lang, "All years"), false)
                    .on_hover_text(t(lang, "clear the year filter"))
                    .clicked()
            {
                set = Some(None);
            }
            for (year, count) in cloud {
                let pick = YearPick::Year(year.clone());
                let selected = self.year_filter.as_ref() == Some(&pick);
                let hint = format!("{year} · {}", i18n::count(lang, *count, "file"));
                if year_chip(ui, year, selected)
                    .on_hover_text(hint)
                    .clicked()
                {
                    // A second click on the picked year clears it: a toggle, as a chip behaves.
                    set = Some(if selected { None } else { Some(pick) });
                }
            }
            if let Some((bound, count)) = &older {
                let pick = YearPick::Older(bound.clone());
                let selected = self.year_filter.as_ref() == Some(&pick);
                let hint = i18n::fill(
                    lang,
                    "older than {} · {}",
                    &[bound.clone(), i18n::count(lang, *count, "file")],
                );
                let hint = format!("{hint} · {}", years_range(years, CLOUD));
                if year_chip(ui, "…", selected)
                    .on_hover_text(hint)
                    .clicked()
                {
                    set = Some(if selected { None } else { Some(pick) });
                }
            }
        });
        if let Some(pick) = set {
            self.set_year(pick);
        }
    }

    /// The years of the index with the number of files: the newest first, every year of the
    /// archive — the cloud takes the five newest and knows whether the rest exists (M25.2). A
    /// file without a date belongs to no year and is not counted.
    pub(crate) fn year_counts(&self) -> Vec<(String, usize)> {
        let mut map: BTreeMap<String, usize> = BTreeMap::new();
        for r in &self.items {
            let Some(year) = r.taken_at.as_deref().and_then(|d| d.get(0..4)) else {
                continue;
            };
            if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) {
                *map.entry(year.to_string()).or_default() += 1;
            }
        }
        let mut out: Vec<(String, usize)> = map.into_iter().collect();
        out.sort_by(|a, b| b.0.cmp(&a.0));
        out
    }

    /// A year or "the older years" clicked in the panel: the filter is its own (`year_filter`),
    /// so a typed path/date word survives the click (M25.2, M25.3). A semantic search and the
    /// text snippets are dropped — a year is a date, not words.
    pub(crate) fn set_year(&mut self, pick: Option<YearPick>) {
        self.year_filter = pick;
        self.semantic_hits = None;
        self.ocr_snippets.clear();
    }

}
