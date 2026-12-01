//! The tests of the settings dialog and its panes (M27.6).

use super::*;

/// M21.4f: the sections of the "Settings" dialog are translated completely: the model, the
/// indexing, the tags with the dictionary, the storage and the external programs. The face
/// model left the dialog in M26.5 — it is checked on the People screen itself.
#[test]
fn english_translates_the_settings_panes() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-settings-i18n.db",
    ));
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    app.settings.lang = i18n::Lang::En;
    app.refresh_tool_states();
    let ctx = egui::Context::default();
    let model = settings_frame(&mut app, &ctx, SettingsTab::Model);
    for want in [
        "Model",
        "Model state",
        "Not downloaded",
        "Check the model",
        "Model folder",
        "Apply the path",
        "Download limit",
        "Network consent",
        "Download the model",
        "Compute tags",
    ] {
        assert!(
            model.iter().any(|t| t == want),
            "missing “{want}” in the model section: {model:?}"
        );
    }
    assert!(
        model.iter().any(|t| t.contains("dims")),
        "the size units are not translated: {model:?}"
    );
    let index = settings_frame(&mut app, &ctx, SettingsTab::Index);
    for want in ["Indexing threads", "Duplicate threshold", "bits out of 64"] {
        assert!(
            index.iter().any(|t| t == want),
            "missing “{want}” in the indexing section: {index:?}"
        );
    }
    // An empty dictionary: otherwise the row of buttons under 14 labels goes beyond the tall frame.
    app.tag_defs.clear();
    let tags = settings_frame(&mut app, &ctx, SettingsTab::Tags);
    for want in [
        "Tag filter threshold",
        "Confident tag threshold (cosine)",
        "Margin over the second tag",
        "Tag dictionary",
        "the dictionary is not seeded yet — it appears after the first “Compute tags”",
        "Recompute tags",
        "Add to the dictionary",
        "Export JSON",
        "Import JSON",
        "Restore the defaults",
    ] {
        assert!(
            tags.iter().any(|t| t == want),
            "missing “{want}” in the tags section: {tags:?}"
        );
    }
    // M38.2: the preview on hover is a setting, off by default.
    assert!(!app.settings.hover_preview);
    let interface = settings_frame(&mut app, &ctx, SettingsTab::Interface);
    assert!(
        interface.iter().any(|t| t == "Preview on hover"),
        "the interface section has no hover preview switch: {interface:?}"
    );
    let storage = settings_frame(&mut app, &ctx, SettingsTab::Storage);
    for want in [
        "Index",
        "DB",
        "Cache",
        "Models",
        "People",
        "Cleaning the cache and the index",
        "Clear the previews…",
        "Database file:",
        "Compact the database…",
        // M33.1: the preview cache is a profile, and the line says what it would cost.
        "Previews",
        "Preview size",
        "Quality",
    ] {
        assert!(
            storage.iter().any(|t| t == want),
            "missing “{want}” in the storage section: {storage:?}"
        );
    }
    // The "Text on photos" pane (M25.13): the tesseract program, the state and the pass, and
    // the honest line when the program does not start.
    app.tesseract = None;
    let text = settings_frame(&mut app, &ctx, SettingsTab::Text);
    for want in [
        "Text on photos",
        "tesseract",
        "with text: 0 of 0 photos",
        "0 candidates, 0 left",
        "Recognize documents (0)",
    ] {
        assert!(
            text.iter().any(|t| t == want),
            "missing “{want}” in the text pane: {text:?}"
        );
    }
    assert!(
        text.iter()
            .any(|t| t == "tesseract does not start — set its path above"),
        "the text pane does not say why the pass is disabled: {text:?}"
    );
    assert!(
        text.iter().any(|t| t.starts_with("The pass walks over")),
        "the candidate rule is not explained: {text:?}"
    );
    let tools = settings_frame(&mut app, &ctx, SettingsTab::Tools);
    assert!(
        tools.iter().any(|t| t == "Check and save the programs"),
        "the save-programs button is missing: {tools:?}"
    );
    assert!(
        !tools.iter().any(|t| t == "tesseract"),
        "tesseract is still in the external tools: {tools:?}"
    );
    assert!(
        tools.iter().any(|t| t.starts_with("without it: ")),
        "the “without it” label is not translated: {tools:?}"
    );
    assert!(
        tools
            .iter()
            .any(|t| t.contains("videos without duration or resolution")),
        "the ffprobe description is not translated: {tools:?}"
    );
    for (name, texts) in [
        ("model", &model),
        ("index", &index),
        ("tags", &tags),
        ("storage", &storage),
        ("tools", &tools),
    ] {
        for ru in [
            "Модель",
            "Состояние модели",
            "Порог дублей",
            "Словарь тегов",
            "Хранилище",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left in the {name} section: {texts:?}"
            );
        }
    }
}

