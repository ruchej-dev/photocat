//! The tests of the top strip, the left panel, the ribbon, the selection bar and the status line (M27.6).

use super::*;

/// M26.4: the top strip is exactly `TOP_H` logical points at every `pixels_per_point`, and no
/// child may raise it. The regression: the search well and the "Tiles" pill filled the available
/// height, so every pass row a running job added was kept for good — on the owner's Windows
/// build the strip ended up twice the design (the screenshot of 2026-11-26).
#[test]
fn the_top_strip_is_top_h_at_every_scale_and_never_ratchets() {
    use super::{LEFT_W, PILL_H, SEARCH_H, SEARCH_MAX_W, TOP_H};
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-top-strip.db"));
    app.settings.lang = i18n::Lang::En;
    let size = egui::vec2(1240.0, 840.0);
    // One frame of the whole window at a given scale, with every filled rectangle.
    let fills = |app: &mut App, ppp: f32| -> Vec<(egui::Rect, egui::Color32)> {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(ppp);
        super::style(&ctx);
        let raw = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        let mut rects = Vec::new();
        // The panel remembers its size from the frame before, so the scale is measured after a
        // few frames of the same context; every frame but the last is thrown away.
        for pass in 0..4 {
            let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
            if pass == 3 {
                for c in &out.shapes {
                    collect_fills(&c.shape, &mut rects);
                }
            }
            out.drop_without_applying_deltas();
        }
        rects
    };
    // The band of the strip: the panel's own fill, the full window width.
    let band = |rects: &[(egui::Rect, egui::Color32)]| -> f32 {
        rects
            .iter()
            .find(|(r, _)| r.top() <= 0.5 && (r.width() - size.x).abs() < 1.0)
            .map(|(r, _)| r.height())
            .expect("the top strip is drawn")
    };
    // A child of the strip by its width and height: the well, the pill, the toggle, "Settings".
    let find = |rects: &[(egui::Rect, egui::Color32)], w: (f32, f32), h: (f32, f32)| {
        *rects
            .iter()
            .find(|(r, _)| {
                r.top() < TOP_H
                    && (w.0..=w.1).contains(&r.width())
                    && (h.0..=h.1).contains(&r.height())
            })
            .map(|(r, _)| r)
            .unwrap_or_else(|| panic!("a child of the strip is missing: {rects:?}"))
    };

    for ppp in [1.0_f32, 1.5, 2.0] {
        let f = fills(&mut app, ppp);
        let h = band(&f);
        assert!(
            (h - TOP_H).abs() < 0.01,
            "at {ppp} the strip is {h} px instead of {TOP_H}"
        );
        // The well, the pill, the details toggle and "Settings" keep their own heights, stand on
        // the one row in that order and do not touch each other.
        let well = find(
            &f,
            (SEARCH_MAX_W - 16.0, SEARCH_MAX_W + 16.0),
            (SEARCH_H, SEARCH_H),
        );
        let pill = find(&f, (100.0, 140.0), (PILL_H, PILL_H));
        let toggle = find(&f, (27.0, 29.0), (27.0, 29.0));
        let settings = find(&f, (60.0, 100.0), (PILL_H, PILL_H));
        assert!(
            well.right() < pill.left()
                && pill.right() < toggle.left()
                && toggle.right() < settings.left(),
            "at {ppp} the children of the strip overlap: well {well:?}, pill {pill:?}, \
                 toggle {toggle:?}, settings {settings:?}"
        );
        assert!(
            [well, pill, toggle, settings]
                .iter()
                .all(|r| r.top() >= 0.0 && r.bottom() <= TOP_H),
            "at {ppp} a child leaves the row: {well:?} {pill:?} {toggle:?} {settings:?}"
        );
        // The content panel begins right below the strip: no dead band.
        assert!(
            f.iter()
                .any(|(r, _)| (r.top() - TOP_H).abs() < 0.51 && r.left() >= LEFT_W - 0.5),
            "at {ppp} the content does not begin at {TOP_H} px: {:?}",
            f.iter()
                .filter(|(r, _)| r.top() < TOP_H + 4.0)
                .collect::<Vec<_>>()
        );
    }

    // A pass row adds height under the one row while it runs; when the pass ends the strip is
    // exactly `TOP_H` again — nothing ratchets.
    let _ = fills(&mut app, 1.0);
    app.progress = Some(std::sync::Arc::new(db::Progress::default()));
    let running = band(&fills(&mut app, 1.0));
    assert!(
        running > TOP_H + 10.0,
        "the pass row does not add height: {running} px"
    );
    app.progress = None;
    let after = band(&fills(&mut app, 1.0));
    assert!(
        (after - TOP_H).abs() < 0.01,
        "the strip stayed at {after} px after the pass instead of {TOP_H}"
    );
}

/// The M25.6 panel budget on the real corpus: the threshold is pinned above the scroll, the tag
/// cloud opens it, and the years follow; at the owner's 1021 px they are on screen too.
/// `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
/// cargo test --release -- --ignored panel_years_measurement --nocapture`.
#[test]
#[ignore]
fn panel_years_measurement() {
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    app.settings.lang = i18n::Lang::Ru;
    let years = app.year_counts();
    let cloud: Vec<&str> = years.iter().take(5).map(|(y, _)| y.as_str()).collect();
    assert_eq!(cloud.len(), 5, "the corpus needs at least five years");
    let ctx = egui::Context::default();
    for height in [840.0, 1021.0] {
        let size = egui::vec2(1240.0, height);
        let _ = window_layout(&mut app, &ctx, size);
        let drawn = window_layout(&mut app, &ctx, size);
        let at = |needle: &str| {
            drawn
                .iter()
                .rfind(|(text, pos)| text == needle && pos.x < super::LEFT_W)
                .map(|(_, pos)| *pos)
                .unwrap_or_else(|| panic!("“{needle}” is not drawn"))
        };
        let below = |needle: &str| {
            drawn
                .iter()
                .rfind(|(text, pos)| text == needle && pos.x < super::LEFT_W)
                .map(|(_, pos)| format!("{:.1}", pos.y))
                .unwrap_or_else(|| "below the strip".to_string())
        };
        let threshold = at("Порог фильтра");
        let tags = at("ТЕГИ");
        let strip = height - 28.0;
        let last_old = years.last().map(|(y, _)| y.as_str()).unwrap_or("");
        println!(
            "corpus: {n} files, {} years ({last_old}–{}), window 1240×{height:.0}; the pinned \
                 threshold at y {:.1}, the “Tags” heading at y {:.1}, the “Years” heading at y {}, \
                 the model block at y {}; the bottom strip at y {strip:.1}",
            years.len(),
            cloud[0],
            threshold.y,
            tags.y,
            below("ГОДЫ"),
            below("Модель ИИ")
        );
        assert!(threshold.y < strip, "the pinned threshold is off screen");
        assert!(tags.y < strip, "the cloud is off screen");
    }
    assert!(
        !window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0))
            .iter()
            .any(|(t, _)| t == "Сводка"),
        "the summary is still drawn"
    );
}

