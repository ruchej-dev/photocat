//! The content of the frame (M27.6, step 6e): the central panel with the ribbon, the view of the
//! moment and the selection bar, and the presses those draw. The chrome around it — the two panels
//! on the sides, the dialogs — lives in `ui/window.rs`; the views themselves live in `ui/screens/`.
//!
//! The frame takes `items`, `groups`, the albums and the faces out of `App` before the tiles borrow
//! the texture cache; `ContentState` holds them, the drawing writes what was pressed into it and
//! `apply_content` writes it back into `App` once every borrow is released (the pattern the screens
//! got with `DupesPress` and `AlbumsPress`). The presses live in `press.rs`.

mod press;

use photocat_data::db;
use photocat_engine::dupes::Group;
use photocat_core::i18n::{self, t};
use crate::app::{
    draw_sticky_month, month_groups, month_header, App, BusyAction, MonthHead, View,
};
use crate::buttons::word_button;
use crate::frame::{Cells, PickClick};
use crate::icon::Icon;
use crate::screens::albums::{albums_body, AlbumAction, AlbumDialog, AlbumsCtx};
use crate::screens::calendar::{calendar_body, week_range, CalScale};
use crate::screens::cards::FaceCells;
use crate::screens::dupes::{dupes_body, DupesPress};
use crate::screens::grid::draw_files;
use crate::screens::people::{faces_body, FaceSettingsPress, FacesCtx};
use crate::screens::trash::trash_body;
use crate::shell::chips::{Chips, FilterClear};
use crate::shell::ribbon::{ribbon, RibbonState};
use crate::shell::selection::selection_bar;
use crate::theme::*;
use std::collections::{BTreeSet, HashSet};

/// Everything a frame's content draws from and writes back. The rows and groups leave `App` before
/// the tiles borrow the texture cache, so the drawing never holds `App`; the presses it records are
/// applied by `apply_content` after the borrows are released.
struct ContentState {
    visible: Vec<usize>,
    ordered: Vec<usize>,
    pick_order: Vec<i64>,
    chips: Chips,
    tag_filter_now: Vec<String>,
    tag_filter_raw: f32,
    items: Vec<db::FileRow>,
    groups: Vec<Group>,
    trash_items: Vec<db::FileRow>,
    albums: Vec<db::AlbumNode>,
    album_selected: Option<i64>,
    album_expanded: BTreeSet<i64>,
    album_browse: bool,
    album_action: Option<AlbumAction>,
    album_dialog_request: Option<AlbumDialog>,
    album_export_request: Option<i64>,
    trash_clear: bool,
    trash_restore_all: bool,
    face_clusters: Vec<db::FaceCluster>,
    face_views: Vec<db::FaceView>,
    face_proposals: Vec<db::FaceProposal>,
    face_quarantine: bool,
    face_picked: HashSet<i64>,
    clear_picked: bool,
    face_group_input: String,
    face_cells: FaceCells,
    face_selected: Option<i64>,
    face_together: bool,
    face_picked_clusters: HashSet<i64>,
    face_label_input: String,
    face_total: i64,
    face_photos: i64,
    face_save_label: Option<String>,
    face_assign: Option<String>,
    face_split_picked: bool,
    face_confirm: Vec<i64>,
    face_reject: Vec<i64>,
    face_confirm_all: bool,
    face_together_toggle: bool,
    face_press: FaceSettingsPress,
    dupes_press: DupesPress,
    face_plan_request: bool,
    reset: bool,
    empty_click: bool,
    album_pick_request: bool,
    view_save: bool,
    clear_chips: FilterClear,
    cal_year: i32,
    cal_month: u32,
    cal_day: Option<String>,
    cal_scale: CalScale,
    cal_week: chrono::NaiveDate,
    ribbon_state: RibbonState,
    cell_open: Option<i64>,
    cell_click: Option<(i64, PickClick)>,
    keep_click: Option<i64>,
    restore_click: Option<i64>,
    /// A word or a failure from a tile's context menu (M38.2).
    cell_notice: Option<(bool, String)>,
    face_split: Option<i64>,
    face_open: Option<i64>,
    face_viewer: Option<i64>,
}