/// M21.5: the confirmation of cleaning the cache and the index is translated — all four
/// variants, the compaction of the database file included (M26.8).
#[test]
fn english_translates_the_emptying_confirmation() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-storage-i18n.db",
    ));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    for (action, title, button) in [
        (
            StorageAction::Thumbs,
            "Clear the previews of 320-q75?",
            "Clear the previews of 320-q75",
        ),
        (
            StorageAction::ThumbsAll,
            "Clear every preview?",
            "Clear every preview",
        ),
        (
            StorageAction::Faces,
            "Clear the face crops?",
            "Clear the faces",
        ),
        (StorageAction::Index, "Reset the index?", "Reset the index"),
        (
            StorageAction::Compact,
            "Compact the database?",
            "Compact the database",
        ),
    ] {
        app.storage_confirm = Some(action);
        let texts = modal_frame(&mut app, &ctx, App::storage_modal);
        for want in [title, button, "Cancel"] {
            assert!(
                texts.iter().any(|t| t == want),
                "missing “{want}” in the cleanup confirmation: {texts:?}"
            );
        }
        for ru in [
            "Очистить превью 320-q75?",
            "Очистить все превью?",
            "Очистить кропы лиц?",
            "Сбросить индекс?",
            "Сжать базу данных?",
            "Отмена",
        ] {
            assert!(
                !texts.iter().any(|t| t == ru),
                "the Russian label “{ru}” is left in the confirmation: {texts:?}"
            );
        }
        // The frame is read only: the confirmation is cleared, nothing is deleted.
        app.storage_confirm = None;
    }
}

/// M31.4: the used space is measured when the pane opens, by no press of the owner, and the end
/// of a pass throws the numbers away — a size is never shown as the current one while it is not.
/// The two rows of the database carry one measurement, so “Database” and “Database file” cannot
/// disagree about the same file.
#[test]
fn the_storage_pane_measures_when_it_opens_and_forgets_at_the_end_of_a_pass() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-storage-sizes-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&path).unwrap();
        c.execute_batch("CREATE TABLE junk(id INTEGER PRIMARY KEY, data BLOB)")
            .unwrap();
        c.execute(
            "INSERT INTO junk(id, data) VALUES (1, ?1)",
            rusqlite::params![vec![7u8; 64 * 1024]],
        )
        .unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    }
    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::En;
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
    let ctx = egui::Context::default();
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Storage);
    assert!(
        !texts.iter().any(|t| t == "Compute the used space"),
        "the pane still waits for a press: {texts:?}"
    );
    let usage = app
        .storage_usage
        .clone()
        .expect("the pane did not measure the used space on open");
    let space = app.db_space.expect("the pane did not read the file's facts");
    assert_eq!(
        usage.db_bytes, space.file_bytes,
        "the two rows of the database read two measurements: {usage:?} against {space:?}"
    );
    for want in ["Database:", "Previews:", "Face crops:", "Models:", "Whole cache:"] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the storage pane: {texts:?}"
        );
    }

    // A pass that ends invalidates what was measured — here the compaction, which reports its own
    // `after` so the pane needs no second read.
    let (tx, rx) = std::sync::mpsc::channel();
    app.compact_rx = Some(rx);
    app.compact_progress = Some(std::sync::Arc::new(db::Progress::default()));
    let after = db::DbSpace {
        file_bytes: space.file_bytes + 4096,
        free_bytes: 0,
        ..space
    };
    tx.send(Ok(db::Compaction {
        before: space,
        after,
        rebuilt: false,
    }))
    .unwrap();
    app.pump_passes(&ctx);
    assert!(app.compact_rx.is_none(), "the compaction did not end");
    assert!(
        app.storage_usage.is_none(),
        "the end of a pass kept the measured sizes: {:?}",
        app.storage_usage
    );
    assert_eq!(
        app.db_space.map(|s| s.file_bytes),
        Some(after.file_bytes),
        "the pane would read the file again although the pass measured it"
    );
}

