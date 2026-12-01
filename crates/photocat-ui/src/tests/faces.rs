//! The tests of the "People" and "Faces" screens (M27.6).

use super::*;

/// M21.4c: the "Faces" screen is translated completely — the threshold panel, the group list,
/// the face tiles and the name fields. The names of people and the thresholds are data and are not translated.
#[test]
fn english_translates_the_faces_screen() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-faces-i18n.db"));
    app.face_faces = 2;
    app.face_photos = 1;
    app.face_images = 3;
    app.face_todo = 2;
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
        taken_at: None,
        thumb: None,
        score: 0.62,
        cluster_id: Some(7),
    }];
    app.face_selected_cluster = Some(7);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
    // A tall window: the group list in the right panel must not be cut off.
    let texts = window_frame_at(
        &mut app,
        &egui::Context::default(),
        Vec::new(),
        egui::vec2(1240.0, 1400.0),
    );
    for needle in [
        "People",
        "Resume (2)",
        "Rebuild groups",
        "Groups",
        "All people · 2",
        "no name · 1 photo",
        "Person's name:",
        "Save the name",
        "Name the picked people",
        "Unpick",
        "no frame",
        "no date",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}”: {texts:?}"
        );
    }
    for ru in [
        "Лица",
        "Найти лица (2)",
        "Продолжить (2)",
        "Пересобрать группы",
        "Группы",
        "без имени",
        "не он",
        "выбрать",
        "нет кадра",
    ] {
        assert!(
            !texts.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left: {texts:?}"
        );
    }
}

/// M26.16: the People page starts with the model, one line of counters and one row of actions;
/// the three thresholds live behind the "Tuning" switch, and the switch carries their values.
/// The group on screen begins at 223 px instead of the row that stood under a stack of
/// sliders, which took the whole first screen of a laptop window.
#[test]
fn the_people_page_keeps_its_thresholds_behind_one_switch() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-people-compact.db",
    ));
    app.face_faces = 2;
    app.face_photos = 1;
    app.face_images = 2;
    app.face_todo = 0;
    app.face_clusters = vec![db::FaceCluster {
        id: 7,
        label: "Lisa".into(),
        faces: 1,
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
    app.settings.lang = i18n::Lang::En;
    // The page above the group depends on whether the face model is on disk; the numbers below
    // were measured with it present, so the test brings its own (empty) model files instead of
    // reading the machine's `~/.cache`.
    app.settings.models_dir = model_dir_with_files();
    app.view = View::Faces;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let pos = |layout: &[(String, egui::Pos2)], needle: &str| {
        layout
            .iter()
            .find(|(t, _)| t == needle)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| panic!("no “{needle}”: {layout:?}"))
    };
    let layout = window_layout(&mut app, &ctx, size);
    pos(&layout, "Tuning · 0.45 / 0.50 / 0.03");
    assert!(
        !layout.iter().any(|(t, _)| t == "Merge threshold"),
        "the thresholds are open without a press: {layout:?}"
    );
    // The group on screen begins at 223 px; the old stack of three slider labels pushed it
    // past the first screen of a laptop window.
    assert!(
        pos(&layout, "Person's name:").y <= 260.0,
        "the settings still take the top of the page: {:?}",
        pos(&layout, "Person's name:")
    );
    // The switch opens the three rows under the actions row, and the values stay on the switch.
    app.face_tuning_open = true;
    let layout = window_layout(&mut app, &ctx, size);
    let open = pos(&layout, "Merge threshold");
    assert!(
        open.y >= 200.0 && open.y <= 240.0,
        "the thresholds do not open under the actions row: {open:?}"
    );
    assert!(
        pos(&layout, "Closeness to a named person").y > open.y,
        "the matching sliders do not follow the merge threshold: {layout:?}"
    );
    pos(&layout, "Lead over the next person");
    assert!(
        pos(&layout, "Person's name:").y > 340.0,
        "the page did not spend the room on the open thresholds: {:?}",
        pos(&layout, "Person's name:")
    );
    // A 700 px window leaves ~400 px for the block: the open rows fold instead of painting
    // past the window edge (M26.6's rule).
    let narrow = egui::vec2(700.0, 600.0);
    let win = egui::Rect::from_min_size(egui::Pos2::ZERO, narrow);
    for (text, rect) in clipped_words_at(&mut app, &ctx, narrow) {
        assert!(
            win.contains_rect(rect),
            "the open thresholds paint “{text}” outside a 700×600 window: {rect:?}"
        );
    }
}

