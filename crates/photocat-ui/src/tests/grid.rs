//! The tests of the grid, the cells, the scrolling, the order and the selection (M27.6).

use super::*;

/// A wheel notch used to be 40 px on a grid of 2000 rows — 50 notches to a month. Now one
/// notch is a third of the default window, and the profile is one for both themes.
#[test]
fn wheel_scrolls_a_third_of_the_screen() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let fallback_h = 840.0;
    let speed = ctx.options(|o| o.input_options.line_scroll_speed);
    assert!(
        (speed - WHEEL_NOTCH_PTS).abs() < 0.01,
        "the notch is not from the profile: {speed}"
    );
    assert!(
        (speed - fallback_h / 3.0).abs() < 0.01,
        "the notch {speed} is not a third of the window {fallback_h}"
    );
    super::apply_theme(&ctx, db::ThemeMode::Light);
    assert_eq!(
        ctx.options(|o| o.input_options.line_scroll_speed),
        WHEEL_NOTCH_PTS
    );
    let decay = ctx
        .style_of(egui::Theme::Light)
        .spacing
        .scroll
        .kinetic
        .decay_time;
    assert!(
        (decay - COAST_DECAY_S).abs() < 1e-6,
        "the decay is not from the profile: {decay}"
    );
}

/// The touchpad: after the fingers lift the gesture continues as a coast and stops by itself.
/// A short gesture — 200–300 px, not "half a row" and not half a screen.
#[test]
fn trackpad_coasts_after_the_fingers_lift() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut scroll = Scroll::default();
    let (coasted, frames) = swipe_and_coast(&mut scroll, &ctx);
    assert!(
        (200.0..=340.0).contains(&coasted),
        "a short gesture coasts {coasted} px — not 200–300"
    );
    assert!(frames > 5, "coasting broke off after {frames} frames");
}

/// An end-to-end check on a real window frame: the wheel and the touchpad move the grid itself.
/// The scrolling profile was checked by numbers above; what matters here is that the addition
/// does not get lost on the way to the `ScrollArea`, and that the coast runs without touchpad events and fades out by itself.
#[test]
fn wheel_and_trackpad_move_the_grid() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-scroll.db"));
    app.settings.grid_layout = db::GridLayout::Flat;
    app.settings.lang = i18n::Lang::En;
    app.items = (0..60)
        .map(|i| file_row(i as i64 + 1, "image", &format!("f{i}.jpg")))
        .collect();
    let ctx = egui::Context::default();
    // The cursor in the centre of the grid: without it the `ScrollArea` does not take the scroll.
    let at_grid = vec![egui::Event::PointerMoved(egui::pos2(700.0, 400.0))];
    // The first visible tile: the smaller name on the screen.
    let first_shown = |texts: &[String]| {
        texts
            .iter()
            .filter_map(|t| {
                t.strip_prefix('f')?
                    .strip_suffix(".jpg")?
                    .parse::<usize>()
                    .ok()
            })
            .min()
            .unwrap_or(usize::MAX)
    };
    window_frame_with(&mut app, &ctx, at_grid.clone());
    let top = window_frame_with(&mut app, &ctx, at_grid.clone());
    assert_eq!(
        first_shown(&top),
        0,
        "the grid does not start at the top: {:?}",
        top.len()
    );

    // The wheel: two notches (a third of the screen each) — the first tiles go up.
    let mut after_wheel = top.clone();
    for _ in 0..2 {
        after_wheel = window_frame_with(&mut app, &ctx, vec![wheel_event(-1.0)]);
    }
    for _ in 0..20 {
        after_wheel = window_frame_with(&mut app, &ctx, Vec::new());
    }
    let wheel_top = first_shown(&after_wheel);
    assert!(wheel_top > 0, "the wheel did not move the grid");

    // The touchpad: a gesture, and after the fingers lift — frames without events.
    for _ in 0..6 {
        let mut events = vec![trackpad_event(-20.0)];
        events.extend(at_grid.clone());
        window_frame_with(&mut app, &ctx, events);
    }
    // Wait for the coast to start (the state of the profile itself, not "the frame moved":
    // the smoothing of the last deltas moves the grid without inertia too).
    let mut coast_from = None;
    let mut settled_at = None;
    for _ in 0..300 {
        let texts = window_frame_with(&mut app, &ctx, Vec::new());
        if coast_from.is_none() && app.scroll.coasting {
            coast_from = Some(first_shown(&texts));
        } else if coast_from.is_some() && !app.scroll.coasting {
            settled_at = Some(first_shown(&texts));
            break;
        }
    }
    let coast_from = coast_from.expect("coasting did not start after the fingers lift");
    let settled_at = settled_at.expect("coasting did not settle within 300 frames");
    assert!(
        settled_at > coast_from,
        "coasting does not move the grid: was {coast_from}, became {settled_at}"
    );
    // At rest the profile is silent and the grid stands.
    let mut settled = Vec::new();
    for _ in 0..40 {
        settled = window_frame_with(&mut app, &ctx, Vec::new());
    }
    assert_eq!(
        first_shown(&settled),
        settled_at,
        "the grid keeps moving after the coast"
    );
}

