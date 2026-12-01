//! The tests of the blocked actions (M29.4): a pass disables four actions and only those, every
//! one of them says which pass it waits for, what is left of it and the way out, and a frame test
//! walks every screen to prove that no button a pass disables lacks that reason.

use super::*;
use std::sync::mpsc;
use std::sync::Arc;

/// The four actions a run holds back: the compaction, the two cleanings that write what a pass is
/// writing and the rebuild of the groups.
const FOUR: [&str; 4] = [
    "Compact the database…",
    "Clear the previews…",
    "Clear the face crops…",
    "Rebuild groups",
];

/// An app that offers all four actions: a face group on the People screen and a database file with
/// free pages to reclaim in "Storage".
fn busy_app(name: &str) -> App {
    let mut app = App::new(std::env::temp_dir().join(format!(
        "photocat-test-busy-{name}-{}.db",
        std::process::id()
    )));
    app.settings.lang = i18n::Lang::En;
    app.face_faces = 2;
    app.face_photos = 1;
    app.face_images = 2;
    app.face_todo = 0;
    app.face_clusters = vec![db::FaceCluster {
        id: 7,
        label: String::new(),
        faces: 2,
        photos: 1,
    }];
    app.face_views = vec![db::FaceView {
        id: 1,
        file_id: 1,
        path: "/tmp/a.jpg".into(),
        taken_at: Some("2024-05-01".into()),
        thumb: None,
        score: 0.62,
        cluster_id: Some(7),
    }];
    app.face_selected_cluster = Some(7);
    // A file with free pages: the compaction is offered on its own (M26.8).
    app.db_space = Some(db::DbSpace {
        file_bytes: 20 * 1024 * 1024,
        free_bytes: 4 * 1024 * 1024,
        page_size: db::PAGE_SIZE,
        auto_vacuum: db::AUTO_VACUUM,
    });
    app
}

/// A running pass whose sender lives in the leaked channel: the frame must see it as running for
/// the whole test, and a dropped sender would end the pass on the first `try_recv`.
fn running<T>(total: usize, done: usize) -> (Arc<db::Progress>, mpsc::Receiver<T>) {
    let progress = Arc::new(db::Progress::default());
    progress.set_total(total);
    for _ in 0..done {
        progress.tick();
    }
    let (tx, rx) = mpsc::channel::<T>();
    std::mem::forget(tx);
    (progress, rx)
}

fn start_index(app: &mut App, total: usize, done: usize) -> Arc<db::Progress> {
    let (progress, rx) = running(total, done);
    app.progress = Some(progress.clone());
    app.rx = Some(rx);
    progress
}

fn stop_index(app: &mut App) {
    app.rx = None;
    app.progress = None;
}

/// The disabled targets of every screen: the seven views and the seven sections of the dialog,
/// drawn in a tall window so that nothing of a section is scrolled away.
fn disabled_targets(app: &mut App, ctx: &egui::Context) -> BTreeSet<String> {
    let size = egui::vec2(1240.0, 1600.0);
    let mut out = BTreeSet::new();
    let views = [
        View::Grid,
        View::Albums,
        View::Dupes,
        View::Calendar,
        View::Faces,
        View::Trash,
        View::Integrity,
    ];
    app.settings_open = false;
    for view in views {
        app.view = view;
        for target in target_states_at(app, ctx, size) {
            if !target.enabled {
                out.insert(target.text);
            }
        }
    }
    app.settings_open = true;
    for tab in SettingsTab::ALL {
        app.settings_tab = tab;
        for target in target_states_at(app, ctx, size) {
            if !target.enabled {
                out.insert(target.text);
            }
        }
    }
    app.settings_open = false;
    out
}

/// Where a target of a screen landed: the whole window, or one settings section drawn on its own.
fn target_pos(
    app: &mut App,
    ctx: &egui::Context,
    view: Option<View>,
    tab: Option<SettingsTab>,
    needle: &str,
) -> egui::Pos2 {
    let targets = match (view, tab) {
        (Some(view), _) => {
            app.settings_open = false;
            app.view = view;
            target_states_at(app, ctx, egui::vec2(1240.0, 1600.0))
        }
        (_, Some(tab)) => section_targets(app, ctx, tab),
        _ => unreachable!(),
    };
    targets
        .into_iter()
        .find(|t| t.text == needle)
        .map(|t| t.rect.center())
        .unwrap_or_else(|| panic!("no target “{needle}” on the screen"))
}

