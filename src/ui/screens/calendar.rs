//! The Calendar screen (M27.6, step 5): the four layers — year, month, week, day — and the
//! photos of the picked period under their tiles.

use crate::db::{self, FileRow};
use crate::i18n::{self, t, Lang};
use crate::ui::buttons::{word_button, WordButton};
use crate::ui::frame::Cells;
use crate::ui::icon::Icon;
use crate::ui::image::paint_thumb;
use crate::ui::screens::calendar_layers::calendar_layers;
use crate::ui::screens::cards::caption_name;
use crate::ui::screens::grid::draw_files;
use crate::ui::text::num;
use crate::ui::theme::*;
use crate::ui::widgets::hairline;
use chrono::Datelike;
use std::collections::{BTreeMap, BTreeSet};

/// The calendar gradation: year, month, week and day. A double click goes one layer down,
/// the tabs left of the heading go back up (docs/UI.md).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum CalScale {
    Year,
    Month,
    Week,
    Day,
}

impl CalScale {
    /// The layer below on a double click: year → month → week → day; there is nothing below a day.
    pub(crate) fn deeper(self) -> Option<CalScale> {
        match self {
            CalScale::Year => Some(CalScale::Month),
            CalScale::Month => Some(CalScale::Week),
            CalScale::Week => Some(CalScale::Day),
            CalScale::Day => None,
        }
    }
}

pub(crate) fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let m = month as i32 - 1 + delta;
    let y = year + m.div_euclid(12);
    let m = m.rem_euclid(12) as u32 + 1;
    (y.clamp(1900, 2199), m)
}

/// A date from `taken_at` (`YYYY-MM-DD[THH:MM]`) without a panic on garbage.
pub(crate) fn parse_date(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s.get(0..10)?, "%Y-%m-%d").ok()
}

/// The Monday of the week the date falls into.
pub(crate) fn monday_of(d: chrono::NaiveDate) -> chrono::NaiveDate {
    d - chrono::Duration::days(d.weekday().num_days_from_monday() as i64)
}

#[allow(dead_code)] // the calendar's week and day layers of M25.11.
pub(crate) fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = shift_month(year, month, 1);
    let next = chrono::NaiveDate::from_ymd_opt(ny, nm, 1);
    let first = chrono::NaiveDate::from_ymd_opt(year, month, 1);
    match (first, next) {
        (Some(a), Some(b)) => (b - a).num_days() as u32,
        _ => 30,
    }
}

#[allow(dead_code)] // the calendar's week and day layers of M25.11.
pub(crate) fn first_weekday_monday(year: i32, month: u32) -> u32 {
    chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .map(|d| d.weekday().num_days_from_monday())
        .unwrap_or(0)
}

pub(crate) fn month_key(year: i32, month: u32) -> String {
    format!("{year:04}-{month:02}")
}

/// The nearest month in the direction of `delta` that has files.
/// Empty months are not shown: paging through them is pointless.
pub(crate) fn shift_to_file_month(
    months: &BTreeSet<String>,
    year: i32,
    month: u32,
    delta: i32,
) -> Option<(i32, u32)> {
    let mut cur = (year, month);
    for _ in 0..1200 {
        cur = shift_month(cur.0, cur.1, delta);
        if months.contains(&month_key(cur.0, cur.1)) {
            return Some(cur);
        }
    }
    None
}

/// The nearest month with files to the given one (backwards first, then forwards).
pub(crate) fn nearest_file_month(months: &BTreeSet<String>, year: i32, month: u32) -> Option<(i32, u32)> {
    for d in 0..1200 {
        let back = shift_month(year, month, -d);
        if months.contains(&month_key(back.0, back.1)) {
            return Some(back);
        }
        let forward = shift_month(year, month, d);
        if months.contains(&month_key(forward.0, forward.1)) {
            return Some(forward);
        }
    }
    None
}