impl App {
    /// The content of the frame: the ribbon, the view of the moment and the selection bar. The
    /// tile order is computed here and nowhere else (M17); the full screen and the selection (M18)
    /// take the very same list.
    pub(crate) fn content(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let visible = self.filtered();
        let ordered = self.ordered(&visible);
        let pick_order: Vec<i64> = ordered.iter().map(|&i| self.items[i].id).collect();
        let mut state = self.content_state(visible, ordered, pick_order);
        // The tiles borrow the texture cache; the cache leaves `App` for the frame, so the drawing
        // can still take `&mut self` for the settings and the passes it starts.
        let mut textures = std::mem::take(&mut self.textures);
        let mut missing = std::mem::take(&mut self.missing);
        let thumbs_dir = self.thumbs_dir.clone();
        let picked = self.picked.clone();
        let lang = self.settings.lang;
        let mut cells = Cells {
            textures: &mut textures,
            missing: &mut missing,
            thumbs_dir: &thumbs_dir,
            selected: self.selected,
            picked: &picked,
            clicked: None,
            open_clicked: None,
            show_keep: self.view == View::Dupes,
            keep_clicked: None,
            trash_mode: self.view == View::Trash,
            restore_clicked: None,
            tile: self.tile_size,
            lang,
            budget: 8,
            cell_style: self.grid_cell_style(),
            time_only: false,
            hover_preview: self.settings.hover_preview,
            notice: None,
            // The background a tile lies on: the corner cuts of the preview paint exactly it.
            // A duplicate group is a card, so its tiles lie on the card tone (M22.9).
            bg: if self.view == View::Dupes {
                theme(ui).card
            } else {
                theme(ui).canvas
            },
        };
        self.draw_content(ui, &ctx, &mut state, &mut cells);
        state.cell_open = cells.open_clicked;
        state.cell_click = cells.clicked;
        state.keep_click = cells.keep_clicked;
        state.restore_click = cells.restore_clicked;
        state.cell_notice = cells.notice.take();
        state.face_split = state.face_cells.split_clicked;
        state.face_open = state.face_cells.open_clicked;
        state.face_viewer = state.face_cells.viewer_clicked;
        // Release the borrows of the tile cache before the presses touch `App`.
        #[allow(clippy::drop_non_drop)]
        drop(cells);
        self.textures = textures;
        self.missing = missing;
        self.face_textures = std::mem::take(&mut state.face_cells.textures);
        self.face_missing = std::mem::take(&mut state.face_cells.missing);
        self.apply_content(&ctx, &mut state);
    }

    /// The snapshot of what the content draws from: the rows and the groups leave `App` here.
    fn content_state(
        &mut self,
        visible: Vec<usize>,
        ordered: Vec<usize>,
        pick_order: Vec<i64>,
    ) -> ContentState {
        let tag_filter_now = self.tag_filters.clone();
        let tag_filter_raw = tag_filter_now
            .iter()
            .map(|t| self.tag_threshold(t))
            .fold(0.0_f32, f32::max);
        let chips = self.chips_snapshot();
        let face_picked = self.face_picked.clone();
        ContentState {
            visible,
            ordered,
            pick_order,
            chips,
            tag_filter_now,
            tag_filter_raw,
            items: std::mem::take(&mut self.items),
            groups: std::mem::take(&mut self.groups),
            trash_items: std::mem::take(&mut self.trash_items),
            albums: std::mem::take(&mut self.albums),
            album_selected: self.album_selected,
            album_expanded: std::mem::take(&mut self.album_expanded),
            album_browse: self.album_browse_all,
            album_action: None,
            album_dialog_request: None,
            album_export_request: None,
            trash_clear: false,
            trash_restore_all: false,
            face_clusters: std::mem::take(&mut self.face_clusters),
            face_views: std::mem::take(&mut self.face_views),
            // The quarantine (M26.17): the face → person proposals, drawn as their own list.
            face_proposals: std::mem::take(&mut self.face_proposals),
            face_quarantine: self.face_quarantine,
            face_picked,
            clear_picked: false,
            face_group_input: self.face_group_input.clone(),
            face_cells: FaceCells {
                textures: std::mem::take(&mut self.face_textures),
                missing: std::mem::take(&mut self.face_missing),
                dir: db::cache_dir().join("faces"),
                selected_file: self.selected,
                split_clicked: None,
                confirmed: None,
                rejected: None,
                open_clicked: None,
                viewer_clicked: None,
                picked: self.face_picked.clone(),
                tile: self.tile_size,
            },
            face_selected: self.face_selected_cluster,
            face_together: self.face_together,
            face_picked_clusters: self.face_picked_clusters.clone(),
            face_label_input: self.face_label_input.clone(),
            face_total: self.face_faces,
            face_photos: self.face_photos,
            face_save_label: None,
            face_assign: None,
            face_split_picked: false,
            face_confirm: Vec::new(),
            face_reject: Vec::new(),
            face_confirm_all: false,
            face_together_toggle: false,
            face_press: FaceSettingsPress::None,
            dupes_press: DupesPress::None,
            face_plan_request: false,
            reset: false,
            empty_click: false,
            album_pick_request: false,
            view_save: false,
            clear_chips: FilterClear::default(),
            cal_year: self.cal_year,
            cal_month: self.cal_month,
            cal_day: self.cal_day.clone(),
            cal_scale: self.cal_scale,
            cal_week: self.cal_week,
            ribbon_state: RibbonState {
                cell_style: self.settings.cell_style,
                sort: self.settings.grid_sort,
                layout: self.settings.grid_layout,
                changed: false,
            },
            cell_open: None,
            cell_click: None,
            keep_click: None,
            restore_click: None,
            cell_notice: None,
            face_split: None,
            face_open: None,
            face_viewer: None,
        }
    }

