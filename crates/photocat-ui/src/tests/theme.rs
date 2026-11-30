//! The tests of the palette and the contrast of the two themes (M27.6).

use super::*;

/// M22, ADR 0044: the two palettes of the mock-up and the choice in the settings. The theme is
/// settings data, not a global variable, so the test sets it itself.
#[test]
fn the_theme_switches_the_palette_and_persists() {
    let ctx = egui::Context::default();
    super::apply_theme(&ctx, db::ThemeMode::Light);
    assert_eq!(ctx.theme(), egui::Theme::Light);
    let light = ctx.style_of(egui::Theme::Light);
    assert!(
        !light.visuals.dark_mode,
        "the light palette was not applied"
    );
    assert_eq!(light.visuals.panel_fill, super::LIGHT.panel);
    // M22.11: the light accent is the design system's `amber-focus`, not the drawn screen's
    // `#d97706`, which reads below AA under the words it colours.
    assert_eq!(
        super::LIGHT.accent,
        egui::Color32::from_rgb(0xb4, 0x53, 0x09)
    );
    super::apply_theme(&ctx, db::ThemeMode::Dark);
    assert_eq!(ctx.theme(), egui::Theme::Dark);
    let dark = ctx.style_of(egui::Theme::Dark);
    assert!(dark.visuals.dark_mode, "the dark palette was not applied");
    assert_eq!(dark.visuals.panel_fill, super::DARK.panel);
    // The radii of the mock-up: 4 for buttons and chips, 6 for menus, 8 for cards and dialogs.
    assert_eq!(
        dark.visuals.widgets.inactive.corner_radius,
        egui::CornerRadius::same(super::RADIUS_CTRL as u8)
    );
    assert_eq!(
        dark.visuals.menu_corner_radius,
        egui::CornerRadius::same(super::RADIUS_ITEM as u8)
    );
    assert_eq!(
        dark.visuals.window_corner_radius,
        egui::CornerRadius::same(super::RADIUS_CARD as u8)
    );
    // The theme is stored in `settings` (key/value, the schema does not change).
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("photocat-theme-{}-{stamp}.db", std::process::id()));
    {
        let c = db::open(&path).unwrap();
        let s = db::Settings {
            theme: db::ThemeMode::Light,
            ..Default::default()
        };
        db::save_settings(&c, &s).unwrap();
    }
    let c = db::open(&path).unwrap();
    assert_eq!(db::load_settings(&c).theme, db::ThemeMode::Light);
    // A fresh install opens the dark screen of the mock-up: the choice is a change, not a state.
    assert_eq!(db::Settings::default().theme, db::ThemeMode::Dark);
}

/// M22.11: contrast is a number, not a taste. AA body text is 4.5:1, a dim hint 3.0:1; the
/// accent words — a picked chip, the active row, a confident tag — are body text. The pairs
/// below are the ones the screens actually paint: the field tone carries only body and dim
/// words (an idle chip, a disabled row), never an accent one.
#[test]
fn both_themes_pass_the_contrast_ratio() {
    for (name, p) in [("dark", super::DARK), ("light", super::LIGHT)] {
        for (ground_name, ground) in [
            ("canvas", p.canvas),
            ("panel", p.panel),
            ("card", p.card),
            ("field", p.field),
        ] {
            for (what, tone, need) in [
                ("text", p.text, 4.5),
                ("text_med", p.text_med, 4.5),
                ("text_dim", p.text_dim, 3.0),
            ] {
                let ratio = contrast(tone, ground);
                assert!(
                    ratio >= need,
                    "{name}: {what} on {ground_name} is {ratio:.2}:1, below {need}"
                );
            }
        }
        // The accent words: a picked chip and the active row on the selection fill, a
        // confident tag and a mode value on the card, a banner word on the panel.
        for (ground_name, ground) in [
            ("canvas", p.canvas),
            ("panel", p.panel),
            ("card", p.card),
            ("selection", over(p.accent_soft, p.card)),
        ] {
            let ratio = contrast(p.accent, ground);
            assert!(
                ratio >= 4.5,
                "{name}: accent on {ground_name} is {ratio:.2}:1, below 4.5"
            );
        }
        // The one red word, on the grounds it is drawn on (a danger button is transparent).
        for (ground_name, ground) in [("canvas", p.canvas), ("panel", p.panel), ("card", p.card)] {
            let ratio = contrast(p.danger, ground);
            assert!(
                ratio >= 4.5,
                "{name}: danger on {ground_name} is {ratio:.2}:1, below 4.5"
            );
        }
        // A filled accent button: white on amber in light, ink on amber in dark — idle and
        // under the cursor, because the hover tone is the darker one.
        for (state, fill) in [("idle", p.accent), ("hovered", p.accent_hover)] {
            let ratio = contrast(p.on_accent, fill);
            assert!(
                ratio >= 4.5,
                "{name}: text on the {state} accent fill is {ratio:.2}:1, below 4.5"
            );
        }
    }
}