/// A calendar cell: the card tone with a 1 px line while the cell holds files, the accent fill and
/// a 1 px accent frame while it is picked (the month, the day), nothing while it is empty — so the
/// archive's shape is visible without reading the numbers (M22.5). Returns the palette of the
/// frame, because the number, the counter and the bar inside are drawn in its tones.
pub(crate) fn cal_cell(ui: &egui::Ui, rect: egui::Rect, radius: f32, has_files: bool, picked: bool) -> Theme {
    let th = theme(ui);
    let corners = egui::CornerRadius::same(radius as u8);
    let (fill, stroke) = if picked {
        (th.accent_soft, egui::Stroke::new(1.0, th.accent))
    } else if has_files {
        (th.card, egui::Stroke::new(1.0, th.border))
    } else {
        // An empty cell keeps the panel tone instead of vanishing: the month stays a grid, and the
        // gaps of the archive are seen instead of searched for.
        (th.panel, egui::Stroke::NONE)
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, corners, fill);
    }
    if stroke != egui::Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, corners, stroke, egui::StrokeKind::Inside);
    }
    th
}

/// A card of the year or the month layer (M25.10): the mono lead, the name beside it, the counter
/// at the right edge, the first snapshot as a cover fitted whole, a volume bar against the fullest
/// card of the layer and the size at the right. One helper for both layers, so they cannot drift.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_arch_card(
    ui: &egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells,
    items: &[db::FileRow],
    rect: egui::Rect,
    lead: &str,
    name: &str,
    count: usize,
    bytes: i64,
    first: Option<usize>,
    selected: bool,
    busiest: usize,
    lang: i18n::Lang,
) {
    let th = cal_cell(ui, rect.shrink(1.0), RADIUS_CARD, count > 0, selected);
    let r = rect.shrink(1.0);
    let pad = 8.0;
    // The lead is the mono index of a month ("01"); a year has none and its name starts at the edge.
    let name_x = if lead.is_empty() {
        r.left() + pad
    } else {
        ui.painter().text(
            egui::pos2(r.left() + pad, r.top() + 6.0),
            egui::Align2::LEFT_TOP,
            lead,
            egui::FontId::monospace(10.0),
            th.text_dim,
        );
        r.left() + pad + 18.0
    };
    // The counter keeps the right edge, so the name is cut to the room it leaves (M26.6): in a
    // 700 px window a month card is ~100 px wide and "September" used to run into its number.
    let count_color = if selected { th.accent } else { th.text_med };
    let count_galley = ui.painter().layout_no_wrap(
        format!("{count}"),
        egui::FontId::monospace(10.0),
        count_color,
    );
    let name_color = if selected {
        th.accent
    } else if count > 0 {
        th.text
    } else {
        th.text_dim
    };
    let name_room = (r.right() - pad - count_galley.size().x - 6.0 - name_x).max(12.0);
    let name_galley = caption_name(
        ui,
        name,
        egui::FontId::proportional(12.0),
        name_color,
        name_room,
    );
    ui.painter()
        .galley(egui::pos2(name_x, r.top() + 4.0), name_galley, name_color);
    let count_x = r.right() - pad - count_galley.size().x;
    ui.painter()
        .galley(egui::pos2(count_x, r.top() + 5.0), count_galley, count_color);
    // The cover: the first snapshot of the cell, fitted whole — a preview is never cropped.
    let cover = egui::Rect::from_min_max(
        egui::pos2(r.left() + pad, r.top() + 23.0),
        egui::pos2(r.right() - pad, r.bottom() - 17.0),
    );
    if cover.height() > 8.0 {
        ui.painter()
            .rect_filled(cover, egui::CornerRadius::same(RADIUS_CTRL as u8), th.canvas);
        if let Some(i) = first {
            paint_thumb(ui, ctx, cells, &items[i], cover);
        }
    }
    // The footer: the volume at the left edge and the size at the right one.
    let bar = egui::Rect::from_min_size(
        egui::pos2(r.left() + pad, r.bottom() - 9.0),
        egui::vec2(44.0, 4.0),
    );
    if count > 0 && busiest > 0 {
        cal_bar(ui, bar, count as f32 / busiest as f32);
        ui.painter().text(
            egui::pos2(r.right() - pad, r.bottom() - 5.0),
            egui::Align2::RIGHT_BOTTOM,
            db::human_in(lang, bytes),
            egui::FontId::monospace(10.0),
            th.text_dim,
        );
    }
}

