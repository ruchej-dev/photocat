//! The tests of the “Pass reports” window (M31.2): the table of the last runs, the opened line
//! with its phases, the two copies, and the promise that it fits every window size in both
//! languages — with no rows, with fifty and with a 200-character folder in the opened line.

use super::*;

/// A finished run and a killed one, written straight into the app's catalogue: the window reads
/// them the same way it reads a real pass. The killed one is `interrupted` because its guard never
/// finished — exactly what a process that dies leaves behind (M31.1).
fn seed_runs(path: &std::path::Path) {
    let start = |kind: &'static str, root: &'static str| db::runs::Start {
        kind,
        root: Some(root),
        media: Some("photo+video"),
        threads: 12,
        lang: i18n::Lang::En,
    };
    let index = db::runs::Run::start(path, start("index", "/archive/photos")).expect("a row");
    let mut end = db::runs::End::done("indexed 2230 files in 1:03, 3 errors".into(), 63.0);
    end.total = 2230;
    end.done = 2230;
    end.errors = 3;
    end.bytes = 22_809_843_057;
    end.phases = vec![("walk", 0.002), ("process", 62.99), ("write", 0.0)];
    index.finish(end).expect("the row is finished");

    let killed = db::runs::Run::start(path, start("index", "/archive/videos")).expect("a row");
    killed
        .progress_in(&db::open(path).expect("the catalogue"), 3421, 45_941, 4 << 30, 754.5)
        .expect("the progress of the run");
    // No `finish` and no `Drop`: the row stays as the pass left it when the process was killed.
    std::mem::forget(killed);
}

/// One row of a hand-built table: the copy is checked without a database.
fn run_row(id: i64, outcome: db::runs::Outcome, done: i64, total: i64, detail: &str) -> db::runs::RunRow {
    db::runs::RunRow {
        id,
        kind: "index".into(),
        root: Some("/archive/photos".into()),
        media: Some("photo+video".into()),
        threads: 12,
        total,
        done,
        skipped: 0,
        errors: if outcome == db::runs::Outcome::Done { 3 } else { 0 },
        bytes: 22_809_843_057,
        seconds: 63.0,
        phases: "{\"walk\":0.002,\"process\":62.99}".into(),
        outcome,
        started_at: "2026-11-30T14:03:12+00:00".into(),
        finished_at: (outcome == db::runs::Outcome::Done)
            .then(|| "2026-11-30T14:04:15+00:00".into()),
        detail: detail.into(),
        lang: i18n::Lang::En,
    }
}

/// The output commands of one frame: what a copy button put on the clipboard.
fn frame_commands(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    size: egui::Vec2,
) -> Vec<egui::OutputCommand> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let commands = out.platform_output.commands.clone();
    out.drop_without_applying_deltas();
    commands
}

/// A press and its release, with the commands of both frames: a copy lives in the frame that
/// answers the release.
fn click_collecting(
    app: &mut App,
    ctx: &egui::Context,
    at: egui::Pos2,
    size: egui::Vec2,
) -> Vec<egui::OutputCommand> {
    let mut commands = Vec::new();
    for pressed in [true, false] {
        commands.extend(frame_commands(
            app,
            ctx,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            size,
        ));
    }
    commands
}

/// The fields of one CSV line, honouring the quoted fields: a report line with a comma in it is
/// one field, not two.
fn csv_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut field)),
            other => field.push(other),
        }
    }
    out.push(field);
    out
}

fn copied(commands: &[egui::OutputCommand]) -> Option<String> {
    commands.iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    })
}