/// One frame of a settings section drawn alone at 560 × 1400 with every target it recorded: the
/// whole dialog scrolls, a section on its own does not hide its buttons.
fn section_targets(app: &mut App, ctx: &egui::Context, tab: SettingsTab) -> Vec<Target> {
    // The same style the hovered frame uses: a different font moves every button.
    style(ctx);
    TARGETS.with_borrow_mut(|t| *t = Some(Vec::new()));
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(560.0, 1400.0),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |ui| app.settings_section(ui, tab));
    out.drop_without_applying_deltas();
    TARGETS.with_borrow_mut(|t| t.take().unwrap_or_default())
}

/// The words of the frame that are painted only while the pointer rests on a target: the tooltip
/// of a disabled button is the only place its reason can appear (M29.4). The tooltip delay is set
/// to zero, so no test waits for a second of hovering.
fn hovered_words(
    app: &mut App,
    ctx: &egui::Context,
    view: Option<View>,
    tab: Option<SettingsTab>,
    at: egui::Pos2,
) -> Vec<String> {
    let size = egui::vec2(1240.0, 1600.0);
    let mut words = Vec::new();
    for _ in 0..3 {
        style(ctx);
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
        let events = vec![egui::Event::PointerMoved(at)];
        if let Some(tab) = tab {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(560.0, 1400.0),
                )),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(raw, |ui| app.settings_section(ui, tab));
            words.clear();
            for c in &out.shapes {
                collect_text(&c.shape, &mut words);
            }
            out.drop_without_applying_deltas();
        } else {
            app.view = view.unwrap_or(View::Grid);
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let mut frame = eframe::Frame::_new_kittest();
            let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
            words.clear();
            for c in &out.shapes {
                collect_text(&c.shape, &mut words);
            }
            out.drop_without_applying_deltas();
        }
    }
    words
}

/// M29.4: the reason is one place — the pass, what is left of it and the way out — and the pass
/// that blocks each of the four actions is the one that writes the same data.
#[test]
fn a_blocked_action_names_the_pass_the_rest_and_the_way_out() {
    let mut app = busy_app("reason");
    for action in [
        BusyAction::Compact,
        BusyAction::ClearPreviews,
        BusyAction::ClearFaces,
        BusyAction::RebuildGroups,
    ] {
        assert!(
            app.busy_reason(action).is_none(),
            "an action waits while nothing runs: {action:?}"
        );
    }
    // The index writes the previews, wipes the faces of a changed file and holds the database for
    // the length of a batch: all four wait for it, and the reason counts what is left.
    start_index(&mut app, 10, 4);
    for action in [
        BusyAction::Compact,
        BusyAction::ClearPreviews,
        BusyAction::ClearFaces,
        BusyAction::RebuildGroups,
    ] {
        let reason = app
            .busy_reason(action)
            .unwrap_or_else(|| panic!("the index leaves {action:?} live"));
        assert!(reason.contains("Indexing"), "no pass named: {reason}");
        assert!(reason.contains("6 files to go"), "no count: {reason}");
        assert!(reason.contains("press Stop"), "no way out: {reason}");
    }
    stop_index(&mut app);

    // The People pass counts photos, and it writes the faces and the groups only: the previews
    // keep working during it.
    let (progress, rx) = running(5, 1);
    app.face_progress = Some(progress);
    app.face_rx = Some(rx);
    let reason = app
        .busy_reason(BusyAction::RebuildGroups)
        .expect("the People pass leaves the groups live");
    assert!(
        reason.contains("4 photos to go") && reason.contains("press Stop"),
        "the People reason does not count photos: {reason}"
    );
    assert!(
        app.busy_reason(BusyAction::ClearFaces).is_some(),
        "the face crops are cleared during the People pass"
    );
    assert!(
        app.busy_reason(BusyAction::ClearPreviews).is_none(),
        "the previews are blocked by a pass that does not write them"
    );
    app.face_rx = None;
    app.face_progress = None;

    // The CLIP pass writes neither the previews nor the faces: only the compaction waits.
    let (progress, rx) = running(8, 2);
    app.embed_progress = Some(progress);
    app.embed_rx = Some(rx);
    assert!(
        app.busy_reason(BusyAction::Compact)
            .is_some_and(|r| r.contains("CLIP")),
        "the compaction does not wait for CLIP"
    );
    assert!(
        app.busy_reason(BusyAction::RebuildGroups).is_none(),
        "CLIP blocks the groups"
    );
    app.embed_rx = None;
    app.embed_progress = None;

    // Before a pass counted its work there is no number to promise, and `VACUUM` can never be
    // stopped: its reason promises neither a count nor a "Stop" (M26.8).
    start_index(&mut app, 0, 0);
    let reason = app
        .busy_reason(BusyAction::Compact)
        .expect("the index holds the database");
    assert!(
        !reason.contains("to go") && reason.contains("press Stop"),
        "an uncounted pass invents a number: {reason}"
    );
    stop_index(&mut app);
    let (progress, rx) = running(0, 0);
    app.compact_progress = Some(progress);
    app.compact_rx = Some(rx);
    let reason = app
        .busy_reason(BusyAction::ClearPreviews)
        .expect("a running VACUUM blocks the cleanings");
    assert!(
        reason.contains("Compact") && reason.contains("cannot be stopped") && !reason.contains("Stop\""),
        "the compaction promises a way out it does not have: {reason}"
    );
    app.compact_rx = None;
    app.compact_progress = None;

    // The same reason in Russian: the pass name, the count and the button come from the table.
    start_index(&mut app, 10, 4);
    app.settings.lang = i18n::Lang::Ru;
    let reason = app
        .busy_reason(BusyAction::ClearPreviews)
        .expect("the index is still running");
    assert!(
        reason.contains("Индексация") && reason.contains("6 файлов") && reason.contains("«Стоп»"),
        "the Russian reason is not translated: {reason}"
    );
}