/// M22.11: the light ground is neutral — a warm canvas casts on the photograph, and a
/// photograph is the one thing the window must not judge. The well of a tile is the field
/// token (the mock-up's `surface-container-highest`), so the letterbox around a preview comes
/// from the theme and never from the accent.
#[test]
fn the_light_ground_is_neutral_and_the_tile_well_is_the_field() {
    let p = super::LIGHT;
    for (name, tone) in [
        ("canvas", p.canvas),
        ("panel", p.panel),
        ("card", p.card),
        ("field", p.field),
        ("border", p.border),
    ] {
        let [r, g, b, _] = tone.to_srgba_unmultiplied();
        assert!(r <= g && g <= b, "the light {name} is warm: {tone:?}");
    }
    // The cool `canvas-base` of the light design system, not its warm Material `background`.
    assert_eq!(
        p.canvas,
        egui::Color32::from_rgb(0xf8, 0xfa, 0xfc),
        "the light canvas is not the neutral `canvas-base`"
    );
    // The grid paints the well of every tile in that tone: the letterbox around a preview is
    // the neutral field in both themes.
    for theme in [super::DARK, super::LIGHT] {
        let mut app = calendar_app();
        app.view = View::Grid;
        let ctx = egui::Context::default();
        let mode = if theme.dark {
            db::ThemeMode::Dark
        } else {
            db::ThemeMode::Light
        };
        let parts = window_parts_in(&mut app, &ctx, egui::vec2(1240.0, 840.0), mode);
        let frames = parts
            .fills
            .iter()
            .filter(|(r, c)| *c == theme.field && r.width() > 80.0 && r.height() > 60.0)
            .count();
        assert!(
            frames >= 3,
            "the tile wells are not the field tone in this theme: {frames} of them, {:?}",
            parts.fills
        );
    }
}

/// M22.11: every screen is looked at in both palettes — its words, fills and lines stay the
/// tokens of the theme in use, so the light window is not the dark screen with a white ground.
/// The four screens without a mock-up and the seven dialogs check themselves in their own
/// tests; here are the main screen, the calendar in its layers, the albums and the full screen.
#[test]
fn every_screen_paints_only_the_tokens_of_its_theme() {
    let ctx = egui::Context::default();
    for p in [super::DARK, super::LIGHT] {
        let mut app = calendar_app();
        app.view = View::Grid;
        assert_palette(&mut app, &ctx, "grid", p);
        for scale in [
            CalScale::Year,
            CalScale::Month,
            CalScale::Week,
            CalScale::Day,
        ] {
            let mut app = calendar_app();
            app.cal_scale = scale;
            app.cal_day = Some("2024-05-01".into());
            assert_palette(&mut app, &ctx, "calendar", p);
        }
        let mut app = calendar_app();
        app.view = View::Albums;
        app.albums = vec![db::AlbumNode {
            id: 1,
            parent_id: 0,
            position: 0,
            name: "Summer".into(),
            note: String::new(),
            updated_at: "1714557600".into(),
            depth: 0,
            files: 3,
            trashed: 0,
            subalbums: 0,
            bytes: 6144,
            covers: vec!["/tmp/a.jpg".into()],
        }];
        app.album_selected = Some(1);
        app.album_set = app.items.iter().map(|f| f.id).collect();
        assert_palette(&mut app, &ctx, "albums", p);
        let mut app = calendar_app();
        app.selected = Some(1);
        app.viewer = Some(viewer_with(vec![1], 0));
        assert_palette(&mut app, &ctx, "full screen", p);
    }
}
