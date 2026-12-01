//! The tests of the full-screen viewer and its player controls (M27.6).

use super::*;

/// The full screen on the real DB: the frame, the face chips, the series strip and the
/// inspector, sixteen 1240×840 frames. The numbers go to `docs/ARCHITECTURE.md`
/// § Measurements.
/// `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored viewer_measurement --nocapture`.
#[test]
#[ignore]
fn viewer_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    // The day with the most snapshots: the series strip is part of the measurement.
    let mut best = (0usize, 0i64);
    for r in app
        .items
        .iter()
        .filter(|r| r.kind == "image" && r.taken_at.is_some())
    {
        let day = r.taken_at.as_deref().map(|d| &d[..10.min(d.len())]);
        let same = app
            .items
            .iter()
            .filter(|x| x.taken_at.as_deref().map(|d| &d[..10.min(d.len())]) == day)
            .count();
        if same > best.0 {
            best = (same, r.id);
        }
    }
    assert!(best.1 != 0, "a photo with a date in the corpus");
    app.open_viewer(best.1);
    app.viewer.as_mut().expect("the viewer is open").inspector = true;
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut frame = eframe::Frame::_new_kittest();
    let size = egui::vec2(1240.0, 840.0);
    let mut drive = |app: &mut App, t: f64| -> f32 {
        let raw = egui::RawInput {
            time: Some(t),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let start = Instant::now();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        out.drop_without_applying_deltas();
        ms
    };
    let mut t = 0.0_f64;
    for (inspector, word) in [
        (false, "frame + chips + strip"),
        (true, "frame + chips + strip + inspector"),
    ] {
        app.viewer.as_mut().expect("the viewer is open").inspector = inspector;
        for _ in 0..4 {
            drive(&mut app, t);
            t += 1.0 / 60.0;
        }
        let mut times = Vec::new();
        for _ in 0..16 {
            times.push(drive(&mut app, t));
            t += 1.0 / 60.0;
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
        println!(
            "corpus {n} files, full screen ({word}): p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
            p(0.50),
            1000.0 / p(0.50),
            p(0.95),
            p(0.99)
        );
    }
    let faces = app.viewer_faces.as_ref().map(|(_, f)| f.len()).unwrap_or(0);
    let (day, series) = app
        .viewer
        .as_ref()
        .map(|v| (v.day.clone(), v.series.len()))
        .unwrap_or_default();
    println!("the series of {day:?} — {series} snapshots, {faces} faces on the frame");
}

/// M21.5: the full screen and the player controls are translated completely: the heading,
/// paging, the slideshow, the scale, the text on a photo and the caption over a video frame.
#[test]
fn english_translates_the_full_screen() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-i18n.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    for want in [
        "Back to the grid",
        "Full screen",
        "Fit",
        "1:1",
        "Rotate",
        "Inspector",
        "Zoom out",
        "Zoom in",
        "interval:",
        "3 s",
        "Text on the photo",
        "Show faces",
        "In the system viewer",
        "1 of 1",
        "the full frame is loading…",
    ] {
        assert!(
            texts.iter().any(|t| t == want || t.contains(want)),
            "missing “{want}” on the full screen: {texts:?}"
        );
    }
    for ru in [
        "К сетке",
        "Вписать",
        "Уменьшить",
        "Повернуть",
        "Инспектор",
        "интервал:",
        "Текст на фото",
        "Показать лица",
        "В системном просмотрщике",
        "масштаб",
        "полный кадр загружается",
        "из",
    ] {
        assert!(
            !texts.iter().any(|t| t.contains(ru)),
            "the Russian label “{ru}” is left on the full screen: {texts:?}"
        );
    }
    // Video: the caption on the big ▶ button is translated too.
    app.items = vec![file_row(2, "video", "b.mp4")];
    app.open_viewer(2);
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts.iter().any(|t| t.contains("press ▶ to play")),
        "the video label is not translated: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("нажмите ▶")),
        "a Russian label is left on the video: {texts:?}"
    );
}

