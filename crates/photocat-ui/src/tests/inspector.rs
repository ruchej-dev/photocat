//! The tests of the inspector and the file card (M27.6).

use super::*;

/// Paging in the full screen must change the file within the same second, and a video must
/// stop. Otherwise the frame of the old video is drawn over the new file.
/// The owner: "a document on top, a screenshot below, and the furniture later". With close
/// weights the card must say "not sure", show the top 3 and highlight nothing.
#[test]
fn card_writes_not_sure_when_tags_are_close() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.items = vec![file_row(1, "image", "8.jpg")];
    app.selected = Some(1);
    app.tags.insert(
        1,
        vec![
            ("документ".to_string(), 0.276),
            ("интерьер".to_string(), 0.271),
            ("мебель".to_string(), 0.255),
            ("дети".to_string(), 0.080),
        ],
    );
    app.tag_dists = embed::tag_distributions(&app.tags);
    // The Russian text is checked explicitly: the language is a settings field, not a global variable.
    app.settings.lang = i18n::Lang::Ru;
    let texts = card_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t.contains("тег: не уверен")),
        "no honest “not sure”: {texts:?}"
    );
    assert!(texts.iter().any(|t| t.starts_with("документ ")));
    assert!(texts.iter().any(|t| t.starts_with("мебель ")));
    assert!(
        !texts.iter().any(|t| t.starts_with("дети ")),
        "the fourth tag is hidden under “all tags”: {texts:?}"
    );
}

#[test]
fn card_highlights_a_confident_tag() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.selected = Some(1);
    app.tags.insert(
        1,
        vec![("мебель".to_string(), 0.30), ("интерьер".to_string(), 0.25)],
    );
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.lang = i18n::Lang::Ru;
    let texts = card_frame(&mut app, &egui::Context::default());
    assert!(texts.iter().any(|t| t == "тег: мебель"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("не уверен")), "{texts:?}");
}

/// M21.3: the card and the inspector are translated completely — the heading, the captions,
/// the date source, the tags, the own tags and the recognition block. The data (the file name, the tags themselves) is not touched.
#[test]
fn english_translates_the_file_card() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-card-i18n.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.items[0].camera = Some("Canon".into());
    app.items[0].taken_src = "filename".into();
    app.selected = Some(1);
    app.tags.insert(
        1,
        vec![
            ("furniture".to_string(), 0.30),
            ("interior".to_string(), 0.25),
        ],
    );
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.lang = i18n::Lang::En;
    let texts = card_frame(&mut app, &egui::Context::default());
    for needle in [
        "File details",
        "SHOOTING PARAMS",
        "DATE AND TIME",
        "RESOLUTION",
        "AI TAGS",
        "MY TAGS",
        "TEXT ON THE PHOTO",
        "Open full screen",
        "To trash",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}”: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|t| t.starts_with("tag: ")),
        "a tag without an English label: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("file name")),
        "the date source is not translated: {texts:?}"
    );
    for ru in [
        "Сведения о файле",
        "ТЕГИ ИИ",
        "СВОИ ТЕГИ",
        "ТЕКСТ НА ФОТО",
        "Открыть полный экран",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
}

/// M22.7: the inspector shows the file card of the frame inside the viewer.
#[test]
fn the_inspector_shows_the_card_of_the_frame() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-viewer-card.db",
    ));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.open_viewer(1);
    app.viewer.as_mut().expect("the viewer is open").inspector = true;
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts.iter().any(|t| t == "AI TAGS"),
        "the card of the frame is next to it: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "a.jpg"),
        "the header keeps the name: {texts:?}"
    );
}