/// M35.1: no button on the People page runs the sha256 of the weights in the frame — every face
/// pass verifies them anyway — and the model line says where the check happens.
#[test]
fn the_people_page_presses_nothing_to_check_the_model() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-people-model-check.db",
    ));
    app.settings.models_dir = model_dir_with_files();
    app.settings.lang = i18n::Lang::En;
    app.face_faces = 2;
    app.face_photos = 1;
    app.face_images = 2;
    app.face_todo = 0;
    app.view = View::Faces;
    let ctx = egui::Context::default();
    for lang in i18n::Lang::ALL {
        app.settings.lang = lang;
        let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 840.0));
        let check_word = t(lang, "checked at the start of every pass");
        assert!(
            texts.iter().any(|line| line.contains(check_word)),
            "the model line does not name the automatic check ({lang:?}): {texts:?}"
        );
        for dead in ["Check the face model", "Проверить модель лиц"] {
            assert!(
                !texts.iter().any(|t| t == dead),
                "the page still offers “{dead}”: {texts:?}"
            );
        }
    }
}

/// M26.5/M26.14: the "People" pane of the settings dialog lives on the People screen — the model
/// with its licence, the consent and "Download the face model" with its progress and "Stop",
/// the merge threshold and "Rebuild groups" — the screen owns its settings on its page, not in
/// the left panel, and the dialog keeps no section for it.
#[test]
fn the_people_screen_owns_its_face_model_settings() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-people-settings.db",
    ));
    app.settings.models_dir = std::env::temp_dir().join("photocat-test-faces-never-downloaded");
    app.settings.face_threshold = 0.45;
    app.settings.lang = i18n::Lang::En;
    app.face_faces = 2;
    app.face_photos = 1;
    app.face_images = 3;
    app.face_todo = 2;
    app.face_clusters = vec![db::FaceCluster {
        id: 7,
        label: "Lisa".into(),
        faces: 2,
        photos: 1,
    }];
    app.view = View::Faces;
    // The thresholds live behind the "Tuning" switch since M26.16; the test opens it.
    app.face_tuning_open = true;
    let ctx = egui::Context::default();
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1400.0));
    for needle in [
        "Download the face model",
        "the button is disabled: network consent is required",
        "Merge threshold",
        "Rebuild groups",
        "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use",
    ] {
        assert!(
            texts.iter().any(|t| t == needle),
            "missing “{needle}” on the People screen: {texts:?}"
        );
    }
    assert!(
        texts
            .iter()
            .any(|t| t.contains(super::face_pass::MODEL_ID) && t.contains("not downloaded")),
        "the model state is not on the screen: {texts:?}"
    );
    // M26.14: the settings stand on the page of the screen, right of the 260 px left panel that
    // is the map of the application — they left the panel for the page that owns the faces.
    let layout = window_layout(&mut app, &ctx, egui::vec2(1240.0, 1400.0));
    for needle in [
        "Merge threshold",
        "Download the face model",
        "Rebuild groups",
        "SCRFD and ArcFace (InsightFace buffalo_l): non-commercial research use",
    ] {
        let pos = layout
            .iter()
            .find(|(text, _)| text == needle)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| panic!("no “{needle}” in the frame: {layout:?}"));
        assert!(
            pos.x >= super::LEFT_W,
            "“{needle}” still stands in the left panel: {pos:?}"
        );
    }
    let model_pos = layout
        .iter()
        .find(|(text, _)| text.contains(super::face_pass::MODEL_ID))
        .map(|(_, p)| *p)
        .expect("the model state line is missing");
    assert!(
        model_pos.x >= super::LEFT_W,
        "the model state line still stands in the left panel: {model_pos:?}"
    );
    // A running download shows its progress and one "Stop": the transfer can be interrupted.
    let p = std::sync::Arc::new(db::Progress::default());
    p.set_total(2);
    app.face_download_progress = Some(p);
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 1400.0));
    assert!(
        texts.iter().any(|t| t == "face files: 0/2"),
        "the progress of the download is not on the screen: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "Stop"),
        "the download cannot be stopped: {texts:?}"
    );
    app.face_download_progress = None;
    // The dialog keeps no section for a screen that holds its own settings.
    assert!(
        !SettingsTab::ALL
            .iter()
            .any(|s| s.label(i18n::Lang::En) == "People"),
        "the settings dialog still has a People section"
    );
    app.settings_open = true;
    // The rows of the section list stand in the left column of the dialog, under its heading;
    // the words of the screen behind the modal (the view title, the navigation) do not count.
    // A modal knows its size on the second frame, so every language is drawn twice.
    for lang in i18n::Lang::ALL {
        app.settings.lang = lang;
        let _ = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let drawn = window_layout(&mut app, &ctx, egui::vec2(1240.0, 840.0));
        let word = t(lang, "People");
        assert!(
            !drawn.iter().any(|(text, pos)| text == word
                && pos.x > 270.0
                && pos.x < 440.0
                && pos.y > 150.0
                && pos.y < 500.0),
            "the section list still holds “{word}” under {lang:?}: {drawn:?}"
        );
    }
}