/// M38.2: the playback row of a photo keeps one line and one order — the interval on the left,
/// the way to the system viewer on the right, both between the transport and the edge.
#[test]
fn the_playback_row_of_a_photo_is_one_line_in_one_order() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-playback.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let at = viewer_frame_positions(&mut app, &ctx);
    let find = |want: &str| {
        at.iter()
            .find(|(text, _)| text == want)
            .map(|(_, pos)| *pos)
            .unwrap_or_else(|| panic!("“{want}” is not on the playback row: {at:?}"))
    };
    let interval = find("interval:");
    let three = find("3 s");
    let system = find("In the system viewer");
    assert!(
        (interval.y - system.y).abs() < 12.0 && (three.y - system.y).abs() < 12.0,
        "the interval and the system viewer are on different rows: {interval:?}, {system:?}"
    );
    assert!(
        interval.x < three.x && three.x < system.x,
        "the playback row is out of order: {interval:?}, {three:?}, {system:?}"
    );
}

/// M38.2: F11 is the system full screen of the viewer and F11 again leaves it; the flag lives in
/// the viewer, so every frame redraws the same picture.
#[test]
fn f11_switches_the_viewer_full_screen_and_back() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-fullscreen.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let _ = viewer_frame(&mut app, &ctx, Some(egui::Key::F11));
    assert!(
        app.viewer.as_ref().is_some_and(|v| v.fullscreen),
        "F11 did not enter the system full screen"
    );
    // The transport is over the frame, and the way out of the full screen is in it.
    let texts = viewer_frame(&mut app, &ctx, None);
    for want in ["Leave full screen", "interval:", "In the system viewer"] {
        assert!(
            texts.iter().any(|t| t == want),
            "“{want}” left the full screen: {texts:?}"
        );
    }
    let _ = viewer_frame(&mut app, &ctx, Some(egui::Key::F11));
    assert!(
        app.viewer.as_ref().is_some_and(|v| !v.fullscreen),
        "F11 did not leave the system full screen"
    );
}

/// M39.2: in the system full screen the frame itself is the screen — no header, no tools row and
/// no series strip — and the transport lies over the bottom edge, out of the way of the picture.
#[test]
fn the_full_screen_is_the_frame_alone() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-frame-alone.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    // The windowed viewer is a dialog with a margin — the check below means something only
    // because it is false there. The dialog's backdrop is a translucent black, the picture well
    // is an opaque tone of the theme, so the two are told apart.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1240.0, 840.0));
    let covers = |rects: &[(egui::Rect, egui::Color32)]| {
        rects.iter().any(|(r, fill)| {
            (r.min - screen.min).length() < 0.5
                && (r.max - screen.max).length() < 0.5
                && fill.to_srgba_unmultiplied()[..3] != [0, 0, 0]
        })
    };
    assert!(
        !covers(&viewer_frame_rects(&mut app, &ctx)),
        "the windowed viewer already covers the screen"
    );
    let _ = viewer_frame(&mut app, &ctx, Some(egui::Key::F11));
    let texts = viewer_frame_positions(&mut app, &ctx);
    for gone in ["Back to the grid", "Fit", "Rotate", "Inspector", "Full screen"] {
        assert!(
            !texts.iter().any(|(t, _)| t == gone),
            "“{gone}” is still drawn in the system full screen: {texts:?}"
        );
    }
    let (_, y) = texts
        .iter()
        .find(|(t, _)| t == "Leave full screen")
        .unwrap_or_else(|| {
            panic!("the way out of the system full screen is not drawn: {texts:?}")
        });
    assert!(
        y.y > 700.0,
        "the transport does not lie on the bottom edge: {y:?}"
    );
    let rects = viewer_frame_rects(&mut app, &ctx);
    assert!(covers(&rects), "the frame does not cover the screen: {rects:?}");
}

/// M39.2: the controls of the system full screen lie over the frame in an area of their own — a
/// press on "Leave full screen" is taken there and not by the picture underneath.
#[test]
fn the_word_on_the_plate_leaves_the_full_screen() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-leave-fullscreen.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let _ = viewer_frame(&mut app, &ctx, Some(egui::Key::F11));
    // The head of the plate: the word is drawn at 13..149 px of a 1240 px window.
    let at = egui::pos2(70.0, 814.0);
    let click = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let _ = viewer_frame_with(
        &mut app,
        &ctx,
        vec![egui::Event::PointerMoved(at), click(true)],
    );
    let _ = viewer_frame_with(&mut app, &ctx, vec![click(false)]);
    assert!(
        app.viewer.as_ref().is_some_and(|v| !v.fullscreen),
        "the word on the plate did not leave the system full screen"
    );
}