/// M26.8: the storage pane shows the size of the database file and the free share before the
/// press; the button is live only when there is something to reclaim, and the confirmation
/// says what is rebuilt and what is untouched.
#[test]
fn the_storage_pane_offers_the_compaction_with_its_facts() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-compact-pane-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&path).unwrap();
        c.execute_batch("CREATE TABLE junk(id INTEGER PRIMARY KEY, data BLOB)")
            .unwrap();
        for i in 0..64u8 {
            c.execute(
                "INSERT INTO junk(id, data) VALUES (?1, ?2)",
                rusqlite::params![i as i64, vec![i; 64 * 1024]],
            )
            .unwrap();
        }
        c.execute("DELETE FROM junk WHERE id % 2 = 0", []).unwrap();
        c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    }
    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::En;
    app.db_space = None;
    let ctx = egui::Context::default();
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Storage);
    for want in ["Database file:", "Compact the database…"] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the storage pane: {texts:?}"
        );
    }
    assert!(
        texts
            .iter()
            .any(|t| t.contains("of which") && t.contains("is free")),
        "the pane does not name the free share: {texts:?}"
    );
    let space = app.db_space.expect("the pane read the file's facts");
    assert!(
        space.worth_compacting(),
        "the compaction is offered with nothing to reclaim: {space:?}"
    );

    // The confirmation says what is rebuilt, what is untouched and that it cannot be stopped.
    app.storage_confirm = Some(StorageAction::Compact);
    let modal = modal_frame(&mut app, &ctx, App::storage_modal);
    assert!(
        modal.iter().any(|t| t.contains("cannot be stopped")),
        "the confirmation does not promise a stoppable pass: {modal:?}"
    );
    app.storage_confirm = None;

    // After the pass the button has nothing to do: a second press is a no-op.
    db::vacuum(&path).unwrap();
    app.db_space = None;
    settings_frame(&mut app, &ctx, SettingsTab::Storage);
    let space = app.db_space.expect("the pane read the file's facts again");
    assert!(
        !space.worth_compacting(),
        "the compaction is still offered after the pass: {space:?}"
    );
}

/// M33.6: a file built before the milestone names the layout it keeps, the pane offers the
/// rebuild while the layout is older than the new one, and the pass converts it once and for all.
#[test]
fn an_older_database_offers_the_rebuild_once() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-layout-pane-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&path).unwrap();
        c.execute_batch("CREATE TABLE junk(id INTEGER PRIMARY KEY, data BLOB)")
            .unwrap();
        c.execute(
            "INSERT INTO junk(id, data) VALUES (1, ?1)",
            rusqlite::params![vec![7u8; 64 * 1024]],
        )
        .unwrap();
    }
    // A file the way 0.1.0 built it: 4 KiB pages and no auto-vacuum.
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch(
            "PRAGMA journal_mode=DELETE;
             PRAGMA auto_vacuum=NONE;
             PRAGMA page_size=4096;
             VACUUM;
             PRAGMA journal_mode=WAL;",
        )
        .unwrap();
    }
    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::En;
    app.db_space = None;
    let ctx = egui::Context::default();
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Storage);
    let space = app.db_space.expect("the pane read the file's facts");
    assert_eq!(space.page_size, 4096, "the fixture is not an old file");
    assert!(space.layout_stale(), "an old layout is not seen as stale");
    assert!(
        space.worth_rebuilding(),
        "the pane would not offer the rebuild: {space:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("4.0 KiB pages") && t.contains("none")),
        "the pane does not name the layout it keeps: {texts:?}"
    );

    // The offered rebuild converts the file, keeps the rows and leaves nothing to offer.
    db::vacuum(&path).unwrap();
    app.db_space = None;
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Storage);
    let space = app.db_space.expect("the pane read the file's facts again");
    assert!(
        space.layout_current(),
        "the rebuild did not convert the file: {space:?}"
    );
    assert!(
        !space.worth_rebuilding(),
        "the rebuild is still offered after the pass: {space:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("8.0 KiB pages") && t.contains("incremental")),
        "the pane does not name the new layout: {texts:?}"
    );
    let c = db::open(&path).unwrap();
    let kept: i64 = c
        .query_row("SELECT COUNT(*) FROM junk", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, 1, "the rebuild lost the rows");
}