/// M22.26: the group list is the right panel of the "People" screen, and the ribbon carries
/// no dead cell-view switch there: the face tiles have one look of their own.
#[test]
fn the_faces_screen_keeps_its_list_in_the_right_panel() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-faces-panel.db",
    ));
    app.face_faces = 2;
    app.face_photos = 1;
    app.face_clusters = vec![db::FaceCluster {
        id: 7,
        label: "Lisa".into(),
        faces: 2,
        photos: 1,
    }];
    app.face_views = vec![db::FaceView {
        id: 1,
        file_id: 1,
        path: "/tmp/a.jpg".into(),
        taken_at: None,
        thumb: None,
        score: 0.62,
        cluster_id: Some(7),
    }];
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
    app.face_tuning_open = true;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 1400.0);
    let layout = window_layout(&mut app, &ctx, size);
    let pos = |needle: &str| {
        layout
            .iter()
            .find(|(t, _)| t == needle)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| panic!("no “{needle}”: {layout:?}"))
    };
    // The list lives on the right, after the 280 px panel edge, not in the left panel.
    assert!(
        pos("Groups").x >= size.x - super::RIGHT_W - 1.0,
        "the group heading is not in the right panel: {:?}",
        pos("Groups")
    );
    assert!(
        pos("All people · 2").x >= size.x - super::RIGHT_W,
        "the group rows are not in the right panel: {:?}",
        pos("All people · 2")
    );
    // The dead look switch and the card's own toggle are gone from this screen.
    for word in ["Tile", "Rows", "List", "Details"] {
        assert!(
            !layout.iter().any(|(t, _)| t == word),
            "the dead control “{word}” is drawn on the People screen: {layout:?}"
        );
    }
    // A narrow window has no room for a 280 px list beside the tiles: the list goes back into
    // the left panel, while the settings stay on the page (M26.14).
    // A tall window: at 700 px the left panel scrolls, and a word below the fold is not drawn.
    let small = egui::vec2(900.0, 1400.0);
    let layout = window_layout(&mut app, &ctx, small);
    let pos = |needle: &str| {
        layout
            .iter()
            .find(|(t, _)| t == needle)
            .map(|(_, p)| *p)
            .unwrap_or_else(|| panic!("no “{needle}” at 900×1400: {layout:?}"))
    };
    assert!(
        pos("Groups").x < super::LEFT_W,
        "the group list left the left panel of a narrow window: {:?}",
        pos("Groups")
    );
    assert!(
        pos("All people · 2").x < super::LEFT_W,
        "the group rows left the left panel of a narrow window: {:?}",
        pos("All people · 2")
    );
    assert!(
        pos("Merge threshold").x >= super::LEFT_W,
        "the settings of the screen are in the left panel of a narrow window: {:?}",
        pos("Merge threshold")
    );
}

