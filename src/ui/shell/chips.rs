//! The chips row: the snapshot of the filters, the drawn chips and what a click removes.
use crate::i18n::{self, t};
use crate::ui::app::{App, KindFilter, View, YearPick};
use crate::ui::buttons::*;
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;
use super::catalog::catalog_name;

/// A tag chip: 20 px high, mono 11, the word and its count after a middle dot, the picked chip in
/// the accent. The width comes from the text and not from the state, so a click never moves the
/// row (M22.3).
pub(crate) fn tag_chip(ui: &mut egui::Ui, text: &str, selected: bool) -> bool {
    cloud_chip(ui, text, selected, 20.0).clicked()
}

/// A year chip of the cloud (M25.2): the geometry of a tag chip with an 18 px height and no
/// number inside — the count lives in the hint. The width follows the text and never the state.
pub(crate) fn year_chip(ui: &mut egui::Ui, text: &str, selected: bool) -> egui::Response {
    cloud_chip(ui, text, selected, YEARS_CHIP_H)
}

/// The chip of a cloud: mono 11, the width from the text, the picked one on the accent. The
/// height separates a tag chip (20 px) from a year chip (18 px); nothing else differs, so the
/// two clouds cannot drift apart.
pub(crate) fn cloud_chip(ui: &mut egui::Ui, text: &str, selected: bool, height: f32) -> egui::Response {
    let th = theme(ui);
    let font = egui::FontId::monospace(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), th.text_med);
    let size = egui::vec2(galley.size().x + 14.0, height);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    #[cfg(test)]
    crate::ui::app::note_target(text, rect.intersect(ui.clip_rect()));
    if ui.is_rect_visible(rect) {
        let (fill, border, color) = if selected {
            (th.accent_soft, th.accent, th.accent)
        } else if resp.hovered() {
            (th.card, th.border_strong, th.text)
        } else {
            (th.field, th.border, th.text_med)
        };
        let radius = egui::CornerRadius::same(RADIUS_CTRL as u8);
        ui.painter().rect_filled(rect, radius, fill);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        ui.painter()
            .galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A snapshot of the active filters for the row of chips.
pub(crate) struct Chips {
    pub(crate) query: String,
    /// The catalog scope as a chip ("catalog: Name"), M26.7.
    pub(crate) catalog: Option<String>,
    pub(crate) tags: Vec<String>,
    /// The year filter as a chip ("year: 2019" or "older than 2020"), M25.2.
    pub(crate) year: Option<String>,
    /// The two "missing" filters (M25.4).
    pub(crate) no_date: bool,
    pub(crate) no_preview: bool,
    pub(crate) kind: KindFilter,
    /// The language the chips are written in; the snapshot is taken once per frame.
    pub(crate) lang: i18n::Lang,
    pub(crate) hits: Option<usize>,
    /// The open album (M19): an "Album “Name”" chip with "×".
    pub(crate) album: Option<String>,
    /// The multi-select (M18): how many are picked, their volume and whether picking is allowed in this view.
    pub(crate) picked: usize,
    pub(crate) picked_bytes: i64,
    pub(crate) pickable: bool,
}

impl Chips {
    /// Whether anything narrows the grid: an empty row of chips costs height and says nothing
    /// (M22.19 — the row is drawn only while a filter is on).
    pub(crate) fn any(&self) -> bool {
        !self.query.is_empty()
            || self.catalog.is_some()
            || !self.tags.is_empty()
            || self.year.is_some()
            || self.no_date
            || self.no_preview
            || self.album.is_some()
            || self.kind != KindFilter::All
            || self.hits.is_some()
    }
}

/// Which filters a click on a chip asks to remove.
#[derive(Default, Clone, Copy)]
pub(crate) struct FilterClear {
    pub(crate) query: bool,
    /// The catalog scope (M26.7): "×" shows every catalog again.
    pub(crate) catalog: bool,
    /// The index of the tag whose chip was clicked: one "×" removes exactly that tag (M25.1).
    pub(crate) tag_at: Option<usize>,
    /// "Reset" or a year-like reset: the whole tag filter goes.
    pub(crate) tags: bool,
    /// The year chip of the chips row: clear the year filter.
    pub(crate) year: bool,
    /// The two "missing" filters (M25.4).
    pub(crate) no_date: bool,
    pub(crate) no_preview: bool,
    pub(crate) kind: bool,
    pub(crate) hits: bool,
    /// Close the open album: go back to the album tree.
    pub(crate) album: bool,
    /// "Select all (M)" — mark what is visible without touching what the filter hides.
    pub(crate) pick_all: bool,
    /// "Clear the selection" — an empty selection, as on Esc.
    pub(crate) clear_pick: bool,
}

/// A short caption for a chip: a long path does not blow up the filter row.
pub(crate) fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(max).collect::<String>())
    }
}