    /// The title and the facts of the view (M22.6): the heading names the view, not the open album.
    fn content_title(&self, state: &ContentState) -> (String, String) {
        let lang = self.settings.lang;
        let files_n = |n: usize| i18n::count(lang, n, "file");
        match self.view {
            View::Grid => (
                t(lang, "All files").to_string(),
                if state.visible.len() == state.items.len() {
                    files_n(state.items.len())
                } else {
                    i18n::fill(
                        lang,
                        "{} of {} files",
                        &[
                            state.visible.len().to_string(),
                            state.items.len().to_string(),
                        ],
                    )
                },
            ),
            // M22.6: the heading names the view, not the open album — the album's own card header
            // (the name at 14 px and its facts) is drawn above its sub-albums, so the name is not
            // printed twice on one screen.
            View::Albums => (
                t(lang, "Albums").to_string(),
                i18n::count(lang, state.albums.len(), "album"),
            ),
            View::Dupes => {
                let waste: i64 = state.groups.iter().map(|g| g.waste).sum();
                (
                    t(lang, "Duplicates & series").to_string(),
                    i18n::fill(
                        lang,
                        "{}, {} spare",
                        &[
                            i18n::count(lang, state.groups.len(), "group"),
                            db::human_in(lang, waste).to_string(),
                        ],
                    ),
                )
            }
            // The facts of the calendar name the layer: a year, a month or a day — the title of the
            // screen stays "Calendar", so the tabs above the grid do not have to be read twice.
            View::Calendar => (
                t(lang, "Calendar").to_string(),
                match state.cal_scale {
                    CalScale::Year => t(lang, "the years of the archive").to_string(),
                    CalScale::Month => format!("{}", state.cal_year),
                    CalScale::Week => format!(
                        "{} {}",
                        i18n::month_name(lang, state.cal_month as usize),
                        state.cal_year
                    ),
                    CalScale::Day => week_range(lang, state.cal_week),
                },
            ),
            View::Faces => (
                t(lang, "People").to_string(),
                i18n::fill(
                    lang,
                    "{} faces in {} photos",
                    &[state.face_total.to_string(), state.face_photos.to_string()],
                ),
            ),
            View::Trash => (
                t(lang, "Trash").to_string(),
                // The rows were taken from `App` above, before the title is built: the header
                // must count the local list, otherwise it always says "0 files, 0 B".
                i18n::fill(
                    lang,
                    "{} files, {}",
                    &[
                        state.trash_items.len().to_string(),
                        db::human_in(lang, state.trash_items.iter().map(|r| r.size).sum())
                            .to_string(),
                    ],
                ),
            ),
            // The "Integrity" screen is drawn in the chrome (see `ui/window.rs`); the branch is
            // needed only for the enum match to be complete.
            View::Integrity => (
                t(lang, "Integrity").to_string(),
                t(lang, "comparing copies and a sha256 manifest").to_string(),
            ),
        }
    }

