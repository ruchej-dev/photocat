//! The tests of the calendar with its layers (M27.6).

use super::*;

/// The M22.5 measurement on the real corpus: how much a calendar frame costs in the year and the
/// month layers, and that the year layer fits a 1240×840 window. `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
/// cargo test --release -- --ignored calendar_measurement --nocapture`.
#[test]
#[ignore]
fn calendar_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut frame = eframe::Frame::_new_kittest();
    let size = egui::vec2(1240.0, 840.0);
    app.view = View::Calendar;
    fn drive(
        app: &mut App,
        ctx: &egui::Context,
        frame: &mut eframe::Frame,
        size: egui::Vec2,
        t: f64,
    ) -> f32 {
        let raw = egui::RawInput {
            time: Some(t),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let start = Instant::now();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, frame));
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        out.drop_without_applying_deltas();
        ms
    }
    let mut t = 0.0_f64;
    for (scale, word) in [
        (CalScale::Year, "years"),
        (CalScale::Month, "months"),
        (CalScale::Week, "weeks"),
        (CalScale::Day, "days"),
    ] {
        app.cal_scale = scale;
        for _ in 0..4 {
            drive(&mut app, &ctx, &mut frame, size, t);
            t += 1.0 / 60.0;
        }
        let mut times = Vec::new();
        for _ in 0..16 {
            times.push(drive(&mut app, &ctx, &mut frame, size, t));
            t += 1.0 / 60.0;
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
        println!(
            "corpus {n} files, {word} layer: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
            p(0.50),
            1000.0 / p(0.50),
            p(0.95),
            p(0.99)
        );
    }
    // The years layer fits a 1240×840 window: its last year card is on the screen.
    app.cal_scale = CalScale::Year;
    let drawn = window_layout(&mut app, &ctx, size);
    let years = app.year_counts();
    let last_year = years.last().map(|(y, _)| y.clone()).unwrap_or_default();
    let last = drawn
        .iter()
        .find(|(text, _)| text == &last_year)
        .map(|(_, pos)| *pos);
    println!(
        "{} files, {} years; the oldest card “{last_year}” at {last:?} in a 1240×840 window",
        app.items.len(),
        years.len()
    );
}

/// M21.4b, M25.10: the calendar is translated completely — the four layer tabs, the years and
/// the months of the two upper layers, the weekdays of the week layer and the facts of each.
#[test]
fn english_translates_the_calendar() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-calendar-i18n.db",
    ));
    let mut may = file_row(1, "image", "may.jpg");
    may.taken_at = Some("2024-05-01T09:10".into());
    app.items = vec![may];
    app.settings.lang = i18n::Lang::En;
    app.view = View::Calendar;
    app.cal_year = 2024;
    app.cal_month = 5;
    let ctx = egui::Context::default();
    // The years layer: its tabs, its heading and the year card.
    app.cal_scale = CalScale::Year;
    let texts = window_frame(&mut app, &ctx);
    for needle in [
        "Year",
        "Month",
        "Week",
        "Day",
        "Today",
        "the years of the archive",
        "2024",
        "1 year · 1 file · 1 B",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}”: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|t| t == "THE YEARS OF THE ARCHIVE"),
        "the caps heading of the years layer is not translated: {texts:?}"
    );
    // The month layer: the twelve cards of the picked year.
    app.cal_scale = CalScale::Month;
    let texts = window_frame(&mut app, &ctx);
    for needle in [
        "12 MONTHS OF 2024",
        "1 file in the year · 1 B",
        "May",
        "2024",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}” in the month layer: {texts:?}"
        );
    }
    // The week layer: its tiles with the date ranges.
    app.cal_scale = CalScale::Week;
    app.cal_week =
        super::monday_of(chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"));
    let texts = window_frame(&mut app, &ctx);
    for needle in ["May 2024", "29 April – 5 May"] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}” in the week layer: {texts:?}"
        );
    }
    // The day layer: the weekday names of the seven days of the picked week.
    app.cal_scale = CalScale::Day;
    let texts = window_frame(&mut app, &ctx);
    for needle in ["Mon", "Sun"] {
        assert!(
            texts.iter().any(|t| t == needle),
            "no weekday “{needle}”: {texts:?}"
        );
    }
    for ru in [
        "Год",
        "Месяц",
        "Неделя",
        "День",
        "Сегодня",
        "Пн",
        "Вс",
        "мая",
        "годы архива",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
}