/// The row of an own tag has to fit the 280 px panel: the field takes what the button leaves.
/// A fixed 150 px field plus the word button were wider than the card, egui widened the panel
/// past the window edge, the panel was shifted right and the card was clipped on both sides
/// (M22.12).
#[test]
fn the_file_card_fits_the_right_panel() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-card-fit.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    // The own-tag row is the widest row of the card and the one that used to widen the panel
    // (M22.12). Since M22.18 its button is an icon-only "+", so the hint of the field is the
    // widest word of the row; the box of the button is covered by
    // `the_file_card_keeps_the_mock_ups_band_and_air`.
    app.settings.lang = i18n::Lang::Ru;
    app.selected = Some(1);
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let words = window_word_rects_at(&mut app, &ctx, size);
    let panel_left = size.x - 280.0;
    let field = words
        .iter()
        .find(|(w, _)| w == "свой тег, например мебель")
        .unwrap_or_else(|| panic!("the own-tag row is on screen: {words:?}"));
    assert!(
        field.1.left() >= panel_left && field.1.right() <= size.x,
        "the own-tag row stays in the panel: {:?} in [{panel_left}, {}]",
        field.1,
        size.x
    );
    let title = words
        .iter()
        .find(|(w, _)| w == "Сведения о файле")
        .expect("the panel title is on screen");
    // The panel keeps its 280 px: a row wider than the card widens it past the window and
    // shifts the whole card right, so the title leaves its edge. The info icon and the gap
    // before the word take 20 px of the 12 px inner margin.
    assert!(
        title.1.left() >= panel_left && title.1.left() <= panel_left + 40.0,
        "the card is not shifted right: the title at {:?}, the panel at {panel_left}",
        title.1
    );
    // Nothing is painted past the window edge: the frame of the own-tag button used to be
    // 13 px wider than the card and the whole panel was pushed out (M22.12).
    for rect in window_rects_at(&mut app, &ctx, size) {
        assert!(
            rect.left() >= -0.5 && rect.right() <= size.x + 0.5,
            "a frame leaves the window: {rect:?} in {size:?}"
        );
    }
}

/// M22.25: a long file name is cut to the room the size leaves. It used to widen the card and
/// with it the whole right panel (306 px instead of 280), the panel ran past the window and the
/// grid changed its tile width as soon as a photo was selected.
#[test]
fn a_long_file_name_does_not_widen_the_right_panel() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-long-name.db"));
    let long = "66248-chelovek_logotip_chernyj_fon_2026-10-16_18-38-42_very_long_name.jpg";
    app.items = vec![file_row(1, "image", long)];
    app.settings.lang = i18n::Lang::Ru;
    app.selected = None;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let central = |rects: &[egui::Rect]| {
        let mut widths: Vec<f32> = rects
            .iter()
            .filter(|r| r.left() >= super::LEFT_W && r.right() <= size.x - super::RIGHT_W)
            .filter(|r| r.width() > 100.0 && r.width() < 300.0 && r.height() > 100.0)
            .map(|r| r.width())
            .collect();
        widths.sort_by(|a, b| a.total_cmp(b));
        widths.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        widths
    };
    let before = window_rects_at(&mut app, &ctx, size);
    app.selected = Some(1);
    let after = window_rects_at(&mut app, &ctx, size);
    assert!(
            after
                .iter()
                .any(|r| (r.width() - super::RIGHT_W).abs() <= 1.5
                    && (r.right() - size.x).abs() <= 1.5),
            "the right panel keeps its 280 px at the window edge: {:?}",
            after
                .iter()
                .filter(|r| r.right() > size.x - 40.0)
                .collect::<Vec<_>>()
        );
    for rect in &after {
        assert!(
            rect.left() >= -0.5 && rect.right() <= size.x + 0.5,
            "a frame leaves the window: {rect:?} in {size:?}"
        );
    }
    let panel_left = size.x - super::RIGHT_W;
    let words = window_word_rects_at(&mut app, &ctx, size);
    for (word, r) in &words {
        assert!(
            r.right() <= size.x + 0.5,
            "the word “{word}” leaves the window: {r:?}"
        );
    }
    assert!(
        !words
            .iter()
            .any(|(w, r)| w == long && r.left() >= panel_left),
        "the long name in the panel is cut, not printed whole: {words:?}"
    );
    assert_eq!(
        central(&before),
        central(&after),
        "selecting a photo must not change the tile width"
    );
}

