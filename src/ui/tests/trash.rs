//! The tests of the "Trash" screen (M27.6).

use super::*;

/// M21.4d: the trash is translated completely — the screen, the tile and the confirmation dialog.
/// A modal window does not know its size on the first frame, so there are two frames.
#[test]
fn english_translates_the_trash() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-trash-i18n.db"));
    let mut row = file_row(1, "image", "trashed.jpg");
    row.trashed_at = Some(1_700_000_000);
    app.trash_items = vec![row];
    app.settings.lang = i18n::Lang::En;
    app.view = View::Trash;
    app.trash_confirm = true;
    let ctx = egui::Context::default();
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    for needle in [
        "Restore all",
        "Empty the trash (1)",
        "in trash",
        "Empty the trash?",
        "Move to the OS trash",
        "Cancel",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}”: {texts:?}"
        );
    }
    assert!(
        texts.iter().any(|t| t.contains("1 file · ")),
        "the trash counter is not translated: {texts:?}"
    );
    for ru in [
        "Корзина пуста.",
        "Вернуть всё",
        "Очистить корзину (1)",
        "в корзине",
        "вернуть",
        "Очистить корзину?",
        "Переместить в системную корзину",
        "Отмена",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
}

/// M22.9: the trash counts in mono and has exactly one red word — its one action that changes
/// the disk.
#[test]
fn the_trash_paints_only_its_emptying_in_danger() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-trash-card.db"));
    let mut row = file_row(1, "image", "trashed.jpg");
    row.trashed_at = Some(1_700_000_000);
    app.trash_items = vec![row];
    app.settings.lang = i18n::Lang::En;
    app.view = View::Trash;
    let ctx = egui::Context::default();
    let formats = window_text_formats(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
    let find = |needle: &str| {
        formats
            .iter()
            .find(|(t, _, _)| t == needle)
            .cloned()
            .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
    };
    find("Restore all");
    find("in trash");
    // M22.27: the per-tile restore is a round icon target, not a worded button.
    assert!(
        !formats.iter().any(|(t, _, _)| t == "restore"),
        "a worded restore is still on the tile: {formats:?}"
    );
    let (_, empty_font, empty_color) = find("Empty the trash (1)");
    assert_eq!(
        empty_color,
        super::DARK.danger,
        "the emptying is the red word"
    );
    assert_eq!(empty_font.size, 13.0);
    let restore_color = find("Restore all").2;
    assert_ne!(
        restore_color,
        super::DARK.danger,
        "the restore stays neutral"
    );
    let (_, count_font, count_color) = find("1 file · 1 B");
    assert_eq!(
        count_font,
        egui::FontId::monospace(11.0),
        "the counter is mono"
    );
    assert_eq!(count_color, super::DARK.text_med);
    assert_palette(&mut app, &ctx, "trash", super::DARK);
    assert_palette(&mut app, &ctx, "trash", super::LIGHT);
}