#[test]
fn months_page_across_year_boundaries() {
    assert_eq!(shift_month(2024, 12, 1), (2025, 1));
    assert_eq!(shift_month(2024, 1, -1), (2023, 12));
    assert_eq!(shift_month(2024, 5, 0), (2024, 5));
}

#[test]
fn the_month_length_respects_a_leap_year() {
    assert_eq!(days_in_month(2024, 2), 29);
    assert_eq!(days_in_month(2023, 2), 28);
    assert_eq!(days_in_month(2024, 5), 31);
}

#[test]
fn empty_months_are_skipped_when_paging() {
    let m = months(&["2024-01", "2024-05", "2024-09"]);
    assert_eq!(shift_to_file_month(&m, 2024, 1, 1), Some((2024, 5)));
    assert_eq!(shift_to_file_month(&m, 2024, 5, -1), Some((2024, 1)));
    assert_eq!(shift_to_file_month(&m, 2024, 5, 1), Some((2024, 9)));
    assert_eq!(shift_to_file_month(&m, 2024, 9, 1), None);
    assert_eq!(shift_to_file_month(&m, 2024, 1, -1), None);
    assert_eq!(shift_to_file_month(&months(&[]), 2024, 5, 1), None);
}

#[test]
fn today_jumps_to_the_nearest_month_with_files() {
    let m = months(&["2024-01", "2024-07"]);
    assert_eq!(nearest_file_month(&m, 2024, 3), Some((2024, 1)));
    assert_eq!(nearest_file_month(&m, 2024, 6), Some((2024, 7)));
    assert_eq!(nearest_file_month(&months(&[]), 2024, 3), None);
}

#[test]
fn the_date_from_a_string_and_the_monday_of_the_week() {
    let d = parse_date("2024-05-15T12:30:00").unwrap();
    assert_eq!(d.to_string(), "2024-05-15");
    assert_eq!(monday_of(d).to_string(), "2024-05-13");
    assert!(parse_date("no date").is_none());
    assert!(parse_date("2024-13-40").is_none());
}

#[test]
fn the_calendar_week_starts_on_monday() {
    assert_eq!(first_weekday_monday(2024, 1), 0); // 1 January 2024 is a Monday
    assert_eq!(first_weekday_monday(2024, 5), 2); // 1 May 2024 is a Wednesday
}

#[test]
fn the_calendar_drills_down_to_a_day() {
    assert_eq!(CalScale::Year.deeper(), Some(CalScale::Month));
    assert_eq!(CalScale::Month.deeper(), Some(CalScale::Week));
    assert_eq!(CalScale::Week.deeper(), Some(CalScale::Day));
    assert_eq!(CalScale::Day.deeper(), None);
}

/// M22.5, M25.10: the month layer is 12 month cards, each with a counter and a size in mono
/// digits, and a line above them saying what the whole year holds. An empty month is drawn, so
/// the gaps of the archive are visible instead of hidden.
#[test]
fn the_month_layer_draws_twelve_months_with_counts_and_sizes() {
    let mut app = calendar_app();
    app.cal_scale = CalScale::Month;
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t == "12 MONTHS OF 2024"),
        "no year heading: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "3 files in the year · 6.0 KiB"),
        "no facts of the year: {texts:?}"
    );
    for month in ["January", "May", "December"] {
        assert!(
            texts.iter().any(|t| t == month),
            "no card “{month}”: {texts:?}"
        );
    }
    // The counter of May is two, the others are zero; the size of May is the sum of its files.
    // Both are painted as plain numbers, so their presence is what is checked.
    assert!(
        texts.iter().filter(|t| *t == "2").count() >= 1,
        "no counter on the May card: {texts:?}"
    );
    assert!(
        texts.iter().filter(|t| *t == "0").count() >= 10,
        "an empty month lost its zero counter: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "5.0 KiB") && texts.iter().any(|t| t == "1.0 KiB"),
        "no size under the month cards: {texts:?}"
    );
}

