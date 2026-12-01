//! The version, the “About” card and the update check (M34): the words of the new section, the
//! facts the card reads and the one promise of the copied diagnostics — no path of the archive.

use super::*;

/// Store the settings of the test in its database and read them back the way a frame does.
fn save(app: &mut App) {
    let conn = db::open(&app.db_path).expect("the test database opens");
    db::save_settings(&conn, &app.settings).expect("the settings are written");
    app.reload();
}

/// The card's facts and the words of "Settings → General" in both languages (M34.1, M34.8).
#[test]
fn english_translates_the_general_section_and_the_about_card() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-general.db"));
    app.settings.lang = i18n::Lang::En;
    app.settings.update_asked = true;
    let ctx = egui::Context::default();
    let general = settings_frame(&mut app, &ctx, SettingsTab::General);
    for want in ["Version", "Updates", "Check now", "Once a day"] {
        assert!(
            general.iter().any(|t| t == want),
            "missing “{want}” in the general section: {general:?}"
        );
    }
    // Before the question is answered there is no mode picker, only the question (M34.3).
    app.settings.update_asked = false;
    let asked = settings_frame(&mut app, &ctx, SettingsTab::General);
    assert!(
        asked.iter().any(|t| t.contains("Look for updates?")),
        "the one-time question is missing: {asked:?}"
    );
    assert!(
        asked.iter().all(|t| t != "Once a day"),
        "a request could be configured before consent: {asked:?}"
    );

    app.settings.lang = i18n::Lang::Ru;
    app.settings.update_asked = true;
    let ru = settings_frame(&mut app, &ctx, SettingsTab::General);
    assert!(
        ru.iter().any(|t| t == "Обновления"),
        "the section is not translated: {ru:?}"
    );
}

/// The “About” card draws, and the diagnostics it copies name no folder of the owner's (M34.8).
#[test]
fn the_about_card_copies_diagnostics_without_the_archive() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-about.db"));
    app.settings.lang = i18n::Lang::En;
    app.settings.roots = vec!["/home/someone/archive".into()];
    app.open_about();
    let facts = app.about_facts.clone().expect("the card measured its facts");
    let text = app.diagnostics(&facts);
    assert!(
        !text.contains("/home/someone/archive"),
        "the diagnostics name the archive: {text}"
    );
    for want in ["photocat ", "platform:", "schema", "machine:", "models:", "database:"] {
        assert!(text.contains(want), "missing “{want}”: {text}");
    }
    let ctx = egui::Context::default();
    // A modal settles its size on the second frame, the way the other dialog tests read it.
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    for want in ["photocat", "Apache-2.0", "Copy the diagnostics", "Where the files are"] {
        assert!(
            texts.iter().any(|t| t.contains(want)),
            "missing “{want}” in the about card: {texts:?}"
        );
    }
    app.about_open = false;
}

/// A newer release raises one chip in the status bar and one card; the running version does not
/// (M34.4, M34.5).
#[test]
fn a_newer_release_raises_a_chip_and_the_running_one_does_not() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-update-chip.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    // A release newer than this build: the chip is there.
    app.settings.update_latest = photocat_core::update::Release {
        version: "99.0.0".into(),
        date: "2026-12-20T10:00:00Z".into(),
        body: "## What's new\n\n- The update check\n".into(),
        assets: vec![photocat_core::update::Asset {
            name: "photocat-99.0.0-linux-x86_64.tar.gz".into(),
            size: 28,
            url: "https://example.invalid/l.tar.gz".into(),
        }],
    }
    .to_json();
    // The window parses the known release once, when it reads its rows (M34.4); the row is stored
    // first, because a read takes the settings from the database.
    save(&mut app);
    assert!(app.available_update.is_some());
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Update 99.0.0"),
        "the chip is missing: {texts:?}"
    );
    // The card names the release and its file, and offers one accent action.
    app.update_open = true;
    let _ = window_frame(&mut app, &ctx);
    let card = window_frame(&mut app, &ctx);
    assert!(
        card.iter().any(|t| t.contains("photocat 99.0.0 is out")),
        "the card is missing: {card:?}"
    );
    assert!(
        card.iter().any(|t| t.contains("Open the release file")),
        "the one action is missing: {card:?}"
    );
    app.update_open = false;
    // The running version is no news: no chip and no marker.
    app.settings.update_latest = photocat_core::update::Release {
        version: photocat_core::version::VERSION.into(),
        ..Default::default()
    }
    .to_json();
    save(&mut app);
    let quiet = window_frame(&mut app, &ctx);
    assert!(
        quiet.iter().all(|t| !t.starts_with("Update ")),
        "a chip for the running version: {quiet:?}"
    );
}

/// The measurement of the “About” card (M34.8): the one walk it does when it opens, on the real
/// cache of this machine. Run with `cargo test --release about_measurement -- --ignored --nocapture`.
#[test]
#[ignore]
fn about_measurement() {
    let db = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join(".cache/photocat/photocat.db");
    let cache = db.parent().map(|p| p.join("thumbs")).unwrap_or_default();
    let files: usize = walk(&cache);
    let mut app = App::new(db);
    let start = std::time::Instant::now();
    app.open_about();
    let elapsed = start.elapsed();
    let facts = app.about_facts.clone().unwrap_or_default();
    println!(
        "about: {elapsed:?} for {files} cache files, db {} B, cache {} B, models {} B, schema {}",
        facts.db_bytes, facts.cache_bytes, facts.models_bytes, facts.schema
    );
}

fn walk(dir: &std::path::Path) -> usize {
    let mut n = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(path) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&path) {
            for entry in entries.flatten() {
                if let Ok(kind) = entry.file_type() {
                    if kind.is_dir() {
                        stack.push(entry.path());
                    } else {
                        n += 1;
                    }
                }
            }
        }
    }
    n
}