    /// The central panel: the view heading and its controls on one row, the view itself, and the
    /// floating selection bar at the bottom edge (M22.19).
    fn draw_content(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let (title, count) = self.content_title(state);
        let lang = self.settings.lang;
        let searching = self.semantic_hits.is_some();
        let album_scope_now = self.view == View::Albums && state.album_selected.is_some();
        egui::CentralPanel::default().show(ui, |ui| {
            // The content panel: the canvas background, the view heading and the row of chips.
            egui::Frame::new()
                .fill(theme(ui).canvas)
                .inner_margin(egui::Margin::symmetric(12, 6))
                .show(ui, |ui| {
            // The content ribbon — one 44 px row, the mock-up's `h-11`: the view name and its
            // facts on the left, the controls of the view on the right (M22.19). M26.6: the row is
            // measured before it is drawn, and the title never runs under a control.
            state.clear_chips = ribbon(
                ui,
                self.view,
                lang,
                &title,
                &count,
                album_scope_now,
                searching,
                &state.chips,
                &mut state.ribbon_state,
            );
            ui.add_space(2.0);
            ui.separator();
            self.draw_view(ui, ctx, state, cells);
            // The selection bar of the mock-up: a floating pill at the bottom edge of the grid,
            // where the eye is after picking a tile (M22.19). The body lives in
            // `ui/shell/selection.rs` (M27.6); the presses are applied here.
            if let Some(press) =
                selection_bar(ui, lang, &state.chips, state.visible.len(), state.albums.is_empty())
            {
                state.album_pick_request |= press.add_album;
                state.clear_chips.pick_all |= press.pick_all;
                state.clear_chips.clear_pick |= press.clear_pick;
            }
                });
        });
    }

    fn draw_view(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        match self.view {
            View::Grid => self.draw_grid(ui, ctx, state, cells),
            View::Albums => self.draw_albums(ui, ctx, state, cells),
            View::Dupes => self.draw_dupes(ui, ctx, state, cells),
            View::Calendar => self.draw_calendar(ui, ctx, state, cells),
            View::Faces => self.draw_faces(ui, ctx, state, cells),
            View::Trash => self.draw_trash(ui, ctx, state, cells),
            // Unreachable: the screen is drawn in the chrome, but the enum must be matched.
            View::Integrity => {}
        }
    }

