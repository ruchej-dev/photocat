//! The tests of the "Integrity" screen and its check (M27.6).

use super::*;

/// M21.4e: the "Integrity" screen is translated completely — the fields, the three buttons,
/// the reminder and the verdict. The report text is the output of the `verify` module (as in the CLI), M21.6 translates it.
#[test]
fn english_translates_the_integrity_screen() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-integrity-i18n.db",
    ));
    app.settings.lang = i18n::Lang::En;
    app.view = View::Integrity;
    app.integrity_result = Some(IntegrityOutcome::Verify {
        a: std::path::PathBuf::from("/tmp/a"),
        b: std::path::PathBuf::from("/tmp/b"),
        report: photocat_engine::verify::Report {
            files_a: 2,
            files_b: 2,
            only_a: Vec::new(),
            only_b: Vec::new(),
            size_diff: Vec::new(),
            content_diff: Vec::new(),
            read_errors: Vec::new(),
            same: 2,
            hashed: 2,
            hashed_bytes: 20,
            unchecked: 0,
            scan_errors: 0,
            skipped_a: 0,
            skipped_b: 0,
            cancelled: false,
            seconds: 1.0,
            lang: i18n::Lang::En,
        },
    });
    let texts = window_frame(&mut app, &egui::Context::default());
    for want in [
        "Integrity",
        "comparing copies and a sha256 manifest",
        "Folder A (archive):",
        "Folder B (copy):",
        "Manifest file:",
        "Show all paths",
        "Compare the copies",
        "Write the manifest",
        "Check against the manifest",
        "Remind me to check every",
        "0 — do not remind",
        "no manifest set — the reminder stays quiet",
        "the copies match",
        "Copy the report",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}”: {texts:?}"
        );
    }
    for ru in [
        "Сверить копии",
        "Записать слепок",
        "Проверить по слепку",
        "Показать все пути",
        "Каталог A (архив):",
        "Напоминать о проверке каждые",
        "Скопировать отчёт",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
    // Since M21.6 the report text is the `verify` output in the same language: the report and
    // the screen no longer differ in words or units.
    assert!(
        texts
            .iter()
            .any(|t| t.contains("verdict: the copies match")),
        "the report is drawn in the report's language: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("вердикт: копии совпадают")),
        "a Russian report is left in the English window: {texts:?}"
    );
}

/// M22.9: the integrity screen is a form of the same window — the title where the grid's title
/// stands, the path fields in the numeric family, one accent button and no other colour.
#[test]
fn the_integrity_screen_takes_its_fields_and_its_one_accent() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-integrity-card.db",
    ));
    app.integrity_a = "/tmp/archive".into();
    app.settings.lang = i18n::Lang::En;
    app.view = View::Integrity;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 1400.0);
    let formats = window_text_formats(&mut app, &ctx, size);
    let find = |needle: &str| {
        formats
            .iter()
            .find(|(t, _, _)| t == needle)
            .cloned()
            .unwrap_or_else(|| panic!("no “{needle}”: {formats:?}"))
    };
    // "Integrity" is also the word of the navigation row (13 px): the view title is the 18 px one.
    let title_font = formats
        .iter()
        .find(|(t, f, _)| t == "Integrity" && f.size == 18.0)
        .map(|(_, f, _)| f.clone())
        .expect("the title of the form");
    assert_eq!(title_font.size, 18.0, "the title is the view title");
    let (_, facts_font, _) = find("comparing copies and a sha256 manifest");
    assert_eq!(
        facts_font,
        egui::FontId::monospace(12.0),
        "the facts are mono 12"
    );
    let (_, path_font, _) = find("/tmp/archive");
    assert_eq!(
        path_font.family,
        egui::FontFamily::Monospace,
        "a path is not proportional text"
    );
    // The title stands at the same place as the title of the grid: the content panel margin
    // of 12 px, not the raw edge of the central panel.
    let layout = window_layout(&mut app, &ctx, size);
    let (_, title_pos) = layout
        .iter()
        .find(|(t, pos)| t == "Integrity" && pos.x > super::LEFT_W)
        .expect("the title of the form");
    assert!(
        title_pos.x >= super::LEFT_W + 12.0,
        "the form starts at the edge of the panel: {title_pos:?}"
    );
    // One accent button: the main action of the screen.
    let content =
        egui::Rect::from_min_max(egui::pos2(super::LEFT_W, 100.0), egui::pos2(1240.0, 1000.0));
    let accent_fills = window_fills(&mut app, &ctx)
        .into_iter()
        .filter(|(r, c)| *c == super::DARK.accent && content.contains_rect(*r))
        .count();
    assert_eq!(accent_fills, 1, "the form has exactly one accent fill");
    assert_palette(&mut app, &ctx, "integrity", super::DARK);
    assert_palette(&mut app, &ctx, "integrity", super::LIGHT);
}