/// M22.18: the own-tag row keeps a wide field and a bare "+" — a word button took 140 px of
/// the 255 px card and left the field short.
#[test]
fn the_own_tag_row_keeps_a_wide_field_and_a_bare_plus() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-add-tag.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.selected = Some(1);
    // The Russian hint of the field is the widest text of the row.
    app.settings.lang = i18n::Lang::Ru;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let words = window_word_rects_at(&mut app, &ctx, size);
    assert!(
        !words.iter().any(|(w, _)| w == "Добавить тег"),
        "the button keeps only the +: {words:?}"
    );
    let row = words
        .iter()
        .find(|(w, _)| w == "СВОИ ТЕГИ")
        .expect("the own-tag block is on screen")
        .1;
    let hint = words
        .iter()
        .find(|(w, _)| w == "свой тег, например мебель")
        .expect("the field of the own tag is on screen")
        .1;
    let plus = window_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|r| {
            (r.width() - 22.0).abs() < 0.5
                && (r.height() - 22.0).abs() < 0.5
                && r.center().y > row.bottom()
                && r.left() > size.x - RIGHT_W
        })
        .expect("the + of the own-tag row is drawn");
    assert!(
        plus.left() - hint.left() >= 150.0,
        "the field stays wide: the hint at {hint:?}, the + at {plus:?}"
    );
    assert!(
        plus.right() <= size.x,
        "the + stays in the window: {plus:?}"
    );
    // The row is the mock-up's 28 px, so the field is neither tight nor loose.
    assert!(
        window_rects_at(&mut app, &ctx, size).iter().any(|r| {
            (r.height() - 28.0).abs() < 0.5 && r.width() > 200.0 && r.contains(plus.center())
        }),
        "the own-tag row is 28 px high: {plus:?}"
    );
    // M22.18: the text edit used to be a 26 px button-like box with its text at the top, so
    // the hint stuck to the upper edge of the row and the field looked short. The "#", the tag
    // and the "+" share one line now.
    let hash = words
        .iter()
        .find(|(w, _)| w == "#")
        .expect("the # of the own-tag row is on screen")
        .1;
    for (name, r) in [("#", hash), ("the hint", hint)] {
        assert!(
            (r.center().y - plus.center().y).abs() <= 1.0,
            "the {name} sits on the line of the +: {r:?} against {plus:?}"
        );
    }
}

/// M22.17: the word of a card chip acts on the tag, the "×" on its right edge removes it. One
/// click must never hide a tag that the owner only wanted to look at.
#[test]
fn the_word_of_a_card_chip_acts_and_the_cross_removes() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let size = egui::vec2(300.0, 120.0);
    let raw = |events: Vec<egui::Event>| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    // The box of the chip is known after a frame: it is the only 20 px-high rectangle here.
    let first = ctx.run_ui(raw(Vec::new()), |ui| {
        let _ = super::card_chip(ui, "beach 40%", None, false, "body", "remove");
    });
    let mut rects = Vec::new();
    for c in &first.shapes {
        collect_rect_bounds(&c.shape, &mut rects);
    }
    first.drop_without_applying_deltas();
    let chip = *rects
        .iter()
        .find(|r| (r.height() - 20.0).abs() < 0.5)
        .expect("the chip is drawn");
    let hit = |at: egui::Pos2| {
        let mut got = super::ChipClick::None;
        for pressed in [true, false] {
            let out = ctx.run_ui(
                raw(vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::PointerButton {
                        pos: at,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]),
                |ui| {
                    got = super::card_chip(ui, "beach 40%", None, false, "body", "remove");
                },
            );
            out.drop_without_applying_deltas();
        }
        got
    };
    assert_eq!(
        hit(egui::pos2(chip.left() + 8.0, chip.center().y)),
        super::ChipClick::Body,
        "the word filters the photos: {chip:?}"
    );
    assert_eq!(
        hit(egui::pos2(chip.right() - 8.0, chip.center().y)),
        super::ChipClick::Remove,
        "the × removes the tag: {chip:?}"
    );
}

/// M22.17: a click on a tag in the card is a filter by that tag, not a removal; the accent
/// marks the tag the photos are filtered by, and a second click clears the filter.
#[test]
fn a_click_on_a_tag_in_the_card_filters_the_photos() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tag-click.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.selected = Some(1);
    app.tags.insert(
        1,
        vec![("beach".to_string(), 0.40), ("sea".to_string(), 0.30)],
    );
    app.tag_dists = embed::tag_distributions(&app.tags);
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    let chip = |app: &mut App| {
        window_word_rects_at(app, &ctx, size)
            .into_iter()
            .find(|(w, _)| w == "beach 40%")
            .unwrap_or_else(|| panic!("the tag chip is on screen"))
            .1
    };
    // The accent marks the filter and nothing else: no chip is highlighted before a click,
    // even though "beach" is the confident tag of the photo.
    let accented_chip = |app: &mut App| {
        window_fills(app, &ctx).into_iter().any(|(r, c)| {
            (r.height() - 20.0).abs() < 0.5
                && r.left() > size.x - RIGHT_W
                && c == super::DARK.accent_soft
        })
    };
    assert!(
        !accented_chip(&mut app),
        "no chip is accented before a click"
    );
    let r = chip(&mut app);
    click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
    assert_eq!(
        app.tag_filters,
        vec!["beach".to_string()],
        "a click on the tag filters the photos by it"
    );
    assert_eq!(
        app.tags.get(&1).map(Vec::len),
        Some(2),
        "nothing is removed"
    );
    assert!(
        accented_chip(&mut app),
        "the chip of the active filter is in the accent"
    );
    // A second tag joins the filter instead of replacing it (M25.1).
    let r = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "sea 30%")
        .unwrap_or_else(|| panic!("the second tag chip is on screen"))
        .1;
    click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
    assert_eq!(
        app.tag_filters,
        vec!["beach".to_string(), "sea".to_string()],
        "the second tag is added to the filter, not swapped in"
    );
    // A second click on one chip removes only that tag.
    let r = chip(&mut app);
    click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
    assert_eq!(
        app.tag_filters,
        vec!["sea".to_string()],
        "a second click removes exactly its own tag"
    );
    let r = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "sea 30%")
        .unwrap_or_else(|| panic!("the second tag chip is on screen"))
        .1;
    click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
    assert!(app.tag_filters.is_empty(), "the last click clears the set");
    assert!(
        !accented_chip(&mut app),
        "no chip is accented after the reset"
    );
}

