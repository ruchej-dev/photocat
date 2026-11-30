//! The tests of the drawn icons and the buttons that carry them (M27.6).

use super::*;

/// M22.8: every icon of the set is geometry, and the geometry stays inside the 2s box of the
/// glyph. An empty arm would leave a button with a hole where the mock-up has a sign.
#[test]
fn every_icon_paints_inside_its_box() {
    let ctx = egui::Context::default();
    let centre = egui::pos2(100.0, 100.0);
    for icon in all_icons() {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(200.0, 200.0),
            )),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| {
            super::paint_icon(ui.painter(), centre, 6.0, icon, egui::Color32::WHITE);
        });
        let mut bounds = None;
        for c in &out.shapes {
            collect_bounds(&c.shape, &mut bounds);
        }
        out.drop_without_applying_deltas();
        let bounds = bounds.unwrap_or_else(|| panic!("{icon:?} paints nothing"));
        let glyph_box = egui::Rect::from_center_size(centre, egui::vec2(14.0, 14.0)).expand(1.0);
        assert!(
            glyph_box.contains_rect(bounds),
            "{icon:?} leaves its box: {bounds:?} outside {glyph_box:?}"
        );
    }
}

/// The list above is the whole enum: a variant added to `Icon` without a line here fails, so
/// nobody can add an icon that no test ever paints.
#[test]
fn the_icon_inventory_covers_the_enum() {
    let src = include_str!("../icon/mod.rs");
    let head = src.find("enum Icon {").expect("the Icon enum is gone");
    let body = &src[head + "enum Icon {".len()..];
    let body = &body[..body.find("\n}").expect("an unterminated enum")];
    let mut declared = Vec::new();
    for line in body.lines() {
        let word = line.trim().trim_end_matches(',');
        if word.is_empty()
            || word.starts_with("//")
            || !word.starts_with(|c: char| c.is_ascii_uppercase())
        {
            continue;
        }
        declared.push(word.to_string());
    }
    let mut drawn: Vec<String> = all_icons().iter().map(|i| format!("{i:?}")).collect();
    declared.sort();
    drawn.sort();
    assert_eq!(declared, drawn, "the icon inventory and the enum disagree");
}

/// M22.8: a button keeps its word and puts the icon before it — the icon never replaces the
/// word, and the word is still drawn by the same call, so every frame test keeps reading it.
#[test]
fn a_word_button_draws_the_icon_before_the_word() {
    let ctx = egui::Context::default();
    super::style(&ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(300.0, 120.0),
        )),
        ..Default::default()
    };
    let mut rect = egui::Rect::NOTHING;
    let out = ctx.run_ui(raw, |ui| {
        rect = ui
            .add(super::WordButton::new(super::Icon::Search, "Find"))
            .rect;
    });
    // The icon is every shape of the frame except the button's own background rect.
    fn icon_bounds(shape: &egui::Shape, frame: egui::Rect, out: &mut Option<egui::Rect>) {
        match shape {
            egui::Shape::Rect(r) if r.rect == frame => {}
            egui::Shape::Vec(v) => {
                for s in v {
                    icon_bounds(s, frame, out);
                }
            }
            s => collect_bounds(s, out),
        }
    }
    let mut texts = Vec::new();
    let mut icon = None;
    for c in &out.shapes {
        collect_text_pos(&c.shape, &mut texts);
        icon_bounds(&c.shape, rect, &mut icon);
    }
    out.drop_without_applying_deltas();
    let (word, pos) = texts
        .iter()
        .find(|(text, _)| text == "Find")
        .expect("the word of the button is not drawn");
    assert!(!word.is_empty());
    let icon = icon.expect("no icon next to the word");
    assert!(
        icon.left() >= rect.left() - 0.5 && icon.right() <= pos.x,
        "the icon is not left of the word: {icon:?} vs {pos:?}"
    );
    assert!(
        rect.width() > 40.0,
        "a button with an icon is wider than its word: {:?}",
        rect.width()
    );
    assert!(
        rect.contains_rect(icon),
        "the icon left the button: {icon:?} outside {rect:?}"
    );
}

