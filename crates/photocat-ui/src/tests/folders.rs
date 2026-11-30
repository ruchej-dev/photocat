//! The tests of the folder list and the built-in folder picker (M27.6).

use super::*;

/// M21.5: the archive folders and the built-in folder picker are translated together:
/// opening a folder without translating the parent dialog is a half translation.
#[test]
fn english_translates_the_folders_and_the_folder_picker() {
    let mut app = App::new(std::path::PathBuf::from(
        "/tmp/photocat-test-picker-i18n.db",
    ));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    app.roots_open = true;
    let roots = modal_frame(&mut app, &ctx, App::roots_modal);
    for want in [
        "Archive folders",
        "No folders yet — add one with the button below.",
        "Add a folder…",
        "Index all",
        "Close",
    ] {
        assert!(
            roots.iter().any(|t| t == want),
            "missing “{want}” in the folder list: {roots:?}"
        );
    }
    for ru in [
        "Каталоги архива",
        "Добавить каталог",
        "Индексировать все",
        "Закрыть",
    ] {
        assert!(
            !roots.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left in the folders: {roots:?}"
        );
    }
    // An empty folder: a hint is visible instead of the list of subfolders.
    let empty = std::env::temp_dir().join("photocat-test-picker-empty");
    std::fs::create_dir_all(&empty).expect("a temporary folder");
    app.roots_open = false;
    app.picker_open = true;
    app.picker_current = empty;
    app.refresh_picker();
    let picker = modal_frame(&mut app, &ctx, App::picker_modal);
    for want in [
        "Add a folder",
        "Up",
        "Add and index",
        "Add without indexing",
        "Cancel",
        "No subfolders.",
    ] {
        assert!(
            picker.iter().any(|t| t == want),
            "missing “{want}” in the folder picker: {picker:?}"
        );
    }
    for ru in ["Добавить каталог", "Вверх", "Отмена", "Подкаталогов нет."]
    {
        assert!(
            !picker.iter().any(|t| t == ru),
            "the Russian label “{ru}” is left in the folder picker: {picker:?}"
        );
    }
    app.picker_open = false;
}