/// M22.9: the faces screen keeps the metrics of a face tile (150×150 + 26) and takes the look
/// from the palette: the date and the score in mono 10, a picked face in the accent.
#[test]
fn the_faces_screen_takes_its_caption_from_the_palette() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-faces-card.db"));
    app.face_faces = 1;
    app.face_photos = 1;
    app.face_images = 1;
    app.face_todo = 0;
    app.face_clusters = vec![db::FaceCluster {
        id: 7,
        label: "Lisa".into(),
        faces: 1,
        photos: 1,
    }];
    app.face_views = vec![db::FaceView {
        id: 1,
        file_id: 1,
        path: "/tmp/a.jpg".into(),
        taken_at: Some("2024-05-01 10:00".into()),
        thumb: None,
        score: 0.62,
        cluster_id: Some(7),
    }];
    app.face_selected_cluster = Some(7);
    app.face_picked.insert(1);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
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
    // The tile buttons are icons now: no word "not him", no word "pick" (M22.26).
    assert!(
        !formats
            .iter()
            .any(|(t, _, _)| t == "not him" || t == "pick" || t == "picked"),
        "a face tile still carries a worded button: {formats:?}"
    );
    find("Save the name");
    let (_, title_font, _) = find("Lisa");
    assert_eq!(
        title_font.size, 14.0,
        "the group's name is a 14 px subheading"
    );
    let (_, facts_font, _) = find("1 person · 1 photo");
    assert_eq!(
        facts_font,
        egui::FontId::monospace(11.0),
        "the facts are mono"
    );
    let (_, date_font, date_color) = find("2024-05-01");
    assert_eq!(
        date_font,
        egui::FontId::monospace(10.0),
        "the date is mono 10"
    );
    assert_eq!(date_color, super::DARK.text_med);
    let (_, score_font, score_color) = find("0.62");
    assert_eq!(
        score_font,
        egui::FontId::monospace(10.0),
        "the score is mono 10"
    );
    assert_eq!(score_color, super::DARK.text_dim);
    // A picked face carries a 2 px accent frame — the same mark as a picked tile.
    let strokes = window_strokes(&mut app, &ctx, size);
    assert!(
        strokes
            .iter()
            .any(|(_, s)| s.width == 2.0 && s.color == super::DARK.accent),
        "the picked face is not marked in the accent: {strokes:?}"
    );
    assert_palette(&mut app, &ctx, "faces", super::DARK);
    assert_palette(&mut app, &ctx, "faces", super::LIGHT);
}