/// A change of direction gives no jump: a new touch cancels the coast in the same frame.
#[test]
fn a_new_gesture_cancels_the_coast() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut scroll = Scroll::default();
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    for _ in 0..4 {
        scroll_frame(&mut scroll, &ctx, t, vec![trackpad_event(-12.0)]);
        t += dt;
    }
    // The first frame after the pause starts the coast.
    let mut started = false;
    for _ in 0..10 {
        let (wants, _) = scroll_frame(&mut scroll, &ctx, t, Vec::new());
        t += dt;
        if wants {
            started = true;
            break;
        }
    }
    assert!(started, "coasting never started");
    // The reverse gesture: in this frame the profile adds nothing — no jump; after that egui
    // itself drives the wheel.
    let (wants, added) = scroll_frame(&mut scroll, &ctx, t, vec![trackpad_event(30.0)]);
    assert!(!wants, "a new gesture did not interrupt the coast");
    assert_eq!(
        added,
        egui::Vec2::ZERO,
        "a jump on a change of direction: {added:?}"
    );
}

/// The wheel and any other way of scrolling break the touchpad coast too.
#[test]
fn the_wheel_cancels_the_trackpad_coast() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut scroll = Scroll::default();
    let (coasted, _) = swipe_and_coast(&mut scroll, &ctx);
    assert!(coasted > 0.0);
    let (wants, added) = scroll_frame(&mut scroll, &ctx, 10.0, vec![wheel_event(-1.0)]);
    assert!(!wants, "the wheel did not cancel the coast");
    assert_eq!(added, egui::Vec2::ZERO);
}

/// Ctrl/Cmd + gesture is a zoom, not a scroll: after it the grid must not roll.
#[test]
fn a_ctrl_gesture_does_not_coast() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut scroll = Scroll::default();
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    for _ in 0..6 {
        let (wants, added) = scroll_frame_mod(
            &mut scroll,
            &ctx,
            t,
            vec![trackpad_event_mod(-20.0, egui::Modifiers::COMMAND)],
            egui::Modifiers::COMMAND,
        );
        assert!(!wants);
        assert_eq!(added, egui::Vec2::ZERO, "a zoom gesture moved the grid");
        t += dt;
    }
    for i in 0..30 {
        let (wants, added) = scroll_frame_mod(
            &mut scroll,
            &ctx,
            t + i as f64 * dt,
            Vec::new(),
            egui::Modifiers::NONE,
        );
        assert!(!wants, "coasting started after a zoom gesture");
        assert_eq!(added, egui::Vec2::ZERO);
    }
}

/// At rest the profile is silent: no idle frames are requested, the window is not repainted in vain.
#[test]
fn frames_are_not_requested_at_rest() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut scroll = Scroll::default();
    for i in 0..30 {
        let (wants, added) = scroll_frame(&mut scroll, &ctx, i as f64 / 60.0, Vec::new());
        assert!(!wants, "a frame was requested without scrolling");
        assert_eq!(added, egui::Vec2::ZERO);
    }
}

/// The rule "one profile for every area": no `ScrollArea` sets wheel multipliers of its own
/// and does not switch the scroll sources on or off.
#[test]
fn scroll_areas_do_not_set_their_own_multipliers() {
    // The scroll profile lives in `ui/theme.rs` (M27.6): the rule covers the whole interface.
    let src = concat!(include_str!("../app.rs"), include_str!("../theme.rs"));
    for needle in [
        concat!("wheel_scroll", "_multiplier"),
        concat!(".scroll_", "source("),
    ] {
        assert!(
            !src.contains(needle),
            "a hand-rolled scroll rule was found: {needle}"
        );
    }
    assert!(
        src.contains("ScrollArea"),
        "the file holds no scroll area at all"
    );
}