/// M22.8: the section list of the settings dialog is a caps line over the sections, each with
/// its icon, and the active row carries the 2 px accent edge of the mock-up.
#[test]
fn the_settings_sections_are_caps_with_icons_and_an_accent_edge() {
    let mut app = calendar_app();
    app.settings_open = true;
    app.settings_tab = SettingsTab::Interface;
    let ctx = egui::Context::default();
    // A modal does not know its size on the first frame, so the dialog is drawn twice.
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "SETTINGS SECTIONS"),
        "no caps heading over the section list: {texts:?}"
    );
    for section in ["Interface", "AI model", "Storage", "External tools"] {
        assert!(
            texts.iter().any(|t| t == section),
            "section {section} is missing: {texts:?}"
        );
    }
    let _ = window_fills(&mut app, &ctx);
    let fills = window_fills(&mut app, &ctx);
    // The modal fades in, so the edge arrives with a multiplied alpha: the hue is what the
    // accent is, the alpha is the animation of the dialog.
    let accent = super::DARK.accent.to_srgba_unmultiplied();
    let same_hue = |c: egui::Color32| {
        let u = c.to_srgba_unmultiplied();
        (0..3).all(|i| (u[i] as i16 - accent[i] as i16).abs() <= 2)
    };
    // The left panel keeps an edge of its own on the active view (M22.11): it sits at the
    // panel's padding, so the section list of the dialog is found to the right of x = 100.
    let mut edges: Vec<egui::Rect> = fills
        .iter()
        .filter(|(r, c)| {
            (r.width() - 2.0).abs() < 0.01
                && (r.height() - super::NAV_H).abs() < 0.01
                && r.left() > 100.0
                && same_hue(*c)
        })
        .map(|(r, _)| *r)
        .collect();
    edges.dedup();
    assert_eq!(
        edges.len(),
        1,
        "the accent edge of the active section: {edges:?}"
    );
    assert!(
        edges[0].left() > 200.0,
        "the edge is outside the section list: {:?}",
        edges[0]
    );
}

/// The settings dialog on the real DB: sixteen 1240×840 frames with the section list, the
/// icons and the mono values. The numbers go to `docs/ARCHITECTURE.md` § Measurements (M22.8).
/// `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored settings_measurement --nocapture`.
#[test]
#[ignore]
fn settings_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    // M31.4: what the pane pays for measuring the used space when it opens, once per visit.
    let facts = Instant::now();
    let space = db::db_space(&app.db_path).unwrap_or_default();
    let used = photocat_data::storage::usage(space.file_bytes, &app.settings.models_dir);
    println!(
        "used space on open: {:.1} ms — {used:?}, the file {space:?}",
        facts.elapsed().as_secs_f32() * 1000.0
    );
    app.settings_open = true;
    for section in SettingsTab::ALL {
        app.settings_tab = section;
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
        // A modal knows its size on the second frame: three warm-up frames.
        for _ in 0..3 {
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
            "corpus {n} files, settings «{}»: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
            section.label(app.settings.lang),
            p(0.50),
            1000.0 / p(0.50),
            p(0.95),
            p(0.99)
        );
    }
    // The list keeps its width and the pane its 520 px: the dialog is 760×620 as the spec says.
    app.settings_tab = SettingsTab::Interface;
    let ctx = egui::Context::default();
    // A modal knows its size only on the second frame.
    let _ = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let _ = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let drawn = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let caps = i18n::t(app.settings.lang, "Settings sections").to_uppercase();
    let heading = drawn
        .iter()
        .find(|(text, _)| *text == caps)
        .map(|(_, pos)| *pos);
    println!("section list heading at {heading:?}");
}

