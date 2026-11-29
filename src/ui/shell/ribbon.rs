//! The content ribbon: the view title and facts, the cell views, the order and the layout.
use crate::db;
use crate::i18n::{t, Lang};
use crate::ui::app::{sort_label, View, GRID_SORTS};
use crate::ui::buttons::*;
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::text::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;
use super::chips::{draw_filter_chips, Chips, FilterClear};

/// The look of the grid as the content ribbon sees it (M26.6): the ribbon is drawn inside the
/// content panel, where the tiles' cache has already borrowed `App`, so the controls read and write
/// this copy and `App::ui` applies it to the settings once the frame is over.
pub(crate) struct RibbonState {
    pub(crate) cell_style: db::CellStyle,
    pub(crate) sort: db::GridSort,
    pub(crate) layout: db::GridLayout,
    pub(crate) changed: bool,
}

/// A ui laid out away from the window and painted nowhere: the ribbon measures itself there before
/// it draws (M26.6). An empty clip keeps the measurement out of every hit test and every painting.
pub(crate) fn measuring_ui(ui: &mut egui::Ui, right_to_left: bool) -> egui::Ui {
    let far = egui::Rect::from_min_size(egui::pos2(-10_000.0, -10_000.0), egui::vec2(10_000.0, RIBBON_H));
    let layout = if right_to_left {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    let mut away = ui.new_child(egui::UiBuilder::new().max_rect(far).layout(layout));
    // An invisible ui paints nothing and takes no clicks: the frame the measurement ran in is the
    // frame the owner sees, and it must not gain a single word or target from a probe.
    away.set_clip_rect(egui::Rect::NOTHING);
    away.set_invisible();
    away
}

/// How wide the title of the view and its facts are, measured by drawing them away from the window.
pub(crate) fn ribbon_title_width(ui: &mut egui::Ui, title: &str, count: &str) -> f32 {
    let mut away = measuring_ui(ui, false);
    away.spacing_mut().item_spacing.x = 6.0;
    away.label(egui::RichText::new(title).size(18.0).strong());
    away.label(num(&away, count, 12.0));
    away.min_rect().width()
}

/// How wide the controls of the ribbon are: the measurement is the drawing itself, so the two can
/// never drift apart (M26.6).
pub(crate) fn ribbon_controls_width(
    ui: &mut egui::Ui,
    view: View,
    lang: Lang,
    album_scope_now: bool,
    searching: bool,
    tight: bool,
    right_to_left: bool,
) -> f32 {
    let mut away = measuring_ui(ui, right_to_left);
    let mut st = RibbonState {
        cell_style: db::CellStyle::Tiles,
        sort: db::GridSort::DateDesc,
        layout: db::GridLayout::Flat,
        changed: false,
    };
    ribbon_controls(&mut away, view, lang, album_scope_now, searching, tight, &mut st);
    away.min_rect().width()
}

/// The controls of the content ribbon (M22.19): the cell view, the order of the grid and its layout.
/// One body, drawn in two places — right-aligned in a wide window, left-to-right with wrapping in
/// the second row of a narrow one (M26.6). `tight` sends the layout switch into the "Sort" menu,
/// where the order already lives: at 700 px the cell views and the order take the whole row.
pub(crate) fn ribbon_controls(
    ui: &mut egui::Ui,
    view: View,
    lang: Lang,
    album_scope_now: bool,
    searching: bool,
    tight: bool,
    st: &mut RibbonState,
) {
    ui.spacing_mut().item_spacing.x = 6.0;
    // The cell view (M22): the mock-up tile is the main one, the rows and the list come
    // second. The tile size is the pill of the top bar (M22.19). On the Albums screen the
    // "Cards / List" switch of the album control row is the one look switch: it changes the
    // album cards and the snapshots together, so no second, dead "List" sits in the ribbon
    // (M22.22/M22.23). The face tiles have one look of their own, so the switch is not drawn
    // there either (M22.26).
    if !matches!(view, View::Albums | View::Faces) {
        let mut style = st.cell_style;
        for (value, icon, label, hint) in [
            (
                db::CellStyle::Tiles,
                Icon::GridView,
                t(lang, "Tile"),
                t(
                    lang,
                    "as in the mock-up: a 4:3 frame, the snapshot fills it, the sides are cut",
                ),
            ),
            (
                db::CellStyle::Rows,
                Icon::ViewAgenda,
                t(lang, "Rows"),
                t(lang, "proportion rows: the tile width follows the frame"),
            ),
            (
                db::CellStyle::List,
                Icon::ViewList,
                t(lang, "List"),
                t(lang, "a list: name, date and size in one row"),
            ),
        ] {
            if ui
                .add(WordButton::picked(icon, label, style == value).compact())
                .on_hover_text(hint)
                .clicked()
            {
                style = value;
            }
        }
        if style != st.cell_style {
            st.cell_style = style;
            st.changed = true;
        }
        ui.add_space(6.0);
        hairline_vertical(ui);
        ui.add_space(6.0);
    }
    // The order is available in the grid and inside an album (M19), but not in the tree.
    if view == View::Grid || album_scope_now {
        // M17: how to look (months or a run) and in which order. While a semantic search runs
        // the search sets the order — the switch is dimmed.
        let mut sort = st.sort;
        let mut layout = st.layout;
        let sort_resp = ui.add_enabled_ui(!searching, |ui| {
            let resp = ui.add(WordButton::new(Icon::Sort, t(lang, "Sort")));
            egui::Popup::menu(&resp).show(|ui| {
                if album_scope_now {
                    ui.selectable_value(
                        &mut sort,
                        db::GridSort::Album,
                        t(lang, "Album order"),
                    );
                }
                for (value, label) in GRID_SORTS {
                    ui.selectable_value(&mut sort, value, t(lang, label));
                }
                // The look of the grid sits under the order it belongs to (M26.6): in a tight
                // window it is the only entrance to the layout, in a wide one a second one.
                if view == View::Grid {
                    ui.separator();
                    ui.label(
                        egui::RichText::new(t(lang, "Layout"))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                    for (value, label) in [
                        (db::GridLayout::Flat, "Flat"),
                        (db::GridLayout::Months, "By months"),
                    ] {
                        ui.selectable_value(&mut layout, value, t(lang, label));
                    }
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} {}",
                        t(lang, "now:"),
                        sort_label(sort, lang)
                    ))
                    .size(11.0)
                    .color(dim(ui)),
                );
            });
            resp
        });
        sort_resp
            .inner
            .on_disabled_hover_text(t(lang, "the search sets the order"))
            .on_hover_text(t(lang, "tile order: date, name or size"));
        if sort != st.sort {
            st.sort = sort;
            st.changed = true;
        }
        if view == View::Grid && !tight {
            ui.add_space(6.0);
            hairline_vertical(ui);
            ui.add_space(6.0);
            for (value, icon, label) in [
                (db::GridLayout::Flat, Icon::ViewAgenda, t(lang, "Flat")),
                (
                    db::GridLayout::Months,
                    Icon::CalendarMonth,
                    t(lang, "By months"),
                ),
            ] {
                // `add_enabled`, not `add_enabled_ui`: a child ui reports its size only after
                // it is drawn, so the row could not wrap it and the last button left the
                // panel (M22.8).
                let r = ui.add_enabled(
                    !searching,
                    WordButton::picked(icon, label, layout == value).compact(),
                );
                if r.clicked() {
                    layout = value;
                }
                r.on_disabled_hover_text(t(lang, "the search sets the order"));
            }
        }
        if layout != st.layout {
            st.layout = layout;
            st.changed = true;
        }
    }
}