/// The Mondays of the weeks that touch the month (M25.11): 4–6 of them, the first may start in the
/// previous month and the last may end in the next one.
pub(crate) fn weeks_of_month(year: i32, month: u32) -> Vec<chrono::NaiveDate> {
    let Some(first) = chrono::NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let last = first + chrono::Duration::days(days_in_month(year, month) as i64 - 1);
    let mut out = Vec::new();
    let mut monday = monday_of(first);
    while monday <= last {
        out.push(monday);
        monday += chrono::Duration::days(7);
    }
    out
}

/// The label of a week tile (M25.11): "12–18 May" inside one month, "28 Apr – 4 May" across two.
pub(crate) fn week_range(lang: i18n::Lang, monday: chrono::NaiveDate) -> String {
    let sunday = monday + chrono::Duration::days(6);
    if monday.month() == sunday.month() {
        format!(
            "{}–{} {}",
            monday.day(),
            sunday.day(),
            i18n::month_name(lang, monday.month() as usize)
        )
    } else {
        format!(
            "{} {} – {} {}",
            monday.day(),
            i18n::month_name(lang, monday.month() as usize),
            sunday.day(),
            i18n::month_name(lang, sunday.month() as usize)
        )
    }
}

/// The first and the last year that have files: "2024-05" keys of the calendar's month set
/// (M25.10). The years layer's arrows step inside this range, never into an empty year.
pub(crate) fn year_bounds(months: &BTreeSet<String>) -> (Option<i32>, Option<i32>) {
    let mut first: Option<i32> = None;
    let mut last: Option<i32> = None;
    for key in months {
        let Some(year) = key.get(0..4).and_then(|y| y.parse::<i32>().ok()) else {
            continue;
        };
        first = Some(first.map_or(year, |f| f.min(year)));
        last = Some(last.map_or(year, |l| l.max(year)));
    }
    (first, last)
}

/// The volume of a calendar cell as a bar: the share of the fullest month of the year or the
/// fullest day of the month — the mock-up's 4 px strip under the cell.
pub(crate) fn cal_bar(ui: &egui::Ui, rect: egui::Rect, share: f32) {
    let th = theme(ui);
    let corners = egui::CornerRadius::same(2);
    ui.painter().rect_filled(rect, corners, th.field);
    let w = rect.width() * share.clamp(0.0, 1.0);
    if w >= 1.0 {
        let filled = egui::Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        ui.painter().rect_filled(filled, corners, th.accent);
    }
}

/// The title of a day: "Wed, 01.05.2024"; a key that is not a date is shown as it is.
pub(crate) fn day_title(lang: i18n::Lang, key: &str) -> String {
    match parse_date(key) {
        Some(d) => format!(
            "{}, {}",
            i18n::weekday(lang, d.weekday().num_days_from_monday() as usize),
            d.format("%d.%m.%Y")
        ),
        None => key.to_string(),
    }
}

/// The heading of a day: the date at 14 px and its facts at 11 px in the numeric family — the same
/// words as a month heading, so the calendar and the grid speak alike.
pub(crate) fn day_heading(ui: &mut egui::Ui, title: &str, files: usize, bytes: i64, lang: i18n::Lang) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).size(14.0).strong());
        let facts = i18n::fill(
            lang,
            "· {}, {}",
            &[i18n::count(lang, files, "file"), db::human_in(lang, bytes)],
        );
        ui.label(num(ui, facts, 11.0).color(dim(ui)));
    });
    ui.add_space(4.0);
}
/// The state and the data every layer of the calendar draws from.
pub(crate) struct CalCtx<'a> {
    pub items: &'a [FileRow],
    pub by_day: &'a BTreeMap<String, Vec<usize>>,
    pub months: &'a BTreeSet<String>,
    pub lang: Lang,
    pub year: &'a mut i32,
    pub month: &'a mut u32,
    pub day: &'a mut Option<String>,
    pub scale: &'a mut CalScale,
    pub week: &'a mut chrono::NaiveDate,
}

