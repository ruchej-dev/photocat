//! The tests of the rows, the filters, the tags and the language of the window (M27.6).

use super::*;

/// M26.7: the catalog block is one pill and its menu. A row of the menu is a scope, not a text
/// filter: the grid, the trash and every counter see only that root, the chips row names it,
/// and the DB is untouched. The menu lists every root with its count, keeps a switched-off
/// catalog with the word "off" and a way back on, and its gear opens the folder list on that
/// root. The old path field and the "Index"/"Refresh" buttons left the panel for good.
#[test]
fn a_catalog_scopes_every_view_and_the_menu_lists_the_roots() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let db_path = std::env::temp_dir().join(format!(
        "photocat-catalog-scope-{}-{stamp}.db",
        std::process::id()
    ));
    let root_a = format!("/tmp/photocat-catalog-a-{stamp}");
    let root_b = format!("/tmp/photocat-catalog-b-{stamp}");
    {
        let conn = db::open(&db_path).expect("a temporary DB");
        for (path, trashed) in [
            (format!("{root_a}/a.jpg"), false),
            (format!("{root_b}/b1.jpg"), false),
            (format!("{root_b}/b2.jpg"), false),
            (format!("{root_b}/gone.jpg"), true),
        ] {
            let mut row = file_row(0, "image", "photo.jpg");
            row.path = path.clone();
            db::insert(&conn, &row).expect("a file row");
            if trashed {
                conn.execute(
                    "UPDATE files SET trashed_at=1700000000 WHERE path=?1",
                    [&path],
                )
                .expect("the trash mark");
            }
        }
        let mut settings = db::load_settings(&conn);
        settings.roots = vec![root_a.clone(), root_b.clone()];
        db::save_settings(&conn, &settings).expect("the settings");
    }

    let mut app = App::new(db_path.clone());
    app.settings.lang = i18n::Lang::En;
    app.reload();
    assert_eq!(app.items.len(), 3, "three photos are in the visible index");
    assert_eq!(app.trash_items.len(), 1);
    assert_eq!(app.catalog_visible.0, 3);
    assert_eq!(app.catalog_facts.len(), 2, "every catalog has a fact");
    let name_a = super::catalog_name(&root_a);
    let name_b = super::catalog_name(&root_b);

    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    // The pill names the whole visible index; the old field and its two buttons are gone.
    let words = clipped_words_at(&mut app, &ctx, size);
    assert!(
        words.iter().any(|(t, _)| t == "WORKING CATALOG"),
        "the block has no heading: {words:?}"
    );
    assert!(
        words.iter().any(|(t, _)| t == "All catalogs"),
        "the pill does not name the whole index: {words:?}"
    );
    assert!(
        words.iter().any(|(t, _)| t.contains("3 files")),
        "the pill does not count the files: {words:?}"
    );
    for gone in ["Start indexing", "Refresh", "path to a folder"] {
        assert!(
            !words.iter().any(|(t, _)| t == gone),
            "the panel still draws “{gone}”: {words:?}"
        );
    }

    // A click on the pill opens the menu: every catalog by its last segment, the actions below.
    let pill = |app: &mut App| {
        targets_at(app, &ctx, size)
            .into_iter()
            .find(|(t, _)| t.starts_with("catalog: "))
            .map(|(_, r)| r.center())
            .expect("the catalog pill is a target")
    };
    let at = pill(&mut app);
    click_at(&mut app, &ctx, at);
    let menu = window_frame_at(&mut app, &ctx, Vec::new(), size);
    for want in [
        "STORAGE CATALOGS",
        "All catalogs",
        "Connect a catalog…",
        "Re-index",
    ] {
        assert!(
            menu.iter().any(|t| t == want),
            "missing “{want}” in the catalog menu: {menu:?}"
        );
    }
    for name in [&name_a, &name_b] {
        let cut = super::shorten(name, 18);
        assert!(
            menu.iter().any(|t| t == &cut),
            "the catalog “{cut}” has no row: {menu:?}"
        );
    }
    // Nothing of the menu leaves the window.
    let win = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    for (text, r) in clipped_words_at(&mut app, &ctx, size) {
        assert!(
            win.contains_rect(r),
            "the menu paints “{text}” outside the window: {r:?}"
        );
    }

    // A click on a row is a scope: only that root stays, the trash follows it, nothing is lost.
    let row = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == &format!("catalog row: {name_a}"))
        .map(|(_, r)| r.center())
        .expect("the catalog row is a target");
    click_at(&mut app, &ctx, row);
    assert_eq!(
        app.catalog_scope.as_deref(),
        Some(root_a.as_str()),
        "the row did not set the scope"
    );
    assert_eq!(
        app.items.len(),
        1,
        "only the files of the scope are in the grid"
    );
    assert!(app.items.iter().all(|r| r.path.starts_with(&root_a)));
    assert!(
        app.trash_items.is_empty(),
        "the trash of another catalog stays hidden"
    );
    assert_eq!(
        app.chips_snapshot().catalog.as_deref(),
        Some(name_a.as_str()),
        "the chips row does not name the catalog"
    );
    assert!(
        app.status.contains(&name_a),
        "the status does not name the catalog: {}",
        app.status
    );
    {
        let conn = db::open(&db_path).expect("the DB is still there");
        let files: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
            .expect("a count");
        assert_eq!(files, 4, "a scope deleted rows");
    }

    // "All catalogs" brings every root back.
    let at = pill(&mut app);
    click_at(&mut app, &ctx, at);
    let all = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t == "catalog row: All catalogs")
        .map(|(_, r)| r.center())
        .expect("the “All catalogs” row is a target");
    click_at(&mut app, &ctx, all);
    assert!(
        app.catalog_scope.is_none(),
        "“All catalogs” did not drop the scope"
    );
    assert_eq!(app.items.len(), 3);
    assert_eq!(app.trash_items.len(), 1);

    // A switched-off catalog keeps its row, says "off" and is switched on right in the menu.
    app.settings.set_root_off(&root_a, true);
    app.save_settings();
    app.reload();
    assert_eq!(app.items.len(), 2, "the switched-off root is hidden");
    let at = pill(&mut app);
    click_at(&mut app, &ctx, at);
    let menu = window_frame_at(&mut app, &ctx, Vec::new(), size);
    assert!(
        menu.iter().any(|t| t == "off"),
        "the menu does not say that a catalog is off: {menu:?}"
    );
    let on = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t.starts_with("switch this catalog on again"))
        .map(|(_, r)| r.center())
        .expect("the switched-off catalog has no way back on");
    click_at(&mut app, &ctx, on);
    assert!(
        !app.settings.root_off(&root_a),
        "the catalog was not switched on from the menu"
    );
    assert_eq!(
        app.items.len(),
        3,
        "the rows of the switched-on root did not come back"
    );

    // The gear opens the folder list on that catalog: its box, "Index this catalog", "Refresh".
    let at = pill(&mut app);
    click_at(&mut app, &ctx, at);
    let gear = targets_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(t, _)| t.starts_with("catalog settings"))
        .map(|(_, r)| r.center())
        .expect("no gear in the catalog menu");
    click_at(&mut app, &ctx, gear);
    assert!(app.roots_open, "the gear did not open the folder list");
    assert_eq!(app.roots_focus.as_deref(), Some(root_a.as_str()));
    let dialog = modal_frame(&mut app, &ctx, App::roots_modal);
    for want in ["Archive folders", "Index all", "Refresh", "Close"] {
        assert!(
            dialog.iter().any(|t| t == want),
            "missing “{want}” in the folder list: {dialog:?}"
        );
    }
    app.roots_open = false;
    app.roots_focus = None;
}

