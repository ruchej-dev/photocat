//! The tests of the shared shape of every dialog (M27.6).

use super::*;

/// M22.10: every dialog of the window is a card — the `card` tone, a 1 px `border` line, the
/// 8 px radius and its own air inside — with one accent button at most and no 16 px title: the
/// type scale stops at 14. The trash confirmation is the one dialog whose button touches the
/// disk, so it wears `danger` and no accent at all; the settings dialog has no primary action,
/// because every change is saved at once.
#[test]
fn every_dialog_is_a_card_with_one_accent_button() {
    let ctx = egui::Context::default();
    let radius = egui::CornerRadius::same(super::RADIUS_CARD as u8);
    // Both themes: a dialog is a card in each of them, and the red of the OS-trash path has to
    // stay a token of the theme it is drawn in (M22.11).
    for (mode, th) in [
        (db::ThemeMode::Dark, super::DARK),
        (db::ThemeMode::Light, super::LIGHT),
    ] {
        let allowed = palette(th);
        for which in [
            Dialog::Roots,
            Dialog::Picker,
            Dialog::Storage,
            Dialog::Album,
            Dialog::Export,
            Dialog::Trash,
            Dialog::Settings,
            Dialog::Limited,
            Dialog::Reports,
        ] {
            let mut app = dialog_app("cards");
            app.settings.theme = mode;
            let draw = open_dialog(&mut app, which);
            let parts = dialog_parts(&mut app, &ctx, draw);
            // The frame of the dialog: the card tone, a 1 px line, the 8 px radius.
            let card = parts
                .rects
                .iter()
                .filter(|(_, fill, stroke, r)| {
                    *fill == th.card && stroke.color == th.border && *r == radius
                })
                .max_by(|a, b| a.0.width().total_cmp(&b.0.width()))
                .cloned();
            let card = card.unwrap_or_else(|| {
                panic!("{which:?}: the dialog is not a card: {:?}", parts.rects)
            });
            assert!(
                card.0.width() > 400.0 && card.0.height() > 120.0,
                "{which:?}: the card frame is too small to be the dialog: {:?}",
                card.0
            );
            // One accent button: a pressed target at least 20 px high. A 2 px accent edge of a
            // picked row is a fill too, so the height and the width both have to be a button's.
            let accents: Vec<egui::Rect> = parts
                .fills
                .iter()
                .filter(|(r, c)| *c == th.accent && r.width() > 20.0 && r.height() >= 20.0)
                .map(|(r, _)| *r)
                .collect();
            if matches!(which, Dialog::Trash) {
                assert!(
                    accents.is_empty(),
                    "{which:?}: the path to the OS trash must not wear the accent: {accents:?}"
                );
                assert!(
                    parts
                        .rects
                        .iter()
                        .any(|(_, _, s, _)| s.color == th.danger && s.width > 0.5),
                    "{which:?}: the danger border is missing: {:?}",
                    parts.rects
                );
            } else if matches!(which, Dialog::Settings | Dialog::Reports) {
                // Every change is saved at once: the settings dialog has no primary action, and
                // the reports window only reads — its two copies and “Close” are equal.
                assert!(
                    accents.is_empty(),
                    "{which:?}: the settings dialog has no main action: {accents:?}"
                );
            } else {
                assert_eq!(
                    accents.len(),
                    1,
                    "{which:?}: the dialog has {} accent buttons: {accents:?}",
                    accents.len()
                );
            }
            // The type scale has no 16: a dialog's title is a 14 px subheading.
            assert!(
                !parts.texts.iter().any(|(_, f, _)| f.size == 16.0),
                "{which:?}: a 16 px word is outside the type scale: {:?}",
                parts
                    .texts
                    .iter()
                    .filter(|(_, f, _)| f.size == 16.0)
                    .map(|(t, _, _)| t.clone())
                    .collect::<Vec<_>>()
            );
            // Nothing here is a colour of its own: every word, fill and line is a token.
            let ok = |c: &egui::Color32, what: &str| {
                assert!(
                    allowed.iter().any(|p| p == c) || c.a() < 255,
                    "{which:?} paints {what} off the palette: {c:?}"
                );
            };
            for (text, _, color) in &parts.texts {
                ok(color, &format!("“{text}”"));
            }
            for (_, color) in &parts.fills {
                ok(color, "a fill");
            }
            for (_, _, stroke, _) in &parts.rects {
                if *stroke != egui::Stroke::NONE {
                    ok(&stroke.color, "a line");
                }
            }
        }
    }
}