/// M39.2: the controls of the system full screen go away by themselves — a rested pointer leaves
/// the frame alone; a key brings them back.
#[test]
fn the_controls_of_the_full_screen_go_away_while_the_pointer_rests() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-controls-away.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let _ = viewer_frame(&mut app, &ctx, Some(egui::Key::F11));
    if let Some(v) = app.viewer.as_mut() {
        v.overlay_until = std::time::Instant::now() - std::time::Duration::from_secs(1);
    }
    let texts = viewer_frame(&mut app, &ctx, None);
    for gone in ["Leave full screen", "interval:", "In the system viewer"] {
        assert!(
            !texts.iter().any(|t| t == gone),
            "“{gone}” is still drawn over the frame: {texts:?}"
        );
    }
    let texts = viewer_frame(&mut app, &ctx, Some(egui::Key::ArrowRight));
    assert!(
        texts.iter().any(|t| t == "Leave full screen"),
        "a key did not bring the controls back: {texts:?}"
    );
}

/// M26.12: a video the built-in player refuses does not start anything by itself — the
/// viewer names the reason and offers the external player as a press only.
#[test]
fn a_refused_video_explains_itself_and_starts_nothing() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-refused-video.db",
    ));
    let mut row = file_row(1, "video", "broken.mp4");
    row.path = "/tmp/photocat-test-no-such-video.mp4".into();
    app.items = vec![row.clone()];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    app.start_video_playback(&row);
    assert!(
        app.video_error.is_some(),
        "the refusal is not remembered: {:?}",
        app.video_error
    );
    assert!(
        app.video_child.is_none(),
        "the app started an external player by itself"
    );
    let reason = app
        .video_error
        .as_ref()
        .map(|e| e.reason.clone())
        .unwrap_or_default();
    assert!(
        reason.contains("No such file") || reason.contains("no such file"),
        "the reason is not the real one: {reason}"
    );
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    for want in [
        "The built-in player cannot open this video",
        "Copy the reason",
        "Open in the system player",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the refusal card: {texts:?}"
        );
    }
    assert!(
        texts
            .iter()
            .any(|t| t.contains("No such file") || t.contains("no such file")),
        "the viewer does not show the reason: {texts:?}"
    );
    // The next file starts with a clean slate.
    app.stop_video();
    assert!(app.video_error.is_none(), "the refusal outlives the file");
}

/// M37.3: a refusal in the middle of a file is the same refusal as at its start — the viewer
/// shows the reason and offers the way out instead of an empty frame.
#[test]
fn a_refusal_while_playing_offers_the_same_way_out() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-refused-frame.db",
    ));
    let row = file_row(4, "video", "old.mov");
    app.items = vec![row.clone()];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(4);
    app.video_id = Some(4);
    app.playback_failed("the frame format yuv422p10le is not supported".into());
    assert_eq!(app.video_id, None, "the player is gone");
    let err = app.video_error.as_ref().expect("the refusal is remembered");
    assert_eq!(err.file_id, 4);
    assert_eq!(err.path, row.path);
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    for want in [
        "The built-in player cannot open this video",
        "Copy the reason",
        "Open in the system player",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the refusal card: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|t| t.contains("yuv422p10le")),
        "the viewer does not show the reason: {texts:?}"
    );
}

#[test]
fn paging_wraps_around_and_resets_the_slideshow_timer() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    let mut v = viewer_with(vec![7, 8, 9], 0);
    app.viewer_step(&mut v, 1);
    assert_eq!(v.idx, 1);
    app.viewer_step(&mut v, 1);
    assert_eq!(v.idx, 2);
    app.viewer_step(&mut v, 1);
    assert_eq!(
        v.idx, 0,
        "the last file gives way to the first, as in a slideshow"
    );
    app.viewer_step(&mut v, -1);
    assert_eq!(v.idx, 2);
    assert!(v.last_advance.elapsed() < std::time::Duration::from_millis(100));
}