/// M25.11: the week tiles cover the picked month exactly once, and there are 4–6 of them.
#[test]
fn the_week_tiles_cover_the_month_exactly_once() {
    use chrono::Datelike;
    for (year, month, weeks) in [(2024, 5u32, 5usize), (2024, 2, 5), (2023, 1, 6)] {
        let tiles = super::weeks_of_month(year, month);
        assert_eq!(
            tiles.len(),
            weeks,
            "{month}/{year} has {} weeks",
            tiles.len()
        );
        assert!((4..=6).contains(&tiles.len()), "not 4–6 weeks");
        let mut seen = std::collections::HashSet::new();
        for monday in &tiles {
            for d in 0..7i64 {
                let day = *monday + chrono::Duration::days(d);
                if day.year() == year && day.month() == month {
                    assert!(
                        seen.insert(day.day()),
                        "the {day} of {month}/{year} is in two tiles"
                    );
                }
            }
        }
        let month_len = super::days_in_month(year, month) as usize;
        assert_eq!(seen.len(), month_len, "a day of the month is in no tile");
    }
}

/// M25.11: the day layer is the seven days Monday–Sunday of the picked week; a click (or a
/// double click that ends the drill-down) puts the photos of that day below.
#[test]
fn the_day_layer_shows_the_week_and_opens_a_day_below() {
    let mut app = calendar_app();
    app.cal_scale = CalScale::Day;
    app.cal_week =
        super::monday_of(chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"));
    app.cal_day = None;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 1100.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    for day in ["Mon", "Tue", "Sun"] {
        assert!(
            texts.iter().any(|t| t == day),
            "no weekday “{day}”: {texts:?}"
        );
    }
    for date in ["29.04", "01.05", "05.05"] {
        assert!(
            texts.iter().any(|t| t == date),
            "no date “{date}”: {texts:?}"
        );
    }
    assert_eq!(texts.iter().filter(|t| *t == "Mon").count(), 1, "{texts:?}");
    // A click on the 1st of May opens its two photos below.
    let rects = window_word_rects_at(&mut app, &ctx, size);
    let cell = rects
        .iter()
        .find(|(text, _)| text == "01.05")
        .expect("the 1st of May is drawn")
        .1;
    click_at(
        &mut app,
        &ctx,
        egui::pos2(cell.left() + 8.0, cell.center().y),
    );
    assert_eq!(app.cal_day.as_deref(), Some("2024-05-01"));
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
        texts.iter().any(|t| t == "· 2 files, 5.0 KiB"),
        "the photos of the day do not appear below: {texts:?}"
    );
}

