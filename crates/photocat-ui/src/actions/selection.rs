//! The selection (M18), its scope, the keys and the view filters that reset it.

use photocat_data::db;
use photocat_core::i18n;
use photocat_core::i18n::t;
use crate::app::*;
use crate::frame::*;
use crate::screens::calendar::{monday_of, parse_date};
use chrono::Datelike;

impl App {
    pub(crate) fn save_settings(&mut self) {
        let lang = self.settings.lang;
        let res = db::open(&self.db_path).and_then(|c| db::save_settings(&c, &self.settings));
        match res {
            Ok(()) => self.status = t(lang, "settings saved").into(),
            Err(e) => self.status = format!("{}: {e}", t(lang, "settings not saved")),
        }
    }

    pub(crate) fn reset_filters(&mut self) {
        let lang = self.settings.lang;
        // The catalog scope is a filter too (M26.7): "Reset" brings every catalog back, and the
        // rows of the other roots return with it.
        if self.catalog_scope.is_some() {
            self.catalog_scope = None;
            self.reload();
        }
        self.query.clear();
        self.kind_filter = KindFilter::All;
        self.tag_filters.clear();
        self.year_filter = None;
        self.only_no_date = false;
        self.only_no_preview = false;
        self.semantic_hits = None;
        self.ocr_snippets.clear();
        self.status = t(lang, "the filters are reset").into();
    }

    /// Going from a face to the photo: not into the common grid but into the calendar day it lies in.
    /// Without a date — the common grid with this file selected.
    pub(crate) fn open_from_faces(&mut self, file_id: i64) {
        let lang = self.settings.lang;
        // The old search and filter must not hide the photo inside a calendar day.
        self.reset_filters();
        self.select_one(file_id);
        // The filters were removed on purpose: that is no reason to drop the selection just made.
        self.pick_scope = self.pick_scope_now();
        let date = self
            .items
            .iter()
            .find(|r| r.id == file_id)
            .and_then(|r| r.taken_at.as_deref())
            .and_then(parse_date);
        match date {
            Some(d) => {
                self.cal_year = d.year();
                self.cal_month = d.month();
                self.cal_day = Some(d.format("%Y-%m-%d").to_string());
                self.cal_week = monday_of(d);
                self.cal_scale = CalScale::Month;
                self.view = View::Calendar;
                self.status = i18n::fill(
                    lang,
                    "the photo is open in the calendar: {}",
                    &[d.format("%Y-%m-%d").to_string()],
                );
            }
            None => {
                self.view = View::Grid;
                self.status = t(
                    lang,
                    "the photo has no date — it is open in all files, selected",
                )
                .into();
            }
        }
    }

    /// The current set of files the selection lives in (M18).
    pub(crate) fn pick_scope_now(&self) -> PickScope {
        PickScope {
            view: self.view,
            query: self.query.trim().to_lowercase(),
            catalog: self.catalog_scope.clone(),
            kind: self.kind_filter,
            tags: self.tag_filters.clone(),
            year: self.year_filter.clone(),
            no_date: self.only_no_date,
            no_preview: self.only_no_preview,
            hits: self.semantic_hits.as_ref().map(|h| h.len()),
            sort: self.settings.grid_sort,
            layout: self.settings.grid_layout,
            album: self.album_selected,
            browse_all: self.album_browse_all,
        }
    }

    /// A change of the view, filter, query, search or order clears the selection: an action
    /// must not touch files that are no longer on the screen. The status bar says why (M18).
    pub(crate) fn sync_pick_scope(&mut self) {
        let lang = self.settings.lang;
        let now = self.pick_scope_now();
        if now == self.pick_scope {
            return;
        }
        let reason = if now.view != self.pick_scope.view {
            t(lang, "the view changed")
        } else if now.catalog != self.pick_scope.catalog {
            t(lang, "the catalog changed")
        } else if now.query != self.pick_scope.query {
            t(lang, "the folder and date filter changed")
        } else if now.kind != self.pick_scope.kind {
            t(lang, "the photo and video filter changed")
        } else if now.tags != self.pick_scope.tags {
            t(lang, "the tag filter changed")
        } else if now.year != self.pick_scope.year {
            t(lang, "the year filter changed")
        } else if now.no_date != self.pick_scope.no_date
            || now.no_preview != self.pick_scope.no_preview
        {
            t(lang, "the no-date and no-preview filters changed")
        } else if now.hits != self.pick_scope.hits {
            t(lang, "the search changed")
        } else if now.album != self.pick_scope.album {
            if now.album.is_none() {
                t(lang, "the album was closed")
            } else {
                t(lang, "another album was opened")
            }
        } else if now.browse_all != self.pick_scope.browse_all {
            t(lang, "the grid of the album changed")
        } else {
            t(lang, "the order changed")
        };
        self.pick_scope = now;
        self.clear_picked(&i18n::fill(
            lang,
            "the selection is cleared: {}",
            &[reason.to_string()],
        ));
    }

