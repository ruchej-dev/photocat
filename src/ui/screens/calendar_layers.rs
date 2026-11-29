//! The four layers of the Calendar screen (M27.6, step 5): the years, the months, the weeks and
//! the days, each one file-sized function.

use crate::ui::frame::{Cells, CAL_CARD_H, CAL_GAP};
use crate::i18n::{self, t};
use crate::ui::buttons::WordButton;
use crate::ui::icon::Icon;
use crate::ui::image::paint_thumb;
use crate::ui::screens::calendar::CalCtx;
use crate::db;
use crate::ui::screens::calendar::{
    cal_bar, cal_cell, month_key, monday_of, nearest_file_month, paint_arch_card, week_range,
    weeks_of_month, CalScale,
};
use crate::ui::text::{caps_label, num};
use crate::ui::theme::*;
use chrono::Datelike;

/// The layers of the screen: year → month → week → day.
pub(crate) fn calendar_layers(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    cal: &mut CalCtx<'_>,
) {
    match *cal.scale {
        CalScale::Year => year_layer(ui, ctx, cells, cal),
        CalScale::Month => month_layer(ui, ctx, cells, cal),
        CalScale::Week => week_layer(ui, ctx, cells, cal),
        CalScale::Day => day_layer(ui, ctx, cells, cal),
    }
}