/// M22.17: the same split on an album chip — the word opens the album, only the "×" removes
/// the photo from it.
#[test]
fn the_word_of_an_album_chip_opens_the_album_and_the_cross_removes_the_row() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-album-chip.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.settings.lang = i18n::Lang::En;
    app.selected = Some(1);
    // The album rows are taken as they are: no DB read on this path.
    app.file_albums_for = Some(1);
    app.file_albums = vec![(7, "/tmp/Album".into())];
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    let r = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "/tmp/Album")
        .expect("the album chip is on screen")
        .1;
    click_at(&mut app, &ctx, egui::pos2(r.left() + 4.0, r.center().y));
    assert!(app.view == View::Albums, "the word opens the album");
    assert_eq!(app.album_selected, Some(7));
    // The "×" removes the album row of the photo and does not navigate anywhere.
    app.view = View::Grid;
    let _ = window_frame(&mut app, &ctx);
    let r = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "/tmp/Album")
        .expect("the album chip is on screen")
        .1;
    click_at(&mut app, &ctx, egui::pos2(r.right() + 8.0, r.center().y));
    assert!(app.view == View::Grid, "the × does not open the album");
    assert_eq!(
        app.file_albums_for, None,
        "the row was removed: the list of the file is reloaded"
    );
}

/// M22.16: the right panel follows the composition of `photocat_12` — a 44 px header band on
/// the panel's whole width with its close target at the right, and the file card on 12 px of
/// air, so the preview and the blocks never touch the panel's lines.
#[test]
fn the_file_card_keeps_the_mock_ups_band_and_air() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-card-air.db"));
    app.items = vec![file_row(1, "image", "a.jpg")];
    app.selected = Some(1);
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let panel_left = size.x - RIGHT_W;
    let rects = window_rects_at(&mut app, &ctx, size);
    let band = rects
        .iter()
        .find(|r| {
            (r.height() - PANEL_HEAD_H).abs() < 0.5
                && (r.width() - RIGHT_W).abs() <= 1.5
                && r.left() >= panel_left - 1.5
        })
        .unwrap_or_else(|| panic!("the header band is drawn: {rects:?}"));
    let title = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "File details")
        .expect("the panel title is on screen")
        .1;
    assert!(
        title.top() >= band.top() && title.bottom() <= band.bottom(),
        "the title stands inside the band: {title:?} in {band:?}"
    );
    // The mock-up's "×" sits 12 px from the panel's right edge, inside the band.
    assert!(
        rects.iter().any(|r| (r.width() - 22.0).abs() < 0.5
            && (r.height() - 22.0).abs() < 0.5
            && (r.right() - (size.x - PANEL_PAD)).abs() < 0.5
            && r.center().y > band.top()
            && r.center().y < band.bottom()),
        "the close target is at the right of the band: {rects:?}"
    );
    // Below the band every block keeps the 12 px air of the card: the preview, the shooting
    // params, the chips and the own-tag field all start on the same column.
    let card: Vec<&egui::Rect> = rects
        .iter()
        // The scroll area paints its ground over the whole panel: the card is what is
        // narrower than the panel minus its two margins. The 1 px scrollbar of the panel is
        // not a card either — the card is taller than the panel since the "Albums" block is
        // always here (M22.20), so the bar appears.
        .filter(|r| {
            r.top() >= band.bottom()
                && r.left() >= panel_left - 1.5
                && r.width() <= RIGHT_W - 2.0 * PANEL_PAD + 0.5
                && r.width() > 8.0
        })
        .collect();
    let left = card.iter().map(|r| r.left()).fold(f32::INFINITY, f32::min);
    let right = card.iter().map(|r| r.right()).fold(0.0, f32::max);
    assert!(
        (left - (band.left() + PANEL_PAD)).abs() < 1.0,
        "the card starts 12 px inside the panel: {left} against {}",
        band.left() + PANEL_PAD
    );
    assert!(
        (right - (band.right() - PANEL_PAD)).abs() < 1.0,
        "the card ends 12 px before the edge: {right} against {}",
        band.right() - PANEL_PAD
    );
}