/// M31.2: the window lists the last runs as a table — the date, the pass, the files, the size, the
/// time and the result — and an interrupted run says how many files it left, in the accent, which
/// is the row the owner has to look at. A click opens the whole line and its phases.
#[test]
fn the_reports_window_lists_the_runs_and_opens_one() {
    let mut app = dialog_app("reports-list");
    seed_runs(&app.db_path.clone());
    app.open_reports();
    assert!(app.reports_open, "the window did not open");
    assert_eq!(app.reports_runs.len(), 2, "the window read the runs");
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    // A modal measures itself on its first frame and fades in over a fifth of a second: the
    // words are there from the second frame on (the same warm-up `dialog_parts` needs).
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    for want in [
        "Pass reports",
        "Copy as text",
        "Copy as CSV",
        "Close",
        "2230/2230",
        "3421/45941",
        "1:03",
        "21.2 GiB",
        "4.0 GiB",
        "done",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the reports window: {texts:?}"
        );
    }
    // The interrupted row carries the number it left, in the accent; the finished one is quiet.
    let formats = window_text_formats(&mut app, &ctx, size);
    let (_, _, left_color) = formats
        .iter()
        .find(|(text, _, _)| text == "interrupted · 42520 left")
        .cloned()
        .unwrap_or_else(|| panic!("no interrupted row: {formats:?}"));
    assert_eq!(left_color, super::DARK.accent, "the interrupted row is not marked");
    let (_, _, done_color) = formats
        .iter()
        .find(|(text, _, _)| text == "done")
        .cloned()
        .expect("the finished row is missing");
    assert_eq!(done_color, super::DARK.text_dim, "a finished run shouts");

    // A click opens the whole line of a run. The row of the window notes itself as “run <id>”, so
    // the target is found without guessing pixels. The newest row first: the killed run was
    // written after the finished one.
    let row_at = |app: &mut App, id: i64| {
        targets_at(app, &ctx, size)
            .into_iter()
            .find(|(text, _)| text == &format!("run {id}"))
            .map(|(_, rect)| rect.center())
            .expect("no row target in the table")
    };
    let killed = app.reports_runs[0].id;
    let at = row_at(&mut app, killed);
    click_at(&mut app, &ctx, at);
    assert_eq!(app.reports_selected, Some(killed), "the row did not open");
    let texts = window_frame(&mut app, &ctx);
    for want in [
        "/archive/videos",
        "Folder",
        "Started",
        "Media",
        "photo+video · 12 threads",
        "3421 of 45941",
        "42520 left",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "the opened row hides “{want}”: {texts:?}"
        );
    }
    // A killed run reported a total, so the window does not claim it knew nothing.
    assert!(
        !texts.iter().any(|t| t == "the pass reported no count"),
        "the window denies a count it has: {texts:?}"
    );
    // The same press closes it: a row is a switch, not a state that has to be undone elsewhere.
    click_at(&mut app, &ctx, at);
    assert_eq!(app.reports_selected, None, "the second press did not close the row");

    // A finished run carries the line the CLI printed and where its time went.
    let finished = app.reports_runs[1].id;
    let at = row_at(&mut app, finished);
    click_at(&mut app, &ctx, at);
    assert_eq!(app.reports_selected, Some(finished), "the other row did not open");
    let texts = window_frame(&mut app, &ctx);
    for want in [
        "/archive/photos",
        "REPORT",
        "indexed 2230 files in 1:03, 3 errors",
        "PHASES",
        "process 1:03 · walk 0.0 s · write 0.0 s",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "the opened row hides “{want}”: {texts:?}"
        );
    }
}

/// M31.2: the two buttons put the table on the clipboard — the text in the interface language and
/// a CSV with English field names, both with the report line of the run. Nothing is written to a
/// file, so the only place the data can land is the clipboard.
#[test]
fn the_two_buttons_copy_the_table() {
    let mut app = dialog_app("reports-copy");
    seed_runs(&app.db_path.clone());
    app.open_reports();
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let at = |app: &mut App, word: &str| {
        targets_at(app, &ctx, size)
            .into_iter()
            .find(|(text, _)| text == word)
            .map(|(_, rect)| rect.center())
            .unwrap_or_else(|| panic!("no “{word}” in the window"))
    };
    let text_at = at(&mut app, "Copy as text");
    let text = copied(&click_collecting(&mut app, &ctx, text_at, size))
        .expect("“Copy as text” put nothing on the clipboard");
    assert!(text.starts_with("Date"), "no header line: {text}");
    assert_eq!(text.lines().count(), 3, "one line per run plus the header: {text}");
    assert!(
        text.contains("interrupted · 42520 left"),
        "the copied line lost the interrupted count: {text}"
    );
    assert!(
        text.contains("indexed 2230 files in 1:03, 3 errors"),
        "the copied line lost the report of the pass: {text}"
    );
    assert_eq!(
        app.status,
        "the pass reports are copied to the clipboard",
        "the copy was not announced"
    );

    let csv_at = at(&mut app, "Copy as CSV");
    let csv = copied(&click_collecting(&mut app, &ctx, csv_at, size))
        .expect("“Copy as CSV” put nothing on the clipboard");
    assert!(
        csv.starts_with("id,started_at,finished_at,kind,root,media,threads,total,done,skipped,left,bytes,seconds,errors,outcome,detail"),
        "the CSV header changed: {csv}"
    );
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3, "one line per run plus the header: {csv}");
    for line in &lines[1..] {
        assert_eq!(csv_fields(line).len(), 16, "a row lost a field: {line}");
    }
    assert!(csv.contains(",42520,"), "the CSV lost the files left: {csv}");
}