    fn draw_grid(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let lang = self.settings.lang;
        if state.items.is_empty() {
            ui.add_space(12.0);
            ui.label(t(
                lang,
                "Add a folder with the “+” of the catalog block, then “Re-index” in its menu.",
            ));
            return;
        }
        if state.visible.is_empty() {
            ui.add_space(12.0);
            match state.tag_filter_now.len() {
                0 => {
                    ui.label(t(lang, "nothing found"));
                }
                1 => {
                    ui.label(i18n::fill(
                        lang,
                        "no photos with the tag “{}” above the threshold {}% ({}) — lower the threshold slider in the left panel",
                        &[
                            state.tag_filter_now[0].clone(),
                            self.settings.tag_show_pct.to_string(),
                            format!("{:.2}", state.tag_filter_raw),
                        ],
                    ));
                }
                _ => {
                    ui.label(t(
                        lang,
                        "no photos carry all the picked tags above their thresholds — lower the threshold slider in the left panel",
                    ));
                }
            }
            if word_button(ui, Icon::Close, t(lang, "Reset the filter")).clicked() {
                state.reset = true;
            }
            return;
        }
        // A click on an empty place clears the selection: the area is registered before the
        // tiles, so a click on a tile stays a click on a tile.
        let bg = ui.interact(
            ui.available_rect_before_wrap(),
            egui::Id::unique("grid-empty"),
            egui::Sense::click(),
        );
        let mut heads: Vec<MonthHead> = Vec::new();
        let grid_out = egui::ScrollArea::vertical()
            .id_salt("grid")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // The order came from `App::ordered`; only the layout is here.
                // "Run" — one continuous grid without month headings.
                // In a semantic search the search sets the order, so the list is flat.
                if self.semantic_hits.is_some()
                    || self.settings.grid_layout == db::GridLayout::Flat
                {
                    let row: Vec<&db::FileRow> =
                        state.ordered.iter().map(|&i| &state.items[i]).collect();
                    draw_files(ui, ctx, cells, &row);
                    return;
                }
                // "By months": the months in sort order, "No date" as the last group in both
                // directions; inside a month — the `ordered` order.
                let ascend = self.settings.grid_sort == db::GridSort::DateAsc;
                for (key, ids) in month_groups(&state.ordered, &state.items, ascend) {
                    let bytes: i64 = ids.iter().map(|&i| state.items[i].size).sum();
                    let head_top = ui.cursor().top();
                    month_header(ui, &key, ids.len(), bytes, lang);
                    heads.push(MonthHead {
                        top: head_top,
                        height: ui.cursor().top() - head_top,
                        key,
                        files: ids.len(),
                        bytes,
                    });
                    let row: Vec<&db::FileRow> = ids.iter().map(|&i| &state.items[i]).collect();
                    draw_files(ui, ctx, cells, &row);
                    ui.add_space(24.0);
                }
            });
        // M22.4: the heading of the group under the top edge stays in view.
        draw_sticky_month(ui, grid_out.inner_rect, &heads, lang);
        if bg.clicked() && cells.clicked.is_none() {
            state.empty_click = true;
        }
    }

    fn draw_albums(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let lang = self.settings.lang;
        let mut albums_ctx = AlbumsCtx {
            lang,
            items: &state.items,
            albums: &state.albums,
            visible: &state.visible,
            ordered: &state.ordered,
            selected: state.album_selected,
            expanded: &mut state.album_expanded,
            browse: &mut state.album_browse,
            filter: &mut self.album_filter,
            list: &mut self.settings.album_list,
            sort: &mut self.settings.album_sort,
            picked: &self.picked,
            album_set: &self.album_set,
            selected_file: self.selected,
            tile: self.tile_size,
        };
        let press = albums_body(ui, ctx, cells, &mut albums_ctx);
        if let Some(action) = press.action {
            state.album_action = Some(action);
        }
        if let Some(dialog) = press.dialog {
            state.album_dialog_request = Some(dialog);
        }
        if let Some(id) = press.export {
            state.album_export_request = Some(id);
        }
        state.view_save |= press.save;
        state.empty_click |= press.empty_click;
    }

    fn draw_dupes(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let lang = self.settings.lang;
        state.dupes_press = dupes_body(
            ui,
            ctx,
            &state.items,
            &state.groups,
            &mut self.max_dist,
            cells,
            lang,
        );
    }

    fn draw_calendar(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let lang = self.settings.lang;
        let (year, month, day, scale, week) = calendar_body(
            ui,
            ctx,
            cells,
            &state.items,
            &state.visible,
            lang,
            state.cal_year,
            state.cal_month,
            state.cal_day.clone(),
            state.cal_scale,
            state.cal_week,
        );
        state.cal_year = year;
        state.cal_month = month;
        state.cal_day = day;
        state.cal_scale = scale;
        state.cal_week = week;
    }

    fn draw_faces(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let lang = self.settings.lang;
        // A pass that writes the faces keeps "Rebuild groups" out of reach (M29.4): the reason
        // is the button's hint while it waits.
        let recluster_reason = self.busy_reason(BusyAction::RebuildGroups);
        let mut faces_ctx = FacesCtx {
            lang,
            items: &state.items,
            clusters: &state.face_clusters,
            views: &state.face_views,
            proposals: &state.face_proposals,
            settings: &mut self.settings,
            consent: &mut self.face_download_consent,
            plan: self.face_plan.as_ref(),
            plan_at: self.face_plan_at,
            plan_counting: self.face_plan_rx.is_some(),
            tuning_open: self.face_tuning_open,
            quarantine_open: state.face_quarantine,
            pass_running: self.face_rx.is_some(),
            pass_progress: self.face_progress.as_deref(),
            download_running: self.face_download_rx.is_some(),
            download_progress: self.face_download_progress.as_deref(),
            todo: self.face_todo as i64,
            images: self.face_images as i64,
            skipped: self.face_skipped as i64,
            faces_total: state.face_total,
            photos: state.face_photos,
            selected: state.face_selected,
            picked: &mut state.face_picked,
            group_input: &mut state.face_group_input,
            picked_clusters: &state.face_picked_clusters,
            together: state.face_together,
            label_input: &mut state.face_label_input,
            name_pending: self.face_name_rx.is_some(),
            recluster_reason,
        };
        let press = faces_body(ui, ctx, cells, &mut state.face_cells, &mut faces_ctx);
        state.face_press = press.settings;
        state.face_plan_request |= press.plan_request;
        state.face_save_label = press.save_label;
        state.face_assign = press.assign;
        state.face_split_picked = press.split_picked;
        state.clear_picked |= press.unpicked;
        state.face_confirm.extend(press.confirm);
        state.face_reject.extend(press.reject);
        state.face_confirm_all |= press.confirm_all;
        state.face_together_toggle |= press.together_toggle;
    }

    fn draw_trash(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        state: &mut ContentState,
        cells: &mut Cells<'_>,
    ) {
        let lang = self.settings.lang;
        let press = trash_body(ui, ctx, &state.trash_items, cells, lang);
        state.trash_clear |= press.clear;
        state.trash_restore_all |= press.restore_all;
    }
}