/// M25.10: the years layer draws the archive's years, newest first, one card each; a click picks
/// a year and a double click opens its months.
#[test]
fn the_years_layer_draws_the_archive_years_and_drills_on_a_double_click() {
    let mut app = calendar_app();
    let mut middle = file_row(4, "image", "middle.jpg");
    middle.taken_at = Some("2023-03-01T10:00".into());
    app.items.push(middle);
    let mut older = file_row(5, "image", "old.jpg");
    older.taken_at = Some("2022-03-01T10:00".into());
    app.items.push(older);
    app.cal_scale = CalScale::Year;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let drawn = window_layout(&mut app, &ctx, size);
    let pos = |needle: &str| {
        drawn
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, pos)| *pos)
            .unwrap_or_else(|| panic!("“{needle}” is not drawn: {drawn:?}"))
    };
    // Three years, the newest first: on the same row, left to right 2024, 2023, 2022.
    assert!(
        pos("2024").x < pos("2023").x,
        "2024 is not first: {drawn:?}"
    );
    assert!(
        pos("2023").x < pos("2022").x,
        "2023 is not second: {drawn:?}"
    );
    assert_eq!(pos("2024").y, pos("2022").y, "the cards are not in one row");
    let texts: Vec<&str> = drawn.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        texts.iter().any(|t| t.contains("3 years")),
        "the layer does not count its years: {texts:?}"
    );
    // A click picks the year, a double click opens its months.
    let rects = window_word_rects_at(&mut app, &ctx, size);
    let card = rects
        .iter()
        .find(|(text, rect)| text == "2023" && rect.center().x >= super::LEFT_W)
        .expect("the 2023 card is drawn")
        .1;
    click_at(&mut app, &ctx, card.center());
    assert_eq!(app.cal_year, 2023, "the click does not pick the year");
    click_at(&mut app, &ctx, card.center());
    assert_eq!(
        app.cal_scale,
        CalScale::Month,
        "the double click does not open the months"
    );
    assert_eq!(app.cal_year, 2023);
}

/// M22.5: the picked month carries the accent frame and no other card does; the frame is 1 px of
/// the palette accent, not the blue of the old calendar.
#[test]
fn the_picked_month_and_day_are_framed_in_the_accent() {
    let mut app = calendar_app();
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let accent = super::DARK.accent;
    let framed = |app: &mut App| -> Vec<egui::Rect> {
        window_strokes(app, &ctx, size)
            .into_iter()
            .filter(|(r, s)| {
                s.color == accent
                    && (s.width - 1.0).abs() < 0.01
                    && r.left() > super::LEFT_W
                    && r.top() > super::TOP_H + 8.0
            })
            .map(|(r, _)| r)
            .collect()
    };
    // The years layer frames the picked year and nothing else.
    app.cal_scale = CalScale::Year;
    app.cal_year = 2024;
    let year_frames = framed(&mut app);
    assert_eq!(year_frames.len(), 1, "one picked year, not {year_frames:?}");
    // The month layer frames the picked month and nothing else.
    app.cal_scale = CalScale::Month;
    app.cal_month = 5;
    let month_frames = framed(&mut app);
    assert_eq!(
        month_frames.len(),
        1,
        "one picked month, not {month_frames:?}"
    );
    // The week layer frames the picked day, a day cell and not a card.
    app.cal_scale = CalScale::Week;
    app.cal_day = Some("2024-05-01".into());
    app.cal_week =
        super::monday_of(chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"));
    let day_frames = framed(&mut app);
    assert_eq!(day_frames.len(), 1, "one picked day, not {day_frames:?}");
    assert!(
        day_frames[0].width() > 60.0 && day_frames[0].height() > 80.0,
        "the framed day is a cell: {:?}",
        day_frames[0]
    );
}

/// M25.12: under the tiles of every layer stand exactly the files of its period, drawn by the
/// owner's cell view — the switch changes the drawing of every layer, not only of the grid.
#[test]
fn the_calendar_photos_are_exactly_the_periods() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-cal-periods.db",
    ));
    let names = ["a.jpg", "b.jpg", "c.jpg", "d.jpg"];
    let months = [
        "2024-05-01T10:00",
        "2024-05-02T10:00",
        "2024-04-30T10:00",
        "2023-06-01T10:00",
    ];
    app.items = names
        .iter()
        .zip(months)
        .enumerate()
        .map(|(i, (name, at))| {
            let mut r = file_row(i as i64 + 1, "image", name);
            r.taken_at = Some(at.into());
            r
        })
        .collect();
    app.settings.lang = i18n::Lang::En;
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    app.view = View::Calendar;
    app.cal_year = 2024;
    app.cal_month = 5;
    app.cal_week =
        super::monday_of(chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"));
    app.cal_day = Some("2024-05-01".into());
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 1200.0);
    for (scale, expected) in [
        (CalScale::Year, vec!["a.jpg", "b.jpg", "c.jpg"]),
        (CalScale::Month, vec!["a.jpg", "b.jpg"]),
        (CalScale::Week, vec!["a.jpg", "b.jpg", "c.jpg"]),
        (CalScale::Day, vec!["a.jpg"]),
    ] {
        for style in [db::CellStyle::List, db::CellStyle::Tiles] {
            app.cal_scale = scale;
            app.settings.cell_style = style;
            let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
            let drawn: Vec<&str> = names
                .iter()
                .copied()
                .filter(|n| texts.iter().any(|t| t == n))
                .collect();
            assert_eq!(
                drawn, expected,
                "{scale:?} in {style:?} does not hold exactly its period: {texts:?}"
            );
            // The list draws "date · size" in one row; the tile caption keeps the date only.
            // The day layer lists the time, because the date is the same on every row.
            let row = if scale == CalScale::Day {
                "10:00 · 1 B"
            } else {
                "2024-05-01 10:00 · 1 B"
            };
            let meta = texts.iter().any(|t| t == row);
            assert_eq!(
                meta,
                style == db::CellStyle::List,
                "the cell view does not change {scale:?}: {texts:?}"
            );
        }
    }
}