/// M26.10: a wrong merge is undone without leaving the group. The ticked strangers leave in
/// one press, the ticks clear, the open group stays selected, and a single split moves the
/// face out while the screen stays where it was.
#[test]
fn splitting_faces_keeps_the_people_screen_where_it_was() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-split-view-{}-{stamp}.db",
        std::process::id()
    ));
    let (named, ids) = {
        let c = db::open(&path).unwrap();
        db::insert(&c, &file_row(0, "image", "people.jpg")).unwrap();
        let file_id: i64 = c
            .query_row(
                "SELECT id FROM files WHERE path=?1",
                ["/tmp/people.jpg"],
                |r| r.get(0),
            )
            .unwrap();
        let faces: Vec<db::FaceRow> = (0..4u8)
            .map(|i| db::FaceRow {
                id: 0,
                x: i as i32,
                y: 0,
                w: 10,
                h: 10,
                score: 0.9,
                quality: 0.8,
                thumb: None,
                embedding: vec![1.0, i as f32],
                cluster_id: None,
                manual: false,
            })
            .collect();
        db::save_faces_for_file(&c, file_id, "aa", &faces).unwrap();
        let ids: Vec<i64> = db::load_faces(&c).unwrap().iter().map(|f| f.id).collect();
        let named = db::create_face_cluster(&c).unwrap();
        db::label_face_cluster(&c, named, "Lisa").unwrap();
        db::save_face_assignments(
            &mut db::open(&path).unwrap(),
            &ids.iter().map(|&id| (id, Some(named))).collect::<Vec<_>>(),
            false,
        )
        .unwrap();
        (named, ids)
    };
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
    app.face_selected_cluster = Some(named);
    app.face_picked = ids[0..2].iter().copied().collect();
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == "Split the picked (2)")
        .map(|(_, r)| r.center())
        .expect("the ticked strangers have no split action");
    click_at(&mut app, &ctx, at);
    assert_eq!(
        app.face_selected_cluster,
        Some(named),
        "the open group was left"
    );
    assert!(app.face_picked.is_empty(), "the ticks did not clear");
    let group = app
        .face_clusters
        .iter()
        .find(|c| c.id == named)
        .expect("the named group disappeared");
    assert_eq!(
        group.faces, 2,
        "the group did not lose exactly the picked faces"
    );
    assert!(
        app.status.contains("left the group"),
        "the status does not say what happened: {:?}",
        app.status
    );

    // One more face leaves by the single split: the view still stays, the group keeps one.
    app.split_face_keeping_view(ids[2], Some(named));
    assert_eq!(app.face_selected_cluster, Some(named));
    let group = app
        .face_clusters
        .iter()
        .find(|c| c.id == named)
        .expect("the named group disappeared");
    assert_eq!(group.faces, 1);
    let moved = app.face_views.iter().find(|v| v.id == ids[2]).unwrap();
    assert_ne!(
        moved.cluster_id,
        Some(named),
        "the split face is still in the group"
    );
}

/// M26.17: naming a person proposes the free faces instead of adding them. The quarantine
/// lists the proposals with the person and the closeness, "Confirm all" moves them into the
/// group and pins them, and the screen says what happened.
#[test]
fn the_quarantine_confirms_a_proposal_and_moves_the_face_only_then() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-quarantine-{}-{stamp}.db",
        std::process::id()
    ));
    let (named, free) = {
        let c = db::open(&path).unwrap();
        db::insert(&c, &file_row(0, "image", "own.jpg")).unwrap();
        db::insert(&c, &file_row(0, "image", "other.jpg")).unwrap();
        let id_of = |name: &str| -> i64 {
            c.query_row(
                "SELECT id FROM files WHERE path=?1",
                [format!("/tmp/{name}")],
                |r| r.get(0),
            )
            .unwrap()
        };
        let add = |name: &str, v: Vec<f32>| -> i64 {
            db::save_faces_for_file(
                &c,
                id_of(name),
                "sha",
                &[db::FaceRow {
                    id: 0,
                    x: 0,
                    y: 0,
                    w: 40,
                    h: 40,
                    score: 0.9,
                    quality: 30.0,
                    thumb: None,
                    embedding: v,
                    cluster_id: None,
                    manual: false,
                }],
            )
            .unwrap();
            c.query_row("SELECT MAX(id) FROM faces", [], |r| r.get(0))
                .unwrap()
        };
        let unit = |deg: f32| -> Vec<f32> {
            let a: f32 = deg.to_radians();
            vec![a.cos(), a.sin(), 0.0, 0.0]
        };
        let own = add("own.jpg", unit(2.0));
        let free = add("other.jpg", unit(20.0));
        let named = db::create_face_cluster(&c).unwrap();
        db::label_face_cluster(&c, named, "Lisa").unwrap();
        db::save_face_assignments(&mut db::open(&path).unwrap(), &[(own, Some(named))], true)
            .unwrap();
        (named, free)
    };
    // The name is the last decision: the matching step runs with it and writes a proposal.
    let report = photocat_ml::faces::label(&path, named, "Lisa").unwrap();
    assert_eq!((report.matched, report.people), (1, 1), "{report}");
    let moved = db::load_faces(&db::open(&path).unwrap()).unwrap();
    let proposed = moved.iter().find(|f| f.id == free).unwrap();
    assert_eq!(
        proposed.cluster_id, None,
        "a proposal moved the face into the group before the owner answered"
    );

    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
    app.face_selected_cluster = Some(named);
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
        texts
            .iter()
            .any(|t| t == "in quarantine: 1 proposal — open the group list to confirm them"),
        "the counters do not name the quarantine: {texts:?}"
    );
    // The row is a selectable label of the group list, so its place comes from the frame.
    let row = window_layout(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == "Quarantine · 1")
        .map(|(_, p)| p)
        .expect("the group list has no quarantine row");
    click_at(&mut app, &ctx, row + egui::vec2(6.0, 4.0));
    assert!(app.face_quarantine, "the quarantine did not open");
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
        texts.iter().any(|t| t.starts_with("Lisa 0.")),
        "the proposal does not name the person and the closeness: {texts:?}"
    );
    assert!(
            texts.iter().any(|t| t == "Each face resembles a person you named. Nothing has joined a group: the tick confirms it, the crossed head turns it down and the face stays where it is."),
            "the quarantine does not explain itself: {texts:?}"
        );
    // A wrong merge is undone on a tile, and nothing joins the group by itself.
    let at = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == "Confirm all (1)")
        .map(|(_, r)| r.center())
        .expect("the quarantine has no bulk confirmation");
    click_at(&mut app, &ctx, at);
    assert!(
        app.status.contains("joined the person it resembles"),
        "the status does not say what happened: {:?}",
        app.status
    );
    let faces = db::load_faces(&db::open(&path).unwrap()).unwrap();
    let joined = faces.iter().find(|f| f.id == free).unwrap();
    assert_eq!(
        joined.cluster_id,
        Some(named),
        "the confirmed face did not join"
    );
    assert!(joined.manual, "the confirmed face is not pinned");
    assert!(
        app.face_proposals.is_empty(),
        "the answered proposal is still there"
    );
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
            texts.iter().any(|t| t == "Nothing waits for confirmation. Name a group, then open “Tuning” and press “Look for the named people”: the close faces will be offered here."),
            "the empty quarantine does not explain how proposals appear: {texts:?}"
        );
}