/// The M22.2b measurement on the real corpus: grid frames while scrolling with the wheel and the touchpad.
/// Not in the ordinary run: `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
/// cargo test --release -- --ignored scroll_bench --nocapture`.
#[test]
#[ignore]
fn grid_scroll_measurement() {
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
    let mut drive = |events: Vec<egui::Event>, t: f64| {
        let raw = egui::RawInput {
            time: Some(t),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut app, ui, &mut frame));
        out.drop_without_applying_deltas();
    };
    let dt = 1.0 / 240.0;
    let mut t: f64 = 0.0;
    let run =
        |drive: &mut dyn FnMut(Vec<egui::Event>, f64), t: &mut f64, events: Vec<egui::Event>| {
            let start = Instant::now();
            drive(events, *t);
            *t += dt;
            start.elapsed().as_secs_f32() * 1000.0
        };
    let mut times = Vec::new();
    for _ in 0..20 {
        run(&mut drive, &mut t, Vec::new());
    }
    // Wheel notches down — the grid goes from the fresh months to the old ones: one frame per
    // notch, 240 "notches per second", together with loading the previews.
    for _ in 0..80 {
        times.push(run(&mut drive, &mut t, vec![wheel_event(-1.0)]));
    }
    // The touchpad: a continuous gesture with a coast (the profile adds the inertia itself).
    for _ in 0..80 {
        times.push(run(&mut drive, &mut t, vec![trackpad_event(-14.0)]));
    }
    times.sort_by(|a, b| a.total_cmp(b));
    let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
    println!(
        "corpus: {n} files; frames: {}; p50 {:.2} ms ({:.0} fps), p95 {:.2} ms ({:.0} fps), p99 {:.2} ms",
        times.len(),
        p(0.50),
        1000.0 / p(0.50),
        p(0.95),
        1000.0 / p(0.95),
        p(0.99)
    );
}

/// The M22.4 pinning on the real corpus: after a wheel notch the month heading of the group
/// under the top edge is still drawn in the same place. `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
/// cargo test --release -- --ignored sticky_heading_measurement --nocapture`.
#[test]
#[ignore]
fn sticky_heading_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    let lang = app.settings.lang;
    let ctx = egui::Context::default();
    let mut clock = 0.0_f64;
    // The owner may keep "Flat": the heading exists only in the grouped layout.
    app.settings.grid_layout = db::GridLayout::Months;
    let start = scrolled_grid(&mut app, &ctx, &mut clock, 0.0);
    let (first, top) = start
        .iter()
        .find(|(text, _)| is_month_heading(text, lang))
        .cloned()
        .expect("no month heading on the first screen");
    let began = Instant::now();
    let scrolled = scrolled_grid(&mut app, &ctx, &mut clock, 1.0);
    let frames = began.elapsed();
    let (pinned, placed) = scrolled
        .iter()
        .find(|(text, pos)| is_month_heading(text, lang) && (pos.y - top.y).abs() < 1.5)
        .cloned()
        .unwrap_or_else(|| panic!("no heading is pinned after a notch: {scrolled:?}"));
    println!(
        "corpus: {n} files; the first heading “{first}” at y {:.1}; after a wheel notch “{pinned}” \
             is drawn at y {:.1} ({}); 24 frames in {:.1} ms ({:.1} ms/frame)",
        top.y,
        placed.y,
        if pinned == first {
            "the same group"
        } else {
            "the next group"
        },
        frames.as_secs_f32() * 1000.0,
        frames.as_secs_f32() * 1000.0 / 24.0
    );
}

#[test]
fn a_portrait_fits_by_height_and_centre() {
    let r = fit_rect(bounds(), egui::vec2(320.0, 640.0));
    assert!((r.height() - 150.0).abs() < 0.01);
    assert!((r.width() - 75.0).abs() < 0.01);
    assert!((r.center().x - bounds().center().x).abs() < 0.01);
    assert!((r.center().y - bounds().center().y).abs() < 0.01);
}

#[test]
fn a_panorama_fits_by_width() {
    let r = fit_rect(bounds(), egui::vec2(1200.0, 400.0));
    assert!((r.width() - 150.0).abs() < 0.01);
    assert!((r.height() - 50.0).abs() < 0.01);
}

#[test]
fn a_square_fills_the_whole_tile() {
    let r = fit_rect(bounds(), egui::vec2(320.0, 320.0));
    assert!((r.width() - 150.0).abs() < 0.01);
    assert!((r.height() - 150.0).abs() < 0.01);
}

#[test]
fn a_zero_size_does_not_break_the_layout() {
    let r = fit_rect(bounds(), egui::vec2(0.0, 0.0));
    assert_eq!(r, bounds());
}

/// M22.15: a tile preview covers the frame — the whole tile, no margin. A portrait is cut at
/// the top and the bottom, the proportions are kept (the picture is never stretched).
#[test]
fn a_portrait_covers_the_tile_and_keeps_its_proportions() {
    let r = cover_rect(bounds(), egui::vec2(320.0, 640.0));
    assert!((r.width() - 150.0).abs() < 0.01, "the frame is full: {r:?}");
    assert!(
        (r.height() - 300.0).abs() < 0.01,
        "the edges are cut: {r:?}"
    );
    assert!((r.center().x - bounds().center().x).abs() < 0.01);
    assert!((r.center().y - bounds().center().y).abs() < 0.01);
}