/// M26.1: a folder is switched off, not deleted. Its files leave every view (the grid, the
/// counters, the trash, the tags), while the rows, the previews and the files on disk stay;
/// switching it back on restores everything without reading a single file.
#[test]
fn a_switched_off_folder_hides_its_files_and_keeps_its_rows() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let db_path = std::env::temp_dir().join(format!(
        "photocat-roots-off-{}-{stamp}.db",
        std::process::id()
    ));
    let root_a = format!("/tmp/photocat-roots-off-a-{stamp}");
    let root_b = format!("/tmp/photocat-roots-off-b-{stamp}");
    let (id_a, id_trashed) = {
        let conn = db::open(&db_path).expect("a temporary DB");
        let mut a = file_row(0, "image", "a.jpg");
        a.path = format!("{root_a}/a.jpg");
        a.thumb = Some("aa/aaaaaaaaaaaaaaaaaaaaaaaa.jpg".into());
        let mut b1 = file_row(0, "image", "b1.jpg");
        b1.path = format!("{root_b}/b1.jpg");
        let mut b2 = file_row(0, "image", "b2.jpg");
        b2.path = format!("{root_b}/b2.jpg");
        let mut gone = file_row(0, "image", "gone.jpg");
        gone.path = format!("{root_a}/gone.jpg");
        for row in [&a, &b1, &b2, &gone] {
            db::insert(&conn, row).expect("a file row");
        }
        let id_of = |p: &str| -> i64 {
            conn.query_row("SELECT id FROM files WHERE path=?1", [p], |r| r.get(0))
                .expect("a file id")
        };
        let id_a = id_of(&a.path);
        let id_trashed = id_of(&gone.path);
        conn.execute(
            "UPDATE files SET trashed_at=1700000000 WHERE id=?1",
            [id_trashed],
        )
        .expect("the trash mark");
        let mut settings = db::load_settings(&conn);
        settings.roots = vec![root_a.clone(), root_b.clone()];
        db::save_settings(&conn, &settings).expect("the settings");
        (id_a, id_trashed)
    };
    db::add_user_tag(&db_path, id_a, "summer").expect("an own tag");

    let mut app = App::new(db_path.clone());
    app.settings.lang = i18n::Lang::En;
    app.refresh_root_counts();
    assert_eq!(app.items.len(), 3, "two photos and one outside the trash");
    assert_eq!(app.trash_items.len(), 1);
    assert_eq!(
        app.root_counts.get(&root_a),
        Some(&1),
        "the trashed file is not counted"
    );
    assert_eq!(app.root_counts.get(&root_b), Some(&2));

    // Switch the first folder off: exactly its files leave every view.
    app.settings.set_root_off(&root_a, true);
    app.save_settings();
    app.reload();
    assert_eq!(
        app.items.len(),
        2,
        "only the files of the shown folder are left"
    );
    assert!(
        app.items.iter().all(|r| r.path.starts_with(&root_b)),
        "a file of the switched-off folder is still in the grid: {:?}",
        app.items.iter().map(|r| r.path.clone()).collect::<Vec<_>>()
    );
    assert!(
        app.trash_items.is_empty(),
        "the trash of a hidden folder stays hidden"
    );
    assert!(
        !app.user_tags.contains_key(&id_a),
        "the tags of hidden files leave the filters"
    );
    assert_eq!(
        app.root_counts.get(&root_a),
        Some(&1),
        "the folder list still counts the rows of a switched-off folder"
    );
    assert!(
        app.status.contains("1 file in switched-off folders"),
        "the status line does not name the hidden files: {}",
        app.status
    );

    // Nothing is deleted: the rows, the preview and the tags are in the DB.
    {
        let conn = db::open(&db_path).expect("the DB is still there");
        let files: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
            .expect("a count");
        assert_eq!(files, 4, "a switched-off folder lost its rows");
        let thumb: Option<String> = conn
            .query_row("SELECT thumb FROM files WHERE id=?1", [id_a], |r| r.get(0))
            .expect("the preview path");
        assert_eq!(
            thumb.as_deref(),
            Some("aa/aaaaaaaaaaaaaaaaaaaaaaaa.jpg"),
            "the preview of a hidden file was dropped"
        );
        let tags: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM user_tags WHERE file_id=?1",
                [id_a],
                |r| r.get(0),
            )
            .expect("a count");
        assert_eq!(tags, 1, "the own tags of a hidden file were deleted");
        let rooted = db::load_settings(&conn);
        assert!(rooted.root_off(&root_a), "the switch is not saved");
        assert!(
            rooted.path_hidden(&format!("{root_a}/a.jpg")),
            "the saved switch does not hide the file"
        );
        assert!(!rooted.path_hidden(&format!("{root_a}2/a.jpg")));
    }

    // Back on: the rows return and no file is read from disk.
    app.settings.set_root_off(&root_a, false);
    app.save_settings();
    app.reload();
    assert_eq!(app.items.len(), 3);
    assert_eq!(app.trash_items.len(), 1);
    assert!(
        app.user_tags.contains_key(&id_a),
        "the tags of the folder did not come back"
    );
    assert!(
        !app.status.contains("switched-off folders"),
        "the status line still counts hidden files: {}",
        app.status
    );

    // The dialog shows the switch and the word "off" for a switched-off folder.
    app.settings.set_root_off(&root_a, true);
    app.settings.lang = i18n::Lang::En;
    app.roots_open = true;
    let ctx = egui::Context::default();
    let texts = modal_frame(&mut app, &ctx, App::roots_modal);
    assert!(
        texts.iter().any(|t| t == "off"),
        "the folder list does not say that a folder is off: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("switches a folder off")),
        "the folder list does not explain the switch: {texts:?}"
    );
    app.roots_open = false;
    let _ = id_trashed;
}