/// M22.28: a click on a face opens the right panel with every photo of that face, oldest
/// first; an ungrouped face lists only the frame on screen.
#[test]
fn a_picked_face_lists_its_photos_in_the_right_panel() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-face-panel.db"));
    app.items = vec![file_row(1, "image", "a.jpg"), file_row(2, "image", "b.jpg")];
    app.items[1].taken_at = Some("2024-04-01T10:00".into());
    app.face_views = vec![
        db::FaceView {
            id: 10,
            file_id: 1,
            path: "/tmp/a.jpg".into(),
            taken_at: Some("2024-05-01T10:00".into()),
            thumb: None,
            score: 0.9,
            cluster_id: Some(7),
        },
        db::FaceView {
            id: 11,
            file_id: 2,
            path: "/tmp/b.jpg".into(),
            taken_at: Some("2024-04-01T10:00".into()),
            thumb: None,
            score: 0.8,
            cluster_id: Some(7),
        },
    ];
    app.settings.lang = i18n::Lang::En;
    let face = db::FaceBox {
        id: 10,
        x: 10,
        y: 20,
        w: 30,
        h: 40,
        score: 0.92,
        cluster_id: Some(7),
        label: "Lisa".into(),
    };
    let focus = app.face_focus_for(&face, 1);
    assert_eq!(
        focus.file_ids,
        vec![2, 1],
        "every photo of the group, oldest first"
    );
    app.open_viewer(1);
    let viewer = app.viewer.as_mut().expect("the viewer is open");
    viewer.show_faces = true;
    viewer.face_focus = Some(focus);
    let ctx = egui::Context::default();
    let texts = viewer_frame(&mut app, &ctx, None);
    for needle in ["Lisa", "2 photos", "a.jpg", "b.jpg"] {
        assert!(
            texts.iter().any(|t| t == needle),
            "the panel lists “{needle}”: {texts:?}"
        );
    }
    // A face that is not grouped yet: the panel says so and lists only this frame.
    let lone = db::FaceBox {
        id: 12,
        x: 10,
        y: 20,
        w: 30,
        h: 40,
        score: 0.7,
        cluster_id: None,
        label: String::new(),
    };
    let focus = app.face_focus_for(&lone, 1);
    assert_eq!(focus.file_ids, vec![1]);
    app.viewer.as_mut().expect("the viewer is open").face_focus = Some(focus);
    let texts = viewer_frame(&mut app, &ctx, None);
    assert!(
        texts
            .iter()
            .any(|t| t == "This face is not in a group yet."),
        "an ungrouped face is explained: {texts:?}"
    );
}