#[test]
fn a_panorama_covers_the_tile_by_height() {
    let r = cover_rect(bounds(), egui::vec2(1200.0, 400.0));
    assert!((r.width() - 450.0).abs() < 0.01, "the sides are cut: {r:?}");
    assert!(
        (r.height() - 150.0).abs() < 0.01,
        "the frame is full: {r:?}"
    );
}

#[test]
fn a_square_covers_the_whole_tile() {
    let r = cover_rect(bounds(), egui::vec2(320.0, 320.0));
    assert!((r.width() - 150.0).abs() < 0.01);
    assert!((r.height() - 150.0).abs() < 0.01);
}

#[test]
fn a_zero_size_does_not_break_the_cover() {
    let r = cover_rect(bounds(), egui::vec2(0.0, 0.0));
    assert_eq!(r, bounds());
}

/// M22.15 end to end: a portrait preview is drawn bigger than the 4:3 tile frame, so the frame
/// shows a cropped photograph with no field margins — the state the owner asked to bring back.
#[test]
fn the_tile_draws_the_preview_over_the_whole_frame() {
    let dir = std::env::temp_dir().join(format!(
        "photocat-app-tile-fill-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    image::RgbImage::from_pixel(160, 320, image::Rgb([200, 120, 60]))
        .save(dir.join("p.png"))
        .unwrap();
    let mut f = file_row(1, "image", "p.png");
    f.thumb = Some("p.png".into());
    let mut textures = std::collections::HashMap::new();
    let mut missing = std::collections::HashSet::new();
    let picked = BTreeSet::new();
    let ctx = egui::Context::default();
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(400.0, 400.0),
        )),
        ..Default::default()
    };
    let mut frame = egui::Rect::NOTHING;
    let out = ctx.run_ui(raw(), |ui| {
        let mut cs = super::Cells {
            bg: egui::Color32::BLACK,
            cell_style: db::CellStyle::Tiles,
            time_only: false,
            textures: &mut textures,
            missing: &mut missing,
            thumbs_dir: &dir,
            selected: None,
            picked: &picked,
            clicked: None,
            open_clicked: None,
            show_keep: false,
            keep_clicked: None,
            trash_mode: false,
            restore_clicked: None,
            tile: 150.0,
            lang: i18n::Lang::En,
            budget: 4,
            hover_preview: false,
            notice: None,
        };
        super::draw_cell(
            ui,
            &ctx,
            &mut cs,
            &f,
            200.0,
            150.0,
            super::ThumbFit::Filling,
        );
        frame = egui::Rect::from_min_size(ui.min_rect().min, egui::vec2(200.0, 150.0));
    });
    let mut meshes = Vec::new();
    for c in &out.shapes {
        collect_meshes(&c.shape, &mut meshes);
    }
    out.drop_without_applying_deltas();
    let picture = meshes
        .first()
        .unwrap_or_else(|| panic!("the preview is drawn: {meshes:?}"));
    assert!(
        (picture.width() - 200.0).abs() < 1.0,
        "the photograph fills the frame's width: {picture:?} in {frame:?}"
    );
    assert!(
        picture.top() < frame.top() && picture.bottom() > frame.bottom(),
        "the portrait is cut above and below instead of leaving margins: {picture:?} in {frame:?}"
    );
    assert!(
        (picture.height() - 400.0).abs() < 1.0,
        "the proportions are kept: {picture:?}"
    );
}

/// The grid is "moments": the fresh month first, inside a month the fresh ones on top, the
/// files without a date in the last group (M16, ADR 0033).
#[test]
fn the_grid_groups_by_month_from_the_newest() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-ui.db"));
    let mut may_old = file_row(1, "image", "may-old.jpg");
    may_old.taken_at = Some("2024-05-01T08:00".into());
    let mut may_new = file_row(2, "image", "may-new.jpg");
    may_new.taken_at = Some("2024-05-09T10:00".into());
    let mut april = file_row(3, "image", "april.jpg");
    april.taken_at = Some("2024-04-30T09:00".into());
    let mut undated = file_row(4, "image", "undated.jpg");
    undated.taken_at = None;
    app.items = vec![may_old, may_new, april, undated];

    let texts = window_frame(&mut app, &egui::Context::default());
    let pos = |needle: &str| {
        texts
            .iter()
            .position(|t| t == needle)
            .unwrap_or_else(|| panic!("no heading “{needle}”: {texts:?}"))
    };
    let (may, april_pos, no_date) = (pos("May 2024"), pos("April 2024"), pos("No date"));
    assert!(may < april_pos, "May is newer than April: {texts:?}");
    assert!(
        april_pos < no_date,
        "“No date” is the last group: {texts:?}"
    );
    // Inside a month the tile captions go from the fresh ones to the old ones.
    let may_new = texts.iter().position(|t| t == "2024-05-09 10:00").unwrap();
    let may_old = texts.iter().position(|t| t == "2024-05-01 08:00").unwrap();
    assert!(
        may_new < may_old,
        "inside a month the newest come first: {texts:?}"
    );
}