/// The body of the Calendar screen. The layer and the picked day come in and go out: the frame
/// writes them back to `App` once the tiles release their borrows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn calendar_body(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cells: &mut Cells<'_>,
    items: &[FileRow],
    visible: &[usize],
    lang: Lang,
    mut cal_year: i32,
    mut cal_month: u32,
    mut cal_day: Option<String>,
    mut cal_scale: CalScale,
    mut cal_week: chrono::NaiveDate,
) -> (i32, u32, Option<String>, CalScale, chrono::NaiveDate) {
    egui::ScrollArea::vertical()
        .id_salt("calendar-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
                        let mut by_day: std::collections::BTreeMap<String, Vec<usize>> =
                            std::collections::BTreeMap::new();
                        for &i in visible {
                            let k = items[i]
                                .taken_at
                                .as_deref()
                                .map(|d| d.chars().take(10).collect::<String>())
                                .unwrap_or_else(|| "no date".into());
                            by_day.entry(k).or_default().push(i);
                        }
                        let months: BTreeSet<String> = by_day
                            .keys()
                            .filter(|k| k.as_str() != "no date")
                            .map(|d| d.chars().take(7).collect())
                            .collect();
            let mut cal = CalCtx {
                items,
                by_day: &by_day,
                months: &months,
                lang,
                year: &mut cal_year,
                month: &mut cal_month,
                day: &mut cal_day,
                scale: &mut cal_scale,
                week: &mut cal_week,
            };
            calendar_header(ui, &mut cal);
            calendar_layers(ui, ctx, cells, &mut cal);
            photos_section(ui, ctx, cells, &cal);
        });
    (cal_year, cal_month, cal_day, cal_scale, cal_week)
}