/// The year layer.
#[allow(unused_mut, unused_variables, unused_assignments)]
pub(super) fn year_layer(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    cal: &mut CalCtx<'_>,
) {
    let lang = cal.lang;
    let items = cal.items;
    let by_day = cal.by_day;
    let months = cal.months;
    let mut cal_year = *cal.year;
    let mut cal_month = *cal.month;
    let mut cal_day = cal.day.clone();
    let mut cal_scale = *cal.scale;
    let mut cal_week = *cal.week;
                                // The archive's years, newest first (M25.10): the year, its counter
                                // and size, its first snapshot as a cover and a volume bar against
                                // the fullest year.
                                let mut by_year: Vec<(String, usize, i64, Option<usize>)> =
                                    Vec::new();
                                for (day, ids) in by_day {
                                    let Some(year) = day.get(0..4) else {
                                        continue;
                                    };
                                    if !year.bytes().all(|b| b.is_ascii_digit()) {
                                        continue;
                                    }
                                    let bytes: i64 = ids.iter().map(|&i| items[i].size).sum();
                                    match by_year.iter_mut().find(|e| e.0 == year) {
                                        Some(entry) => {
                                            entry.1 += ids.len();
                                            entry.2 += bytes;
                                        }
                                        None => by_year.push((
                                            year.to_string(),
                                            ids.len(),
                                            bytes,
                                            ids.first().copied(),
                                        )),
                                    }
                                }
                                by_year.sort_by(|a, b| b.0.cmp(&a.0));
                                if by_year.is_empty() {
                                    ui.add_space(8.0);
                                    ui.label(t(lang, "No files in the archive."));
                                    return;
                                }
                                let total_n: usize = by_year.iter().map(|e| e.1).sum();
                                let total_bytes: i64 = by_year.iter().map(|e| e.2).sum();
                                let busiest = by_year.iter().map(|e| e.1).max().unwrap_or(0);
                                ui.horizontal(|ui| {
                                    caps_label(ui, t(lang, "the years of the archive"));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let facts = i18n::fill(
                                                lang,
                                                "{} · {} · {}",
                                                &[
                                                    i18n::count(lang, by_year.len(), "year"),
                                                    i18n::count(lang, total_n, "file"),
                                                    db::human_in(lang, total_bytes),
                                                ],
                                            );
                                            ui.label(num(ui, facts, 10.0).color(dim(ui)));
                                        },
                                    );
                                });
                                ui.add_space(6.0);
                                let cell_w =
                                    ((ui.available_width() - 3.0 * CAL_GAP) / 4.0).max(40.0);
                                let rows = by_year.len().div_ceil(4);
                                for row in 0..rows {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = CAL_GAP;
                                        for col in 0..4usize {
                                            let Some((year, count, bytes, first)) =
                                                by_year.get(row * 4 + col)
                                            else {
                                                ui.allocate_space(egui::vec2(
                                                    cell_w,
                                                    CAL_CARD_H,
                                                ));
                                                continue;
                                            };
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(cell_w, CAL_CARD_H),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_text(t(
                                                lang,
                                                "double-click to open the months of the year",
                                            ));
                                            if ui.is_rect_visible(rect) {
                                                let selected = *year == cal_year.to_string();
                                                paint_arch_card(
                                                    ui,
                                                    ctx,
                                                    cells,
                                                    items,
                                                    rect,
                                                    "",
                                                    year,
                                                    *count,
                                                    *bytes,
                                                    *first,
                                                    selected,
                                                    busiest,
                                                    lang,
                                                );
                                            }
                                            if resp.double_clicked() {
                                                if let Ok(y) = year.parse::<i32>() {
                                                    cal_year = y;
                                                }
                                                cal_day = None;
                                                if let Some(next) = cal_scale.deeper() {
                                                    cal_scale = next;
                                                }
                                            } else if resp.clicked() {
                                                if let Ok(y) = year.parse::<i32>() {
                                                    cal_year = y;
                                                }
                                                cal_day = None;
                                            }
                                        }
                                    });
                                    ui.add_space(CAL_GAP);
                                }
    *cal.year = cal_year;
    *cal.month = cal_month;
    *cal.day = cal_day;
    *cal.scale = cal_scale;
    *cal.week = cal_week;
}
/// The month layer.
#[allow(unused_mut, unused_variables, unused_assignments)]
pub(super) fn month_layer(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    cal: &mut CalCtx<'_>,
) {
    let lang = cal.lang;
    let items = cal.items;
    let by_day = cal.by_day;
    let months = cal.months;
    let mut cal_year = *cal.year;
    let mut cal_month = *cal.month;
    let mut cal_day = cal.day.clone();
    let mut cal_scale = *cal.scale;
    let mut cal_week = *cal.week;
                                // The month cards of the year: their counters, their volumes and
                                // the first snapshot of each for the cover.
                                let mut per_month = Vec::with_capacity(12);
                                for m in 1..=12u32 {
                                    let key = month_key(cal_year, m);
                                    let mut count = 0usize;
                                    let mut bytes = 0i64;
                                    let mut first: Option<usize> = None;
                                    for (day, ids) in by_day.range(key.clone()..) {
                                        if !day.starts_with(&key) {
                                            break;
                                        }
                                        count += ids.len();
                                        bytes += ids.iter().map(|&i| items[i].size).sum::<i64>();
                                        if first.is_none() {
                                            first = ids.first().copied();
                                        }
                                    }
                                    per_month.push((count, bytes, first));
                                }
                                let year_n: usize = per_month.iter().map(|(n, _, _)| *n).sum();
                                let year_bytes: i64 = per_month.iter().map(|(_, b, _)| *b).sum();
                                let busiest = per_month.iter().map(|(n, _, _)| *n).max().unwrap_or(0);
                                ui.horizontal(|ui| {
                                    caps_label(
                                        ui,
                                        &i18n::fill(
                                            lang,
                                            "12 months of {}",
                                            &[cal_year.to_string()],
                                        ),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let facts = i18n::fill(
                                                lang,
                                                "{} in the year · {}",
                                                &[
                                                    i18n::count(lang, year_n, "file"),
                                                    db::human_in(lang, year_bytes),
                                                ],
                                            );
                                            ui.label(num(ui, facts, 10.0).color(dim(ui)));
                                        },
                                    );
                                });
                                // A year without files names the nearest month that has them, so
                                // an empty year is a stop on the way, not a dead end (M25.10).
                                if year_n == 0 {
                                    ui.add_space(8.0);
                                    ui.label(t(lang, "No files in this year."));
                                    if let Some((y, m)) =
                                        nearest_file_month(months, cal_year, cal_month)
                                    {
                                        ui.add_space(4.0);
                                        if ui
                                            .add(WordButton::new(
                                                Icon::CalendarToday,
                                                format!(
                                                    "{} {} {}",
                                                    t(lang, "Go to"),
                                                    i18n::month_name(lang, m as usize),
                                                    y
                                                ),
                                            ))
                                            .clicked()
                                        {
                                            cal_year = y;
                                            cal_month = m;
                                            cal_day = None;
                                        }
                                    }
                                    return;
                                }
                                ui.add_space(6.0);
                                let cell_w =
                                    ((ui.available_width() - 3.0 * CAL_GAP) / 4.0).max(40.0);
                                for row in 0..3u32 {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = CAL_GAP;
                                        for col in 0..4u32 {
                                            let m = row * 4 + col + 1;
                                            let (count, bytes, first) = per_month[(m - 1) as usize];
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(cell_w, CAL_CARD_H),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_text(t(
                                                lang,
                                                "double-click to open the month",
                                            ));
                                            if ui.is_rect_visible(rect) {
                                                let selected = cal_month == m;
                                                paint_arch_card(
                                                    ui,
                                                    ctx,
                                                    cells,
                                                    items,
                                                    rect,
                                                    &format!("{m:02}"),
                                                    i18n::month_name(lang, m as usize),
                                                    count,
                                                    bytes,
                                                    first,
                                                    selected,
                                                    busiest,
                                                    lang,
                                                );
                                            }
                                            if resp.double_clicked() {
                                                cal_month = m;
                                                cal_day = None;
                                                if let Some(next) = cal_scale.deeper() {
                                                    cal_scale = next;
                                                }
                                            } else if resp.clicked() {
                                                cal_month = m;
                                                cal_day = None;
                                            }
                                        }
                                    });
                                    ui.add_space(CAL_GAP);
                                }
    *cal.year = cal_year;
    *cal.month = cal_month;
    *cal.day = cal_day;
    *cal.scale = cal_scale;
    *cal.week = cal_week;
}
/// The week layer.
#[allow(unused_mut, unused_variables, unused_assignments)]
pub(super) fn week_layer(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    cal: &mut CalCtx<'_>,
) {
    let lang = cal.lang;
    let items = cal.items;
    let by_day = cal.by_day;
    let months = cal.months;
    let mut cal_year = *cal.year;
    let mut cal_month = *cal.month;
    let mut cal_day = cal.day.clone();
    let mut cal_scale = *cal.scale;
    let mut cal_week = *cal.week;
                                // The weeks that touch the picked month (M25.11): 4–6 tiles, each
                                // with its date range, counter, size, first snapshot as a cover and
                                // a volume bar against the fullest week.
                                let mut weeks: Vec<(chrono::NaiveDate, usize, i64, Option<usize>)> =
                                    Vec::new();
                                for monday in weeks_of_month(cal_year, cal_month) {
                                    let mut count = 0usize;
                                    let mut bytes = 0i64;
                                    let mut cover: Option<usize> = None;
                                    for d in 0..7i64 {
                                        let key =
                                            (monday + chrono::Duration::days(d)).format("%Y-%m-%d").to_string();
                                        if let Some(ids) = by_day.get(&key) {
                                            count += ids.len();
                                            bytes += ids.iter().map(|&i| items[i].size).sum::<i64>();
                                            if cover.is_none() {
                                                cover = ids.first().copied();
                                            }
                                        }
                                    }
                                    weeks.push((monday, count, bytes, cover));
                                }
                                let busiest = weeks.iter().map(|w| w.1).max().unwrap_or(0);
                                let total_n: usize = weeks.iter().map(|w| w.1).sum();
                                let total_bytes: i64 = weeks.iter().map(|w| w.2).sum();
                                let facts = i18n::fill(
                                    lang,
                                    "{} · {} · {}",
                                    &[
                                        i18n::count(lang, weeks.len(), "week"),
                                        i18n::count(lang, total_n, "file"),
                                        db::human_in(lang, total_bytes),
                                    ],
                                );
                                ui.label(num(ui, facts, 11.0).color(dim(ui)));
                                ui.add_space(4.0);
                                let cell_w =
                                    ((ui.available_width() - 2.0 * CAL_GAP) / 3.0).max(60.0);
                                for row in weeks.chunks(3) {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = CAL_GAP;
                                        for (monday, count, bytes, cover) in row {
                                            let (rect, resp) = ui.allocate_exact_size(
                                                egui::vec2(cell_w, CAL_CARD_H),
                                                egui::Sense::click(),
                                            );
                                            let resp = resp.on_hover_text(t(
                                                lang,
                                                "double-click to open the days of the week",
                                            ));
                                            if ui.is_rect_visible(rect) {
                                                let selected = *monday == cal_week;
                                                paint_arch_card(
                                                    ui,
                                                    ctx,
                                                    cells,
                                                    items,
                                                    rect,
                                                    "",
                                                    &week_range(lang, *monday),
                                                    *count,
                                                    *bytes,
                                                    *cover,
                                                    selected,
                                                    busiest,
                                                    lang,
                                                );
                                            }
                                            if resp.double_clicked() {
                                                cal_week = *monday;
                                                cal_year = monday.year();
                                                cal_month = monday.month();
                                                cal_day = None;
                                                if let Some(next) = cal_scale.deeper() {
                                                    cal_scale = next;
                                                }
                                            } else if resp.clicked() {
                                                cal_week = *monday;
                                                cal_year = monday.year();
                                                cal_month = monday.month();
                                                cal_day = None;
                                            }
                                        }
                                    });
                                    ui.add_space(CAL_GAP);
                                }
    *cal.year = cal_year;
    *cal.month = cal_month;
    *cal.day = cal_day;
    *cal.scale = cal_scale;
    *cal.week = cal_week;
}
/// The day layer.
#[allow(unused_mut, unused_variables, unused_assignments)]
pub(super) fn day_layer(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    cal: &mut CalCtx<'_>,
) {
    let lang = cal.lang;
    let items = cal.items;
    let by_day = cal.by_day;
    let months = cal.months;
    let mut cal_year = *cal.year;
    let mut cal_month = *cal.month;
    let mut cal_day = cal.day.clone();
    let mut cal_scale = *cal.scale;
    let mut cal_week = *cal.week;
                                // The seven days of the picked week (M25.11): the weekday and the
                                // date, the counter, up to three thumbnails and the volume bar.
                                let cell_w =
                                    ((ui.available_width() - 6.0 * CAL_GAP) / 7.0).max(32.0);
                                let cell_h = 150.0;
                                let busiest = (0..7i64)
                                    .map(|d| {
                                        let key = (cal_week + chrono::Duration::days(d))
                                            .format("%Y-%m-%d")
                                            .to_string();
                                        by_day.get(&key).map_or(0, |ids| ids.len())
                                    })
                                    .max()
                                    .unwrap_or(0);
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = CAL_GAP;
                                    for d in 0..7i64 {
                                        let date = cal_week + chrono::Duration::days(d);
                                        let key = date.format("%Y-%m-%d").to_string();
                                        let idxs = by_day.get(&key);
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(cell_w, cell_h),
                                            egui::Sense::click(),
                                        );
                                        let resp = resp.on_hover_text(t(
                                            lang,
                                            "double-click to open the photos of the day",
                                        ));
                                        if ui.is_rect_visible(rect) {
                                            let selected = cal_day.as_deref()
                                                == Some(key.as_str());
                                            let n = idxs.map_or(0, |ids| ids.len());
                                            let th = cal_cell(
                                                ui,
                                                rect.shrink(1.0),
                                                RADIUS_CTRL,
                                                n > 0,
                                                selected,
                                            );
                                            let r = rect.shrink(1.0);
                                            let pad = 5.0;
                                            ui.painter().text(
                                                egui::pos2(r.left() + pad, r.top() + 4.0),
                                                egui::Align2::LEFT_TOP,
                                                i18n::weekday(lang, d as usize),
                                                egui::FontId::proportional(11.0),
                                                if selected {
                                                    th.accent
                                                } else if n > 0 {
                                                    th.text
                                                } else {
                                                    th.text_dim
                                                },
                                            );
                                            ui.painter().text(
                                                egui::pos2(r.left() + pad + 26.0, r.top() + 5.0),
                                                egui::Align2::LEFT_TOP,
                                                date.format("%d.%m").to_string(),
                                                egui::FontId::monospace(10.0),
                                                th.text_dim,
                                            );
                                            ui.painter().text(
                                                egui::pos2(r.right() - pad, r.top() + 5.0),
                                                egui::Align2::RIGHT_TOP,
                                                n.to_string(),
                                                egui::FontId::monospace(10.0),
                                                if selected { th.accent } else { th.text_med },
                                            );
                                            if let Some(ids) = idxs {
                                                let area = egui::Rect::from_min_max(
                                                    egui::pos2(r.left() + 4.0, r.top() + 22.0),
                                                    egui::pos2(r.right() - 4.0, r.bottom() - 10.0),
                                                );
                                                let shown = ids.len().min(3);
                                                let tw = ((area.width()
                                                    - (shown as f32 - 1.0) * 2.0)
                                                    / shown as f32)
                                                    .max(8.0);
                                                for (k, &i) in
                                                    ids.iter().take(shown).enumerate()
                                                {
                                                    let tr = egui::Rect::from_min_size(
                                                        egui::pos2(
                                                            area.left()
                                                                + k as f32 * (tw + 2.0),
                                                            area.top(),
                                                        ),
                                                        egui::vec2(tw, area.height()),
                                                    );
                                                    ui.painter().rect_filled(tr, 2.0, th.canvas);
                                                    paint_thumb(
                                                        ui, ctx, cells, &items[i], tr,
                                                    );
                                                }
                                                let bar = egui::Rect::from_min_size(
                                                    egui::pos2(r.left() + 4.0, r.bottom() - 7.0),
                                                    egui::vec2((r.width() - 8.0).max(4.0), 3.0),
                                                );
                                                let share = if busiest > 0 {
                                                    n as f32 / busiest as f32
                                                } else {
                                                    0.0
                                                };
                                                cal_bar(ui, bar, share);
                                            }
                                        }
                                        if resp.double_clicked() || resp.clicked() {
                                            // A double click ends the drill-down: the photos of the
                                            // day appear below the tiles (M25.11).
                                            cal_day = Some(key.clone());
                                            cal_year = date.year();
                                            cal_month = date.month();
                                            cal_week = monday_of(date);
                                        }
                                    }
                                });
    *cal.year = cal_year;
    *cal.month = cal_month;
    *cal.day = cal_day;
    *cal.scale = cal_scale;
    *cal.week = cal_week;
}