#[test]
fn date_order_keeps_undated_last_in_both_directions() {
    let mut app = m17_app();
    let visible: Vec<usize> = (0..app.items.len()).collect();
    app.settings.grid_sort = db::GridSort::DateDesc;
    assert_eq!(
        app.ordered(&visible),
        vec![1, 0, 2, 3],
        "the newest first, the undated last"
    );
    app.settings.grid_sort = db::GridSort::DateAsc;
    assert_eq!(
        app.ordered(&visible),
        vec![2, 0, 1, 3],
        "the oldest first, the undated still last"
    );
}

#[test]
fn months_flip_while_undated_stays_last() {
    let mut app = m17_app();
    let visible: Vec<usize> = (0..app.items.len()).collect();
    app.settings.grid_sort = db::GridSort::DateDesc;
    let desc = app.ordered(&visible);
    let keys: Vec<String> = month_groups(&desc, &app.items, false)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys, ["2024-05", "2024-04", "no date"]);
    app.settings.grid_sort = db::GridSort::DateAsc;
    let asc = app.ordered(&visible);
    let keys: Vec<String> = month_groups(&asc, &app.items, true)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(keys, ["2024-04", "2024-05", "no date"]);
}

#[test]
fn name_and_size_are_sorted() {
    let mut app = m17_app();
    app.items[0].path = "/tmp/b.jpg".into();
    app.items[1].path = "/tmp/A.jpg".into();
    app.items[2].path = "/tmp/c.jpg".into();
    let visible: Vec<usize> = (0..app.items.len()).collect();
    app.settings.grid_sort = db::GridSort::Name;
    // The name is case-insensitive: A, b, c, undated.
    assert_eq!(app.ordered(&visible), vec![1, 0, 2, 3]);
    app.settings.grid_sort = db::GridSort::SizeDesc;
    assert_eq!(
        app.ordered(&visible),
        vec![3, 1, 2, 0],
        "the big ones first: 40, 30, 20, 10"
    );
}

#[test]
fn with_semantic_search_the_search_sets_the_order() {
    let mut app = m17_app();
    app.settings.grid_sort = db::GridSort::SizeDesc;
    app.semantic_hits = Some(vec![4, 1, 3]);
    assert_eq!(app.ordered(&app.filtered()), vec![3, 0, 2]);
    // The search results are a flat list by relevance, without month groups.
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        !texts.iter().any(|t| t == "май 2024"),
        "a search does not group by month: {texts:?}"
    );
}

#[test]
fn the_flat_view_draws_the_grid_without_month_headers() {
    let mut app = m17_app();
    app.settings.grid_layout = db::GridLayout::Flat;
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        !texts.iter().any(|t| t == "май 2024"),
        "the flat view must hold no month headings: {texts:?}"
    );
    assert!(texts.iter().any(|t| t.contains("2024-05-09")), "{texts:?}");
}

#[test]
fn ctrl_and_shift_click_change_the_selection() {
    let mut app = m17_app();
    let order = m18_order(&app);
    assert_eq!(
        order,
        vec![2, 1, 3, 4],
        "the order: the newest first, the undated last"
    );

    app.pick_clicked(2, PickClick::Plain, &order);
    assert_eq!(app.picked, BTreeSet::from([2]));
    assert_eq!(app.selected, Some(2));

    app.pick_clicked(3, PickClick::Toggle, &order);
    assert_eq!(app.picked, BTreeSet::from([2, 3]), "Ctrl+click adds");
    app.pick_clicked(3, PickClick::Toggle, &order);
    assert_eq!(
        app.picked,
        BTreeSet::from([2]),
        "a second Ctrl+click removes"
    );

    app.pick_anchor = Some(2);
    app.pick_clicked(3, PickClick::Range, &order);
    assert_eq!(
        app.picked,
        BTreeSet::from([2, 1, 3]),
        "Shift+click takes a range in grid order"
    );
    assert_eq!(
        app.selected,
        Some(3),
        "the last clicked file is in the inspector"
    );

    // The reverse range gives the same set, and the anchor does not move.
    app.pick_anchor = Some(3);
    app.pick_clicked(2, PickClick::Range, &order);
    assert_eq!(app.picked, BTreeSet::from([2, 1, 3]));

    // The modifiers are read into an action: Ctrl/Cmd and Shift are different things.
    let mut mods = egui::Modifiers::default();
    assert_eq!(pick_kind(&mods), PickClick::Plain);
    mods.command = true;
    assert_eq!(pick_kind(&mods), PickClick::Toggle);
    mods.shift = true;
    assert_eq!(pick_kind(&mods), PickClick::Range);
}