/// M25.12: on the day layer the photos of the day follow the tiles in the owner's cell view —
/// the list shows the time instead of the repeated date, above the day's heading.
#[test]
fn the_day_layer_shows_the_photos_of_the_day_in_the_cell_view() {
    let mut app = calendar_app();
    app.cal_scale = CalScale::Day;
    app.cal_day = Some("2024-05-01".into());
    app.cal_week =
        super::monday_of(chrono::NaiveDate::from_ymd_opt(2024, 5, 1).expect("a valid date"));
    app.settings.cell_style = db::CellStyle::List;
    let ctx = egui::Context::default();
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1200.0));
    assert!(
        texts.iter().any(|t| t == "Wed, 01.05.2024"),
        "no heading of the day: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "· 2 files, 5.0 KiB"),
        "no facts of the day: {texts:?}"
    );
    for needle in [
        "09:10 · 2.0 KiB",
        "14:23 · 3.0 KiB",
        "breakfast.jpg",
        "walk.jpg",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "no row “{needle}” in the day list: {texts:?}"
        );
    }
    // The full date would repeat on every row of one day; the time is what tells them apart.
    assert!(
        !texts.iter().any(|t| t.contains("2024-05-01 09:10")),
        "the day list repeats the date: {texts:?}"
    );
    // The same files in the tile view are the same period, drawn by the same `draw_files`.
    app.settings.cell_style = db::CellStyle::Tiles;
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1200.0));
    assert!(
        texts.iter().any(|t| t == "breakfast.jpg") && texts.iter().any(|t| t == "walk.jpg"),
        "the tile view lost the day's photos: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "09:10 · 2.0 KiB"),
        "the tile view still draws the list rows: {texts:?}"
    );
    // A day without files says so instead of drawing an empty list.
    app.cal_day = Some("2024-05-03".into());
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1200.0));
    assert!(
        texts.iter().any(|t| t == "No files in this period."),
        "an empty day is silent: {texts:?}"
    );
}

/// M25.10: an empty year is a stop on the way, not a dead end: the button names the nearest
/// month that has files (backwards first, as `nearest_file_month`).
#[test]
fn an_empty_year_offers_the_nearest_month_with_files() {
    let mut app = calendar_app();
    app.cal_scale = CalScale::Month;
    app.cal_year = 2023;
    app.cal_month = 6;
    app.cal_day = None;
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t == "No files in this year."),
        "no message of an empty year: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Go to April 2024"),
        "the way out of an empty year is not named: {texts:?}"
    );
}