/// M21.4f: the left panel is translated completely — the model block, the text block and the summary.
/// The model titles, the tags and the paths are data and stay as they are.
#[test]
fn english_translates_the_left_panel() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-left-i18n.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    // An empty models folder: the block says "not downloaded" in both languages.
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 1100.0);
    window_frame_at(&mut app, &ctx, Vec::new(), size);
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    for want in [
        "AI model",
        "model not downloaded",
        "Filter threshold",
        // The two missing numbers are the counts of the filter chips (M25.4), not summary rows;
        // the summary itself is gone (M25.5). The text block moved to the settings (M25.13).
        "No date · 0",
        "No preview · 1",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}”: {texts:?}"
        );
    }
    for ru in [
        "Модель ИИ",
        "модель не скачана",
        "Настройки модели",
        "Текст на фото",
        "Сводка",
        "Файлов:",
        "Объём:",
        "Без даты ·",
        "Распознать документы",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
}

#[test]
fn the_chips_row_shows_the_selection_and_the_buttons() {
    let mut app = m17_app();
    app.picked = BTreeSet::from([1, 2]);
    app.selected = Some(2);
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t.starts_with("2 selected · ")),
        "the chips row shows the count and the size: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Select all (4)"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Clear selection"), "{texts:?}");
}

/// M22.3, M25.2: the year block of the left panel is a filter, not a decoration. The counts
/// come from the dates of the index, a click sets `year_filter` and a second click (or "all
/// years") clears it. A year without files is not in the list at all, and the year is a filter
/// of its own — the path/date field keeps its word.
#[test]
fn a_year_click_narrows_the_date_filter() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-years.db"));
    let dated = |id: i64, name: &str, at: &str| {
        let mut r = file_row(id, "image", name);
        r.taken_at = Some(at.into());
        r
    };
    let undated = |id: i64, name: &str| {
        let mut r = file_row(id, "image", name);
        r.taken_at = None;
        r
    };
    app.items = vec![
        dated(1, "a.jpg", "2024-05-01T08:00"),
        dated(2, "b.jpg", "2024-09-09T10:00"),
        dated(3, "c.jpg", "2023-01-01T09:00"),
        dated(4, "d.jpg", "2020-12-31T23:00"),
        undated(5, "undated.jpg"),
    ];
    let years = app.year_counts();
    let list: Vec<&str> = years.iter().map(|(y, _)| y.as_str()).collect();
    assert_eq!(list, ["2024", "2023", "2020"], "the newest first: {list:?}");
    assert_eq!(years[0].1, 2, "two files in 2024");
    // Every year of the index: the cloud takes the five newest and knows whether the rest
    // exists, so the count here is not cut (M25.2).
    app.items = (0..9)
        .map(|i| dated(i + 1, "x.jpg", &format!("{}-05-01T08:00", 2010 + i)))
        .collect();
    assert_eq!(app.year_counts().len(), 9);
    assert_eq!(app.year_counts()[0].0, "2018");
    assert_eq!(app.year_counts()[8].0, "2010");

    app.items = vec![
        dated(1, "a.jpg", "2024-05-01T08:00"),
        dated(2, "b.jpg", "2024-09-09T10:00"),
        dated(3, "c.jpg", "2023-01-01T09:00"),
        undated(5, "undated.jpg"),
    ];
    // A semantic search plus a year is a contradiction: the click drops the words.
    app.semantic_hits = Some(vec![1]);
    app.ocr_snippets.insert(1, "text".into());
    app.set_year(Some(super::YearPick::Year("2024".into())));
    assert_eq!(
        app.year_filter,
        Some(super::YearPick::Year("2024".into())),
        "the year has its own filter"
    );
    assert!(
        app.query.is_empty(),
        "the year no longer writes into the path field"
    );
    assert!(
        app.semantic_hits.is_none(),
        "the words are gone with the year"
    );
    assert!(app.ocr_snippets.is_empty());
    let visible: Vec<String> = app
        .filtered()
        .iter()
        .map(|&i| super::file_name(&app.items[i].path))
        .collect();
    assert_eq!(visible, ["a.jpg", "b.jpg"], "only 2024: {visible:?}");
    // A typed path word survives a year click: the two filters are independent (M25.3).
    app.query = "vacation".into();
    app.set_year(Some(super::YearPick::Year("2024".into())));
    assert_eq!(
        app.query, "vacation",
        "the typed word survives a year click"
    );
    app.query.clear();
    // The way back: the filter is empty again and every file is visible.
    app.set_year(None);
    assert!(app.query.is_empty());
    assert!(app.year_filter.is_none());
    assert_eq!(app.filtered().len(), 4, "all years are back");
}

/// M25.7: the two archive buttons explain themselves before a click — the pass reads only new
/// and changed files (path + size + mtime, `index::can_skip`) and never writes to the archive;
/// "Refresh" reads no file at all (`App::reload` only re-reads the DB). Both hints are in
/// `PAIRS` and read in Russian.
#[test]
fn the_two_archive_buttons_carry_their_hints() {
    for hint in [super::INDEX_HINT, super::REFRESH_HINT] {
        let ru = i18n::t(i18n::Lang::Ru, hint);
        assert_ne!(ru, hint, "the hint is not in PAIRS");
        assert!(
            ru.chars().any(|c| c.is_alphabetic() && !c.is_ascii()),
            "the hint is not translated: {ru}"
        );
        assert_eq!(i18n::t(i18n::Lang::En, hint), hint);
    }
    // The words and the code agree: the skip rule names the three keys, the pass claims the
    // cache only, and "Refresh" claims no file read.
    assert!(
        super::INDEX_HINT.contains("the path, the size and the modification time"),
        "the index hint does not name the skip rule"
    );
    assert!(
        super::INDEX_HINT.contains("never the archive"),
        "the index hint does not promise the archive is untouched"
    );
    assert!(
        super::REFRESH_HINT.contains("reads no file"),
        "the refresh hint does not promise a read-free pass"
    );
}

