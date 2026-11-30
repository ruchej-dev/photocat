//! The tests of the "Duplicates & series" screen (M27.6).

use super::*;

/// M21.4: the "Duplicates and series" screen is translated completely — the control panel,
/// the tile captions and the group row; the names of the duplicate formats (`reason`, `advice`)
/// are data of the `dupes` module, M21.6 translates them together with the CLI reports.
#[test]
fn english_translates_the_duplicates_screen() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-dupes-i18n.db"));
    let mut a = file_row(1, "image", "a.jpg");
    let mut b = file_row(2, "image", "b.jpg");
    a.sha256 = "same".into();
    b.sha256 = "same".into();
    app.items = vec![a, b];
    app.groups = photocat_engine::dupes::find_groups(&app.items, 6);
    assert_eq!(app.groups.len(), 1, "one group of exact copies");
    app.settings.lang = i18n::Lang::En;
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    app.view = View::Dupes;
    // A taller frame: the two "missing" filter chips (M25.4) start the scrolling part 28 px
    // lower, so the last control of the duplicates block needs the room the test gives it.
    let texts = window_frame_at(
        &mut app,
        &egui::Context::default(),
        Vec::new(),
        egui::vec2(1240.0, 1000.0),
    );
    for needle in [
        "Duplicates & series",
        "Find groups",
        "Export the plan",
        "Copy the list",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}”: {texts:?}"
        );
    }
    // The group is a card: "#1", the reason and the facts in mono (M22.9).
    assert!(
        texts.iter().any(|t| t == "#1")
            && texts
                .iter()
                .any(|t| t.contains("2 files") && t.contains("spare")),
        "the group line is not translated: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Similarity threshold: 6 bits")),
        "the threshold is not translated: {texts:?}"
    );
    for ru in [
        "Найти группы",
        "Экспорт плана",
        "Скопировать список",
        "оставить",
        "без даты",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
}

/// M22.9: the duplicates screen has no mock-up, so it is built from the parts of the main one —
/// a group is a card of the card tone, "#1" and the facts in mono, the words "keep" and "spare"
/// stay words, and nothing here is red: the screen touches no file.
#[test]
fn the_duplicates_screen_borrows_the_parts_of_the_main_one() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-dupes-card.db"));
    let mut a = file_row(1, "image", "a.jpg");
    let mut b = file_row(2, "image", "b.jpg");
    a.sha256 = "same".into();
    b.sha256 = "same".into();
    app.items = vec![a, b];
    app.groups = photocat_engine::dupes::find_groups(&app.items, 6);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Dupes;
    let ctx = egui::Context::default();
    let formats = window_text_formats(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
    let find = |needle: &str| {
        formats
            .iter()
            .find(|(t, _, _)| t == needle)
            .cloned()
            .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
    };
    // The labels are the ones the screen had: the number, the reason, the facts, the buttons.
    let (_, number_font, _) = find("#1");
    assert_eq!(
        number_font,
        egui::FontId::monospace(11.0),
        "the group number is mono"
    );
    find("exact copy");
    let (_, facts_font, _) = find("2 files · 1 B spare");
    assert_eq!(
        facts_font,
        egui::FontId::monospace(11.0),
        "the facts are mono"
    );
    find("Find groups");
    find("keep");
    assert!(
        formats.iter().any(|(t, _, _)| t.contains("keep b.jpg")),
        "the advice keeps its words: {formats:?}"
    );
    // The group is a card: a fill of the card tone across the content panel.
    let content =
        egui::Rect::from_min_max(egui::pos2(super::LEFT_W, 100.0), egui::pos2(1240.0, 800.0));
    let fills = window_fills(&mut app, &ctx);
    assert!(
        fills
            .iter()
            .any(|(r, c)| *c == super::DARK.card && content.contains_rect(*r) && r.width() > 400.0),
        "the group is not a card: {fills:?}"
    );
    assert!(
        !formats.iter().any(|(_, _, c)| *c == super::DARK.danger),
        "the duplicates screen has no red: {formats:?}"
    );
    assert_palette(&mut app, &ctx, "duplicates", super::DARK);
    assert_palette(&mut app, &ctx, "duplicates", super::LIGHT);
}

