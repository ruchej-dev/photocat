//! The tests of the layout of the whole window (M27.6).

use super::*;

/// The M22.9 measurement on the real DB: a frame of each screen without a mock-up.
/// Not in the ordinary run: `PHOTOCAT_BENCH_DB=~/.cache/photocat/photocat.db \
/// cargo test --release -- --ignored screens_without_a_mock_up_measurement --nocapture`.
#[test]
#[ignore]
fn screens_without_a_mock_up_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    // The groups of the left panel's button: the screen is measured with its content, not empty.
    app.groups = photocat_engine::dupes::find_groups(&app.items, app.max_dist);
    let faces = app.face_views.len();
    if let Some(c) = app.face_clusters.first() {
        app.face_selected_cluster = Some(c.id);
    }
    let ctx = egui::Context::default();
    super::style(&ctx);
    let mut frame = eframe::Frame::_new_kittest();
    let size = egui::vec2(1240.0, 840.0);
    let mut t = 0.0_f64;
    let mut drive = |app: &mut App, t: &mut f64| {
        let raw = egui::RawInput {
            time: Some(*t),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let start = Instant::now();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        out.drop_without_applying_deltas();
        *t += 1.0 / 60.0;
        ms
    };
    for (view, screen) in [
        (View::Dupes, "duplicates"),
        (View::Faces, "faces"),
        (View::Trash, "trash"),
        (View::Integrity, "integrity"),
    ] {
        app.view = view;
        // Both palettes (M22.11): the light theme must cost what the dark one costs, and on the
        // real archive no word, fill or line may fall off the palette of the theme in use.
        for (mode, name, theme) in [
            (db::ThemeMode::Dark, "dark", super::DARK),
            (db::ThemeMode::Light, "light", super::LIGHT),
        ] {
            app.settings.theme = mode;
            let mut times = Vec::new();
            for _ in 0..40 {
                times.push(drive(&mut app, &mut t));
            }
            times.sort_by(|a, b| a.total_cmp(b));
            let p = |q: f32| times[((times.len() - 1) as f32 * q) as usize];
            println!(
                "{screen} ({name}): {} files, {} groups, {faces} faces; p50 {:.2} ms ({:.0} fps), p95 {:.2} ms",
                n,
                app.groups.len(),
                p(0.50),
                1000.0 / p(0.50),
                p(0.95)
            );
            assert_palette(&mut app, &ctx, screen, theme);
        }
    }
}