/// M25.9: a photo with GPS shows the "Location" row, the coordinates to five decimals and a
/// copy target; a photo without GPS shows no row at all, and no place name is invented.
#[test]
fn the_location_row_shows_and_copies_the_coordinates() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-location.db"));
    app.settings.lang = i18n::Lang::En;
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    let mut f = file_row(1, "image", "geo.jpg");
    f.lat = Some(55.755_8);
    f.lon = Some(37.617_3);
    app.items = vec![f];
    app.selected = Some(1);
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 900.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let rects = window_word_rects_at(&mut app, &ctx, size);
    assert!(
        rects.iter().any(|(text, _)| text == "LOCATION"),
        "no location row: {:?}",
        rects.iter().map(|(t, _)| t).collect::<Vec<_>>()
    );
    let coords = rects
        .iter()
        .find(|(text, _)| text == "55.75580, 37.61730")
        .unwrap_or_else(|| panic!("no coordinates: {rects:?}"))
        .1;
    // The copy target stands right after the coordinates in the same row.
    click_at(
        &mut app,
        &ctx,
        egui::pos2(coords.right() + 18.0, coords.center().y),
    );
    assert!(
        app.status.contains("coordinates copied"),
        "the copy target did nothing: {}",
        app.status
    );
    // A photo without GPS has no row: nothing is invented about the place.
    app.items[0].lat = None;
    app.items[0].lon = None;
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let rects = window_word_rects_at(&mut app, &ctx, size);
    assert!(
        !rects.iter().any(|(text, _)| text == "LOCATION"),
        "a location row without coordinates: {:?}",
        rects.iter().map(|(t, _)| t).collect::<Vec<_>>()
    );
}

#[test]
fn the_card_writes_how_many_are_selected() {
    let mut app = m17_app();
    app.picked = BTreeSet::from([1, 2]);
    app.selected = Some(2);
    app.settings.lang = i18n::Lang::Ru;
    let texts = card_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t.starts_with("в выделении 2")),
        "the inspector shows the selection size: {texts:?}"
    );
}

#[test]
fn the_album_chip_shows_the_name_and_clears() {
    let mut app = m17_app();
    app.view = View::Albums;
    app.album_selected = Some(7);
    app.albums = vec![db::AlbumNode {
        id: 7,
        parent_id: 0,
        position: 0,
        name: "Дача 2024".into(),
        note: String::new(),
        updated_at: "1714557600".into(),
        depth: 0,
        files: 3,
        trashed: 0,
        subalbums: 0,
        bytes: 30,
        covers: Vec::new(),
    }];
    let chips = app.chips_snapshot();
    assert_eq!(chips.album.as_deref(), Some("Дача 2024"));
    assert!(chips.pickable, "the selection works inside an open album");
    // In "All files" there is no album chip: the grid there is not narrowed by the album.
    app.view = View::Grid;
    assert!(app.chips_snapshot().album.is_none());
    app.view = View::Albums;
    // Closing the album returns the date ↓ and dims the grid.
    app.album_close();
    assert_eq!(app.album_selected, None);
    assert_eq!(app.settings.grid_sort, db::GridSort::DateDesc);
    assert!(app.chips_snapshot().album.is_none());
}

/// M22.20: the file card carries the mock-up's dashed "+ Add" even when the photo is in no
/// album yet — otherwise the way into an album would be invisible.
#[test]
fn the_file_card_carries_the_dashed_add_to_an_album() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.selected = Some(app.items[0].id);
    app.file_albums_for = Some(app.items[0].id);
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(texts.iter().any(|t| t == "Albums"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "+ Add"), "{texts:?}");
}