/// The tabs of the layers, the arrows of the period and the title of the open layer.
#[allow(unused_mut, unused_variables, unused_assignments)]
fn calendar_header(ui: &mut egui::Ui, cal: &mut CalCtx<'_>) {
    let lang = cal.lang;
    let months = cal.months;
    let by_day = cal.by_day;
    let mut cal_year = *cal.year;
    let mut cal_month = *cal.month;
    let mut cal_day = cal.day.clone();
    let mut cal_scale = *cal.scale;
    let mut cal_week = *cal.week;
                        // The calendar layers: year → month → week → day. The tabs go back up, a double click
                        // on a cell goes one layer down.
                        ui.horizontal(|ui| {
                            for (scale, label) in [
                                (CalScale::Year, "Year"),
                                (CalScale::Month, "Month"),
                                (CalScale::Week, "Week"),
                                (CalScale::Day, "Day"),
                            ] {
                                if ui
                                    .selectable_label(cal_scale == scale, t(lang, label))
                                    .clicked()
                                {
                                    // The selected day is the anchor: the month and the week open where it lies.
                                    if let Some(d) = cal_day.as_deref().and_then(parse_date) {
                                        cal_year = d.year();
                                        cal_month = d.month();
                                        cal_week = monday_of(d);
                                    }
                                    // In "Day" without a selected day we show today if it is in the open month, otherwise
                                    // the first day of it.
                                    if scale == CalScale::Day && cal_day.is_none() {
                                        let today = chrono::Local::now().date_naive();
                                        let d = if today.year() == cal_year
                                            && today.month() == cal_month
                                        {
                                            today
                                        } else {
                                            chrono::NaiveDate::from_ymd_opt(
                                                cal_year, cal_month, 1,
                                            )
                                            .unwrap_or(today)
                                        };
                                        cal_day = Some(d.format("%Y-%m-%d").to_string());
                                        cal_week = monday_of(d);
                                    }
                                    cal_scale = scale;
                                }
                            }
                            if word_button(ui, Icon::CalendarToday, t(lang, "Today")).clicked() {
                                let today = chrono::Local::now().date_naive();
                                cal_year = today.year();
                                cal_month = today.month();
                                cal_week = monday_of(today);
                                // On the "Day" layer today is a choice, not a reset.
                                cal_day = if cal_scale == CalScale::Day {
                                    Some(today.format("%Y-%m-%d").to_string())
                                } else {
                                    None
                                };
                                if cal_scale == CalScale::Year {
                                    cal_scale = CalScale::Month;
                                }
                            }
                        });

                        let mut nav = 0i32;
                        ui.horizontal(|ui| {
                            let prev_label = match cal_scale {
                                CalScale::Year => "previous year",
                                CalScale::Month => "previous month with files",
                                CalScale::Week => "previous week",
                                CalScale::Day => "previous day",
                            };
                            let next_label = match cal_scale {
                                CalScale::Year => "next year",
                                CalScale::Month => "next month with files",
                                CalScale::Week => "next week",
                                CalScale::Day => "next day",
                            };
                            // The arrows step by the layer's own unit (M25.10): a year on the
                            // years layer, a month with files on the months layer.
                            let (first_year, last_year) = year_bounds(months);
                            let prev_enabled = match cal_scale {
                                CalScale::Year => first_year.is_some_and(|y| cal_year > y),
                                CalScale::Week | CalScale::Day => true,
                                CalScale::Month => {
                                    shift_to_file_month(months, cal_year, cal_month, -1).is_some()
                                }
                            };
                            let next_enabled = match cal_scale {
                                CalScale::Year => last_year.is_some_and(|y| cal_year < y),
                                CalScale::Week | CalScale::Day => true,
                                CalScale::Month => {
                                    shift_to_file_month(months, cal_year, cal_month, 1).is_some()
                                }
                            };
                            if ui
                                .add_enabled(
                                    prev_enabled,
                                    WordButton::new(Icon::ChevronLeft, ""),
                                )
                                .on_hover_text(t(lang, prev_label))
                                .clicked()
                            {
                                nav = -1;
                            }
                            let title = match cal_scale {
                                CalScale::Year => t(lang, "the years of the archive").to_string(),
                                CalScale::Month => format!("{cal_year}"),
                                CalScale::Week => format!(
                                    "{} {}",
                                    i18n::month_name(lang, cal_month as usize),
                                    cal_year
                                ),
                                CalScale::Day => week_range(lang, cal_week),
                            };
                            ui.heading(title);
                            if ui
                                .add_enabled(
                                    next_enabled,
                                    WordButton::new(Icon::ChevronRight, ""),
                                )
                                .on_hover_text(t(lang, next_label))
                                .clicked()
                            {
                                nav = 1;
                            }
                        });
                        if nav != 0 {
                            match cal_scale {
                                CalScale::Year => {
                                    let (first_year, last_year) = year_bounds(months);
                                    let lo = first_year.unwrap_or(1900);
                                    let hi = last_year.unwrap_or(2199);
                                    cal_year = (cal_year + nav).clamp(lo, hi);
                                    cal_day = None;
                                }
                                CalScale::Month => {
                                    let target = if nav < 0 {
                                        shift_to_file_month(months, cal_year, cal_month, -1)
                                    } else {
                                        shift_to_file_month(months, cal_year, cal_month, 1)
                                    };
                                    if let Some((y, m)) = target {
                                        cal_year = y;
                                        cal_month = m;
                                        cal_day = None;
                                    }
                                }
                                CalScale::Week => {
                                    cal_week += chrono::Duration::days(7 * nav as i64);
                                    cal_year = cal_week.year();
                                    cal_month = cal_week.month();
                                    cal_day = None;
                                }
                                CalScale::Day => {
                                    let d = cal_day
                                        .as_deref()
                                        .and_then(parse_date)
                                        .unwrap_or_else(|| chrono::Local::now().date_naive());
                                    let d = d + chrono::Duration::days(nav as i64);
                                    cal_day = Some(d.format("%Y-%m-%d").to_string());
                                    cal_week = monday_of(d);
                                    cal_year = d.year();
                                    cal_month = d.month();
                                }
                            }
                        }
    *cal.year = cal_year;
    *cal.month = cal_month;
    *cal.day = cal_day;
    *cal.scale = cal_scale;
    *cal.week = cal_week;
}