/// The table without a database: a comma and a quote in the report line do not break the CSV, and
/// the text keeps the numbers of a stopped pass with the files it left.
#[test]
fn a_comma_and_a_quote_survive_the_csv() {
    let rows = vec![
        run_row(1, db::runs::Outcome::Done, 10, 10, "indexed 10 files, 0 errors"),
        run_row(2, db::runs::Outcome::Stopped, 4, 10, "a \"quoted\" report, stopped"),
    ];
    let csv = crate::screens::reports::as_csv(&rows);
    assert!(
        csv.contains("\"indexed 10 files, 0 errors\""),
        "a field with a comma is not quoted: {csv}"
    );
    assert!(
        csv.contains("\"a \"\"quoted\"\" report, stopped\""),
        "a quote is not doubled: {csv}"
    );
    let text = crate::screens::reports::as_text(&rows, i18n::Lang::En);
    assert!(text.contains("stopped · 6 left"), "a stopped run hides what it left: {text}");
    assert!(text.contains("10/10"), "the table lost the files of a run: {text}");
}

/// M31.2: the window is a card of the window's own size at 1240×840, 900×700 and 700×600, in both
/// languages, with no rows, with fifty rows and with a 200-character folder in the opened line.
#[test]
fn the_reports_window_fits_every_size_and_every_language() {
    let sizes = [
        egui::vec2(1240.0, 840.0),
        egui::vec2(900.0, 700.0),
        egui::vec2(700.0, 600.0),
    ];
    for lang in i18n::Lang::ALL {
        // The empty window: it says what to do instead of showing an empty frame.
        let mut app = dialog_app("reports-empty");
        app.settings.lang = lang;
        app.open_reports();
        for size in sizes {
            assert_dialog_fits(&mut app, size, "reports", App::reports_modal);
        }
        assert!(app.reports_runs.is_empty(), "the empty catalogue has rows");
        // An empty table says how a row appears instead of showing an empty frame.
        let ctx = egui::Context::default();
        let _ = window_frame_at(&mut app, &ctx, Vec::new(), sizes[0]);
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), sizes[0]);
        let empty = i18n::t(
            lang,
            "Nothing has run yet: a pass writes its row when it starts — index a folder or run any pass, and it is here.",
        );
        assert!(
            texts.iter().any(|t| t == empty),
            "the empty table explains nothing: {texts:?}"
        );

        // Fifty runs and a 200-character folder, with the longest row opened.
        let mut app = dialog_app("reports-full");
        app.settings.lang = lang;
        {
            let conn = db::open(&app.db_path).expect("the catalogue");
            let root = format!("/archive/{}", "a-rather-long-folder-name/".repeat(8));
            for i in 0..50 {
                let outcome = if i % 3 == 0 { "interrupted" } else { "done" };
                conn.execute(
                    "INSERT INTO runs(kind, root, media, threads, total, done, skipped, errors,
                                      bytes, seconds, phases, outcome, started_at, finished_at,
                                      detail, lang)
                     VALUES(?1, ?2, 'photo+video', 12, 45941, ?3, 120, 7, 22809843057, 1452.5,
                            '{\"walk\":0.002,\"process\":1449.5,\"write\":3.0}', ?4,
                            '2026-11-30T14:03:12+00:00', '2026-11-30T14:27:25+00:00', ?5, 'en')",
                    rusqlite::params![
                        if i % 2 == 0 { "index" } else { "recluster" },
                        root,
                        45_941 - i,
                        outcome,
                        format!("indexed {} files in 24:12, 7 errors", 45_941 - i),
                    ],
                )
                .expect("a run row");
            }
            let _ = conn;
        }
        app.open_reports();
        assert_eq!(app.reports_runs.len(), 50, "the window did not read fifty rows");
        // The first row of the table, opened: its line carries the long folder.
        app.reports_selected = app.reports_runs.first().map(|r| r.id);
        for size in sizes {
            assert_dialog_fits(&mut app, size, "reports", App::reports_modal);
        }
    }
}