/// M29.3: the name of a group is saved off the frame. The button spins while the thread works —
/// a 2 px arc of the accent, the word in the dim tone, no second press — and the bar names both
/// ends: "saving the name “…”" and then "the group is named: “…”".
#[test]
fn the_group_name_is_saved_in_the_background_with_a_spinner() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-name-save-{}-{stamp}.db",
        std::process::id()
    ));
    let named = {
        let c = db::open(&path).unwrap();
        db::insert(&c, &file_row(0, "image", "named.jpg")).unwrap();
        let file_id: i64 = c
            .query_row(
                "SELECT id FROM files WHERE path=?1",
                ["/tmp/named.jpg"],
                |r| r.get(0),
            )
            .unwrap();
        let faces: Vec<db::FaceRow> = (0..3u8)
            .map(|i| db::FaceRow {
                id: 0,
                x: i as i32,
                y: 0,
                w: 10,
                h: 10,
                score: 0.9,
                quality: 0.8,
                thumb: None,
                embedding: vec![1.0, i as f32],
                cluster_id: None,
                manual: false,
            })
            .collect();
        db::save_faces_for_file(&c, file_id, "cc", &faces).unwrap();
        let ids: Vec<i64> = db::load_faces(&c).unwrap().iter().map(|f| f.id).collect();
        let named = db::create_face_cluster(&c).unwrap();
        db::save_face_assignments(
            &mut db::open(&path).unwrap(),
            &ids.iter().map(|&id| (id, Some(named))).collect::<Vec<_>>(),
            false,
        )
        .unwrap();
        named
    };
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
    app.face_selected_cluster = Some(named);
    app.face_label_input = "Ann".into();
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let word_color = |app: &mut App| {
        window_text_formats(app, &ctx, size)
            .into_iter()
            .find(|(t, _, _)| t == "Save the name")
            .map(|(_, _, c)| c)
            .expect("the save button is not on the screen")
    };
    let button = |app: &mut App| {
        targets_at(app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t == "Save the name")
            .map(|(_, r)| r)
            .expect("the save button is not a target")
    };
    assert_ne!(
        word_color(&mut app),
        super::DARK.text_dim,
        "the save button starts dim"
    );
    // In flight, with nothing answered yet: the word dims, the glyph is an arc in the accent, and
    // a press does nothing.
    let (_tx, rx) = std::sync::mpsc::channel::<crate::model::FaceNameReply>();
    app.face_name_rx = Some(rx);
    assert_eq!(
        word_color(&mut app),
        super::DARK.text_dim,
        "a pending button is not dim"
    );
    let rect = button(&mut app);
    let spinner = window_paths(&mut app, &ctx, size).into_iter().any(|(r, s)| {
        (s.width - 2.0).abs() < 0.01 && s.color == super::DARK.accent && rect.contains_rect(r)
    });
    assert!(spinner, "no spinning arc on the pending button");
    let at = rect.center();
    click_at(&mut app, &ctx, at);
    assert!(
        app.face_name_rx.is_some(),
        "a pending button started a second save"
    );
    app.face_name_rx = None;
    // One press: the write leaves the frame, and the bar names the start at once. The target is
    // read again — the pending button was not a click target, so its own frame moved the row.
    let at = button(&mut app).center();
    click_at(&mut app, &ctx, at);
    assert!(
        app.face_name_rx.is_some(),
        "the name was saved on the frame thread"
    );
    assert!(
        app.status.contains("saving the name"),
        "the bar does not name the start: {:?}",
        app.status
    );
    assert!(!app.status_failed(), "the start is painted as a failure");
    // The answer: the bar names the saved group, the group carries it, the button is live again.
    let started = std::time::Instant::now();
    while app.face_name_rx.is_some() && started.elapsed().as_secs() < 30 {
        let _ = window_frame(&mut app, &ctx);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.face_name_rx.is_none(), "the save never answered");
    assert!(
        app.status.contains("the group is named: “Ann”"),
        "the bar does not name the answer: {:?}",
        app.status
    );
    let group = app
        .face_clusters
        .iter()
        .find(|c| c.id == named)
        .expect("the group disappeared");
    assert_eq!(group.label, "Ann");
    assert_ne!(
        word_color(&mut app),
        super::DARK.text_dim,
        "the button stayed pending after the answer"
    );
}