/// M26.9: the folder list gives every catalog its three passes; the choice is saved, and
/// forgetting the analysis is a second press, never an automatic deletion.
#[test]
fn the_folder_list_switches_the_passes_of_each_catalog() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-root-passes-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&path).unwrap();
        db::insert(&c, &file_row(0, "image", "a.jpg")).unwrap();
        let mut s = db::load_settings(&c);
        s.roots = vec!["/archive/a".into(), "/archive/b".into()];
        db::save_settings(&c, &s).unwrap();
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.roots_open = true;
    let ctx = egui::Context::default();
    let texts = modal_frame(&mut app, &ctx, App::roots_modal);
    for want in [
        "Faces",
        "Tags",
        "Text on photos",
        "Forget…",
        "The three boxes switch the expensive analysis for a catalog: faces, CLIP tags and text. Indexing, previews, duplicates and the calendar are not part of the switch. Off is not a deletion — what was computed before stays, and the pass comes back with the box.",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the folder list: {texts:?}"
        );
    }

    // The switch is one catalog's business and survives a restart of the window.
    app.settings
        .set_root_pass("/archive/b", db::Pass::Tags, false);
    app.save_settings();
    let conn = db::open(&app.db_path).unwrap();
    let back = db::load_settings(&conn);
    assert!(!back.pass_allows("/archive/b/x.jpg", db::Pass::Tags));
    assert!(back.pass_allows("/archive/a/x.jpg", db::Pass::Tags));
    assert!(back.pass_allows("/archive/b/x.jpg", db::Pass::Faces));

    // "Forget" asks once: the row shows the question and the red action.
    app.forget_root = Some("/archive/b".into());
    let texts = modal_frame(&mut app, &ctx, App::roots_modal);
    for want in [
        "Forget the faces, tags and text of this catalog?",
        "Forget the faces, tags and text",
        "Cancel",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "missing “{want}” in the forget confirmation: {texts:?}"
        );
    }
}

/// M24.3: the folder list's own indexing path works on a clean install with no model at all —
/// `App::index_roots` (the "Reindex" action of the catalog menu) walks the folder, writes the
/// row and the window reloads it. A broken JPEG gives a row without a preview, so the test
/// writes nothing into the owner's previews folder.
#[test]
fn the_folder_list_indexes_the_first_catalog_with_no_model() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "photocat-first-catalog-{}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("broken.jpg"), b"not a jpeg").unwrap();
    let db_path = std::env::temp_dir().join(format!(
        "photocat-first-catalog-{}-{stamp}.db",
        std::process::id()
    ));
    {
        let c = db::open(&db_path).unwrap();
        let mut s = db::load_settings(&c);
        s.roots = vec![dir.to_string_lossy().to_string()];
        s.models_dir = std::env::temp_dir().join("photocat-test-models-never-downloaded");
        db::save_settings(&c, &s).unwrap();
    }
    let mut app = App::new(db_path.clone());
    app.settings.lang = i18n::Lang::En;
    assert!(
        !photocat_ml::embed::model_present(&app.settings),
        "a clean install has no CLIP model"
    );
    app.index_roots(app.settings.roots.clone());
    let ctx = egui::Context::default();
    let start = std::time::Instant::now();
    while app.rx.is_some() && start.elapsed().as_secs() < 30 {
        window_frame_at(&mut app, &ctx, Vec::new(), egui::vec2(1240.0, 840.0));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        app.rx.is_none(),
        "the index started by the folder list must finish"
    );
    let conn = db::open(&db_path).unwrap();
    let rows: i64 = conn
        .query_row("select count(*) from files", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1, "the row is in the index with no model at all");
    assert_eq!(app.items.len(), 1, "the window shows what it indexed");
    assert!(
        app.items[0].thumb.is_none(),
        "the broken JPEG stays without a preview"
    );
    assert!(
        app.status.contains("1 file"),
        "the window reloaded and names what it has: {}",
        app.status
    );
}