/// M25.3: the path word and the year are two filters with two chips and two "×", and the
/// field explains itself before a key is pressed: the text is a case-insensitive part of the
/// path or of the ISO date, and the content search lives in the top bar.
#[test]
fn the_path_word_and_the_year_are_two_filters_with_two_crosses() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-path-year.db"));
    let dated = |id: i64, path: &str, at: &str| {
        let mut r = file_row(id, "image", path);
        r.taken_at = Some(at.into());
        r
    };
    app.items = vec![
        dated(1, "trip-a.jpg", "2024-05-01T08:00"),
        dated(2, "vacation-b.jpg", "2023-06-01T08:00"),
        dated(3, "vacation-c.jpg", "2024-07-01T08:00"),
    ];
    app.settings.lang = i18n::Lang::En;
    app.query = "vacation".into();
    app.set_year(Some(super::YearPick::Year("2024".into())));
    let visible: Vec<String> = app
        .filtered()
        .iter()
        .map(|&i| super::file_name(&app.items[i].path))
        .collect();
    assert_eq!(
        visible,
        ["vacation-c.jpg"],
        "the word and the year apply together: {visible:?}"
    );
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let word = |app: &mut App, want: &str| {
        window_word_rects_at(app, &ctx, size)
            .into_iter()
            .find(|(text, _)| text == want)
            .unwrap_or_else(|| panic!("“{want}” is not drawn"))
            .1
    };
    let r = word(&mut app, "path/date: vacation ×");
    click_at(&mut app, &ctx, r.center());
    assert!(app.query.is_empty(), "the path chip removes the word");
    assert_eq!(
        app.year_filter,
        Some(super::YearPick::Year("2024".into())),
        "the year survives the word"
    );
    let r = word(&mut app, "year: 2024 ×");
    click_at(&mut app, &ctx, r.center());
    assert!(app.year_filter.is_none(), "the year chip removes the year");
    // The tooltip is in the table and reads in both languages.
    let ru = i18n::t(i18n::Lang::Ru, super::PATH_DATE_HINT);
    assert_ne!(ru, super::PATH_DATE_HINT, "the hint is not in PAIRS");
    assert!(
        ru.chars().any(|c| c.is_alphabetic() && !c.is_ascii()),
        "the hint is not translated: {ru}"
    );
    assert_eq!(
        i18n::t(i18n::Lang::En, super::PATH_DATE_HINT),
        super::PATH_DATE_HINT
    );
}

/// M25.4: the two "missing" chips show how many files have no date and how many have no
/// preview (over the whole index), narrow the grid together and with each other, are dead at
/// zero, and the chips row removes each filter on its own.
#[test]
fn the_no_date_and_no_preview_chips_filter_the_grid() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-missing.db"));
    let dir = std::env::temp_dir().join("photocat-test-missing-thumbs");
    std::fs::create_dir_all(dir.join("ab")).expect("the test thumbs folder is made");
    std::fs::write(dir.join("ab/on.jpg"), b"x").expect("the test preview is written");
    app.thumbs_dir = dir;
    let row = |id: i64, name: &str, at: Option<&str>, thumb: Option<&str>| {
        let mut r = file_row(id, "image", name);
        r.taken_at = at.map(|s| s.to_string());
        r.thumb = thumb.map(|s| s.to_string());
        r
    };
    app.items = vec![
        row(
            1,
            "dated-on.jpg",
            Some("2024-05-01T08:00"),
            Some("ab/on.jpg"),
        ),
        row(
            2,
            "dated-gone.jpg",
            Some("2024-06-01T08:00"),
            Some("ab/gone.jpg"),
        ),
        row(3, "undated.jpg", None, None),
    ];
    app.refresh_missing_previews();
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let word = |app: &mut App, want: &str| {
        window_word_rects_at(app, &ctx, size)
            .into_iter()
            .find(|(text, _)| text == want)
            .unwrap_or_else(|| panic!("“{want}” is not drawn"))
            .1
    };
    // The count is over the whole index: one file has no date, two have no preview (one row
    // never got a preview, one names a file that is gone from the cache).
    let r = word(&mut app, "No preview · 2");
    click_at(&mut app, &ctx, r.center());
    assert!(app.only_no_preview, "the chip is a toggle");
    let names = |app: &App| -> Vec<String> {
        app.filtered()
            .iter()
            .map(|&i| super::file_name(&app.items[i].path))
            .collect()
    };
    assert_eq!(names(&app), ["dated-gone.jpg", "undated.jpg"]);
    // The two filters work together: only the file with neither a date nor a preview passes.
    let r = word(&mut app, "No date · 1");
    click_at(&mut app, &ctx, r.center());
    assert!(app.only_no_date && app.only_no_preview);
    assert_eq!(names(&app), ["undated.jpg"]);
    // Each "×" of the chips row removes exactly its own filter.
    let r = word(&mut app, "No preview ×");
    click_at(&mut app, &ctx, r.center());
    assert!(!app.only_no_preview && app.only_no_date);
    let r = word(&mut app, "No date ×");
    click_at(&mut app, &ctx, r.center());
    assert!(!app.only_no_date);
    assert_eq!(names(&app).len(), 3, "every file is back");
    // At zero the chip is dead: a filter that promises nothing does not invite a click.
    for r in &mut app.items {
        r.taken_at = Some("2024-01-01T00:00".into());
        r.thumb = Some("ab/on.jpg".into());
    }
    app.refresh_missing_previews();
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let r = word(&mut app, "No date · 0");
    click_at(&mut app, &ctx, r.center());
    assert!(!app.only_no_date, "a chip with zero files does nothing");
}

/// M25.2: the cloud keeps the five newest years and a "…" that filters exactly the older
/// ones; a second click clears either pick and "All years" is the one way back. No number is
/// drawn inside a chip.
#[test]
fn the_years_cloud_keeps_five_and_filters_the_older_ones() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-years-cloud.db",
    ));
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    app.items = (0..21)
        .map(|i| {
            let mut r = file_row(i + 1, "image", "y.jpg");
            r.taken_at = Some(format!("{}-05-01T08:00", 2004 + i));
            r
        })
        .collect();
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let drawn = |app: &mut App| window_word_rects_at(app, &ctx, size);
    let texts: Vec<String> = drawn(&mut app).into_iter().map(|(t, _)| t).collect();
    for year in ["2024", "2023", "2022", "2021", "2020"] {
        assert!(
            texts.iter().any(|t| t == year),
            "no chip “{year}”: {texts:?}"
        );
    }
    assert!(
        !texts.iter().any(|t| t == "2019" || t == "2004"),
        "the cloud never grows: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "…"),
        "no ellipsis for the older years: {texts:?}"
    );
    // No number is drawn inside a chip: the count lives in the hint.
    assert!(
        !texts.iter().any(|t| t == "2020 · 1 file"),
        "the count is not a chip: {texts:?}"
    );
    let at = |app: &mut App, want: &str| {
        drawn(app)
            .into_iter()
            .find(|(t, _)| t == want)
            .unwrap_or_else(|| panic!("“{want}” is not drawn"))
            .1
    };
    // The "…" narrows the grid to exactly the years older than the cloud's oldest one.
    let r = at(&mut app, "…");
    click_at(&mut app, &ctx, r.center());
    assert_eq!(
        app.year_filter,
        Some(super::YearPick::Older("2020".into())),
        "the ellipsis filters the older years"
    );
    let mut years: Vec<String> = app
        .filtered()
        .iter()
        .map(|&i| app.items[i].taken_at.clone().unwrap()[0..4].to_string())
        .collect();
    years.sort();
    years.dedup();
    assert_eq!(
        years,
        [
            "2004", "2005", "2006", "2007", "2008", "2009", "2010", "2011", "2012", "2013", "2014",
            "2015", "2016", "2017", "2018", "2019"
        ],
        "the older years only"
    );
    // The chips row names the pick.
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
        texts.iter().any(|t| t == "older than 2020 ×"),
        "the chips row has no year chip: {texts:?}"
    );
    // A second click on "…" clears it.
    let r = at(&mut app, "…");
    click_at(&mut app, &ctx, r.center());
    assert!(
        app.year_filter.is_none(),
        "a second click clears the ellipsis"
    );
    // "All years" is drawn only while a pick is on and clears it.
    let texts = drawn(&mut app)
        .into_iter()
        .map(|(t, _)| t)
        .collect::<Vec<_>>();
    assert!(
        !texts.iter().any(|t| t == "All years"),
        "no way back while the filter is empty: {texts:?}"
    );
    let r = at(&mut app, "2021");
    click_at(&mut app, &ctx, r.center());
    assert_eq!(app.year_filter, Some(super::YearPick::Year("2021".into())));
    let r = at(&mut app, "All years");
    click_at(&mut app, &ctx, r.center());
    assert!(app.year_filter.is_none(), "All years is the way back");
}