/// The row of the filters that are on: the "×" of a chip removes exactly that, "Reset" clears
/// them all. The row is drawn only while something is on (M22.19): an empty row costs height
/// and says nothing. The selection lives in its own floating bar at the bottom of the grid.
pub(crate) fn draw_filter_chips(ui: &mut egui::Ui, chips: &Chips) -> FilterClear {
    let lang = chips.lang;
    let mut clear = FilterClear::default();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        if !chips.query.is_empty() {
            let text = format!("{} {}", t(lang, "path/date:"), shorten(&chips.query, 24));
            if filter_chip(ui, &text, lang) {
                clear.query = true;
            }
        }
        if let Some(catalog) = &chips.catalog {
            let text = i18n::fill(lang, "catalog: {}", &[shorten(catalog, 22)]);
            if filter_chip(ui, &text, lang) {
                clear.catalog = true;
            }
        }
        if let Some(year) = &chips.year
            && filter_chip(ui, year, lang)
        {
            clear.year = true;
        }
        for (i, tag) in chips.tags.iter().enumerate() {
            let text = format!("{} {}", t(lang, "tag:"), shorten(tag, 24));
            if filter_chip(ui, &text, lang) {
                clear.tag_at = Some(i);
            }
        }
        if let Some(album) = &chips.album {
            let name = shorten(album, 22);
            let text = i18n::fill(lang, "Album “{}”", &[name]);
            if filter_chip(ui, &text, lang) {
                clear.album = true;
            }
        }
        if let Some(label) = chips.kind.chip(chips.lang)
            && filter_chip(ui, label, lang)
        {
            clear.kind = true;
        }
        if chips.no_date && filter_chip(ui, t(lang, "No date"), lang) {
            clear.no_date = true;
        }
        if chips.no_preview && filter_chip(ui, t(lang, "No preview"), lang) {
            clear.no_preview = true;
        }
        if let Some(n) = chips.hits
            && filter_chip(ui, &i18n::relevance(lang, n), lang)
        {
            clear.hits = true;
        }
        if ui
            .add(WordButton::small(Icon::Close, t(lang, "Reset")))
            .on_hover_text(t(lang, "removes every filter and the search"))
            .clicked()
        {
            clear = FilterClear {
                query: true,
                catalog: true,
                tags: true,
                year: true,
                no_date: true,
                no_preview: true,
                kind: true,
                hits: true,
                album: true,
                ..FilterClear::default()
            };
        }
    });
    clear
}

impl App {
    /// A snapshot of the filters for the row of chips: the chips are drawn without access to `self`,
    /// because at that moment the grid already holds `&mut self.textures`. The removal applies after the frame.
    pub(crate) fn chips_snapshot(&self) -> Chips {
        // The album chip is shown only in its own view: in "All files" the grid is not narrowed by the
        // album, although the selected node remains, to return to it with one click.
        let album = (self.view == View::Albums)
            .then(|| {
                self.album_selected.and_then(|id| {
                    self.albums
                        .iter()
                        .find(|n| n.id == id)
                        .map(|n| n.name.clone())
                })
            })
            .flatten();
        let lang = self.settings.lang;
        let year = self.year_filter.as_ref().map(|pick| match pick {
            YearPick::Year(y) => format!("{} {y}", t(lang, "year:")),
            YearPick::Older(bound) => {
                i18n::fill(lang, "older than {}", std::slice::from_ref(bound))
            }
        });
        Chips {
            query: self.query.trim().to_string(),
            catalog: self.catalog_scope.as_deref().map(catalog_name),
            tags: self.tag_filters.clone(),
            year,
            no_date: self.only_no_date,
            no_preview: self.only_no_preview,
            kind: self.kind_filter,
            lang: self.settings.lang,
            hits: self.semantic_hits.as_ref().map(|h| h.len()),
            album,
            picked: self.picked.len(),
            picked_bytes: self
                .items
                .iter()
                .filter(|r| self.picked.contains(&r.id))
                .map(|r| r.size)
                .sum(),
            // A selection exists only in the grid: the duplicates, faces and trash views have a choice of their own.
            pickable: self.view == View::Grid
                || (self.view == View::Albums && self.album_selected.is_some()),
        }
    }

}