/// The content ribbon of a screen: the title and its facts, the controls of the view and the row of
/// chips (M22.19, M26.6). Returns what a chip asked to clear; the caller applies it after the frame.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ribbon(
    ui: &mut egui::Ui,
    view: View,
    lang: Lang,
    title: &str,
    count: &str,
    album_scope_now: bool,
    searching: bool,
    chips: &Chips,
    st: &mut RibbonState,
) -> FilterClear {
    let room = ui.available_width();
    let title_room = ribbon_title_width(ui, title, count);
    let tight = room
        < title_room
            + ribbon_controls_width(ui, view, lang, album_scope_now, searching, false, true)
            + RIBBON_ROW_GAP;
    let two_rows = room
        < title_room
            + ribbon_controls_width(ui, view, lang, album_scope_now, searching, tight, false)
            + RIBBON_ROW_GAP;
    if two_rows {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), HEAD_ROW_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(egui::RichText::new(title).size(18.0).strong());
                ui.label(num(ui, count, 12.0).color(dim(ui)));
            },
        );
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ribbon_controls(ui, view, lang, album_scope_now, searching, tight, st);
        });
    } else {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), RIBBON_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(egui::RichText::new(title).size(18.0).strong());
                ui.label(num(ui, count, 12.0).color(dim(ui)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ribbon_controls(ui, view, lang, album_scope_now, searching, tight, st);
                });
            },
        );
    }
    if matches!(view, View::Grid | View::Calendar | View::Albums) && chips.any() {
        ui.add_space(2.0);
        draw_filter_chips(ui, chips)
    } else {
        FilterClear::default()
    }
}