/// M22.10: the numbers of a dialog are in the numeric family — the files of a counted folder,
/// the volume of the trash, the albums and rows of a delete, the export's progress and the
/// report it wrote. A number inside a translated sentence cannot be turned monospace, so the
/// dialogs carry a facts row of their own, exactly like the album header (M22.6).
#[test]
fn the_dialogs_put_their_numbers_in_the_numeric_family() {
    let ctx = egui::Context::default();
    let mono11 = egui::FontId::monospace(11.0);
    let find = |parts: &DialogParts, word: &str| -> (String, egui::FontId, egui::Color32) {
        parts
            .texts
            .iter()
            .find(|(t, _, _)| t == word)
            .cloned()
            .unwrap_or_else(|| panic!("no “{word}”: {:?}", parts.texts))
    };

    // The folder list: how many indexed files lie in each root.
    let mut app = dialog_app("numbers-roots");
    let draw = open_dialog(&mut app, Dialog::Roots);
    let parts = dialog_parts(&mut app, &ctx, draw);
    let (_, font, color) = find(&parts, "2 files");
    assert_eq!(font, mono11, "the count of a folder is mono 11");
    assert_eq!(color, super::DARK.text_med);

    // The album delete: the names stay words, the counters are a row of their own.
    let mut app = dialog_app("numbers-album");
    let draw = open_dialog(&mut app, Dialog::Album);
    let parts = dialog_parts(&mut app, &ctx, draw);
    let (_, font, _) = find(&parts, "2 albums · 2 files");
    assert_eq!(font, mono11, "the counters of a delete are mono 11");
    find(
        &parts,
        "The album rows are removed; the files stay on disk.",
    );

    // The trash: the counted files and their volume.
    let mut app = dialog_app("numbers-trash");
    let draw = open_dialog(&mut app, Dialog::Trash);
    let parts = dialog_parts(&mut app, &ctx, draw);
    let (_, font, _) = find(&parts, "1 file · 1 B");
    assert_eq!(font, mono11, "the volume of the trash is mono 11");
    find(&parts, "Will be moved to the OS trash.");

    // The export: the progress of the copy and the report as it is written to a file.
    let mut app = dialog_app("numbers-export");
    let draw = open_dialog(&mut app, Dialog::Export);
    let progress = db::Progress::default();
    progress.set_total(8);
    for _ in 0..3 {
        progress.tick();
    }
    app.export_progress = Some(std::sync::Arc::new(progress));
    app.export_report = Some(photocat_engine::organize::ExportReport {
        copied: 2,
        bytes: 2048,
        lang: i18n::Lang::En,
        ..Default::default()
    });
    let parts = dialog_parts(&mut app, &ctx, draw);
    let (_, font, _) = find(&parts, "export: 3/8");
    assert_eq!(font, mono11, "the export progress is mono 11");
    let report = parts
        .texts
        .iter()
        .find(|(t, _, _)| t.starts_with("exported 2 files"))
        .unwrap_or_else(|| panic!("no report body: {:?}", parts.texts));
    assert_eq!(report.1, mono11, "the report body is mono 11");
    find(&parts, "Copy the report");
}

/// M22.10: the export dialog was the last surface of the Russian window that answered in
/// English — "Close" and "Copy the report" were written past `t()`. Now the dialog speaks the
/// chosen language like the folder list, the storage confirmation and the trash.
#[test]
fn the_export_dialog_speaks_the_chosen_language() {
    let ctx = egui::Context::default();
    let mut app = dialog_app("export-i18n");
    app.settings.lang = i18n::Lang::Ru;
    let draw = open_dialog(&mut app, Dialog::Export);
    app.export_report = Some(photocat_engine::organize::ExportReport {
        copied: 1,
        lang: i18n::Lang::Ru,
        ..Default::default()
    });
    let parts = dialog_parts(&mut app, &ctx, draw);
    let words: Vec<&str> = parts.texts.iter().map(|(t, _, _)| t.as_str()).collect();
    for want in ["Выгрузить альбом на диск", "Закрыть", "Скопировать отчёт"]
    {
        assert!(
            words.contains(&want),
            "missing “{want}” in the Russian window: {words:?}"
        );
    }
    for english in ["Close", "Copy the report", "Export the album to disk"] {
        assert!(
            !words.contains(&english),
            "the English word “{english}” is left in the Russian window: {words:?}"
        );
    }
}

/// The dialogs on the real DB: the folder list over 2234 files, the export with a 500-line
/// plan, the album delete, the storage confirmation, the trash and the settings dialog.
/// Sixteen frames of each after four warm-up frames; the modal has to find its size and finish
/// fading first. `PHOTOCAT_BENCH_DB=<a copy of photocat.db> cargo test --release -- --ignored
/// dialogs_measurement --nocapture`. The number goes to `docs/ARCHITECTURE.md` § Measurements.
#[test]
#[ignore]
fn dialogs_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    // An album with 500 files: the export dialog then draws a plan of 500 lines.
    let out = std::env::temp_dir().join("photocat-dialogs-measure-out");
    std::fs::create_dir_all(&out).expect("a target folder");
    let album = {
        let conn = db::open(std::path::Path::new(&path)).expect("the bench DB");
        let mut app = App::new(std::path::PathBuf::from(&path));
        let id = match app.albums.first().map(|n| n.id) {
            Some(id) => id,
            None => db::create_album(&conn, 0, "Measurement", "").expect("an album"),
        };
        let ids: Vec<i64> = app.items.iter().take(500).map(|f| f.id).collect();
        db::add_to_album(&conn, id, &ids).expect("the album rows");
        app.settings.roots = app.roots.clone();
        id
    };
    let mut app = App::new(std::path::PathBuf::from(&path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    app.export_out = out.to_string_lossy().to_string();
    app.export_plan_for = Some(app.export_plan_key());
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    for which in [
        Dialog::Roots,
        Dialog::Picker,
        Dialog::Storage,
        Dialog::Album,
        Dialog::Export,
        Dialog::Trash,
        Dialog::Settings,
    ] {
        let draw = open_dialog(&mut app, which);
        if which == Dialog::Export {
            app.export_out = out.to_string_lossy().to_string();
            app.export_dialog_open(album);
            app.export_show_plan();
            assert!(
                app.export_plan.as_ref().is_some_and(|p| p.files() > 100),
                "the plan of the export dialog is empty"
            );
        }
        let drive = |app: &mut App, t: f64| -> f32 {
            let raw = egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(raw, |ui| {
                let ctx = ui.ctx().clone();
                draw(app, &ctx);
            });
            let ms = start.elapsed().as_secs_f32() * 1000.0;
            out.drop_without_applying_deltas();
            ms
        };
        let mut t = 0.0_f64;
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
            "corpus {n} files, dialog {which:?}: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
            p(0.50),
            1000.0 / p(0.50),
            p(0.95),
            p(0.99)
        );
    }
}