#[test]
fn select_all_takes_only_what_is_visible() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-m18.db"));
    app.settings.lang = i18n::Lang::Ru;
    let mut a = file_row(1, "image", "a.jpg");
    a.size = 10;
    let mut b = file_row(2, "video", "b.mp4");
    b.size = 20;
    let mut c = file_row(3, "image", "c.jpg");
    c.size = 30;
    app.items = vec![a, b, c];
    app.kind_filter = KindFilter::Images;
    app.pick_all();
    assert_eq!(
        app.picked,
        BTreeSet::from([1, 3]),
        "the video is hidden by the filter"
    );
    assert_eq!(
        app.selected,
        Some(1),
        "the first visible file is in the inspector"
    );
    assert!(app.status.starts_with("выбрано 2"), "{}", app.status);
}

#[test]
fn esc_drops_the_selection_and_writes_to_the_status() {
    let mut app = m17_app();
    let lang = app.settings.lang;
    app.pick_all();
    assert_eq!(app.picked.len(), 4);
    let ctx = egui::Context::default();
    window_frame_with(&mut app, &ctx, vec![key_event(egui::Key::Escape)]);
    assert!(app.picked.is_empty(), "Esc drops the selection");
    assert_eq!(app.status, t(lang, "the selection is cleared"));
}

#[test]
fn a_new_filter_or_order_drops_the_selection_with_a_reason() {
    let mut app = m17_app();
    let lang = app.settings.lang;
    app.pick_all();
    app.query = "мая".into();
    app.sync_pick_scope();
    assert!(app.picked.is_empty());
    assert!(
        app.status
            .contains(t(lang, "the folder and date filter changed")),
        "{}",
        app.status
    );

    // Return the set of files and reset the comparison before changing the order.
    app.query.clear();
    app.sync_pick_scope();
    app.pick_all();
    app.settings.grid_sort = db::GridSort::Name;
    app.sync_pick_scope();
    assert!(app.picked.is_empty());
    assert!(
        app.status.contains(t(lang, "the order changed")),
        "{}",
        app.status
    );

    // A change of the view is another set of files too.
    app.pick_all();
    app.view = super::View::Dupes;
    app.sync_pick_scope();
    assert!(app.picked.is_empty());
    assert!(
        app.status.contains(t(lang, "the view changed")),
        "{}",
        app.status
    );
}

/// M22.2a: the list scales with the same "Tiles" slider as the tile and the rows. The row
/// height is 24 + 0.16 × the value, the font sizes 12–14 / 10–12 px.
#[test]
fn the_list_scales_with_the_tiles_slider() {
    assert!(
        (list_row_height(100.0) - 40.0).abs() < 0.01,
        "{}",
        list_row_height(100.0)
    );
    assert!((list_row_height(180.0) - 52.8).abs() < 0.01);
    assert!(
        (list_row_height(260.0) - 65.6).abs() < 0.01,
        "{}",
        list_row_height(260.0)
    );
    // The font sizes grow with the row and stay within 12–14 / 10–12.
    assert_eq!(list_name_px(100.0), 12.0);
    assert_eq!(list_name_px(260.0), 14.0);
    assert_eq!(list_meta_px(100.0), 10.0);
    assert_eq!(list_meta_px(260.0), 12.0);
    // One slider value for three views: the list does not reset it.
    let mut app = m17_app();
    app.tile_size = 200.0;
    app.settings.cell_style = db::CellStyle::List;
    assert_eq!(app.tile_size, 200.0);
}

/// M22.2a: the list scales with the slider — two rows are taller at 260 than at 100, and no
/// row cuts the text vertically.
#[test]
fn the_list_draws_taller_rows_with_a_bigger_slider() {
    let small = list_frame_height(100.0);
    let big = list_frame_height(260.0);
    // 40 px and 65.6 px per row, plus the gap under them: the difference matters, not the
    // initial frame offset.
    assert!((small - 84.0).abs() < 8.0, "two rows of 40 px: {small}");
    assert!((big - 135.2).abs() < 8.0, "two rows of 65.6 px: {big}");
    assert!((big - small - 51.2).abs() < 0.5, "{small} → {big}");
}

/// M22.19: the tile size moved from the content panel into the top strip; the pill is drawn
/// in every cell view, so the size never disappears with a view switch.
#[test]
fn the_size_slider_shows_in_all_three_views() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.tile_size = 200.0;
    let ctx = egui::Context::default();
    for style in [
        db::CellStyle::Tiles,
        db::CellStyle::Rows,
        db::CellStyle::List,
    ] {
        app.settings.cell_style = style;
        let strokes = window_strokes(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let pill = strokes
            .iter()
            .find(|(r, s)| s.width < 1.5 && r.top() < 50.0 && (100.0..140.0).contains(&r.width()));
        assert!(
            pill.is_some(),
            "the tile size pill is gone in the {style:?} view: {strokes:?}"
        );
    }
}