/// M26.18: the settings of the duplicates screen live on its page — the threshold, "Find
/// groups", the summary and the plan stand right of the 260 px left panel that is the map of
/// the application, and the panel draws none of them.
#[test]
fn the_duplicates_screen_owns_its_settings() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-dupes-settings.db",
    ));
    let mut a = file_row(1, "image", "a.jpg");
    let mut b = file_row(2, "image", "b.jpg");
    a.sha256 = "same".into();
    b.sha256 = "same".into();
    app.items = vec![a, b];
    app.groups = photocat_engine::dupes::find_groups(&app.items, 6);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Dupes;
    let ctx = egui::Context::default();
    let layout = window_layout(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
    let find = |needle: &str| {
        layout
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| panic!("no “{needle}” in the frame: {layout:?}"))
    };
    for needle in ["Find groups", "Export the plan", "Copy the list"] {
        let pos = find(needle);
        assert!(
            pos.x >= super::LEFT_W,
            "“{needle}” still stands in the left panel: {pos:?}"
        );
    }
    let threshold = layout
        .iter()
        .find(|(text, _)| text.starts_with("Similarity threshold:"))
        .map(|(_, p)| *p)
        .expect("the threshold line is missing");
    assert!(
        threshold.x >= super::LEFT_W,
        "the threshold still stands in the left panel: {threshold:?}"
    );
    // The summary and the hint of the screen moved with the block: the panel keeps none of
    // them, and the group stays below the settings that act on it.
    for needle in [
        "1 in the groups, 0 marked spare, 0 B will be freed",
        "“keep” picks the best frame of the group: it stays, the rest are marked spare. No file is deleted; the decision lives in the DB and lands in the plan.",
    ] {
        let pos = find(needle);
        assert!(
            pos.x >= super::LEFT_W,
            "the settings line still stands in the left panel: {pos:?}"
        );
    }
    assert!(
        find("#1").y > threshold.y,
        "the group does not follow the settings block: {layout:?}"
    );
    // The numbers of the page at 1240×840 (M26.18): the threshold opens the block at 110 px and
    // the first group follows at 311 px, so the settings take ~200 px above the cards.
    let layout = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let at = |needle: &str| {
        layout
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| panic!("no “{needle}” in the frame: {layout:?}"))
    };
    let threshold = at("Similarity threshold: 6 bits out of 64");
    assert!(
        threshold.y >= 100.0 && threshold.y <= 130.0,
        "the threshold does not open the block: {threshold:?}"
    );
    let group = at("#1");
    assert!(
        group.y >= 290.0 && group.y <= 330.0,
        "the group does not start under the settings: {group:?}"
    );
    // A 700 px window: the block folds instead of painting past the edge, and the one action
    // of the screen stays on the page.
    let narrow = egui::vec2(700.0, 600.0);
    let win = egui::Rect::from_min_size(egui::Pos2::ZERO, narrow);
    for (text, rect) in clipped_words_at(&mut app, &ctx, narrow) {
        assert!(
            win.contains_rect(rect),
            "the block paints “{text}” outside a 700×600 window: {rect:?}"
        );
    }
    assert!(
        clipped_words_at(&mut app, &ctx, narrow)
            .iter()
            .any(|(text, r)| text == "Find groups" && r.min.x >= super::LEFT_W),
        "the main action leaves the page in a narrow window"
    );
}

/// M26.20: the "keep" target of a duplicate fits its word in both languages and in both cell
/// views, and the digits at the right of a list row never land under it. Before the fix the
/// Russian word wrapped onto two lines inside a 20 px button (45.6×30 px of text in a
/// 70×20 px box) and "320×240" was drawn at 8 px from the edge, on top of the button's word.
#[test]
fn the_keep_target_fits_its_word_and_keeps_the_digits_clear() {
    for (lang, word) in [(i18n::Lang::En, "keep"), (i18n::Lang::Ru, "оставить")] {
        for style in [db::CellStyle::List, db::CellStyle::Tiles] {
            let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-keep.db"));
            let mut a = file_row(1, "image", "a.jpg");
            let mut b = file_row(2, "image", "b.jpg");
            a.sha256 = "same".into();
            b.sha256 = "same".into();
            app.items = vec![a, b];
            app.groups = photocat_engine::dupes::find_groups(&app.items, 6);
            app.settings.lang = lang;
            app.settings.cell_style = style;
            app.view = View::Dupes;
            let ctx = egui::Context::default();
            let (texts, rects) = window_frame_rects(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
            let keep: Vec<_> = texts
                .iter()
                .filter(|(t, _)| t == word)
                .map(|(_, r)| *r)
                .collect();
            assert!(
                !keep.is_empty(),
                "{lang:?}/{style:?}: no “{word}” on the screen"
            );
            for r in &keep {
                // One line, and inside its own button: a box of 20 px cannot hold two.
                assert!(
                    r.height() <= 16.0,
                    "{lang:?}/{style:?}: the word wraps: {r:?}"
                );
                let btn = rects
                    .iter()
                    .filter(|f| f.contains(r.center()) && (f.height() - 20.0).abs() < 1.0)
                    .max_by(|a, b| a.width().total_cmp(&b.width()))
                    .copied()
                    .unwrap_or_else(|| panic!("{lang:?}/{style:?}: no button under {r:?}"));
                assert!(
                    r.width() < btn.width() && r.height() < btn.height(),
                    "{lang:?}/{style:?}: “{word}” {r:?} does not fit its button {btn:?}"
                );
            }
            if style == db::CellStyle::List {
                // The digits of the row keep to the left of the button's edge.
                let left = keep.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
                for (t, r) in texts.iter().filter(|(t, _)| t == "320×240") {
                    assert!(
                        r.right() <= left,
                        "{lang:?}: “{t}” {r:?} runs under the button that starts at {left}"
                    );
                }
            }
        }
    }
}