/// Changing the file stops the player: without it `video_id` stays from the old frame and
/// `poll_video` keeps drawing it over the new photo.
#[test]
fn changing_the_file_stops_the_video() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.video_id = Some(7);
    let mut v = viewer_with(vec![7, 8], 0);
    app.viewer_step(&mut v, 1);
    assert_eq!(app.video_id, None);
    assert_eq!(v.idx, 1);
}

/// The owner: "paging back and forth shows nothing". A video must be shown with its cover
/// frame and a ▶ button, and the arrow must open the next file.
#[test]
fn the_video_view_draws_the_button_and_pages_with_arrows() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.items = vec![
        file_row(1, "image", "a.jpg"),
        file_row(2, "video", "b.mp4"),
        file_row(3, "image", "c.jpg"),
    ];
    // The behaviour is checked, not the language: the captions on the frame are Russian.
    app.settings.lang = i18n::Lang::Ru;
    app.open_viewer(2);
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts.iter().any(|t| t.contains("нажмите ▶")),
        "a big ▶ button must sit on the video frame: {texts:?}"
    );
    let texts = viewer_frame(&mut app, &ctx, Some(egui::Key::ArrowRight));
    assert_eq!(app.viewer.as_ref().expect("the viewer is open").idx, 2);
    assert!(
        texts.iter().any(|t| t == "c.jpg"),
        "the title must show the next file: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("нажмите ▶")),
        "the photo has no ▶ button: {texts:?}"
    );
}

/// The previous photo is held on the screen while the next frame loads. A video has no
/// "next frame" — otherwise after paging an old photo stayed over the video and the owner
/// saw "nothing is shown".
#[test]
fn switching_to_a_video_keeps_no_previous_photo() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "video", "b.mp4")];
    app.settings.lang = i18n::Lang::Ru;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let prev = ctx.load_texture(
        "prev",
        egui::ColorImage::from_rgba_unmultiplied([2, 2], &[200u8; 16]),
        egui::TextureOptions::LINEAR,
    );
    app.viewer_tex = Some((1, prev));
    let texts = viewer_frame(&mut app, &ctx, Some(egui::Key::ArrowRight));
    assert!(
        texts.iter().any(|t| t == "b.mp4"),
        "the next file must open: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("загрузка следующего кадра")),
        "the previous photo's frame must not stay on the video: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("нажмите ▶")),
        "the video must hold a ▶ button: {texts:?}"
    );
}

#[test]
fn paging_a_single_file_does_nothing() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    let mut v = viewer_with(vec![7], 0);
    app.viewer_step(&mut v, 1);
    assert_eq!(v.idx, 0);
}

/// M13d: at a scale above 100% the frame is dragged with the mouse, and at "fit" the offset
/// is reset — otherwise a new photo would open cropped.
#[test]
fn changing_the_file_centres_the_frame() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    let mut v = viewer_with(vec![7, 8], 0);
    v.pan = egui::vec2(40.0, -10.0);
    app.viewer_step(&mut v, 1);
    assert_eq!(v.pan, egui::Vec2::ZERO);
}

/// The offset does not tear the frame away from the edges of the area; the side that is
/// fitted stands in the centre.
#[test]
fn panning_keeps_the_frame_off_the_edges() {
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
    // A fitted frame: there is nothing to drag.
    assert_eq!(
        clamp_pan(egui::vec2(50.0, -20.0), egui::vec2(400.0, 300.0), area),
        egui::Vec2::ZERO
    );
    // Twice the area: 200 px to each side and 150 px up and down.
    assert_eq!(
        clamp_pan(egui::vec2(999.0, -999.0), egui::vec2(800.0, 600.0), area),
        egui::vec2(200.0, -150.0)
    );
    // Wider than the area but lower than it: it moves horizontally only.
    assert_eq!(
        clamp_pan(egui::vec2(0.0, 80.0), egui::vec2(1000.0, 200.0), area),
        egui::Vec2::ZERO
    );
}