/// M22.8: every action of the window goes through `WordButton`, so every button carries an
/// icon next to its word. The exceptions are named with their reason: a 20 px target inside a
/// tile or a row cannot hold both, and the "×" of a chip is part of the chip.
#[test]
fn every_button_of_the_window_has_an_icon() {
    // The buttons live in four files since M27.6: a new screen, a widget and a helper are all
    // held to the same rule.
    let sources = [
        include_str!("../app.rs"),
        include_str!("../widgets.rs"),
        include_str!("../buttons.rs"),
        include_str!("../icon/mod.rs"),
    ];
    // Only the production code: the test module constructs widgets of its own.
    let production: String = sources
        .iter()
        .map(|src| &src[..src.find("mod tests {").unwrap_or(src.len())])
        .collect();
    const ALLOWED: &[&str] = &[
        // The "×" of a filter chip is part of the chip word, not a button of its own.
        "format!(\"{text} ×\")",
        // The collapse triangle of the album tree: a glyph inside a 20 px row.
        "if open { \"▾\" } else { \"▸\" }",
        // "×" removes a row from an album: a 20 px target in the inspector.
        ".small_button(\"×\")",
        // Per-tile actions are placed into a fixed 20 px rect (`ui.place`): a word and an
        // icon do not fit there, so the word stays alone (the per-tile targets — the two of
        // M22.26 and the trash's restore of M22.27 — are icon-only circles drawn by
        // `tile_icon_target`, not buttons of egui). Since M26.20 the "keep" target is placed
        // by `keep_button`, which sizes the box to the word; it is still one 20 px row.
        "t(lang, \"keep\")",
    ];
    let mut offenders = Vec::new();
    for marker in [
        "egui::Button::new(",
        // A chained `.button(` is a button too; the old scan looked for `ui.button(` only and
        // missed "Open full screen", "Check now" and four more (M22.13).
        ".button(",
        ".small_button(",
        // The one menu of the window is a `WordButton` over `Popup::menu`; a plain
        // `menu_button` carries words only, which the mock-up does not do (M22.13).
        "ui.menu_button(",
        "primary_button(",
        "danger_button(",
    ] {
        let mut rest = production.as_str();
        while let Some(i) = rest.find(marker) {
            let line_start = rest[..i].rfind('\n').map_or(0, |n| n + 1);
            let line = &rest[line_start..];
            let line = &line[..line.find('\n').unwrap_or(line.len())];
            rest = &rest[i + marker.len()..];
            if line.trim_start().starts_with("//") {
                continue;
            }
            let near = format!("{marker}{}", &rest[..rest.len().min(120)]);
            if !ALLOWED.iter().any(|a| near.contains(a)) {
                offenders.push(line.to_string());
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "a button without an icon: {}",
        offenders.join(" | ")
    );
}

/// M26.20: the left of the top bar carries the logo itself — a 24 px picture, not the drawn
/// "photo library" glyph — and it is painted in the accent of the theme that is on: `#f59e0b`
/// on the dark palette, `#b45309` on the light one. One asset, two colours.
///
/// A textured picture is a `Rect` with a brush in this egui, and its tint is the rect's fill,
/// so the theme's decision is read back from the shape itself.
#[test]
fn the_top_bar_carries_the_logo_in_the_accent_of_the_theme() {
    for (mode, accent) in [
        (db::ThemeMode::Dark, super::DARK.accent),
        (db::ThemeMode::Light, super::LIGHT.accent),
    ] {
        let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-mark.db"));
        app.settings.theme = mode;
        let ctx = egui::Context::default();
        super::style(&ctx);
        assert!(
            app.mark_texture(&ctx).is_some(),
            "{mode:?}: the 24 px mark does not decode"
        );
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1240.0, 840.0),
            )),
            ..Default::default()
        };
        let mut frame = eframe::Frame::_new_kittest();
        // The palette is applied to the context while the frame is already built, so the theme
        // of the first frame is the previous one: the second frame is the one that is drawn in
        // the colour the settings asked for.
        for _ in 0..2 {
            let out = ctx.run_ui(raw.clone(), |ui| eframe::App::ui(&mut app, ui, &mut frame));
            out.drop_without_applying_deltas();
        }
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(&mut app, ui, &mut frame));
        let mut pictures = Vec::new();
        for c in &out.shapes {
            collect_pictures(&c.shape, &mut pictures);
        }
        out.drop_without_applying_deltas();
        let (mark, _texture, tint) = pictures
            .iter()
            .find(|(r, _, _)| {
                (r.width() - super::BRAND_MARK).abs() < 0.5
                    && (r.height() - super::BRAND_MARK).abs() < 0.5
                    && r.left() < 40.0
                    && r.top() < super::TOP_H
            })
            .map(|(r, tex, tint)| (*r, *tex, *tint))
            .unwrap_or_else(|| {
                panic!(
                    "{mode:?}: no {0} px picture in the top bar",
                    super::BRAND_MARK
                )
            });
        assert!(
            mark.left() < 12.0,
            "{mode:?}: the logo is not at the left: {mark:?}"
        );
        assert_eq!(
            tint, accent,
            "{mode:?}: the logo is not painted in the accent of the theme"
        );
    }
}

/// The window carries the logo (M26.19): the embedded PNG is a square RGBA image, and a missing
/// or broken asset would leave the window without an icon instead of failing the start.
#[test]
fn the_window_icon_is_the_embedded_logo() {
    let icon = super::window_icon().expect("the logo in assets/ decodes");
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
}