/// M22.3: the year rows are drawn with their counts, and a year with zero files is not drawn.
#[test]
fn the_years_block_draws_the_newest_five_with_counts() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-years-frame.db",
    ));
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    let dated = |id: i64, name: &str, at: &str| {
        let mut r = file_row(id, "image", name);
        r.taken_at = Some(at.into());
        r
    };
    app.items = vec![
        dated(1, "a.jpg", "2024-05-01T08:00"),
        dated(2, "b.jpg", "2024-09-09T10:00"),
        dated(3, "c.jpg", "2023-01-01T09:00"),
        dated(4, "d.jpg", "2020-12-31T23:00"),
    ];
    app.settings.lang = i18n::Lang::Ru;
    let ctx = egui::Context::default();
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "ГОДЫ"),
        "no year block: {texts:?}"
    );
    for year in ["2024", "2023", "2020"] {
        assert!(
            texts.iter().any(|t| t == year),
            "no row “{year}”: {texts:?}"
        );
    }
    for empty in ["2022", "2021", "2019"] {
        assert!(
            !texts.iter().any(|t| t == empty),
            "an empty year is drawn: {texts:?}"
        );
    }
    // "All years" appears only while a year is picked: a way back, not a permanent row.
    assert!(!texts.iter().any(|t| t == "Все годы"), "{texts:?}");
    app.set_year(Some(super::YearPick::Year("2024".into())));
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(texts.iter().any(|t| t == "Все годы"), "{texts:?}");
}

/// M25.6: the panel budget. At 1240×840 the filter block and the pinned threshold fit the
/// window, and the tag cloud opens the scrolling part right under the slider it is cut by.
#[test]
fn the_left_panel_pins_the_threshold_above_the_tag_cloud() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-budget.db"));
    fake_model_dir(&mut app);
    app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "image", "b.jpg")];
    app.tags.insert(1, vec![("beach".into(), 0.9)]);
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.lang = i18n::Lang::Ru;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_layout(&mut app, &ctx, size);
    let drawn = window_layout(&mut app, &ctx, size);
    let at = |needle: &str| {
        drawn
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, pos)| *pos)
            .unwrap_or_else(|| panic!("“{needle}” is not drawn: {drawn:?}"))
    };
    // The summary is gone (M25.5) and "Model settings" left the panel (M25.6).
    for gone in [
        "Сводка",
        "Настройки модели",
        "Summary",
        "Model settings",
        "Files:",
    ] {
        assert!(
            !drawn.iter().any(|(text, _)| text == gone),
            "“{gone}” is still drawn: {drawn:?}"
        );
    }
    // The pinned threshold is seen without a scroll at the minimum window.
    let threshold = at("Порог фильтра");
    assert!(
        threshold.y < 840.0 - 28.0,
        "the threshold slider is off screen: {threshold:?}"
    );
    // The cloud is the first block of the scroll, right under the pinned threshold.
    let cloud = at("ТЕГИ");
    assert!(
        cloud.y > threshold.y,
        "the cloud is not below the threshold: {cloud:?} vs {threshold:?}"
    );
    assert!(cloud.y < 840.0 - 28.0, "the cloud is off screen: {cloud:?}");
}

/// M25.6: the threshold is pinned above the scroll — the tag cloud scrolls under it while the
/// slider stays exactly where it was.
#[test]
fn the_threshold_stays_put_while_the_tag_cloud_scrolls() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-pinned-threshold.db",
    ));
    fake_model_dir(&mut app);
    app.items = m17_rows();
    app.tags.insert(1, vec![("beach".into(), 0.9)]);
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let mut clock = 0.0;
    let before = scrolled_left_panel(&mut app, &ctx, &mut clock, 0.0);
    let after = scrolled_left_panel(&mut app, &ctx, &mut clock, 2.0);
    let y = |drawn: &[(String, egui::Pos2)], needle: &str| {
        drawn
            .iter()
            .rfind(|(text, pos)| text == needle && pos.x < super::LEFT_W)
            .map(|(_, pos)| pos.y)
            .unwrap_or_else(|| panic!("“{needle}” is not drawn: {drawn:?}"))
    };
    assert_eq!(
        y(&after, "Filter threshold"),
        y(&before, "Filter threshold"),
        "the threshold scrolled away with the cloud"
    );
    assert!(
        y(&after, "YEARS") < y(&before, "YEARS"),
        "the cloud did not scroll: the years stand at {} before and {} after",
        y(&before, "YEARS"),
        y(&after, "YEARS")
    );
}