/// M26.13: the settings dialog keeps one size in every section. Seven sections × two languages
/// × three window sizes give one rectangle per window size, and no word of a section reaches
/// past its 520 px column — the row that did (the tag dictionary's five actions, 716 px) used
/// to widen the whole dialog by 172 px and shift it 86 px to the left.
#[test]
fn the_settings_dialog_keeps_one_size_in_every_section() {
    for size in [
        egui::vec2(1240.0, 840.0),
        egui::vec2(900.0, 700.0),
        egui::vec2(700.0, 600.0),
    ] {
        for lang in i18n::Lang::ALL {
            let mut frames = Vec::new();
            for section in SettingsTab::ALL {
                let mut app = calendar_app();
                app.settings.lang = lang;
                app.settings_open = true;
                app.settings_tab = section;
                let ctx = egui::Context::default();
                let (card, words) = settings_card(&mut app, &ctx, size);
                // The section list takes 200 px, the pane 520 at most: everything a section
                // paints lies between the list and that right edge.
                let pane_right = card.left() + 17.0 + 200.0 + 16.0 + 520.0;
                for (text, r) in &words {
                    assert!(
                        r.right() <= pane_right + 0.5,
                        "$section «{}» at {size:?} with {lang:?} paints “{text}” past the pane \
                             (right {:.1} > {pane_right:.1})",
                        section.label(lang),
                        r.right()
                    );
                }
                frames.push((section, card));
            }
            let (_, first) = frames[0];
            for (section, card) in &frames[1..] {
                assert!(
                    (card.width() - first.width()).abs() <= 0.5
                        && (card.height() - first.height()).abs() <= 0.5
                        && (card.left() - first.left()).abs() <= 0.5,
                    "«{}» at {size:?} with {lang:?} moves the dialog: {card:?} against {first:?}",
                    section.label(lang)
                );
            }
        }
    }
}

/// M26.13: the state of a section is not the size of the dialog — a 40-character tag label and
/// a 500-character prompt leave the frame where it was.
#[test]
fn a_long_tag_label_does_not_resize_the_settings_dialog() {
    let size = egui::vec2(1240.0, 840.0);
    let mut app = calendar_app();
    app.settings.lang = i18n::Lang::En;
    app.settings_open = true;
    app.settings_tab = SettingsTab::Interface;
    let ctx = egui::Context::default();
    let (want, _) = settings_card(&mut app, &ctx, size);
    app.tag_defs = (0..20).map(|i| many_tag_defs(&app.settings, i)).collect();
    app.settings_tab = SettingsTab::Tags;
    let (card, _) = settings_card(&mut app, &ctx, size);
    assert!(
        (card.width() - want.width()).abs() <= 0.5
            && (card.height() - want.height()).abs() <= 0.5
            && (card.left() - want.left()).abs() <= 0.5,
        "long tag data moved the dialog: {card:?} against {want:?}"
    );
}