/// M22.4: the heading of the group under the top edge stays at the top of the grid area. After
/// less than one group of scrolling the first month is still named there (its own heading has
/// gone above the edge, the pinned one is drawn instead); after a whole group the next month
/// has taken its place and the first one is gone.
#[test]
fn the_month_heading_stays_pinned_while_its_group_is_on_screen() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-sticky.db"));
    app.items = sticky_rows();
    app.settings.lang = i18n::Lang::En;
    app.settings.grid_layout = db::GridLayout::Months;
    let ctx = egui::Context::default();
    let mut clock = 0.0_f64;
    let at_top = |drawn: &[(String, egui::Pos2)], needle: &str| {
        drawn
            .iter()
            .filter(|(t, _)| t == needle)
            .map(|(_, pos)| *pos)
            .min_by(|a, b| a.y.total_cmp(&b.y))
    };
    // The heading of the first group as drawn in its own place: the top edge of the grid area.
    let start = scrolled_grid(&mut app, &ctx, &mut clock, 0.0);
    let may_top = at_top(&start, "May 2024").expect("no May heading in the first frame");
    let top_caption = |drawn: &[(String, egui::Pos2)]| {
        drawn
            .iter()
            .filter(|(t, _)| t.ends_with(".jpg"))
            .min_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .cloned()
    };
    let first_caption = top_caption(&start).expect("no caption is drawn in the first frame");
    // Less than one group: the May heading is drawn pinned at the top edge although the tiles
    // have moved — and it is the only “May 2024” on the screen, so the pinned row is the one.
    let scrolled = scrolled_grid(&mut app, &ctx, &mut clock, 1.0);
    let moved_caption = top_caption(&scrolled).expect("no caption is drawn after a scroll");
    assert!(
        moved_caption.0 != first_caption.0 || moved_caption.1.y < first_caption.1.y - 1.0,
        "the grid did not scroll: {first_caption:?} vs {moved_caption:?}"
    );
    let may: Vec<egui::Pos2> = scrolled
        .iter()
        .filter(|(t, _)| t == "May 2024")
        .map(|(_, pos)| *pos)
        .collect();
    assert_eq!(
        may.len(),
        1,
        "expected exactly one pinned heading: {scrolled:?}"
    );
    assert!(
        (may[0].y - may_top.y).abs() <= 1.5,
        "the pinned heading is not at the top edge: {:?} vs {may_top:?}",
        may[0]
    );
    // A whole group further: April's heading has pushed May's out and is pinned itself.
    let further = scrolled_grid(&mut app, &ctx, &mut clock, 4.0);
    let april = at_top(&further, "April 2024").expect("no April heading after a scroll");
    assert!(
        (april.y - may_top.y).abs() <= 1.5,
        "April is not pinned at the top edge: {april:?} vs {may_top:?}"
    );
    assert!(
        !further.iter().any(|(t, _)| t == "May 2024"),
        "the May heading did not give way to the next group: {further:?}"
    );
}

/// M22.4: the next group's heading pushes the pinned one out instead of taking its place at
/// once: the pinned row slides up by exactly the overlap and disappears under the top edge.
#[test]
fn the_next_month_heading_pushes_the_pinned_one_out() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let may_y = |next_top: f32| -> f32 {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 600.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| {
            let viewport =
                egui::Rect::from_min_size(egui::pos2(100.0, 200.0), egui::vec2(600.0, 300.0));
            let heads = [
                super::MonthHead {
                    top: -40.0,
                    height: 21.0,
                    key: "2024-05".into(),
                    files: 2,
                    bytes: 1024,
                },
                super::MonthHead {
                    top: next_top,
                    height: 21.0,
                    key: "2024-04".into(),
                    files: 2,
                    bytes: 1024,
                },
            ];
            super::draw_sticky_month(ui, viewport, &heads, i18n::Lang::En);
        });
        let mut texts = Vec::new();
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut texts);
        }
        out.drop_without_applying_deltas();
        texts
            .iter()
            .find(|(t, _)| t == "May 2024")
            .map(|(_, pos)| pos.y)
            .unwrap_or_else(|| panic!("no pinned heading: {texts:?}"))
    };
    // The next heading is far below: the pinned one sits on the top edge (200 px).
    let pinned = may_y(400.0);
    assert!(
        (pinned - 200.0).abs() < 8.0,
        "not on the top edge: {pinned}"
    );
    // The next heading overlaps the last 6 px of the pinned row: it is pushed up by 6 px.
    let pushed = may_y(215.0);
    assert!(
        (pushed - (pinned - 6.0)).abs() < 0.6,
        "the heading did not slide out by the overlap: {pinned} → {pushed}"
    );
}