/// The "Integrity" screen exists without a terminal: the fields, three actions, the hint.
#[test]
fn the_integrity_screen_shows_the_fields_and_the_buttons() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
    app.settings.lang = i18n::Lang::Ru;
    app.view = View::Integrity;
    let texts = window_frame(&mut app, &egui::Context::default());
    for want in [
        "Целостность",
        "Каталог A (архив):",
        "Каталог B (копия):",
        "Файл слепка:",
        "Показать все пути",
        "Сверить копии",
        "Записать слепок",
        "Проверить по слепку",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}”: {texts:?}"
        );
    }
}

/// Comparing one and the same folder with itself is not a check but a waste of time: the
/// refusal comes before the background thread starts.
#[test]
fn the_check_refuses_one_path_twice() {
    let dir = std::env::temp_dir().join(format!("photocat-integrity-same-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
    app.settings.lang = i18n::Lang::Ru;
    app.integrity_a = dir.to_string_lossy().to_string();
    app.integrity_b = dir.to_string_lossy().to_string();
    let err = app
        .integrity_plan(IntegrityJob::Verify)
        .err()
        .expect("identical paths are an error");
    assert!(err.contains("один и тот же путь"), "{err}");
    app.integrity_start(IntegrityJob::Verify);
    assert!(app.integrity_rx.is_none(), "the pass does not start");
}

/// An existing manifest is not overwritten by the first press: a confirmation comes first, and
/// only it unlocks the start. The file stays intact until the confirmation.
#[test]
fn the_manifest_requires_a_confirmation_to_overwrite() {
    let dir = std::env::temp_dir().join(format!(
        "photocat-integrity-manifest-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("list.sha256");
    std::fs::write(&manifest, b"old").unwrap();
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
    app.settings.lang = i18n::Lang::Ru;
    app.integrity_a = dir.to_string_lossy().to_string();
    app.integrity_manifest = manifest.to_string_lossy().to_string();
    app.integrity_start(IntegrityJob::Manifest);
    assert!(
        app.integrity_rx.is_none(),
        "nothing is written without a confirmation"
    );
    assert!(app.integrity_overwrite, "a confirmation is expected");
    assert!(
        app.integrity_error.contains("уже есть"),
        "{}",
        app.integrity_error
    );
    assert_eq!(
        std::fs::read(&manifest).unwrap(),
        b"old",
        "the old manifest is intact"
    );
    // The paths are parsed on the confirmation too: the plan is ready, the thread is not started yet.
    assert!(matches!(
        app.integrity_plan(IntegrityJob::Manifest),
        Ok(IntegrityPlan::Manifest(_, _))
    ));
}

/// The background pass is not a stub: the thread computes sha256 and returns the report
/// through `mpsc`, which the window frame then takes.
#[test]
fn the_check_runs_in_the_background_and_returns_a_report() {
    let base = std::env::temp_dir().join(format!("photocat-integrity-bg-{}", std::process::id()));
    let a = base.join("a");
    let b = base.join("b");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(a.join("x.jpg"), b"same").unwrap();
    std::fs::write(b.join("x.jpg"), b"same").unwrap();
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
    app.integrity_a = a.to_string_lossy().to_string();
    app.integrity_b = b.to_string_lossy().to_string();
    app.integrity_start(IntegrityJob::Verify);
    let rx = app.integrity_rx.take().expect("the pass is started");
    let (job, res) = rx
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the pass returned a result");
    assert_eq!(job, IntegrityJob::Verify);
    match res.expect("no error") {
        IntegrityOutcome::Verify { report, .. } => {
            assert!(report.identical(), "the copies are identical");
            assert_eq!(report.same, 1);
        }
        _ => panic!("not the expected report kind"),
    }
}

/// The finished report is visible in words: the verdict, the counters and the copy button take
/// the text from `verify` instead of building their own.
#[test]
fn the_check_result_shows_on_the_screen() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-integrity.db"));
    app.settings.lang = i18n::Lang::Ru;
    app.view = View::Integrity;
    app.integrity_result = Some(IntegrityOutcome::Verify {
        a: std::path::PathBuf::from("/tmp/a"),
        b: std::path::PathBuf::from("/tmp/b"),
        report: photocat_engine::verify::Report {
            files_a: 2,
            files_b: 2,
            only_a: Vec::new(),
            only_b: Vec::new(),
            size_diff: Vec::new(),
            content_diff: Vec::new(),
            read_errors: Vec::new(),
            same: 2,
            hashed: 2,
            hashed_bytes: 20,
            unchecked: 0,
            scan_errors: 0,
            skipped_a: 0,
            skipped_b: 0,
            cancelled: false,
            seconds: 1.0,
            lang: i18n::Lang::Ru,
        },
    });
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(texts.iter().any(|t| t == "копии совпадают"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Скопировать отчёт"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.contains("вердикт: копии совпадают")),
        "the report prints the same wording: {texts:?}"
    );
}

/// M10: the term is over — there is a banner with words and two buttons, but the pass itself
/// is not started. "Remind me later" hides the banner until the next launch.
#[test]
fn the_banner_reminds_about_the_check_and_does_not_start_it() {
    // The name is unique rather than "over the previous DB": the tests do not delete files.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-reminder-banner-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&path).unwrap();
        let s = db::Settings {
            verify_root: "/tmp/архив".into(),
            verify_manifest: "/tmp/архив.sha256".into(),
            verify_interval_days: 30,
            verify_last_at: (chrono::Utc::now() - chrono::Duration::days(31)).to_rfc3339(),
            verify_last_ok: true,
            ..Default::default()
        };
        db::save_settings(&c, &s).unwrap();
    }
    let mut app = App::new(path);
    assert!(
        matches!(app.verify_due, db::VerifyDue::Due { days_over: 1 }),
        "must be a day overdue: {:?}",
        app.verify_due
    );
    assert!(
        !app.settings.verify_manifest.is_empty(),
        "the manifest is lost"
    );
    assert!(app.settings.verify_interval_days == 30);
    // The panel remembers its height from the previous frame: a banner added to it is visible
    // on the second frame (as the window on a 60 fps screen).
    let ctx = egui::Context::default();
    // The banner text is checked in Russian: the language is a settings field, the test sets it itself.
    app.settings.lang = i18n::Lang::Ru;
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Пора проверить архив"),
        "no banner: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Проверить"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Напомнить позже"), "{texts:?}");
    assert!(
        app.integrity_rx.is_none(),
        "the banner does not start the pass itself"
    );
    assert!(app.integrity_progress.is_none());
    // "Remind me later" is a session decision: the term stays the same, the banner is hidden.
    app.verify_banner_hidden = true;
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    assert!(
        !texts.iter().any(|t| t == "Пора проверить архив"),
        "the banner is hidden until a restart: {texts:?}"
    );
}

/// M10: a successful manifest and check write the date, the outcome and the report into the
/// settings and into `<cache>/photocat/verify-last.txt`; the reminder does not fire after that.
#[test]
fn a_successful_check_writes_the_result_and_clears_the_reminder() {
    let base = std::env::temp_dir().join(format!("photocat-reminder-ok-{}", std::process::id()));
    let dir = base.join("archive");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("x.jpg"), b"data").unwrap();
    let manifest = base.join("list.sha256");
    let db_path = base.join("photocat.db");
    {
        let c = db::open(&db_path).unwrap();
        let s = db::Settings {
            verify_root: dir.to_string_lossy().into_owned(),
            verify_manifest: manifest.to_string_lossy().into_owned(),
            verify_interval_days: 30,
            verify_last_at: (chrono::Utc::now() - chrono::Duration::days(31)).to_rfc3339(),
            // The report and its words are checked in Russian: it is the second language of the project.
            lang: i18n::Lang::Ru,
            ..Default::default()
        };
        db::save_settings(&c, &s).unwrap();
    }
    let mut app = App::new(db_path.clone());
    assert!(matches!(app.verify_due, db::VerifyDue::Due { .. }));
    app.integrity_a = dir.to_string_lossy().into_owned();
    app.integrity_manifest = manifest.to_string_lossy().into_owned();
    // A manifest is a full pass over the archive too: it sets the reference point of the term.
    app.integrity_start(IntegrityJob::Manifest);
    poll_integrity_to_end(&mut app);
    {
        let c = db::open(&db_path).unwrap();
        let s = db::load_settings(&c);
        assert!(!s.verify_last_at.is_empty(), "the pass date is written");
        assert!(s.verify_last_ok);
        assert!(
            s.verify_last_report.contains("слепок"),
            "{}",
            s.verify_last_report
        );
    }
    assert!(
        matches!(app.verify_due, db::VerifyDue::NotYet { .. }),
        "the due date has not passed after writing a manifest: {:?}",
        app.verify_due
    );
    // A check against this manifest writes its own outcome and the same report file.
    app.integrity_start(IntegrityJob::Check);
    poll_integrity_to_end(&mut app);
    let c = db::open(&db_path).unwrap();
    let s = db::load_settings(&c);
    assert!(s.verify_last_ok);
    assert!(
        s.verify_last_report.contains("каталог:"),
        "{}",
        s.verify_last_report
    );
    let file = db::cache_dir().join("verify-last.txt");
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        text, s.verify_last_report,
        "the file and the settings hold one report"
    );
    assert!(text.contains("совпал"), "{text}");
}

/// M10: a check error (a broken manifest) does not erase the previous successful report and date.
#[test]
fn a_failed_check_keeps_the_previous_report() {
    let base = std::env::temp_dir().join(format!("photocat-reminder-error-{}", std::process::id()));
    let dir = base.join("archive");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("x.jpg"), b"data").unwrap();
    let manifest = base.join("broken.sha256");
    std::fs::write(&manifest, b"not a sha256 line\n").unwrap();
    let db_path = base.join("photocat.db");
    let old_at = "2026-10-01T10:00:00+00:00";
    {
        let c = db::open(&db_path).unwrap();
        let s = db::Settings {
            verify_root: dir.to_string_lossy().into_owned(),
            verify_manifest: manifest.to_string_lossy().into_owned(),
            verify_interval_days: 30,
            verify_last_at: old_at.into(),
            verify_last_ok: true,
            verify_last_report: "старый успешный отчёт".into(),
            ..Default::default()
        };
        db::save_settings(&c, &s).unwrap();
    }
    let mut app = App::new(db_path.clone());
    app.integrity_a = dir.to_string_lossy().into_owned();
    app.integrity_manifest = manifest.to_string_lossy().into_owned();
    app.integrity_start(IntegrityJob::Check);
    let ctx = egui::Context::default();
    for _ in 0..200 {
        let _ = window_frame(&mut app, &ctx);
        if app.integrity_rx.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.integrity_rx.is_none(), "the pass has finished");
    assert!(
        !app.integrity_error.is_empty(),
        "a broken manifest is an error in the status"
    );
    let c = db::open(&db_path).unwrap();
    let s = db::load_settings(&c);
    assert_eq!(s.verify_last_report, "старый успешный отчёт");
    assert_eq!(s.verify_last_at, old_at);
    assert!(s.verify_last_ok);
}