/// M26.13: the scroll offset belongs to the section — a switch starts the new one at its top,
/// instead of dropping the owner into the middle of the pane he never scrolled.
#[test]
fn a_section_switch_starts_the_pane_at_its_top() {
    let size = egui::vec2(1240.0, 840.0);
    let mut app = calendar_app();
    app.settings.lang = i18n::Lang::En;
    app.settings_open = true;
    // Twenty dictionary rows make the Tags pane taller than its 520 px, so it really scrolls.
    app.tag_defs = (0..20).map(|i| many_tag_defs(&app.settings, i)).collect();
    app.settings_tab = SettingsTab::Tags;
    let ctx = egui::Context::default();
    // Two frames to learn the size, then a deep scroll of the Tags pane.
    let _ = settings_card(&mut app, &ctx, size);
    let _ = settings_card(&mut app, &ctx, size);
    let over = egui::pos2(700.0, 400.0);
    for _ in 0..30 {
        window_frame_with(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(over),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    // The pane really scrolled: the first row of the section left the view.
    let (_, tags) = settings_card(&mut app, &ctx, size);
    assert!(
        !tags.iter().any(|(text, _)| text == "Tag filter threshold"),
        "the wheel did not scroll the Tags pane, so the test proves nothing"
    );
    // The next section starts at its own top: the offset leaked before M26.13.
    app.settings_tab = SettingsTab::Model;
    let (_, words) = settings_card(&mut app, &ctx, size);
    assert!(
        words.iter().any(|(text, _)| text == "Model"),
        "the next section does not start at its top — the offset leaked: {:?}",
        words.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
    );
}

/// M22.8: the section list of the settings dialog is translated in both languages, and the mono
/// value of a section never touches its word: the widest label of the list makes the value be
/// dropped when it does not fit.
#[test]
fn the_settings_section_list_holds_both_languages() {
    let ctx = egui::Context::default();
    for lang in i18n::Lang::ALL {
        let mut app = calendar_app();
        app.settings.lang = lang;
        app.settings_open = true;
        app.settings_tab = SettingsTab::Interface;
        let _ = window_frame(&mut app, &ctx);
        let drawn = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let words: Vec<&str> = drawn.iter().map(|(text, _)| text.as_str()).collect();
        for section in SettingsTab::ALL {
            let label = section.label(lang);
            // The list starts at the left edge of the 760 px dialog and the icon takes 30 px,
            // so a row's word lies past x 240; the same word in the left panel does not count.
            let pos = drawn
                .iter()
                .find(|(text, pos)| text == label && pos.x > 240.0)
                .map(|(_, pos)| *pos)
                .unwrap_or_else(|| panic!("section {label} is missing from the list: {words:?}"));
            assert!(
                pos.x < 440.0,
                "the word of {label} left the section list: {pos:?}"
            );
        }
        assert!(
            drawn
                .iter()
                .any(|(text, _)| *text == i18n::t(lang, "Settings sections").to_uppercase()),
            "the caps heading is missing under {lang:?}"
        );
    }
}

/// Both weight sets in one test folder, every file empty (M35.2): the sha256 of an empty file
/// matches nothing in the catalogue, so one press reproduces the damaged case without the real
/// 400 MiB of weights.
fn models_with_both_sets(app: &mut App) {
    let dir = std::env::temp_dir().join(format!(
        "photocat-test-model-check-{}",
        std::process::id()
    ));
    let entry = embed::active_entry(&app.settings);
    let clip = dir.join(entry.dir);
    std::fs::create_dir_all(&clip).expect("the test models folder is made");
    for f in entry.files {
        std::fs::write(clip.join(f.name), b"").expect("the test model file is written");
    }
    let faces = dir.join(face_pass::MODEL_DIR);
    std::fs::create_dir_all(&faces).expect("the test faces folder is made");
    for name in ["det.onnx", "rec.onnx"] {
        std::fs::write(faces.join(name), b"").expect("the test face weight is written");
    }
    app.settings.models_dir = dir;
}

/// M35.2: one press verifies every downloaded weight set off the frame, the line says when, and a
/// damaged set names its file and the command that brings it back.
#[test]
fn one_press_checks_both_weight_sets_and_says_when() {
    use std::time::{Duration, Instant};
    let size = egui::vec2(1240.0, 840.0);
    let mut app = calendar_app();
    models_with_both_sets(&mut app);
    app.settings.lang = i18n::Lang::En;
    app.settings.model_checked_at = 0;
    let ctx = egui::Context::default();
    let entry = embed::active_entry(&app.settings);
    // Before any press the pane claims nothing about the files: it says what lies on disk and that
    // nothing was checked yet.
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Model);
    let state = texts
        .iter()
        .find(|t| t.starts_with("Downloaded ·"))
        .unwrap_or_else(|| panic!("no state line in the model pane: {texts:?}"));
    assert!(
        state.contains("never checked yet") && !state.contains("verified"),
        "the pane claims a check nobody made: {state:?}"
    );
    // In flight the button is a spinner, and a press on it does nothing (M29.3).
    let (_tx, rx) = std::sync::mpsc::channel::<photocat_ml::check::CheckReport>();
    app.model_check_rx = Some(rx);
    app.settings_open = true;
    app.settings_tab = SettingsTab::Model;
    let _ = window_frame(&mut app, &ctx);
    let pending = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == "Check the model")
        .map(|(_, r)| r)
        .expect("the check button is not a target");
    // The arc is the accent of the palette, but the dialog fades in, so the tone arrives with a
    // multiplied alpha: the hue is what is compared (M22.8 does the same with the accent edge).
    let accent = super::DARK.accent.to_srgba_unmultiplied();
    let same_hue = |c: egui::Color32| {
        let u = c.to_srgba_unmultiplied();
        (0..3).all(|i| (u[i] as i16 - accent[i] as i16).abs() <= 2)
    };
    let spinner = window_paths(&mut app, &ctx, size)
        .into_iter()
        .any(|(r, s)| (s.width - 2.0).abs() < 0.01 && same_hue(s.color) && pending.contains_rect(r));
    assert!(spinner, "no spinning arc on the pending check");
    click_at(&mut app, &ctx, pending.center());
    assert!(
        app.model_check_rx.is_some(),
        "a pending check was started a second time"
    );
    app.model_check_rx = None;
    // A real press: the answer comes back through the pump. The files of a folder a test can build
    // are empty, so the result is the damaged case — and it stamps no moment.
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == "Check the model")
        .map(|(_, r)| r.center())
        .expect("the check button is not a target");
    click_at(&mut app, &ctx, at);
    let started = Instant::now();
    while app.model_check.is_none() && started.elapsed().as_secs() < 30 {
        let _ = window_frame(&mut app, &ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    let report = app
        .model_check
        .as_ref()
        .unwrap_or_else(|| panic!("the press never answered"));
    assert_eq!(report.sets.len(), 2, "both weight sets are checked");
    assert!(report.failure().is_some(), "empty files pass a sha256 check");
    assert_eq!(
        app.settings.model_checked_at, 0,
        "a damaged set stamped a moment of verification"
    );
    assert!(
        app.status_failed(),
        "the failure is not painted as one: {:?}",
        app.status
    );
    assert!(
        app.status.contains(entry.files[0].name),
        "the bar does not name the damaged file: {:?}",
        app.status
    );
    assert!(
        app.status.contains("models download --id"),
        "the bar keeps no way out for the CLIP weights: {:?}",
        app.status
    );
    // One line per model, and the face line carries its own command.
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Model);
    let face_line = texts
        .iter()
        .find(|t| t.starts_with(face_pass::MODEL_ID))
        .unwrap_or_else(|| panic!("no line for the face weights: {texts:?}"));
    assert!(
        face_line.contains("faces download --yes"),
        "the face line keeps no way out: {face_line:?}"
    );
    // A good answer of the same shape: the moment is stamped and the line says how old it is.
    let good = photocat_ml::check::CheckReport {
        sets: vec![
            photocat_ml::check::SetReport {
                title: entry.title,
                bytes: 217 * 1024 * 1024,
                outcome: photocat_ml::check::SetOutcome::Verified,
            },
            photocat_ml::check::SetReport {
                title: face_pass::MODEL_ID,
                bytes: 191_307_687,
                outcome: photocat_ml::check::SetOutcome::Verified,
            },
        ],
        seconds: 0.29,
    };
    app.apply_model_check(good);
    assert!(
        app.settings.model_checked_at > 0,
        "a good answer kept no moment"
    );
    assert!(
        !app.status_failed() && app.status.starts_with("the weights are verified:"),
        "the bar does not name the answer: {:?}",
        app.status
    );
    let texts = settings_frame(&mut app, &ctx, SettingsTab::Model);
    assert!(
        texts.iter().any(|t| t.contains("verified just now")),
        "the state line does not say when: {texts:?}"
    );
    assert_eq!(
        texts.iter().filter(|t| t.contains("sha256 matches")).count(),
        2,
        "one line per model, not one for the pair: {texts:?}"
    );
}