/// M22.3: a tag chip only changes colour, never its place — so the panel does not jump when a
/// tag is picked. The frame draws the chips twice and compares every word and its position.
#[test]
fn the_tag_chips_do_not_jump_when_a_tag_is_picked() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-chips.db"));
    app.items = m17_rows();
    app.tags
        .insert(1, vec![("beach".into(), 0.9), ("mountains".into(), 0.4)]);
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.lang = i18n::Lang::En;
    app.tag_filters.clear();
    let _ = chips_layout(&mut app, 236.0);
    let (plain_size, plain) = chips_layout(&mut app, 236.0);
    app.tag_filters = vec!["beach".into()];
    let _ = chips_layout(&mut app, 236.0);
    let (picked_size, picked) = chips_layout(&mut app, 236.0);
    assert_eq!(
        plain.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(),
        picked.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(),
        "the same chips in the same order"
    );
    assert_eq!(plain_size, picked_size, "the row keeps its size");
    for (a, b) in plain.iter().zip(&picked) {
        assert_eq!(a.1, b.1, "“{}” moved after the click", a.0);
    }
    // The picked chip is there with the count of photos after a middle dot.
    assert!(
        picked.iter().any(|(t, _)| t == "beach · 1"),
        "no chip with a count: {picked:?}"
    );
    assert!(
        !picked.iter().any(|(t, _)| t == "all tags"),
        "the permanent “all tags” chip is gone (M25.1): {picked:?}"
    );
}

/// M25.1: a click on a tag chip adds it to the filter, a second click removes it, a reset
/// beside the "Tags" heading clears the set. The grid keeps only the photos that carry every
/// picked tag.
#[test]
fn the_panel_tag_cloud_accumulates_the_filter() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tags-and.db"));
    app.items = vec![
        file_row(1, "image", "a.jpg"),
        file_row(2, "image", "b.jpg"),
        file_row(3, "image", "c.jpg"),
    ];
    app.tags.insert(1, vec![("beach".into(), 0.9)]);
    app.tags
        .insert(2, vec![("beach".into(), 0.8), ("document".into(), 0.7)]);
    app.tags.insert(3, vec![("document".into(), 0.6)]);
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.lang = i18n::Lang::En;
    let click = |app: &mut App, word: &str| {
        let _ = chips_layout(app, 236.0);
        let (_, chips) = chips_layout(app, 236.0);
        let pos = chips
            .iter()
            .find(|(text, _)| text == word)
            .unwrap_or_else(|| panic!("the chip “{word}” is drawn"))
            .1;
        chips_click(app, 236.0, pos + egui::vec2(4.0, 5.0));
    };
    click(&mut app, "beach · 2");
    assert_eq!(app.tag_filters, vec!["beach".to_string()]);
    click(&mut app, "document · 2");
    assert_eq!(
        app.tag_filters,
        vec!["beach".to_string(), "document".to_string()],
        "the second tag joins the filter"
    );
    let names: Vec<String> = app
        .filtered()
        .iter()
        .map(|&i| super::file_name(&app.items[i].path))
        .collect();
    assert_eq!(
        names,
        ["b.jpg"],
        "a file must carry every picked tag: {names:?}"
    );
    // A second click on one chip leaves the other tag in the filter.
    click(&mut app, "beach · 2");
    assert_eq!(app.tag_filters, vec!["document".to_string()]);
    // Two tags in the filter: the chips row says both, and each "×" removes exactly one.
    app.tag_filters = vec!["beach".to_string(), "document".to_string()];
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let word = |app: &mut App, want: &str| {
        window_word_rects_at(app, &ctx, size)
            .into_iter()
            .find(|(text, _)| text == want)
            .unwrap_or_else(|| panic!("“{want}” is on screen"))
            .1
    };
    let r = word(&mut app, "tag: beach ×");
    click_at(&mut app, &ctx, r.center());
    assert_eq!(
        app.tag_filters,
        vec!["document".to_string()],
        "the “×” of a chip removes exactly its own tag"
    );
    let r = word(&mut app, "tag: document ×");
    click_at(&mut app, &ctx, r.center());
    assert!(app.tag_filters.is_empty(), "the last chip clears the row");
    // "Reset" clears the whole set in one press.
    app.tag_filters = vec!["beach".to_string(), "document".to_string()];
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let r = word(&mut app, "Reset");
    click_at(&mut app, &ctx, r.center());
    assert!(app.tag_filters.is_empty(), "Reset clears every picked tag");
}

/// M25.1: the reset beside the "Tags" heading is drawn only while a tag is picked and clears
/// the whole set — an empty filter spends no room on a reset.
#[test]
fn the_reset_beside_the_tags_heading_clears_the_filter() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tags-reset.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let plain = tags_heading_frame(&mut app, &ctx, Vec::new());
    app.tag_filters = vec!["beach".to_string(), "document".to_string()];
    let with_reset = tags_heading_frame(&mut app, &ctx, Vec::new());
    let target = |rects: &[egui::Rect]| {
        rects
            .iter()
            .find(|r| (r.width() - 20.0).abs() < 0.5 && (r.height() - 20.0).abs() < 0.5)
            .copied()
    };
    assert!(
        target(&plain).is_none(),
        "no reset target while the filter is empty: {plain:?}"
    );
    let at = target(&with_reset)
        .unwrap_or_else(|| panic!("the reset target is drawn while a tag is picked"))
        .center();
    let press = |pressed: bool| {
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let _ = tags_heading_frame(&mut app, &ctx, press(true));
    let _ = tags_heading_frame(&mut app, &ctx, press(false));
    assert!(
        app.tag_filters.is_empty(),
        "the reset clears every picked tag: {:?}",
        app.tag_filters
    );
}

/// M21, ADR 0040: the language is a settings field, not a global variable, so the test sets it
/// itself. The shell of the window (navigation, top bar, filter) is translated completely.
#[test]
fn english_translates_the_window_shell() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-i18n.db"));
    app.settings.lang = i18n::Lang::En;
    let texts = window_frame(&mut app, &egui::Context::default());
    for needle in [
        "All files",
        "Albums",
        "Settings",
        "LIBRARY",
        "FILTER",
        "All",
        "Photos",
        "Videos",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}”: {texts:?}"
        );
    }
    // The content of the screens (the view heading, the chips, the card) is translated by the
    // next M21 steps: here the shell is checked — the navigation, the top bar, the filter.
    // The state pill left the top strip in M25.8: the status bar carries the state now.
    assert!(
        !texts.iter().any(|t| t == "Synced" || t == "Syncing"),
        "the state pill is still in the top strip: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "0 files in the index, 0 B"),
        "the status bar lost the last message: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Search"),
        "no English search button: {texts:?}"
    );
    app.settings.lang = i18n::Lang::Ru;
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(texts.iter().any(|t| t == "Все файлы"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Настройки"), "{texts:?}");
}

/// M25.8: the state moved from the top strip into the status bar — the bar names the running
/// pass within one frame, "N passes" for several, and keeps the last message when nothing runs.
#[test]
fn the_status_bar_names_the_running_pass() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-state-word.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        !texts.iter().any(|t| t == "Synced" || t == "Syncing"),
        "the top strip still carries a state pill: {texts:?}"
    );
    // One pass: its name, not a generic "syncing".
    let (_tx, rx) = std::sync::mpsc::channel();
    app.rx = Some(rx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Indexing"),
        "the status bar does not name the pass: {texts:?}"
    );
    // Two passes: the number instead of a list that would not fit.
    let (_tx2, rx2) = std::sync::mpsc::channel();
    app.ocr_rx = Some(rx2);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "2 passes"),
        "the status bar does not count the passes: {texts:?}"
    );
    // Nothing runs: the last message comes back.
    app.rx = None;
    app.ocr_rx = None;
    app.status = "ready for a check".into();
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "ready for a check"),
        "the last status message is lost: {texts:?}"
    );
    // M29.2: two slots. A pass that runs does not hide the message — both words are on the bar,
    // and the message follows the pass word.
    let (_tx3, rx3) = std::sync::mpsc::channel();
    app.rx = Some(rx3);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Indexing") && texts.iter().any(|t| t == "ready for a check"),
        "the running pass hides the message: {texts:?}"
    );
}