/// The drag hint is visible only when there is something to drag: at "fit" it would be a
/// promise the code does not keep.
#[test]
fn the_pan_hint_shows_only_when_zoomed() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::Ru;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        !texts.iter().any(|t| t.contains("перетаскивание")),
        "at 100 % zoom there is no panning hint: {texts:?}"
    );
    app.viewer.as_mut().expect("the viewer is open").zoom = 2.0;
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("перетаскивание — сдвиг кадра")),
        "at 200 % zoom a panning hint is needed: {texts:?}"
    );
}

/// M22.7: the series is the day of the current file — the neighbours in viewer order with
/// their position inside the day. A file of another date is not in it, and a file without
/// a date has no series at all.
#[test]
fn the_series_is_the_day_of_the_current_file() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-series.db"));
    let mut other = file_row(2, "image", "b.jpg");
    other.taken_at = Some("2024-05-02T09:00".into());
    let mut late = file_row(3, "image", "c.jpg");
    late.taken_at = Some("2024-05-01T23:00".into());
    app.items = vec![file_row(1, "image", "a.jpg"), other, late];
    let v = viewer_with(vec![1, 2, 3], 0);
    let (day, series) = app.viewer_series(&v);
    assert_eq!(day.as_deref(), Some("2024-05-01"));
    assert_eq!(
        series.iter().map(|s| s.idx).collect::<Vec<_>>(),
        vec![0, 2],
        "only the two snapshots of that day"
    );
    assert_eq!(series.iter().map(|s| s.pos).collect::<Vec<_>>(), vec![1, 2]);

    app.items[0].taken_at = None;
    let (day, series) = app.viewer_series(&viewer_with(vec![1, 2], 0));
    assert!(day.is_none(), "a file without a date has no series");
    assert!(series.is_empty());
}

/// M22.7: a turn by 90° swaps the sides of the frame, and the box of a face turns with it.
#[test]
fn a_turn_by_ninety_degrees_swaps_the_sides_of_the_frame() {
    let portrait = egui::vec2(240.0, 320.0);
    assert_eq!(
        rotated_size(egui::vec2(320.0, 240.0), 0),
        egui::vec2(320.0, 240.0)
    );
    assert_eq!(rotated_size(egui::vec2(320.0, 240.0), 1), portrait);
    assert_eq!(
        rotated_size(egui::vec2(320.0, 240.0), 2),
        egui::vec2(320.0, 240.0)
    );
    assert_eq!(rotated_size(egui::vec2(320.0, 240.0), 3), portrait);

    let center = egui::pos2(100.0, 100.0);
    let r = egui::Rect::from_min_size(egui::pos2(80.0, 90.0), egui::vec2(20.0, 10.0));
    assert_eq!(rotate_rect(r, center, 0), r);
    let turned = rotate_rect(r, center, 1);
    assert_eq!(
        turned,
        egui::Rect::from_min_size(egui::pos2(100.0, 80.0), egui::vec2(10.0, 20.0))
    );
    assert_eq!(
        rotate_rect(r, center, 2),
        egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(20.0, 10.0))
    );
}

/// M22.7: "1:1" is the scale where one image pixel takes one screen pixel, not "100 %".
#[test]
fn one_to_one_shows_the_frame_as_it_is_stored() {
    let area = egui::vec2(896.0, 620.0);
    // A 1920×1080 frame is fitted at 0.4667 and needs 2.14× to be seen pixel for pixel.
    let z = one_to_one_zoom(egui::vec2(1920.0, 1080.0), area);
    assert!((z - 2.1429).abs() < 0.001, "got {z}");
    // A small frame is not blown up: the fit is 100 % already, the floor keeps it sane.
    assert_eq!(one_to_one_zoom(egui::vec2(320.0, 240.0), area), 0.5);
    // A huge frame is capped by MAX_ZOOM rather than by an endless scale.
    assert_eq!(
        one_to_one_zoom(egui::vec2(20000.0, 15000.0), area),
        MAX_ZOOM
    );
}

/// M22.7: a turn is about one file; the next one is shown the way it is stored.
#[test]
fn turning_the_view_does_not_follow_the_next_file() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-turn.db"));
    let mut v = viewer_with(vec![7, 8], 0);
    v.rotation = 1;
    app.viewer_step(&mut v, 1);
    assert_eq!(v.rotation, 0);
}