/// M35.2: what the one check of the weights costs the frame and the clock. The CLIP tower and the
/// face model (218 + 182 MiB) are hashed in a thread while the pane draws its spinner, so the frame
/// must stay far under 16 ms.
/// `PHOTOCAT_BENCH_DB=<copy> cargo test --release -- --ignored the_check_of_the_weights --nocapture`.
#[test]
#[ignore]
fn the_check_of_the_weights_costs_no_frame() {
    use std::time::{Duration, Instant};
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    app.settings.lang = i18n::Lang::En;
    app.settings_open = true;
    app.settings_tab = SettingsTab::Model;
    let ctx = egui::Context::default();
    let _ = window_frame(&mut app, &ctx);
    let started = Instant::now();
    app.start_model_check();
    let (mut worst, mut frames) = (Duration::ZERO, 0usize);
    while app.model_check_rx.is_some() && started.elapsed().as_secs() < 300 {
        let t = Instant::now();
        let _ = window_frame(&mut app, &ctx);
        worst = worst.max(t.elapsed());
        frames += 1;
        std::thread::sleep(Duration::from_millis(2));
    }
    let wall = started.elapsed().as_secs_f64();
    let report = app.model_check.as_ref().expect("the check never answered");
    println!(
        "the check: {wall:.3} s wall ({:.3} s in the thread); {frames} frames, the worst {:.2} ms",
        report.seconds,
        worst.as_secs_f64() * 1000.0
    );
    for set in &report.sets {
        println!(
            "  {} · {:.1} MiB · {:?}",
            set.title,
            set.bytes as f64 / (1024.0 * 1024.0),
            set.outcome
        );
    }
}