/// M29.2: a failed action keeps the danger tone in the status bar until the owner does something
/// else or drops the message with its "×" — the end of a pass does not erase it.
#[test]
fn a_failure_keeps_its_tone_until_the_owner_answers_or_dismisses_it() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-status-tone.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    let reason = "the group name is not saved: file is locked";
    app.fail(reason);
    assert!(app.status_failed(), "the tone is not set");
    // One slot: the failure is in `danger`, not in the quiet tone of a fact.
    let formats = window_text_formats(&mut app, &ctx, size);
    let (_, _, color) = formats
        .iter()
        .find(|(t, _, _)| t == reason)
        .cloned()
        .unwrap_or_else(|| panic!("no failure word: {formats:?}"));
    assert_eq!(color, super::DARK.danger, "the failure is not in danger");
    // Two slots: a running pass names itself and leaves the failure where it is.
    let (tx, rx) = std::sync::mpsc::channel();
    app.rx = Some(rx);
    let formats = window_text_formats(&mut app, &ctx, size);
    assert!(
        formats.iter().any(|(t, _, _)| t == "Indexing"),
        "the pass is not named: {formats:?}"
    );
    assert!(
        formats.iter().any(|(t, _, c)| t == reason && *c == super::DARK.danger),
        "the running pass hides the failure: {formats:?}"
    );
    // The end of a pass is not an answer: its report gives way to the failure that still waits.
    tx.send(Ok(photocat_engine::index::Stats {
        total: 10,
        indexed: 10,
        skipped: 0,
        errors: 0,
        streamed: 0,
        rehashed: false,
        medium: None,
        diag: None,
        phases: Vec::new(),
        bytes: 1024,
        seconds: 0.1,
        cancelled: false,
        spend: Default::default(),
        lang: i18n::Lang::En,
    }))
    .unwrap();
    let _ = window_frame(&mut app, &ctx);
    assert_eq!(app.status, reason, "the end of the pass erased the failure");
    assert!(app.status_failed(), "the failure lost its tone at the pass end");
    // The "×" of the bar drops it. It is the only target that carries that hint.
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(text, _)| text == "Dismiss the message")
        .map(|(_, rect)| rect.center())
        .expect("no dismiss target on the failure");
    click_at(&mut app, &ctx, at);
    assert!(
        app.status.is_empty(),
        "the dismiss target left the message: {:?}",
        app.status
    );
    // A long failure stays on the one line: its word is cut, its "×" and the counters stay
    // inside the 28 px strip.
    app.fail("a failed action with a long reason: ".repeat(20));
    let formats = window_text_formats(&mut app, &ctx, size);
    assert!(
        formats.iter().any(|(t, _, _)| t == "0 files · 0 B"),
        "the counters left the bar: {formats:?}"
    );
    let (_, long_at) = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(text, _)| text == "Dismiss the message")
        .expect("the long failure lost its dismiss target");
    assert!(
        long_at.right() <= size.x && long_at.bottom() <= size.y,
        "the dismiss target left the window: {long_at:?}"
    );
    // Any later message is a fact again: the ordinary tone, not the red one.
    app.status = "ready for a check".into();
    let formats = window_text_formats(&mut app, &ctx, size);
    let color = formats
        .iter()
        .find(|(t, _, _)| t == "ready for a check")
        .map(|(_, _, c)| *c)
        .expect("the message is gone");
    assert_ne!(color, super::DARK.danger, "a fact is painted as a failure");
}

/// M29.2: every failure path of the window reaches the status bar — the name of a face group, an
/// own tag, an album name, the app trash and the split of a face. The database is unreachable
/// here, so each action fails; the bar must say so in the danger tone.
#[test]
fn every_failed_action_shows_its_reason_in_the_status_bar() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-status-failures.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    // A path under a folder that does not exist: every write fails, every read fails with it.
    app.db_path = std::env::temp_dir().join("photocat-no-such-folder").join("x.db");
    type Action = fn(&mut App);
    let cases: [(&str, Action); 5] = [
        ("name not saved", |app: &mut App| app.save_face_name(1, "Lisa")),
        ("tag not added", |app: &mut App| app.add_own_tag(1, "family")),
        ("the album is not changed", |app: &mut App| {
            app.album_name_input = "Summer".into();
            app.album_commit_dialog(AlbumDialog::New);
        }),
        ("file not moved to the trash", |app: &mut App| app.move_to_trash(1)),
        ("face not split off", |app: &mut App| {
            app.split_face_keeping_view(1, None)
        }),
    ];
    for (reason, action) in cases {
        app.dismiss_status();
        action(&mut app);
        // The name is saved on a thread (M29.3): its answer reaches the bar on a later frame.
        let start = std::time::Instant::now();
        while app.face_name_rx.is_some() && start.elapsed().as_secs() < 10 {
            let _ = window_frame(&mut app, &ctx);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            app.status_failed(),
            "“{reason}” did not reach the bar: {:?}",
            app.status
        );
        assert!(
            app.status.starts_with(reason),
            "the bar says something else: {:?}",
            app.status
        );
        let formats = window_text_formats(&mut app, &ctx, size);
        assert!(
            formats
                .iter()
                .any(|(t, _, c)| t.starts_with(reason) && *c == super::DARK.danger),
            "“{reason}” is not drawn in danger: {formats:?}"
        );
    }
}