/// The filter threshold is the percentile of its own tag, not a global maximum: at 100%
/// "furniture" keeps its strongest photo, at 0% all of them.
#[test]
fn a_tag_filter_follows_its_own_percentile() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test.db"));
    app.tags.clear();
    for id in 0..120 {
        let v = id as f32 / 120.0;
        app.tags.insert(
            id,
            vec![("мебель".to_string(), v), ("дети".to_string(), 1.0 - v)],
        );
    }
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.tag_show_pct = 100;
    assert!((app.tag_threshold("мебель") - 119.0 / 120.0).abs() < 1e-6);
    assert!((app.tag_threshold("дети") - 1.0).abs() < 1e-6);
    app.settings.tag_show_pct = 0;
    assert!(app.tag_threshold("мебель").abs() < 1e-6);
    let i = app
        .tag_labels()
        .iter()
        .position(|l| l == "мебель")
        .expect("the fixture tag is in the default dictionary");
    assert_eq!(app.tag_counts()[i], 120);
    // A small folder: the percentile is noisy, the raw threshold applies.
    app.tags.retain(|id, _| *id < 50);
    app.settings.tag_show = 0.22;
    assert!((app.tag_threshold("мебель") - 0.22).abs() < 1e-6);
}

/// M24.2: a fresh install detects the language from the locale and stores it once, so the window
/// and the CLI reports agree; the owner's later choice is never overwritten.
#[test]
fn the_first_launch_detects_and_stores_the_language_once() {
    let path = std::env::temp_dir().join(format!(
        "photocat-app-first-lang-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let detected = super::first_lang(&path);
    let stored = db::open(&path)
        .ok()
        .and_then(|c| db::get_setting(&c, "lang"));
    assert_eq!(
        stored.as_deref(),
        Some(detected.code()),
        "the first launch writes the detected language to the DB"
    );
    db::open(&path)
        .map(|c| db::set_setting(&c, "lang", "ru"))
        .unwrap()
        .unwrap();
    assert_eq!(
        super::first_lang(&path),
        i18n::Lang::Ru,
        "the owner's choice is what the next launch shows"
    );
}

/// The filter takes the labels from the dictionary but does not hide computed tags that are
/// no longer in it, and honours the minimum percentile of a tag.
#[test]
fn the_filter_takes_labels_from_the_dictionary_and_respects_the_percentile() {
    let path = std::env::temp_dir().join(format!(
        "photocat-app-tags-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let mut app = App::new(path);
    assert!(
        app.tag_labels().iter().any(|l| l == "beach"),
        "the default is seeded"
    );
    app.tag_defs.push(db::TagDef {
        model: "m".into(),
        id: "custom-1".into(),
        label: "Шкаф".into(),
        prompts: vec!["фотография шкафа".into()],
        enabled: true,
        position: 99,
        min_percentile: 0,
    });
    assert!(app.tag_labels().iter().any(|l| l == "Шкаф"));
    // An old label outside the dictionary is not lost: the weights are computed already.
    app.tags.insert(1, vec![("старый".to_string(), 0.5)]);
    assert!(app.tag_labels().iter().any(|l| l == "старый"));
    // A disabled tag disappears from the filter.
    if let Some(d) = app.tag_defs.iter_mut().find(|d| d.id == "custom-1") {
        d.enabled = false;
    }
    assert!(!app.tag_labels().iter().any(|l| l == "Шкаф"));
    // The minimum percentile of a tag raises its threshold above the common slider.
    app.tags.clear();
    for id in 0..120 {
        app.tags
            .insert(id, vec![("beach".to_string(), id as f32 / 120.0)]);
    }
    app.tag_dists = embed::tag_distributions(&app.tags);
    app.settings.tag_show_pct = 0;
    if let Some(d) = app.tag_defs.iter_mut().find(|d| d.label == "beach") {
        d.min_percentile = 90;
    }
    let thr = app.tag_threshold("beach");
    assert!(thr > 0.8, "a 90 % threshold must be high, got {thr}");
    app.tag_defs.retain(|d| d.label != "beach");
    assert!(
        app.tag_threshold("beach").abs() < 1e-6,
        "no dictionary — a shared slider"
    );
}

#[test]
fn the_weight_percentile_counts_the_share_of_the_weakest() {
    let d = [0.30, 0.20, 0.10];
    assert_eq!(score_percentile(&d, 0.30), Some(67));
    assert_eq!(score_percentile(&d, 0.20), Some(33));
    assert_eq!(score_percentile(&d, 0.10), Some(0));
    assert_eq!(score_percentile(&d, 0.40), Some(100));
    assert_eq!(score_percentile(&[], 0.2), None);
}

/// M33.5: the preview path is derived from the hash and the profile, so it is the file on disk
/// that says whether a preview exists. A cleared cache is a path with no file behind it — the next
/// pass reads the photo again instead of skipping it.
#[test]
fn a_preview_on_disk_decides_whether_the_file_is_skipped() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("photocat-test-preview-{stamp}"));
    let db_path = dir.join("db.sqlite");
    let thumbs = dir.join("thumbs");
    std::fs::create_dir_all(&thumbs).expect("the test thumbs folder is made");
    let conn = photocat_data::db::open(&db_path).expect("the test DB opens");
    let row = |path: &str, sha: &str| photocat_data::db::FileRow {
        id: 0,
        path: path.into(),
        size: 10,
        mtime: 100,
        sha256: sha.into(),
        kind: "image".into(),
        width: 1,
        height: 1,
        taken_at: None,
        taken_src: "mtime".into(),
        lat: None,
        lon: None,
        camera: None,
        dhash: None,
        sharpness: None,
        duration_s: None,
        thumb: None,
        decision: None,
        trashed_at: None,
    };
    let sha_a = "ab".repeat(32);
    let sha_b = "cd".repeat(32);
    photocat_data::db::insert(&conn, &row("/tmp/a.jpg", &sha_a)).expect("the row is inserted");
    photocat_data::db::insert(&conn, &row("/tmp/b.jpg", &sha_b)).expect("the row is inserted");
    let profile = photocat_core::derive::Profile::default();
    let rel_a = profile.rel(&sha_a[..24]);
    let preview = thumbs.join(&rel_a);
    std::fs::create_dir_all(preview.parent().expect("a preview folder"))
        .expect("the preview folder is made");
    std::fs::write(&preview, b"jpeg").expect("the preview is written");
    let existing = |path: &str| {
        let rows = photocat_data::db::load_all(&conn).expect("the rows are read");
        let r = rows.iter().find(|r| r.path == path).expect("the row");
        photocat_engine::index::Existing {
            size: r.size,
            mtime: r.mtime,
            sha_ok: !r.sha256.is_empty(),
            thumb: r.thumb.as_deref().is_some_and(|rel| thumbs.join(rel).exists()),
            duration: r.duration_s.is_some(),
            kind: r.kind.clone(),
        }
    };
    assert_eq!(
        photocat_data::db::load_all(&conn).expect("the rows are read")[0]
            .thumb
            .as_deref(),
        Some(rel_a.as_str()),
        "the hash and the profile name the preview"
    );
    assert!(
        photocat_engine::index::can_skip(Some(&existing("/tmp/a.jpg")), 10, 100, "image"),
        "an unchanged file with a preview on disk is skipped"
    );
    assert!(
        !photocat_engine::index::can_skip(Some(&existing("/tmp/b.jpg")), 10, 100, "image"),
        "a file whose preview is not on disk is read again"
    );
}

/// The language choice lives in the DB (`settings.lang`), not in the process memory: after a
/// restart the window opens in the language the owner chose.
#[test]
fn the_interface_language_is_saved_in_the_db() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("photocat-i18n-{}-{stamp}.db", std::process::id()));
    {
        let c = db::open(&path).unwrap();
        let s = db::Settings {
            lang: i18n::Lang::Ru,
            ..Default::default()
        };
        db::save_settings(&c, &s).unwrap();
    }
    let app = App::new(path);
    assert_eq!(
        app.settings.lang,
        i18n::Lang::Ru,
        "the language is lost on a restart"
    );
}