/// The caption band is 22 px: a long name must be cut with an ellipsis, not wrapped — a wrapped
/// first line went over the preview (found while checking M22.3 on the owner's archive).
#[test]
fn a_long_caption_name_is_cut_to_one_line() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(400.0, 200.0),
        )),
        ..Default::default()
    };
    let mut galleys = Vec::new();
    let out = ctx.run_ui(raw, |ui| {
        for (name, width) in [
            ("creeper_logotip_2026-10-16_18-38-13.png", 80.0),
            ("a.jpg", 80.0),
            ("очень_длинное_имя_снимка_на_русском.jpg", 40.0),
        ] {
            galleys.push(super::caption_name(
                ui,
                name,
                egui::FontId::monospace(10.0),
                egui::Color32::WHITE,
                width,
            ));
        }
    });
    out.drop_without_applying_deltas();
    for g in &galleys {
        assert_eq!(
            g.rows.len(),
            1,
            "a caption name must stay on one line: {g:?}"
        );
    }
    // egui keeps `text()` as it was given and cuts the row visually; the cut is the width.
    assert!(
        galleys[0].size().x <= 80.5,
        "a long name must not run past its place: {}",
        galleys[0].size().x
    );
    assert!(
        galleys[2].size().x <= 40.5,
        "a narrow tile keeps the name inside: {}",
        galleys[2].size().x
    );
    assert_eq!(galleys[1].text(), "a.jpg", "a short name is untouched");
    assert_eq!(galleys[1].rows.len(), 1);
}

/// The tiles go in rows by the frame proportion: the preview fills the tile completely, the
/// width follows the frame, the row height follows the "Tiles" slider.
#[test]
fn grid_rows_are_built_by_proportions() {
    use super::{frame_aspect, row_fit};
    // 10 frames of 4:3 in 700 px at a target height of 150: 4 in a row, height ~130.
    let a = [4.0 / 3.0; 10];
    let (n, h) = row_fit(&a, 700.0, 150.0, 2.0);
    assert_eq!(n, 4, "a row must hold four 4:3 frames");
    assert!((h - 130.0).abs() < 1.0, "the row height is {h}");
    // A lone panorama is not stretched above the target height (600 px of width).
    let (n, h) = row_fit(&[4.0], 700.0, 150.0, 2.0);
    assert_eq!(n, 1);
    assert_eq!(h, 150.0);
    // A panorama and an ordinary frame share a row: the row width is exactly 700 px.
    let (n, h) = row_fit(&[4.0, 4.0 / 3.0], 700.0, 150.0, 2.0);
    assert_eq!(n, 2);
    assert!((h * (4.0 + 4.0 / 3.0) + 2.0 - 700.0).abs() < 1.0, "h={h}");
    // A narrow window: one 4:3 frame in the row, the height no more than the target.
    let (n, h) = row_fit(&[4.0 / 3.0, 4.0 / 3.0], 200.0, 150.0, 2.0);
    assert_eq!(n, 1);
    assert!(h <= 150.0, "the height is {h}");
    // The proportion comes from the file size; a broken file gives 4:3.
    let mut f = file_row(1, "image", "a.jpg");
    assert!((frame_aspect(&f) - 4.0 / 3.0).abs() < 1e-6);
    f.width = 0;
    f.height = 0;
    assert!((frame_aspect(&f) - 4.0 / 3.0).abs() < 1e-6);
    f.width = 240;
    f.height = 320;
    assert!(
        frame_aspect(&f) < 1.0,
        "a portrait must be narrower than it is tall"
    );
}

/// M38.2: a right click on a tile opens the file menu — the three words of the owner's request.
/// The menu is drawn by the next frame, because a popup is an area of its own.
#[test]
fn a_right_click_on_a_tile_offers_the_three_file_words() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-file-menu.db",
    ));
    app.settings.grid_layout = db::GridLayout::Flat;
    app.settings.lang = i18n::Lang::En;
    app.items = (0..4)
        .map(|i| file_row(i as i64 + 1, "image", &format!("f{i}.jpg")))
        .collect();
    let ctx = egui::Context::default();
    let at = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0))
        .into_iter()
        .find(|(text, _)| text == "f0.jpg")
        .map(|(_, pos)| pos)
        .expect("the first tile has no caption");
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Default::default(),
    };
    let events = vec![egui::Event::PointerMoved(at), click(true), click(false)];
    let _ = window_frame_with(&mut app, &ctx, events);
    let texts = window_frame(&mut app, &ctx);
    for want in ["Copy the path", "Copy the name", "Open in the file manager"] {
        assert!(
            texts.iter().any(|t| t == want),
            "“{want}” is missing from the file menu: {texts:?}"
        );
    }
}