/// M26.2: a program that does not start limits only its own work, and the status bar says so
/// with a warning mark before the owner hunts for the reason. A click opens the dialog of the
/// running system: one row per program, what is lost without it and the command to copy. No
/// mark when every program is found, and the mark and the dialog go in the same frame the
/// programs are repaired.
#[test]
fn a_missing_program_leaves_a_warning_mark_and_its_dialog() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-limited.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    // The mark is the only 16×16 target in the bottom strip (the separator there is 1 px wide):
    // it is found by its size and its place, as a person finds it by the eye.
    let mark = |app: &mut App| {
        window_fills(app, &ctx)
            .into_iter()
            .map(|(r, _)| r)
            .find(|r| {
                (r.height() - 16.0).abs() < 0.5
                    && (r.width() - 16.0).abs() < 0.5
                    && r.bottom() > 840.0 - 28.0
            })
    };
    // What is installed on the machine must not decide the frame: the mark is drawn from
    // `tools_missing`, so the test sets that list itself. The probe behind it — a path that
    // does not start, a program missing from `PATH` — is checked in `tools::tests` and in
    // `the_find_programs_button_reports_every_program`.
    app.tools_missing.clear();
    assert!(
        mark(&mut app).is_none(),
        "the mark is drawn with no missing program"
    );
    // A path that does not start is the missing one; the other two may be absent on this
    // machine, so only the tesseract row is asserted.
    app.settings.tools.tesseract = "/nonexistent/photocat-tesseract".into();
    app.tools_input = app.settings.tools.clone();
    app.refresh_tool_states();
    assert!(
        app.tools_missing.contains(&tools::Tool::Tesseract),
        "a path that does not start is not reported: {:?}",
        app.tools_missing
    );
    let r = mark(&mut app).expect("the warning mark of a limited feature is not drawn");
    // The dialog stays closed until the mark is pressed.
    let texts = window_frame(&mut app, &ctx);
    assert!(
        !texts.iter().any(|t| t == "Some features are limited"),
        "the dialog opens by itself: {texts:?}"
    );
    click_at(&mut app, &ctx, r.center());
    assert!(app.limited_open, "the mark does not open its dialog");
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Some features are limited"),
        "the dialog has no title: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "tesseract"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.contains("OCR is off")),
        "the dialog does not say what is lost: {texts:?}"
    );
    // The command of the running system, and the honest promise that nothing is installed.
    let commands = tools::installer().commands();
    assert!(!commands.is_empty(), "no command for this system");
    for command in commands {
        assert!(
            texts.iter().any(|t| t == command),
            "the dialog hides “{command}”: {texts:?}"
        );
    }
    assert!(
        texts
            .iter()
            .any(|t| t.contains("installs and downloads nothing")),
        "the dialog does not say that the app installs nothing: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Copy the commands"), "{texts:?}");
    // The dialog fits the window: a modal that runs past the frame hides its own buttons (M22.12).
    let mut sized = dialog_app("limited-size");
    let draw = open_dialog(&mut sized, Dialog::Limited);
    // A context of its own: the dialog parts measure the clock from zero, and the window's
    // clock has already run here.
    let dctx = egui::Context::default();
    let parts = dialog_parts(&mut sized, &dctx, draw);
    let card = parts
        .rects
        .iter()
        .filter(|(_, fill, stroke, radius)| {
            *fill == super::DARK.card
                && stroke.color == super::DARK.border
                && *radius == egui::CornerRadius::same(super::RADIUS_CARD as u8)
        })
        .max_by(|a, b| a.0.width().total_cmp(&b.0.width()))
        .map(|(r, ..)| *r)
        .expect("the dialog is not a card");
    assert!(
        card.width() <= 1240.0 - 32.0 && card.height() <= 840.0 - 32.0,
        "the dialog does not fit the window: {card:?}"
    );
    // The same dialog in the second language: the rows and the command stay the command.
    app.settings.lang = i18n::Lang::Ru;
    app.refresh_tool_states();
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Часть возможностей ограничена"),
        "the dialog is not translated: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Скопировать команды"),
        "the copy button is not translated: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("OCR выключен")),
        "what is lost is not translated: {texts:?}"
    );
    // The program is back: the mark and the dialog go in the same frame, without a restart.
    app.settings.lang = i18n::Lang::En;
    app.settings.tools.tesseract.clear();
    app.tools_input = app.settings.tools.clone();
    // The repair in one frame: the list is empty again. The probe that fills it is checked in
    // `tools::tests`; here only the frame's reaction to the list is at stake.
    app.tools_missing.clear();
    assert!(mark(&mut app).is_none(), "the mark survives the repair");
    assert!(!app.limited_open, "the dialog survives the repair");
}

/// M26.3: one press of "Find the programs" instead of typing paths. The button is in both panes
/// of the settings, the report names every program — with its version, or that the file does
/// not start, or that nothing was found — and a missing one brings the command of the running
/// system and the promise of a second press. Nothing is installed and nothing is downloaded.
#[test]
fn the_find_programs_button_reports_every_program() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-find-programs.db",
    ));
    app.settings.lang = i18n::Lang::En;
    app.refresh_tool_states();
    let ctx = egui::Context::default();
    for (name, tab) in [
        ("External programs", SettingsTab::Tools),
        ("Text on photos", SettingsTab::Text),
    ] {
        let texts = settings_frame(&mut app, &ctx, tab);
        assert!(
            texts.iter().any(|text| text == "Find the programs"),
            "the button is missing in {name}: {texts:?}"
        );
    }
    // A press that found two programs and lost one: the report is one line per program.
    let mut paths = app.tools_input.clone();
    paths.ffmpeg = "/usr/bin/ffmpeg".into();
    paths.ffprobe = "/usr/bin/ffprobe".into();
    app.apply_tool_search(tools::Search {
        tools: paths,
        rows: vec![
            tools::Found::Works {
                tool: tools::Tool::Ffmpeg,
                version: "ffmpeg version 6.1.2 Copyright (c) 2000-2023".into(),
                path: std::path::PathBuf::from("/usr/bin/ffmpeg"),
            },
            tools::Found::Missing {
                tool: tools::Tool::Ffprobe,
            },
            tools::Found::Broken {
                tool: tools::Tool::Tesseract,
                path: std::path::PathBuf::from("/opt/ocr/bin/tesseract"),
                error: "tesseract: exit code 1".into(),
            },
        ],
    });
    assert_eq!(app.tools_input.ffmpeg, "/usr/bin/ffmpeg");
    assert_eq!(app.tools_input.ffprobe, "/usr/bin/ffprobe");
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Tools);
    for want in [
        "found ffmpeg 6.1.2 at /usr/bin/ffmpeg",
        "not found: ffprobe",
        "found tesseract at /opt/ocr/bin/tesseract, but it does not start: tesseract: exit code 1",
        "press “Find the programs” again after installing",
    ] {
        assert!(
            texts.iter().any(|text| text == want),
            "missing “{want}”: {texts:?}"
        );
    }
    // The package for the running system, the same lines the warning dialog of M26.2 shows.
    let installer = tools::installer();
    let heading = format!("How to install on {}:", installer.system());
    assert!(
        texts.iter().any(|text| text == &heading),
        "missing “{heading}”: {texts:?}"
    );
    for command in installer.commands() {
        assert!(
            texts.iter().any(|text| text == command),
            "the report hides “{command}”: {texts:?}"
        );
    }
    // The same report in the second language: the rows and the system's own command.
    app.settings.lang = i18n::Lang::Ru;
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Tools);
    assert!(
        texts.iter().any(|text| text == "не найдено: ffprobe"),
        "the report is not translated: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|text| text == "после установки нажмите «Найти программы» ещё раз"),
        "the second press is not promised in Russian: {texts:?}"
    );
}