/// M22.7: the full screen shows the series of the day under the frame.
#[test]
fn the_full_screen_draws_the_series_of_the_day() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-series-frame.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "image", "b.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let positions = viewer_frame_positions(&mut app, &ctx);
    let texts: Vec<String> = positions.iter().map(|(t, _)| t.clone()).collect();
    assert!(
        texts.iter().any(|t| t == "SERIES"),
        "the strip has a label: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "2024-05-01"),
        "the strip names the day: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "· 2 files"),
        "the strip counts the snapshots of the day: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "1") && texts.iter().any(|t| t == "2"),
        "every neighbour carries its position in the day: {texts:?}"
    );
    // Neither the tools row nor the strip is cut off by the modal: the window is 840 px, the
    // modal keeps a 24 px margin, a row of buttons is 26 px and a 64×48 thumbnail ends 14 px
    // below the top of its number.
    let bottom = positions
        .iter()
        .filter(|(t, _)| t == "1" || t == "2")
        .map(|(_, p)| p.y)
        .fold(0.0_f32, f32::max);
    assert!(
        bottom + 14.0 <= 816.0,
        "the series strip must fit the modal: the number at {bottom} with a 48 px thumbnail"
    );
    let tools = positions
        .iter()
        .find(|(t, _)| t == "Zoom out")
        .map(|(_, p)| p.y)
        .expect("the tools row is drawn");
    assert!(
        tools + 20.0
            <= positions
                .iter()
                .find(|(t, _)| t == "SERIES")
                .map(|(_, p)| p.y)
                .expect("the strip is below the frame"),
        "the tools row comes before the strip"
    );
    // A narrow window wraps the tools row instead of clipping it, and the body follows: the
    // strip still ends above the bottom edge of the modal.
    let narrow = viewer_frame_positions_at(&mut app, &ctx, egui::vec2(760.0, 620.0));
    let bottom = narrow
        .iter()
        .filter(|(t, _)| t == "1" || t == "2")
        .map(|(_, p)| p.y)
        .fold(0.0_f32, f32::max);
    assert!(
        bottom > 0.0 && bottom + 14.0 <= 596.0,
        "at 760×620 the strip must fit the modal: the number at {bottom}"
    );
}

/// M22.7, M22.28: the boxes of the found faces are a tool, off by default; the "Show faces"
/// word turns them on, and then they are marked with the name and the score.
#[test]
fn the_full_screen_hides_the_face_boxes_until_asked() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-faces.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.viewer_faces = Some((
        1,
        vec![db::FaceBox {
            id: 10,
            x: 10,
            y: 20,
            w: 30,
            h: 40,
            score: 0.92,
            cluster_id: Some(7),
            label: "Lisa".into(),
        }],
    ));
    app.open_viewer(1);
    let ctx = egui::Context::default();
    let tex = ctx.load_texture(
        "frame",
        egui::ColorImage::from_rgba_unmultiplied([4, 3], &[200u8; 48]),
        egui::TextureOptions::LINEAR,
    );
    app.viewer_tex = Some((1, tex));
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        !texts.iter().any(|t| t.contains("(92%)")),
        "the boxes are hidden by default: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Show faces"),
        "the tool is on the row: {texts:?}"
    );
    // The word turns the boxes on: the face is named over the frame.
    app.viewer.as_mut().expect("the viewer is open").show_faces = true;
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts.iter().any(|t| t == "Lisa (92%)"),
        "the face is named over the frame: {texts:?}"
    );
    // Without faces nothing is marked: an empty list draws no chips.
    app.viewer_faces = Some((1, Vec::new()));
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        !texts.iter().any(|t| t.contains("(92%)")),
        "no faces, no chips: {texts:?}"
    );
    // A turned frame is drawn through the mesh and keeps the chips over it.
    app.viewer_faces = Some((
        1,
        vec![db::FaceBox {
            id: 10,
            x: 10,
            y: 20,
            w: 30,
            h: 40,
            score: 0.92,
            cluster_id: Some(7),
            label: "Lisa".into(),
        }],
    ));
    app.viewer.as_mut().expect("the viewer is open").rotation = 1;
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts.iter().any(|t| t == "Lisa (92%)"),
        "the chip turns with the frame: {texts:?}"
    );
}