/// M31.2: the pass word in the status bar is the way in — “how long did the indexing take?” is the
/// same question whether a pass runs or the last one ended. The tab of the window shows the word
/// “Ready” when nothing runs, and that is a target too.
#[test]
fn the_status_bar_opens_the_reports() {
    let mut app = dialog_app("reports-from-status");
    seed_runs(&app.db_path.clone());
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let targets = targets_at(&mut app, &ctx, size);
    let at = targets
        .into_iter()
        .find(|(text, _)| text.contains("A click opens the reports of the last runs"))
        .map(|(_, rect)| rect.center())
        .expect("the status word is not a target");
    click_at(&mut app, &ctx, at);
    assert!(app.reports_open, "the status word does not open the reports");
    assert_eq!(app.reports_runs.len(), 2, "the window read no runs");
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Pass reports"),
        "the window is not on screen: {texts:?}"
    );
    // The message of the last pass does not push the word out of the bar: the moment the report is
    // wanted is the moment the bar carries that message.
    app.reports_open = false;
    app.status = "3 files in the index, 3 B".into();
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
        texts.iter().any(|t| t == "Ready") && texts.iter().any(|t| t.contains("in the index")),
        "the word left the bar when a message came: {texts:?}"
    );
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(text, _)| text.contains("A click opens the reports of the last runs"))
        .map(|(_, rect)| rect.center())
        .expect("the word is not a target next to a message");
    click_at(&mut app, &ctx, at);
    assert!(app.reports_open, "the word next to a message opens nothing");
}


/// What the window costs a frame with the table full: fifty runs and the longest one opened, at
/// the three window sizes. Sixteen frames after four warm-up frames, the modal has to find its
/// size and finish fading first. `cargo test --release -- --ignored reports_measurement
/// --nocapture`; the number goes to `docs/ARCHITECTURE.md` § Measurements (M31.2).
#[test]
#[ignore]
fn reports_measurement() {
    use std::time::Instant;
    let mut app = dialog_app("reports-measure");
    app.settings.lang = i18n::Lang::En;
    {
        let conn = db::open(&app.db_path).expect("the catalogue");
        let root = format!("/archive/{}", "a-rather-long-folder-name/".repeat(8));
        for i in 0..50 {
            conn.execute(
                "INSERT INTO runs(kind, root, media, threads, total, done, skipped, errors, bytes,
                                  seconds, phases, outcome, started_at, finished_at, detail, lang)
                 VALUES(?1, ?2, 'photo+video', 12, 45941, ?3, 120, 7, 22809843057, 1452.5,
                        '{\"walk\":0.002,\"process\":1449.5,\"write\":3.0}', ?4,
                        '2026-11-30T14:03:12+00:00', '2026-11-30T14:27:25+00:00', ?5, 'en')",
                rusqlite::params![
                    if i % 2 == 0 { "index" } else { "recluster" },
                    root,
                    45_941 - i,
                    if i % 3 == 0 { "interrupted" } else { "done" },
                    format!("indexed {} files in 24:12, 7 errors", 45_941 - i),
                ],
            )
            .expect("a run row");
        }
    }
    app.open_reports();
    app.reports_selected = app.reports_runs.first().map(|r| r.id);
    for size in [
        egui::vec2(1240.0, 840.0),
        egui::vec2(900.0, 700.0),
        egui::vec2(700.0, 600.0),
    ] {
        let ctx = egui::Context::default();
        let drive = |app: &mut App, t: f64| -> f32 {
            let raw = egui::RawInput {
                time: Some(t),
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(raw, |ui| {
                let ctx = ui.ctx().clone();
                App::reports_modal(app, &ctx);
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
            "reports, 50 runs: {}×{} p50 {:.2} ms ({:.0} fps), p95 {:.2} ms",
            size.x,
            size.y,
            p(0.50),
            1000.0 / p(0.50),
            p(0.95)
        );
    }
}

/// M31.2: the second way in is “Settings → Storage” — the pane that owns the file's size also owns
/// the reports of the passes that wrote it. One dialog at a time: the settings close and the report
/// opens over the grid.
#[test]
fn the_storage_pane_opens_the_reports() {
    let mut app = dialog_app("reports-from-storage");
    seed_runs(&app.db_path.clone());
    app.settings.lang = i18n::Lang::En;
    app.settings_open = true;
    app.settings_tab = SettingsTab::Storage;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(text, _)| text == "Open the pass reports")
        .map(|(_, rect)| rect.center())
        .expect("the storage pane has no way to the reports");
    click_at(&mut app, &ctx, at);
    assert!(!app.settings_open, "the settings stay over the report");
    assert!(app.reports_open, "the button opened nothing");
    assert_eq!(app.reports_runs.len(), 2, "the window read no runs");
}