/// M25.8: the state pill left the top strip and the search field took its former width — the
/// field is the mock-up's 576 px plus the ~70 px the pill used.
#[test]
fn the_search_field_took_the_room_of_the_state_pill() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-search-width.db",
    ));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let _ = window_frame(&mut app, &ctx);
    let fills = window_fills(&mut app, &ctx);
    // The frame of the well is the field's cap plus its 6 px of air on each side; it is 28 px
    // high inside the 32 px strip (M26.4).
    let field = fills.iter().find(|(r, _)| {
        r.top() < super::TOP_H
            && (r.height() - super::SEARCH_H).abs() < 0.01
            && (r.width() - super::SEARCH_MAX_W).abs() <= 16.0
    });
    assert!(
        field.is_some(),
        "the search field is not about {} px wide: {fills:?}",
        super::SEARCH_MAX_W
    );
    let texts = window_frame(&mut app, &ctx);
    assert!(
        !texts.iter().any(|t| t == "Synced" || t == "Syncing"),
        "the state pill is still in the top strip: {texts:?}"
    );
}

/// M22.19: the title, its facts and the controls of the view share one 44 px ribbon, as in
/// `photocat_1`; the tile size moved into the top strip, so nothing is drawn over the title.
#[test]
fn the_content_controls_keep_their_own_row() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.view = View::Grid;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let drawn = window_layout(&mut app, &ctx, size);
    let at = |word: &str| -> egui::Pos2 {
        drawn
            .iter()
            .find(|(text, _)| text == word)
            .map(|(_, pos)| *pos)
            .unwrap_or_else(|| panic!("“{word}” is not drawn"))
    };
    let title = drawn
        .iter()
        .find(|(text, pos)| text == "All files" && pos.x > super::LEFT_W)
        .map(|(_, pos)| *pos)
        .expect("the view title is not drawn");
    let tile = at("Tile");
    let rows = at("Rows");
    let list = at("List");
    let sort = at("Sort");
    let months = at("By months");
    // The ribbon is one row: the title and every control stand on the same line.
    for word in [tile, rows, list, sort, months] {
        assert!(
            (word.y - title.y).abs() <= 6.0,
            "the ribbon is not one row: {title:?} vs {word:?}"
        );
    }
    // Nothing reaches into the right panel (it starts at 1240 − 280), and the controls stay
    // right of the title.
    let widest = [tile, rows, list, sort, months]
        .iter()
        .map(|p| p.x)
        .fold(0.0f32, f32::max);
    assert!(
        widest < 950.0,
        "the controls run into the details panel: the last one starts at {widest}"
    );
    assert!(
        tile.x > title.x,
        "the controls start left of the title: {tile:?} vs {title:?}"
    );
    // The tile size moved to the top strip: the heading keeps the name and the facts.
    assert!(
        !drawn.iter().any(|(text, _)| text.starts_with("Tiles ")),
        "the size label is back in the content panel: {drawn:?}"
    );
}

/// M29.6: an index run that died with the process leaves one line in the top strip — the count,
/// the folder, one button that starts the same pass and a "×" that drops the note for good. No
/// pass starts by itself.
#[test]
fn an_interrupted_run_leaves_one_line_and_starts_nothing() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-test-run-mark-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&path).unwrap();
        db::RunMark {
            started: chrono::Utc::now().to_rfc3339(),
            root: "/tmp/family archive".into(),
            count: 1234,
        }
        .save(&c)
        .unwrap();
    }
    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    // The top strip remembers the height of the previous frame: the banner is on the second one.
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts
            .iter()
            .any(|t| t == "the last pass was interrupted after 1234 files"),
        "no line about the dead run: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("family archive")),
        "the line does not name the folder: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Index again"), "{texts:?}");
    assert!(app.rx.is_none(), "the note started the pass itself");
    assert!(app.progress.is_none());
    // The line follows the language and the plural forms of the count.
    app.settings.lang = i18n::Lang::Ru;
    app.interrupted = Some(db::RunMark {
        started: "2026-11-30T21:14:00+00:00".into(),
        root: "/tmp/family archive".into(),
        count: 1,
    });
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "прошлый проход прерван: 1 файл"),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Запустить снова"), "{texts:?}");
    // A pass of this window is the news: the note steps aside while its own row is drawn.
    let (_tx, rx) = std::sync::mpsc::channel();
    app.rx = Some(rx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        !texts.iter().any(|t| t.starts_with("прошлый проход")),
        "the note talks over the running pass: {texts:?}"
    );
    app.rx = None;
    // "×" drops the note for good: nothing is left in the settings for the next launch.
    app.dismiss_run_mark();
    assert!(app.interrupted.is_none());
    assert!(
        db::RunMark::load(&db::open(&path).unwrap()).is_none(),
        "the mark is still in the settings"
    );
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        !texts.iter().any(|t| t.starts_with("прошлый проход")),
        "the note survives its own dismissal: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "отметка о прерванном проходе снята"),
        "the status does not say what happened: {texts:?}"
    );
}

/// M29.6 at the narrow window: the line of the interrupted run stays inside 700 px in the longer
/// language — the rule of M26.6 that no row leaves the window.
#[test]
fn the_interrupted_run_line_fits_a_narrow_window() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-run-mark-narrow.db"));
    app.settings.lang = i18n::Lang::Ru;
    app.interrupted = Some(db::RunMark {
        started: chrono::Utc::now().to_rfc3339(),
        root: "/home/alx/Documents/Фотографии с телефона".into(),
        count: 2230,
    });
    let ctx = egui::Context::default();
    let size = egui::vec2(700.0, 600.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let (texts, _) = window_frame_rects(&mut app, &ctx, size);
    let line = texts
        .iter()
        .find(|(t, _)| t.starts_with("прошлый проход прерван"))
        .unwrap_or_else(|| panic!("no line at 700×600: {texts:?}"));
    assert!(
        line.1.right() <= 700.0,
        "the line leaves the window: {:?}",
        line.1
    );
    let (_, rects) = window_frame_rects(&mut app, &ctx, size);
    let widest = texts
        .iter()
        .map(|(_, r)| r.right())
        .chain(rects.iter().map(|r| r.right()))
        .fold(0.0f32, f32::max);
    assert!(
        widest <= 700.5,
        "something of the strip is painted past the window edge: {widest}"
    );
}