/// The photos of the picked period under the tiles (M25.12): the same cell view as the grid,
/// above a heading in the words of a month heading.
#[allow(unused_mut, unused_variables, unused_assignments)]
fn photos_section(ui: &mut egui::Ui, ctx: &egui::Context, cells: &mut Cells<'_>, cal: &CalCtx<'_>) {
    let lang = cal.lang;
    let items = cal.items;
    let by_day = cal.by_day;
    let cal_scale = *cal.scale;
    let cal_day = cal.day.clone();
    let cal_year = *cal.year;
    let cal_month = *cal.month;
    let cal_week = *cal.week;
                        // The photos of the picked period under the tiles (M25.12): the same cell
                        // view as the grid, above a heading in the words of a month heading.
                        let mut period: Vec<usize> = Vec::new();
                        let title = match cal_scale {
                            CalScale::Year => {
                                let prefix = format!("{cal_year:04}-");
                                for (day, ids) in by_day {
                                    if day.starts_with(&prefix) {
                                        period.extend(ids);
                                    }
                                }
                                format!("{cal_year}")
                            }
                            CalScale::Month => {
                                let prefix = format!("{cal_year:04}-{cal_month:02}-");
                                for (day, ids) in by_day {
                                    if day.starts_with(&prefix) {
                                        period.extend(ids);
                                    }
                                }
                                format!(
                                    "{} {}",
                                    i18n::month_name(lang, cal_month as usize),
                                    cal_year
                                )
                            }
                            CalScale::Week => {
                                for d in 0..7i64 {
                                    let key = (cal_week + chrono::Duration::days(d))
                                        .format("%Y-%m-%d")
                                        .to_string();
                                    if let Some(ids) = by_day.get(&key) {
                                        period.extend(ids);
                                    }
                                }
                                week_range(lang, cal_week)
                            }
                            CalScale::Day => {
                                let day = cal_day.clone().unwrap_or_else(|| {
                                    chrono::Local::now()
                                        .date_naive()
                                        .format("%Y-%m-%d")
                                        .to_string()
                                });
                                if let Some(ids) = by_day.get(&day) {
                                    period.extend(ids);
                                }
                                day_title(lang, &day)
                            }
                        };
                        hairline(ui);
                        ui.add_space(8.0);
                        if period.is_empty() {
                            ui.label(t(lang, "No files in this period."));
                        } else {
                            let bytes: i64 = period.iter().map(|&i| items[i].size).sum();
                            day_heading(ui, &title, period.len(), bytes, lang);
                            // Within one day the date is the same on every caption, so the day
                            // layer shows the time instead (M22.5's rule kept for the new list).
                            cells.time_only = cal_scale == CalScale::Day;
                            let row: Vec<&FileRow> =
                                period.iter().map(|&i| &items[i]).collect();
                            draw_files(ui, ctx, cells, &row);
                            cells.time_only = false;
                        }
                        if let Some(idxs) = by_day.get("no date") {
                            hairline(ui);
                            ui.add_space(8.0);
                            egui::CollapsingHeader::new(i18n::fill(lang, "No date — {} files", &[idxs.len().to_string()]))
                            .id_salt("no-date")
                            .show(ui, |ui| {
                                let row: Vec<&FileRow> =
                                    idxs.iter().map(|&i| &items[i]).collect();
                                draw_files(ui, ctx, cells, &row);
                            });
}
}