/// M29.3: a press that writes costs no frame. Measured on a copy of the corpus DB:
/// `PHOTOCAT_BENCH_DB=<copy> cargo test --release -- --ignored a_write_from_the_window --nocapture`.
/// The name of a group reads every face in the matching step, so it runs on a thread; the tag save
/// and the decision on a duplicate are one row each and stay on the frame.
#[test]
#[ignore]
fn a_write_from_the_window_keeps_every_frame_under_16_ms() {
    use std::time::{Duration, Instant};
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(&path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    app.settings.lang = i18n::Lang::En;
    app.view = View::Faces;
    let Some(cluster) = app
        .face_clusters
        .iter()
        .find(|c| !c.label.trim().is_empty())
        .or_else(|| app.face_clusters.first())
        .map(|c| c.id)
    else {
        eprintln!("no face group in {path} — the measurement is skipped");
        return;
    };
    app.face_selected_cluster = Some(cluster);
    let ctx = egui::Context::default();
    // The textures of the tiles load on the first frames: the measurement counts the pass, not
    // the cache.
    for _ in 0..3 {
        let _ = window_frame(&mut app, &ctx);
    }
    // 1. The name of a group: the press spawns a thread, and the frames run while it reads.
    let t = Instant::now();
    app.save_face_name(cluster, "Bench");
    let press_ms = t.elapsed().as_secs_f64() * 1000.0;
    let (mut frames, mut worst) = (0usize, 0.0f64);
    let started = Instant::now();
    while app.face_name_rx.is_some() && started.elapsed() < Duration::from_secs(120) {
        let f = Instant::now();
        let _ = window_frame(&mut app, &ctx);
        let ms = f.elapsed().as_secs_f64() * 1000.0;
        worst = worst.max(ms);
        frames += 1;
    }
    let save_s = started.elapsed().as_secs_f64();
    eprintln!(
        "name save: the press {press_ms:.2} ms, {frames} frames in {save_s:.2} s, the worst frame {worst:.2} ms"
    );
    assert!(worst < 16.0, "a frame took {worst:.2} ms while the name was saved");
    // 2. An own tag: one row on the frame thread.
    let id = app.items[0].id;
    let t = Instant::now();
    app.add_own_tag(id, "bench-tag");
    let tag_ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("tag save: {tag_ms:.2} ms");
    assert!(tag_ms < 16.0, "the tag save blocked the frame for {tag_ms:.2} ms");
    // 3. The decision on a duplicate: two rows of one group, keep and spare.
    app.groups = vec![photocat_engine::dupes::Group {
        members: vec![0, 1],
        waste: 1024,
        reason: photocat_engine::dupes::Reason::Exact,
        suggested: 0,
        advice: photocat_engine::dupes::Advice::default(),
    }];
    let keep_id = app.items[0].id;
    let t = Instant::now();
    app.keep_duplicate(keep_id);
    let keep_ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("duplicate decision: {keep_ms:.2} ms");
    assert!(
        keep_ms < 16.0,
        "the decision blocked the frame for {keep_ms:.2} ms"
    );
}