    /// Clear the selection. The fact goes to the status bar only if there was something to
    /// clear: otherwise the action stays silent and does not overwrite someone else's message.
    pub(crate) fn clear_picked(&mut self, message: &str) {
        if self.picked.is_empty() {
            return;
        }
        self.picked.clear();
        self.pick_anchor = None;
        self.status = message.to_string();
    }

    /// Select one file: it is also the last one selected for the inspector.
    pub(crate) fn select_one(&mut self, id: i64) {
        self.selected = Some(id);
        self.picked.clear();
        self.picked.insert(id);
        self.pick_anchor = Some(id);
    }

    /// A click on a tile: a plain one selects one, Ctrl adds or removes, Shift takes a range
    /// in the current grid order (`order` — the ids in the order of `App::ordered`).
    pub(crate) fn pick_clicked(&mut self, id: i64, click: PickClick, order: &[i64]) {
        let lang = self.settings.lang;
        match click {
            PickClick::Plain => self.select_one(id),
            PickClick::Toggle => {
                if !self.picked.remove(&id) {
                    self.picked.insert(id);
                }
                self.pick_anchor = Some(id);
                if self.picked.is_empty() {
                    self.selected = None;
                    self.status = t(lang, "the selection is cleared").into();
                } else {
                    // A removed tile is no longer "the last selected": take one of the remaining.
                    self.selected = if self.picked.contains(&id) {
                        Some(id)
                    } else {
                        self.picked.iter().next_back().copied()
                    };
                }
            }
            PickClick::Range => {
                let anchor = self.pick_anchor.unwrap_or(id);
                match (
                    order.iter().position(|&x| x == anchor),
                    order.iter().position(|&x| x == id),
                ) {
                    (Some(a), Some(b)) => {
                        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                        self.picked = order[lo..=hi].iter().copied().collect();
                        self.selected = Some(id);
                        // The anchor is not moved: the next Shift+click continues from it.
                    }
                    // The anchor is not in the current set (the filter changed) — a plain click.
                    _ => self.select_one(id),
                }
            }
        }
    }

    /// "Select all": only what is visible now (filter, search and order come from `ordered`).
    pub(crate) fn pick_all(&mut self) {
        let order: Vec<i64> = self
            .ordered(&self.filtered())
            .iter()
            .map(|&i| self.items[i].id)
            .collect();
        let Some(first) = order.first().copied() else {
            return;
        };
        let bytes: i64 = self
            .items
            .iter()
            .filter(|r| order.contains(&r.id))
            .map(|r| r.size)
            .sum();
        self.picked = order.iter().copied().collect();
        self.pick_anchor = Some(first);
        if !self.selected.is_some_and(|id| self.picked.contains(&id)) {
            self.selected = Some(first);
        }
        let lang = self.settings.lang;
        self.status = i18n::fill(
            lang,
            "{} selected · {}",
            &[
                self.picked.len().to_string(),
                db::human_in(self.settings.lang, bytes),
            ],
        );
    }

    /// Esc clears the selection, Ctrl+A takes what was found — only in the grid, when the
    /// keyboard is not taken by an input field and no dialog or full screen is open.
    pub(crate) fn pick_keys(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        let modal = self.viewer.is_some()
            || self.settings_open
            || self.roots_open
            || self.picker_open
            || self.storage_confirm.is_some()
            || self.trash_confirm;
        let grid_active =
            self.view == View::Grid || (self.view == View::Albums && self.album_selected.is_some());
        if modal || !grid_active || ctx.text_edit_focused() {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.clear_picked(t(lang, "the selection is cleared"));
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::A)) {
            self.pick_all();
        }
    }

    /// How the file grid is shown. On the Albums screen the "Cards / List" switch of the album
    /// control row drives the photos too, so one switch changes the album cards and its snapshots
    /// (M22.23); everywhere else the cell view of the ribbon decides.
    pub(crate) fn grid_cell_style(&self) -> db::CellStyle {
        if self.view == View::Albums {
            if self.settings.album_list {
                db::CellStyle::List
            } else {
                db::CellStyle::Tiles
            }
        } else {
            self.settings.cell_style
        }
    }
}