/// M24.4: the folder picker lists the folders of the current directory, not the files, shows the
/// path in an editable field and walks into a folder on a click. The Windows drive row is built
/// from `GetLogicalDrives`, so on this system it is empty.
#[test]
fn the_folder_picker_lists_folders_and_navigates() {
    let temp = std::env::temp_dir().join("photocat-picker-test");
    std::fs::create_dir_all(temp.join("alpha")).expect("the test folder");
    std::fs::create_dir_all(temp.join("beta")).expect("the test folder");
    std::fs::write(temp.join("x.txt"), b"x").expect("the test file");
    let mut app = App::new(std::env::temp_dir().join("photocat-picker-test.db"));
    app.settings.lang = i18n::Lang::En;
    app.picker_current = temp.clone();
    app.picker_open = true;
    app.refresh_picker();
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 900.0);
    let _ = window_frame_at(&mut app, &ctx, Vec::new(), size);
    let texts = window_frame_at(&mut app, &ctx, Vec::new(), size);
    for folder in ["alpha/", "beta/"] {
        assert!(
            texts.iter().any(|t| t == folder),
            "no folder “{folder}”: {texts:?}"
        );
    }
    assert!(
        !texts.iter().any(|t| t == "x.txt"),
        "the picker lists a file as a folder: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| *t == temp.display().to_string()),
        "the path field does not show the current folder: {texts:?}"
    );
    let rects = window_word_rects_at(&mut app, &ctx, size);
    let row = rects
        .iter()
        .find(|(text, _)| text == "alpha/")
        .expect("the folder row is drawn")
        .1;
    click_at(&mut app, &ctx, row.center());
    assert_eq!(
        app.picker_current,
        temp.join("alpha"),
        "a click does not open the folder"
    );
}

/// The same rule as a source guard: the picker must not ask for the available width at all —
/// a content-sized dialog that does grows by its own padding on every frame, and the mouse's
/// movement turns that into an endless widening (seen on Windows).
#[test]
fn the_folder_picker_never_uses_the_available_width() {
    // The picker lives with the folder list since M27.6, step 6c.
    let src = include_str!("../screens/folders.rs");
    let start = src.find("fn picker_modal").expect("the picker exists");
    // The end of the method: the next line that closes an item of the `impl` block.
    let end = src[start..]
        .find("\n    }\n")
        .map(|e| start + e)
        .unwrap_or(src.len());
    let body = &src[start..end];
    assert!(
        !body.contains("available_width"),
        "the folder picker sizes itself to the available width, and the dialog will grow on              every frame"
    );
}

/// The picker's width is fixed: a dialog that sizes itself to "available − N" grows by its own
/// padding on every frame, and the mouse's movement makes that an endless widening.
#[test]
fn the_folder_picker_keeps_its_width_while_the_mouse_moves() {
    let temp = std::env::temp_dir().join("photocat-picker-width");
    for i in 0..30 {
        let name = format!("folder-{i:02}");
        std::fs::create_dir_all(temp.join(name)).expect("the test folder");
    }
    for name in ["alpha", "beta", "gamma", "delta"] {
        std::fs::create_dir_all(temp.join(name)).expect("the test folder");
    }
    let mut app = App::new(std::env::temp_dir().join("photocat-picker-width.db"));
    app.settings.lang = i18n::Lang::En;
    app.picker_current = temp;
    app.picker_open = true;
    app.refresh_picker();
    let ctx = egui::Context::default();
    // A modal knows its size only after a few frames; the measurement starts once it is drawn.
    for i in 0..8 {
        let at = egui::pos2(120.0 + i as f32 * 90.0, 200.0 + i as f32 * 40.0);
        let _ = window_frame_with(&mut app, &ctx, vec![egui::Event::PointerMoved(at)]);
    }
    let mut widths: Vec<f32> = Vec::new();
    for i in 0..8 {
        // In and out of the dialog and its folder list: the scrollbar shows and hides while
        // the pointer moves, and the dialog must not ratchet wider on every hover.
        let at = if i % 2 == 0 {
            egui::pos2(620.0, 600.0)
        } else {
            egui::pos2(60.0, 60.0)
        };
        let _ = window_frame_with(&mut app, &ctx, vec![egui::Event::PointerMoved(at)]);
        let fills = window_fills(&mut app, &ctx);
        let width = fills
            .iter()
            .filter(|(r, c)| *c == super::DARK.card && r.width() > 300.0 && r.height() > 150.0)
            .map(|(r, _)| r.width())
            .fold(0.0_f32, f32::max);
        widths.push(width);
    }
    // The first `window_fills` frame after a modal opens still shows the backdrop only.
    let first = widths[1];
    assert!(first > 0.0, "the dialog was not found: {widths:?}");
    for (i, w) in widths.iter().enumerate().skip(1) {
        assert!(
            (w - first).abs() < 0.5,
            "the dialog width changed on frame {i}: {widths:?}"
        );
    }
}