/// M29.4: the list of blocked actions is honest and short — a run takes exactly these four away,
/// on every screen of the window. The walk covers the seven views and every section of the dialog.
#[test]
fn a_run_takes_away_only_the_four_actions() {
    let mut app = busy_app("list");
    let ctx = egui::Context::default();
    let free = disabled_targets(&mut app, &ctx);
    start_index(&mut app, 10, 4);
    let busy = disabled_targets(&mut app, &ctx);
    let added: BTreeSet<String> = busy.difference(&free).cloned().collect();
    let expected: BTreeSet<String> = FOUR.iter().map(|s| s.to_string()).collect();
    assert_eq!(
        added, expected,
        "a run disables something beyond the four actions"
    );
    assert_eq!(
        free.difference(&busy).count(),
        0,
        "a run re-enabled a button that was dead without it"
    );
    for name in FOUR {
        assert!(busy.contains(name), "“{name}” stays live during a run");
    }
    // Nothing is taken away for the other pass either: it keeps the compaction and the faces to
    // itself.
    stop_index(&mut app);
    let (progress, rx) = running(5, 1);
    app.face_progress = Some(progress);
    app.face_rx = Some(rx);
    let people = disabled_targets(&mut app, &ctx);
    let added: BTreeSet<String> = people.difference(&free).cloned().collect();
    let expected: BTreeSet<String> = ["Compact the database…", "Clear the face crops…"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        added, expected,
        "the People pass disables something beyond the two actions"
    );
    // "Rebuild groups" is not disabled by its own pass: the row turns into “reclustering…” and
    // "Stop" (M26.16), so the action is not a dead button — it is replaced by the way out.
    app.view = View::Faces;
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1600.0));
    assert!(
        texts.iter().any(|t| t == "reclustering…") && !texts.iter().any(|t| t == "Rebuild groups"),
        "the People row does not offer its own way out: {texts:?}"
    );
}

/// M29.4: the guard test. Every screen is drawn with a pass running, and every button that pass
/// disabled must explain itself when the pointer rests on it — the pass, what is left and the way
/// out. A button that is dead and silent is a press that lands nowhere.
#[test]
fn no_button_a_pass_disables_lacks_a_reason() {
    let mut app = busy_app("hover");
    let ctx = egui::Context::default();
    let progress = start_index(&mut app, 10, 4);
    let reason = app
        .busy_reason(BusyAction::ClearPreviews)
        .expect("the index blocks the previews");
    for (name, view, tab) in [
        ("Compact the database…", None, Some(SettingsTab::Storage)),
        ("Clear the previews…", None, Some(SettingsTab::Storage)),
        ("Clear the face crops…", None, Some(SettingsTab::Storage)),
        ("Rebuild groups", Some(View::Faces), None),
    ] {
        let at = target_pos(&mut app, &ctx, view, tab, name);
        let words = hovered_words(&mut app, &ctx, view, tab, at);
        assert!(
            words.iter().any(|w| w == &reason),
            "the disabled “{name}” says nothing about the run that blocks it: {words:?}"
        );
        assert!(
            progress.done() < progress.total(),
            "the test lost its running pass"
        );
    }
}