/// M26.6: the layout survives a narrow window — the owner's complaint that the whole layout
/// drifts apart at a narrow window.
/// Six sizes from 700×600 to 2539×1000 and every screen: no word and no target leaves the
/// window, no two of them overlap, the ribbon is one row while it fits and two when it does not,
/// the left panel scrolls instead of clipping its pinned part, and every dialog fits.
#[test]
fn the_layout_survives_a_narrow_window() {
    use super::{HEAD_ROW_H, LEFT_W};
    let sizes = [
        egui::vec2(700.0, 600.0),
        egui::vec2(900.0, 700.0),
        egui::vec2(1100.0, 800.0),
        egui::vec2(1240.0, 840.0),
        egui::vec2(1691.0, 1021.0),
        egui::vec2(2539.0, 1000.0),
    ];
    let views = [
        (View::Grid, "grid"),
        (View::Albums, "albums"),
        (View::Calendar, "calendar"),
        (View::Faces, "faces"),
        (View::Dupes, "dupes"),
        (View::Trash, "trash"),
        (View::Integrity, "integrity"),
    ];
    let ctx = egui::Context::default();
    for lang in [i18n::Lang::En, i18n::Lang::Ru] {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-narrow.db"));
        fake_model_dir(&mut app);
        app.items = m17_rows();
        app.tags.insert(1, vec![("beach".into(), 0.9)]);
        app.tags.insert(3, vec![("cake".into(), 0.7)]);
        app.tag_dists = embed::tag_distributions(&app.tags);
        app.tag_filters = vec!["beach".into()];
        app.settings.lang = lang;
        app.details_open = true;
        for size in sizes {
            let win = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            for (view, name) in views {
                app.view = view;
                let words = clipped_words_at(&mut app, &ctx, size);
                for (text, r) in &words {
                    assert!(
                        win.contains_rect(*r),
                        "{name} at {}×{} paints “{text}” outside the window: {r:?}",
                        size.x,
                        size.y
                    );
                }
                for i in 0..words.len() {
                    for j in (i + 1)..words.len() {
                        assert!(
                            !strict_overlap(&words[i], &words[j]),
                            "{name} at {}×{}: “{}” {:?} overlaps “{}” {:?}",
                            size.x,
                            size.y,
                            words[i].0,
                            words[i].1,
                            words[j].0,
                            words[j].1
                        );
                    }
                }
                let targets = targets_at(&mut app, &ctx, size);
                for (text, r) in &targets {
                    assert!(
                        win.contains_rect(*r),
                        "{name} at {}×{} has a target outside the window: “{text}” {r:?}",
                        size.x,
                        size.y
                    );
                }
                for i in 0..targets.len() {
                    for j in (i + 1)..targets.len() {
                        assert!(
                            !strict_overlap(&targets[i], &targets[j]),
                            "{name} at {}×{}: the target “{}” {:?} overlaps “{}” {:?}",
                            size.x,
                            size.y,
                            targets[i].0,
                            targets[i].1,
                            targets[j].0,
                            targets[j].1
                        );
                    }
                }
            }
        }
    }

    // The ribbon: the title on its own row under 900 px, next to the controls above it.
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-narrow-ribbon.db",
    ));
    app.items = m17_rows();
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    for size in sizes {
        app.view = View::Grid;
        let targets = targets_at(&mut app, &ctx, size);
        let at = |needle: &str| {
            targets
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, r)| *r)
                .unwrap_or_else(|| panic!("no “{needle}” at {}×{}: {targets:?}", size.x, size.y))
        };
        let title = clipped_words_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(text, r)| text == "All files" && r.min.x >= LEFT_W)
            .map(|(_, r)| r)
            .expect("the view title is drawn");
        let tile = at("Tile");
        let sort = at("Sort");
        // The title and its facts never run under the controls of the ribbon.
        assert!(
            title.min.x >= LEFT_W && title.max.x <= size.x,
            "the title leaves the content panel at {}×{}: {title:?}",
            size.x,
            size.y
        );
        // The controls stand in the content panel: not under the left panel, not past the edge.
        for (what, r) in [("tile", tile), ("sort", sort)] {
            assert!(
                r.min.x >= LEFT_W && r.max.x <= size.x,
                "the ribbon's {what} left the content panel at {}×{}: {r:?}",
                size.x,
                size.y
            );
        }
        // One row while the title and the controls fit with `RIBBON_ROW_GAP` to spare: it
        // holds at every wide window and never at the narrowest one.
        let same_row = title.max.y > tile.min.y && title.min.y < tile.max.y;
        if size.x >= 1240.0 {
            assert!(
                same_row,
                "at {}×{} the ribbon must be one row: {title:?} {tile:?}",
                size.x, size.y
            );
            assert!(
                tile.min.x - title.max.x >= super::RIBBON_ROW_GAP - 40.0,
                "the title runs into the controls at {}×{}: {title:?} {tile:?}",
                size.x,
                size.y
            );
        }
        // The layout switch ("Flat / By months") leaves the row for the "Sort" menu at the
        // narrowest window: the smaller group still fits, the full one does not.
        let flat = targets.iter().find(|(text, _)| text == "Flat");
        if size.x <= 700.0 {
            assert!(
                flat.is_none(),
                "at {}×{} the layout switch still takes the row",
                size.x,
                size.y
            );
        } else if size.x >= 1240.0 {
            assert!(
                flat.is_some(),
                "at {}×{} the layout switch disappeared",
                size.x,
                size.y
            );
        }
        // A longer title wraps the ribbon at the narrowest window: the controls take a second
        // row and the row of the title is the `HEAD_ROW_H` band.
        if size.x <= 700.0 {
            app.view = View::Dupes;
            let words = clipped_words_at(&mut app, &ctx, size);
            let dupes_targets = targets_at(&mut app, &ctx, size);
            let title = words
                .iter()
                .find(|(text, r)| text == "Duplicates & series" && r.min.x >= LEFT_W)
                .map(|(_, r)| *r)
                .expect("the title of the duplicates screen");
            let tile = dupes_targets
                .iter()
                .find(|(text, _)| text == "Tile")
                .map(|(_, r)| *r)
                .expect("the cell views of the duplicates screen");
            assert!(
                title.max.y <= tile.min.y,
                "at {}×{} the controls must take a second row: title {title:?}, tile {tile:?}",
                size.x,
                size.y
            );
            assert!(
                tile.max.y - title.min.y <= HEAD_ROW_H + 32.0,
                "the wrapped ribbon is taller than its two rows at {}×{}: {tile:?} {title:?}",
                size.x,
                size.y
            );
            app.view = View::Grid;
        }
        // The card keeps a panel of its own only above 1200 px: under it, the card moves into
        // the left panel, where it lies in the scrolling part of the panel.
        let card = clipped_words_at(&mut app, &ctx, size)
            .into_iter()
            .find(|(text, _)| text == "File details")
            .map(|(_, r)| r);
        match card {
            Some(r) => assert!(
                size.x >= super::DETAILS_MIN_W && r.min.x > LEFT_W,
                "at {}×{} the card is drawn outside the right panel: {r:?}",
                size.x,
                size.y
            ),
            None => assert!(
                size.x < super::DETAILS_MIN_W,
                "at {}×{} the right panel with the card disappeared: {size:?}",
                size.x,
                size.y
            ),
        }
    }

    // A 600 px window scrolls the whole left panel: the pinned part is reachable, not clipped.
    app.settings.lang = i18n::Lang::En;
    let short = egui::vec2(700.0, 600.0);
    let mut clock = 0.0;
    let top = scrolled_panel_at(&mut app, &ctx, &mut clock, 0.0, short);
    assert!(
        top.iter().any(|(text, _)| text == "WORKING CATALOG"),
        "the catalog block is not drawn at 700×600: {top:?}"
    );
    let down = scrolled_panel_at(&mut app, &ctx, &mut clock, 1.0, short);
    let words: Vec<&String> = down.iter().map(|(text, _)| text).collect();
    assert!(
        words.iter().any(|t| t.starts_with("No preview"))
            || words.iter().any(|t| t.starts_with("No date")),
        "the filter chips of the left panel are unreachable at 700×600: {down:?}"
    );
    assert!(
        !words.iter().any(|t| *t == "WORKING CATALOG"),
        "the panel did not scroll as a whole at 700×600: {down:?}"
    );

    // Every dialog fits the smallest window and keeps its words inside.
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-narrow-dialogs.db",
    ));
    app.items = m17_rows();
    app.settings.lang = i18n::Lang::En;
    let size = egui::vec2(700.0, 600.0);
    app.settings_open = true;
    assert_dialog_fits(&mut app, size, "settings", |app, c| app.settings_modal(c));
    app.settings_open = false;
    app.roots_open = true;
    assert_dialog_fits(&mut app, size, "folders", |app, c| app.roots_modal(c));
    app.roots_open = false;
    app.picker_open = true;
    assert_dialog_fits(&mut app, size, "picker", |app, c| app.picker_modal(c));
    // The same picker in its export role (M36.2): other words, the same frame.
    app.picker_role = crate::app::FolderPick::ExportTarget;
    assert_dialog_fits(&mut app, size, "picker (export)", |app, c| app.picker_modal(c));
    app.picker_role = crate::app::FolderPick::AddRoot;
    app.picker_open = false;
    app.storage_confirm = Some(StorageAction::Thumbs);
    assert_dialog_fits(&mut app, size, "storage", |app, c| app.storage_modal(c));
    app.storage_confirm = None;
    app.album_dialog = Some(AlbumDialog::New);
    assert_dialog_fits(&mut app, size, "album", |app, c| app.album_modal(c));
    app.album_dialog = None;
    app.export_open = true;
    assert_dialog_fits(&mut app, size, "export", |app, c| app.export_modal(c));
    app.export_open = false;
    app.trash_confirm = true;
    assert_dialog_fits(&mut app, size, "trash", |app, c| app.trash_modal(c));
    app.trash_confirm = false;
    app.album_pick = Some(super::AlbumPick {
        files: vec![1],
        target: 0,
        new_name: String::new(),
        filter: String::new(),
    });
    assert_dialog_fits(&mut app, size, "album pick", |app, c| {
        app.album_pick_modal(c)
    });
    app.album_pick = None;
    app.limited_open = true;
    app.tools_missing = vec![tools::Tool::Ffmpeg];
    assert_dialog_fits(&mut app, size, "limited feature", |app, c| {
        app.limited_modal(c)
    });
    app.limited_open = false;
}