/// M29.4: the guard costs no frame. The number that matters is the frame of the window while a
/// pass runs — the reason is built per blocked button (at most four a frame) and drawn as a
/// tooltip only while the pointer rests on it.
/// `PHOTOCAT_BENCH_DB=<copy of the corpus DB> cargo test --release -- --ignored the_busy_guard --nocapture`
#[test]
#[ignore]
fn the_busy_guard_keeps_the_frame() {
    use std::time::Instant;
    let mut app = match std::env::var("PHOTOCAT_BENCH_DB") {
        Ok(path) => {
            let app = App::new(std::path::PathBuf::from(path));
            assert!(
                app.items.len() > 100,
                "{} files — that is not the corpus",
                app.items.len()
            );
            app
        }
        Err(_) => {
            let mut app = busy_app("measure");
            app.items = (0..240)
                .map(|i| file_row(i, if i % 5 == 0 { "video" } else { "image" }, &format!("f{i}.jpg")))
                .collect();
            app
        }
    };
    app.face_selected_cluster = app.face_clusters.first().map(|c| c.id);
    let ctx = egui::Context::default();
    let files = app.items.len();
    for lang in [i18n::Lang::En, i18n::Lang::Ru] {
        app.settings.lang = lang;
        for size in [egui::vec2(1240.0, 840.0), egui::vec2(700.0, 600.0)] {
            let mut worst = 0.0f64;
            for view in [View::Grid, View::Faces, View::Integrity] {
                app.view = view;
                app.settings_open = view == View::Integrity;
                for _ in 0..3 {
                    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
                }
                start_index(&mut app, files, files / 2);
                for _ in 0..5 {
                    let t = Instant::now();
                    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
                    worst = worst.max(t.elapsed().as_secs_f64() * 1000.0);
                }
                stop_index(&mut app);
            }
            app.settings_open = false;
            eprintln!(
                "{files} files, {:?}, {}×{}: the worst frame with a pass running {worst:.2} ms",
                lang, size.x, size.y
            );
            assert!(worst < 16.0, "a frame took {worst:.2} ms");
        }
    }
    // The reason itself: four of them per frame, each a format and a count.
    app.settings.lang = i18n::Lang::En;
    start_index(&mut app, files, files / 3);
    let t = Instant::now();
    for action in [
        BusyAction::Compact,
        BusyAction::ClearPreviews,
        BusyAction::ClearFaces,
        BusyAction::RebuildGroups,
    ] {
        let _ = app.busy_reason(action);
    }
    let us = t.elapsed().as_secs_f64() * 1_000_000.0;
    eprintln!("four reasons: {us:.1} µs");
    assert!(us < 1000.0, "four reasons cost {us:.1} µs");
}

/// M29.4: the confirmation of a cleaning that was opened before a pass started does not write
/// underneath it — the press is refused with the same reason, and the message stays in danger.
#[test]
fn a_confirmation_cannot_write_under_a_pass() {
    let mut app = busy_app("modal");
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let progress = start_index(&mut app, 10, 4);
    app.storage_confirm = Some(StorageAction::Thumbs);
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(text, _)| text == "Clear the previews of 320-q75")
        .map(|(_, rect)| rect.center())
        .expect("the confirmation lost its button");
    assert!(
        progress.done() < progress.total(),
        "the test lost its running pass"
    );
    click_at(&mut app, &ctx, at);
    assert!(
        app.storage_confirm.is_none(),
        "the confirmation stayed open after the press"
    );
    assert!(app.status_failed(), "the refusal is not a failure");
    assert!(
        app.status.contains("Indexing") && app.status.contains("press Stop"),
        "the refusal does not say why: {:?}",
        app.status
    );
}
