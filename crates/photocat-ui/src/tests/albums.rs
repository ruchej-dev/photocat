//! The tests of the "Albums" screen and the album dialogs (M27.6).

use super::*;

/// M36.2: the folder an album is exported into is chosen with the picker, and the picker's export
/// role fills that field and nothing else — a catalog is never connected by an export.
#[test]
fn the_export_folder_comes_from_the_picker_and_adds_no_catalog() {
    let dir = std::env::temp_dir().join("photocat-test-export-picker");
    std::fs::create_dir_all(dir.join("dump")).expect("a temporary folder");
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-export-picker.db"));
    app.settings.lang = i18n::Lang::En;
    app.roots = vec!["/archive".into()];
    app.settings.roots = app.roots.clone();
    app.picker_current = dir.join("dump");
    app.picker_role = crate::app::FolderPick::ExportTarget;
    app.picker_open = true;
    app.picker_choose();
    assert_eq!(
        app.export_out,
        dir.join("dump").to_string_lossy(),
        "the chosen folder is the export target"
    );
    assert!(!app.picker_open, "the picker closes with the choice");
    assert_eq!(app.picker_role, crate::app::FolderPick::AddRoot, "the role goes back");
    assert_eq!(app.roots, vec!["/archive".to_string()], "an export connected a catalog");
    assert_eq!(app.settings.roots, vec!["/archive".to_string()]);

    // The catalog role still adds one, from the same picker.
    app.picker_current = dir.clone();
    app.picker_add(false);
    assert!(
        app.roots.iter().any(|r| r == &dir.to_string_lossy()),
        "the catalog role must still add a folder: {:?}",
        app.roots
    );
}


/// The albums screen on the real DB: a root album with eight sub-albums whose covers are real
/// previews, sixteen 1240×840 frames. The numbers go to `docs/ARCHITECTURE.md` § Measurements.
/// `PHOTOCAT_BENCH_DB=<db> cargo test --release -- --ignored albums_measurement --nocapture`.
#[test]
#[ignore]
fn albums_measurement() {
    use std::time::Instant;
    let Ok(path) = std::env::var("PHOTOCAT_BENCH_DB") else {
        eprintln!("PHOTOCAT_BENCH_DB is not set — the measurement is skipped");
        return;
    };
    let mut app = App::new(std::path::PathBuf::from(path));
    let n = app.items.len();
    assert!(n > 100, "{n} files in the index — that is not the corpus");
    let ids: Vec<i64> = app.items.iter().map(|f| f.id).collect();
    let covers: Vec<String> = app
        .items
        .iter()
        .filter_map(|f| f.thumb.clone())
        .take(8)
        .collect();
    let mut albums = vec![db::AlbumNode {
        id: 1,
        parent_id: 0,
        position: 0,
        name: "Summer 2024".into(),
        note: String::new(),
        updated_at: "1714557600".into(),
        depth: 0,
        files: ids.len() as i64,
        trashed: 0,
        subalbums: covers.len() as i64,
        bytes: app.items.iter().map(|f| f.size).sum(),
        covers: covers.iter().take(4).cloned().collect(),
    }];
    for i in 0..covers.len() {
        albums.push(db::AlbumNode {
            id: i as i64 + 2,
            parent_id: 1,
            position: i as i64,
            name: format!("Month {}", i + 1),
            note: String::new(),
            updated_at: "1714557600".into(),
            depth: 1,
            files: 12,
            trashed: 0,
            subalbums: 0,
            bytes: 12 * 1024 * 1024,
            // Every sub-album card carries the full mosaic of four previews (M22.21).
            covers: covers.iter().take(4).cloned().collect(),
        });
    }
    app.albums = albums;
    app.album_selected = Some(1);
    app.album_set = ids.into_iter().collect();
    app.album_browse_all = false;
    app.view = View::Albums;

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
        "corpus {n} files, albums: p50 {:.2} ms ({:.0} fps), p95 {:.2} ms, p99 {:.2} ms",
        p(0.50),
        1000.0 / p(0.50),
        p(0.95),
        p(0.99)
    );
    let drawn = window_layout(&mut app, &ctx, size);
    let card = drawn
        .iter()
        .find(|(text, _)| text == "Month 1")
        .map(|(_, pos)| *pos);
    // The grid stays on screen under the cards: the album's snapshots are drawn, not pushed out.
    let snapshots = drawn
        .iter()
        .filter(|(text, _)| {
            let low = text.to_lowercase();
            low.ends_with(".jpg")
                || low.ends_with(".jpeg")
                || low.ends_with(".png")
                || low.ends_with(".mp4")
        })
        .count();
    println!(
        "{} files, albums at 1240×840: the first sub-album card at {card:?}, {snapshots} snapshot tiles on screen",
        app.items.len()
    );
}

#[test]
fn the_album_grid_shows_only_its_files_and_the_album_order() {
    let mut app = m17_app();
    app.view = View::Albums;
    app.album_selected = Some(7);
    // Album order is data: id 3, then 1, then 4. File 2 is not in the album.
    app.album_files = vec![3, 1, 4];
    app.album_set = [3, 1, 4].into_iter().collect();
    app.settings.grid_sort = db::GridSort::Album;
    let visible = app.filtered();
    assert_eq!(visible.len(), 3);
    assert!(!visible.contains(&1), "file 2 is not in the album");
    assert_eq!(
        app.ordered(&visible),
        vec![2, 0, 3],
        "the order comes from the album"
    );
    // Outside an album "Album order" reads as the date ↓ instead of staying silent.
    app.view = View::Grid;
    app.album_selected = None;
    assert_eq!(
        app.ordered(&visible),
        vec![0, 2, 3],
        "outside an album — date ↓"
    );
    // "All files" inside an album is a temporary look: the contents are not narrowed.
    app.view = View::Albums;
    app.album_selected = Some(7);
    app.album_browse_all = true;
    assert_eq!(app.filtered().len(), app.items.len());
}

#[test]
fn the_window_draws_the_album_tree_and_the_add_buttons() {
    let path = std::env::temp_dir().join(format!("photocat-album-frame-{}.db", std::process::id()));
    let album;
    {
        let conn = db::open(&path).unwrap();
        db::insert(&conn, &file_row(0, "image", "album.jpg")).unwrap();
        let file = conn
            .query_row(
                "SELECT id FROM files WHERE path=?1",
                ["/tmp/album.jpg"],
                |r| r.get::<_, i64>(0),
            )
            .unwrap();
        album = db::create_album(&conn, 0, "Дача 2024", "").unwrap();
        db::add_to_album(&conn, album, &[file]).unwrap();
    }
    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::Ru;
    app.view = View::Albums;
    app.album_open(album);
    let ctx = egui::Context::default();
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t.contains("Дача 2024")),
        "the tree and the picked album are visible: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Добавить выбранные")),
        "the add button is in place: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains("Выгрузить на диск")),
        "the export (M20) is marked: {texts:?}"
    );
    // Nothing is created on disk: an album is DB rows only.
    assert!(!std::path::Path::new("/tmp/album.jpg").exists());
}

#[test]
fn the_export_dialog_builds_a_plan_and_writes_nothing_into_the_archive() {
    let path =
        std::env::temp_dir().join(format!("photocat-export-frame-{}.db", std::process::id()));
    let out = std::env::temp_dir().join(format!("photocat-export-out-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let album;
    {
        let conn = db::open(&path).unwrap();
        db::insert(&conn, &file_row(0, "image", "export.jpg")).unwrap();
        let file = conn
            .query_row(
                "SELECT id FROM files WHERE path=?1",
                ["/tmp/export.jpg"],
                |r| r.get::<_, i64>(0),
            )
            .unwrap();
        album = db::create_album(&conn, 0, "На печать", "").unwrap();
        db::add_to_album(&conn, album, &[file]).unwrap();
    }
    let mut app = App::new(path);
    app.export_dialog_open(album);
    app.export_out = out.to_string_lossy().to_string();
    app.export_name = "{n}_{orig}".into();
    let plan = app
        .export_build()
        .expect("the plan is built from the DB row");
    assert_eq!(plan.files(), 1);
    assert!(
        plan.items[0].rel.ends_with("01_export.jpg"),
        "{:?}",
        plan.items[0].rel
    );
    assert!(!out.join("На_печать").exists(), "the plan creates nothing");

    // A folder inside the archive is a refusal with a clear text, not an export into the originals.
    let archive = out.join("archive");
    std::fs::create_dir_all(archive.join("sub")).unwrap();
    app.settings.roots = vec![archive.to_string_lossy().to_string()];
    app.export_out = archive.join("sub").to_string_lossy().to_string();
    let err = app.export_build().unwrap_err().to_string();
    assert!(err.contains("inside the archive folder"), "{err}");
}

/// M22.20: an album card is one model — the width from the "Tiles" slider, a 16:10 canvas
/// cover with the mock-up's 10 px of air, the name at 13 px and the mono facts at 10 px.
#[test]
fn the_album_card_follows_the_tiles_slider() {
    let small = album_card_size(100.0);
    let big = album_card_size(260.0);
    assert_eq!(small.x, 100.0);
    assert_eq!(big.x, 260.0);
    // 10 px pad + a 50 px cover (80 × 10/16) + 8 + 18 (name) + 4 + 14 (facts) + 10 px pad.
    assert!((small.y - 114.0).abs() < 0.01, "{}", small.y);
    // 10 + a 150 px cover (240 × 10/16) + 8 + 18 + 4 + 14 + 10.
    assert!((big.y - 214.0).abs() < 0.01, "{}", big.y);
}

/// M22.20: the card grows with the slider: a 114 px card at 100, a 214 px one at 260, and the
/// drawn height is the model's.
#[test]
fn the_album_card_draws_at_the_model_height() {
    let small = album_card_frame_height(100.0);
    let big = album_card_frame_height(260.0);
    assert!((small - 114.0).abs() < 0.01, "a card at 100: {small}");
    assert!((big - 214.0).abs() < 0.01, "a card at 260: {big}");
}

/// M22.6: the cards scale with the slider, so twelve of them at 260 must not push the grid out
/// of the window: the sub-albums scroll and the snapshots of the open album stay visible.
#[test]
fn many_sub_albums_keep_the_grid_visible() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.tile_size = 260.0;
    app.view = View::Albums;
    app.albums = vec![album_node(1, 0, "Summer 2024", 4, 12)];
    for i in 0..12 {
        app.albums.push(album_node(
            i as i64 + 2,
            1,
            &format!("Month {}", i + 1),
            3,
            0,
        ));
    }
    app.album_selected = Some(1);
    app.album_set = app.items.iter().map(|f| f.id).collect();
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t.starts_with("may-")),
        "the snapshots of the album are pushed out by its sub-albums: {texts:?}"
    );
}

/// M22.6: the open album is a card header — the name at 14 px with "N files · M sub-albums ·
/// size" next to it — and the heading of the view stays "Albums", so the name is printed once.
#[test]
fn the_open_album_gets_a_card_header() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    app.albums = vec![
        album_node(1, 0, "Summer 2024", 3, 1),
        album_node(2, 1, "May", 12, 0),
    ];
    app.album_selected = Some(1);
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(texts.iter().any(|t| t == "Albums"), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t == "Album “Summer 2024”"),
        "the album name is printed twice: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "2 albums"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Summer 2024"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t == "3 files · 1 sub-album · 2.0 MiB"),
        "the card header lost its facts: {texts:?}"
    );
    // The sub-album card: the name, the count of files on the cover and the facts under it —
    // the size and the date of the last change (M22.20).
    assert!(texts.iter().any(|t| t == "May"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "12 files"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.starts_with("2.0 MiB · ")),
        "the card lost its facts: {texts:?}"
    );
}

/// M22.20: with no album open the screen is the mock-up's grid of album cards — the cover of
/// the first snapshot, the counters on it, the name and "size · date" under it, and no actions
/// of an album that is not open.
#[test]
fn the_root_of_the_albums_is_a_grid_of_cards() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    app.albums = vec![
        album_node(1, 0, "Summer 2024", 3, 0),
        album_node(2, 0, "Dacha", 0, 2),
    ];
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(texts.iter().any(|t| t == "Summer 2024"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Dacha"), "{texts:?}");
    // The counters of the mock-up on the cover: the files bottom right, the sub-albums top left.
    assert!(texts.iter().any(|t| t == "3 files"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "2 sub-albums"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.starts_with("2.0 MiB · ")),
        "the card carries the size and the date: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "Delete the album"),
        "the actions belong to the open album: {texts:?}"
    );
    // The heading of the view is not printed twice: "Albums" is the ribbon's, the cards are
    // named by the albums themselves.
    assert_eq!(
        texts.iter().filter(|t| t.as_str() == "Albums").count(),
        2,
        "the nav item, the card section of the file card"
    );
}

/// M22.20: the cards of one level are the children of that level only, filtered by a part of
/// the name and ordered by the chosen look — the album order stays the data of the export.
#[test]
fn the_album_filter_and_order_keep_the_album_order_of_the_export() {
    let albums = vec![
        album_node(1, 0, "Май", 5, 0),
        album_node(2, 0, "Август", 9, 0),
        album_node(3, 1, "День 1", 2, 0),
    ];
    let names = |cards: Vec<db::AlbumNode>| cards.into_iter().map(|n| n.name).collect::<Vec<_>>();
    assert_eq!(
        names(super::album_cards_of(
            &albums,
            0,
            "",
            db::AlbumSort::Position
        )),
        ["Май", "Август"]
    );
    assert_eq!(
        names(super::album_cards_of(
            &albums,
            0,
            "АВГ",
            db::AlbumSort::Position
        )),
        ["Август"],
        "the filter ignores the case"
    );
    assert_eq!(
        names(super::album_cards_of(&albums, 0, "", db::AlbumSort::Count)),
        ["Август", "Май"]
    );
    assert_eq!(
        names(super::album_cards_of(
            &albums,
            1,
            "",
            db::AlbumSort::Position
        )),
        ["День 1"],
        "a sub-album is a card of its own level"
    );
    assert!(
        names(super::album_cards_of(
            &albums,
            0,
            "нет такого",
            db::AlbumSort::Position
        ))
        .is_empty()
    );
}

/// The date of a card comes from the unix seconds the DB keeps: a broken stamp prints nothing
/// instead of a wrong date.
#[test]
fn the_album_date_is_dd_mm_yyyy_or_nothing() {
    let date = super::album_date("1714557600");
    assert_eq!(date.len(), 10, "dd.mm.yyyy: {date}");
    assert_eq!(&date[2..3], ".", "{date}");
    assert_eq!(&date[5..6], ".", "{date}");
    assert_eq!(super::album_date(""), "");
    assert_eq!(super::album_date("not a stamp"), "");
}

/// M22.20: "add photos to an album" is one dialog for the file card and for the selection: the
/// open album is the target by default, a typed name makes a root album and fills it, and a
/// repeat does not duplicate rows. Rows only — no file is created.
#[test]
fn the_album_picker_adds_the_photos_and_makes_a_new_album() {
    let path = std::env::temp_dir().join(format!("photocat-album-pick-{}.db", std::process::id()));
    let (album, files) = {
        let conn = db::open(&path).unwrap();
        db::insert(&conn, &file_row(0, "image", "pick-one.jpg")).unwrap();
        db::insert(&conn, &file_row(1, "image", "pick-two.jpg")).unwrap();
        let files: Vec<i64> = {
            let mut st = conn.prepare("SELECT id FROM files ORDER BY id").unwrap();
            let rows = st.query_map([], |r| r.get(0)).unwrap();
            rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
        };
        let album = db::create_album(&conn, 0, "May", "").unwrap();
        (album, files)
    };
    let mut app = App::new(path.clone());
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    app.album_open(album);
    // From the card of one photo: the open album is the target.
    app.album_pick_open(vec![files[0]]);
    assert_eq!(
        app.album_pick.as_ref().unwrap().target,
        album,
        "the open album is the target by default"
    );
    // From the selection of the grid: two photos into a new album in the same press.
    app.album_pick_open(vec![files[0], files[1]]);
    if let Some(pick) = app.album_pick.as_mut() {
        pick.new_name = "For printing".into();
    }
    app.album_pick_commit();
    assert!(app.album_pick.is_none(), "the dialog closes after the add");
    let conn = db::open(&path).unwrap();
    let made = app
        .albums
        .iter()
        .find(|n| n.name == "For printing")
        .expect("the new album is made by the same press")
        .id;
    assert_eq!(db::album_items(&conn, made).unwrap().len(), 2);
    assert!(db::album_items(&conn, album).unwrap().is_empty());
    // A repeat adds nothing twice.
    app.album_pick_open(vec![files[0]]);
    if let Some(pick) = app.album_pick.as_mut() {
        pick.target = made;
    }
    app.album_pick_commit();
    assert_eq!(db::album_items(&conn, made).unwrap().len(), 2);
    // The photos are rows only: nothing appears on disk.
    assert!(!std::path::Path::new("/tmp/pick-one.jpg").exists());
}

/// M22.20: the dialog itself — the facts of the selection, the tree with the paths, the field
/// of a new album and the one accent button.
#[test]
fn the_album_picker_draws_the_tree_and_the_photos() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.albums = vec![
        album_node(1, 0, "Summer 2024", 3, 1),
        album_node(2, 1, "May", 12, 0),
    ];
    app.album_pick_open(vec![1, 2]);
    let ctx = egui::Context::default();
    let texts = modal_frame(&mut app, &ctx, App::album_pick_modal);
    assert!(texts.iter().any(|w| w == "Add to an album"), "{texts:?}");
    assert!(
        texts.iter().any(|w| w == "Add 2 photos"),
        "the primary button names the count: {texts:?}"
    );
    assert!(
        texts.iter().any(|w| w.starts_with("Summer 2024 / May · ")),
        "the nested album is offered with its path: {texts:?}"
    );
    assert!(texts.iter().any(|w| w == "or a new album:"), "{texts:?}");
    assert!(texts.iter().any(|w| w == "Cancel"), "{texts:?}");
}

/// M22.20: with albums around, the selection bar carries the way into them; without albums
/// the word is not promised.
#[test]
fn the_selection_bar_offers_the_way_into_an_album() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.view = View::Grid;
    app.picked = app.items.iter().take(2).map(|f| f.id).collect();
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        !texts.iter().any(|t| t.starts_with("Add to an album…")),
        "no albums — no road into them: {texts:?}"
    );
    app.albums = vec![album_node(1, 0, "Summer 2024", 0, 0)];
    let texts = window_frame(&mut app, &egui::Context::default());
    assert!(
        texts.iter().any(|t| t == "Add to an album… (2)"),
        "the bar offers the way into an album: {texts:?}"
    );
}

/// M22.20: the control row of the albums screen — the filter, the order, the look and the main
/// action — has to fit the content panel at the narrowest working window. A row that does not
/// fit pushes its first word under the left panel, where nobody looks for it.
#[test]
fn the_album_control_row_fits_the_content_panel() {
    let mut app = m17_app();
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    app.albums = vec![album_node(1, 0, "Summer 2024", 3, 0)];
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let left = super::LEFT_W;
    let right = size.x - super::RIGHT_W;
    let words = window_word_rects_at(&mut app, &ctx, size);
    for name in ["Filter the albums", "+ New album", "Cards", "Sort"] {
        let found: Vec<&egui::Rect> = words
            .iter()
            .filter(|(w, _)| w == name)
            .map(|(_, r)| r)
            .collect();
        assert!(
            !found.is_empty(),
            "the control “{name}” is on screen: {words:?}"
        );
        for r in found {
            assert!(
                r.left() >= left - 0.5 && r.right() <= right + 0.5,
                "“{name}” leaves the content panel: {r:?} in [{left}, {right}]"
            );
        }
    }
}

/// M22.23: the "Cards / List" switch of the Albums control row is the one look switch of the
/// screen. Inside an album it changes the photos too — the owner pressed it and the snapshots
/// stayed tiles — and it leaves the global cell view of the other screens as it was.
#[test]
fn the_album_look_switch_changes_the_photos() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-album-look-{}-{stamp}.db",
        std::process::id()
    ));
    let album;
    {
        let conn = db::open(&path).unwrap();
        let mut ids = Vec::new();
        for i in 0..2 {
            let name = format!("{i}.jpg");
            db::insert(&conn, &file_row(0, "image", &name)).unwrap();
            ids.push(
                conn.query_row(
                    "SELECT id FROM files WHERE path=?1",
                    [format!("/tmp/{name}")],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap(),
            );
        }
        album = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
        db::add_to_album(&conn, album, &ids).unwrap();
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::Ru;
    // The global view of the other screens stays what the owner chose for them.
    app.settings.cell_style = db::CellStyle::Rows;
    app.view = View::Albums;
    app.album_open(album);
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    assert!(
        !app.settings.album_list,
        "the album opens on cards: {:?}",
        app.settings.album_list
    );
    assert_eq!(
        app.grid_cell_style(),
        db::CellStyle::Tiles,
        "the photos are tiles"
    );
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Все файлы"),
        "the album switch speaks Russian: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "All files"),
        "no English “All files” in the Russian window: {texts:?}"
    );
    let at = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, r)| w == "Список" && r.center().y > 100.0)
        .expect("the List button of the album control row is on screen")
        .1;
    click_at(&mut app, &ctx, at.center());
    assert!(app.settings.album_list, "List is chosen by the click");
    assert_eq!(
        app.grid_cell_style(),
        db::CellStyle::List,
        "the photos of the album follow the switch"
    );
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t.contains("0.jpg")),
        "the snapshots are drawn: {texts:?}"
    );
    let at = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, r)| w == "Плитки" && r.center().y > 100.0)
        .expect("the Cards button is on screen")
        .1;
    click_at(&mut app, &ctx, at.center());
    assert!(!app.settings.album_list, "Cards is chosen by the click");
    assert_eq!(
        app.grid_cell_style(),
        db::CellStyle::Tiles,
        "the photos are tiles again"
    );
    assert_eq!(
        app.settings.cell_style,
        db::CellStyle::Rows,
        "the album switch does not rewrite the global cell view"
    );
}

/// M22.23: the Albums screen has one look switch. The ribbon's "Tile / Rows / List" is hidden
/// there — otherwise two "List" buttons stand above each other and the upper one does nothing.
#[test]
fn the_albums_view_holds_one_look_switch() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-album-ribbon-{}-{stamp}.db",
        std::process::id()
    ));
    let root;
    {
        let conn = db::open(&path).unwrap();
        root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
        db::create_album(&conn, root, "May", "").unwrap();
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::Ru;
    app.view = View::Albums;
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let check = |app: &mut App, where_: &str| {
        let _ = window_frame(app, &ctx);
        let words = window_word_rects_at(app, &ctx, size);
        let lists: Vec<&egui::Rect> = words
            .iter()
            .filter(|(w, _)| w == "Список")
            .map(|(_, r)| r)
            .collect();
        assert_eq!(
            lists.len(),
            1,
            "{where_}: one List, the album control row's: {words:?}"
        );
        assert!(
            lists[0].center().y > 100.0,
            "{where_}: the List is the album look switch: {:?}",
            lists[0]
        );
        assert!(
            words
                .iter()
                .any(|(w, r)| w == "Плитки" && r.center().y > 100.0),
            "{where_}: the Cards button of the album row is drawn: {words:?}"
        );
        for name in ["Плитка", "Ряды"] {
            assert!(
                !words.iter().any(|(w, _)| w == name),
                "{where_}: the ribbon's “{name}” is hidden: {words:?}"
            );
        }
    };
    check(&mut app, "the root of the albums");
    app.album_open(root);
    check(&mut app, "inside an album");
}

/// M22.24: an album tree row carries a folder glyph, and the whole row — the glyph too — opens
/// the album: the icon is not a dead spot next to the text.
#[test]
fn a_click_on_the_folder_glyph_of_a_tree_row_opens_the_album() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-album-glyph-{}-{stamp}.db",
        std::process::id()
    ));
    let child;
    {
        let conn = db::open(&path).unwrap();
        let root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
        child = db::create_album(&conn, root, "May", "").unwrap();
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    app.album_open(
        app.albums
            .iter()
            .find(|n| n.parent_id == 0)
            .map(|n| n.id)
            .unwrap(),
    );
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    let at = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .filter(|(w, _)| w == "May")
        .min_by(|a, b| a.1.top().total_cmp(&b.1.top()))
        .expect("the tree row of the sub-album is on screen")
        .1;
    // The glyph sits 12 px left of the name; the row, not only the word, answers the click.
    click_at(&mut app, &ctx, egui::pos2(at.left() - 12.0, at.center().y));
    assert_eq!(
        app.album_selected,
        Some(child),
        "the folder glyph opens the album"
    );
}

/// M22.20: the breadcrumb is the way up from an open album — one press per level, and the
/// root is the card grid again.
#[test]
fn the_breadcrumb_goes_back_to_the_root_of_the_albums() {
    let path = std::env::temp_dir().join(format!(
        "photocat-album-breadcrumb-{}.db",
        std::process::id()
    ));
    let child;
    {
        let conn = db::open(&path).unwrap();
        let root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
        child = db::create_album(&conn, root, "May", "").unwrap();
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    app.album_open(child);
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    let r = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "All albums")
        .expect("the breadcrumb is on screen")
        .1;
    click_at(&mut app, &ctx, r.center());
    assert_eq!(app.album_selected, None, "the root of the albums");
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "Summer 2024"),
        "the root is the card grid of the top level: {texts:?}"
    );
}

/// M22.21: the root of the albums is the card grid, so a card there must open its album. The
/// action used to be dropped at the root, where no album was open yet.
#[test]
fn a_click_on_an_album_card_opens_it_from_the_root() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-album-open-{}-{stamp}.db",
        std::process::id()
    ));
    let root;
    {
        let conn = db::open(&path).unwrap();
        root = db::create_album(&conn, 0, "Summer 2024", "").unwrap();
        db::create_album(&conn, root, "May", "").unwrap();
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.view = View::Albums;
    assert_eq!(app.album_selected, None, "the screen starts at the root");
    let ctx = egui::Context::default();
    let size = egui::vec2(1240.0, 840.0);
    let _ = window_frame(&mut app, &ctx);
    let at = window_word_rects_at(&mut app, &ctx, size)
        .into_iter()
        .find(|(w, _)| w == "Summer 2024")
        .expect("the album card is on screen")
        .1;
    click_at(&mut app, &ctx, at.center());
    assert_eq!(app.album_selected, Some(root), "the card opens the album");
    let texts = window_frame(&mut app, &ctx);
    assert!(
        texts.iter().any(|t| t == "May"),
        "the sub-albums of the opened album are shown: {texts:?}"
    );
}

/// M22.21: an album cover is a mosaic of at most four photos: one fills the frame, two split
/// it into columns, three give the first a half and the others the right stack, four make a
/// 2×2 grid. The cells never overlap, so no photo hides another.
#[test]
fn the_album_cover_is_a_mosaic_of_at_most_four_photos() {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 100.0));
    assert!(super::cover_cells(rect, 0).is_empty());
    assert_eq!(super::cover_cells(rect, 1), vec![rect]);
    assert_eq!(super::cover_cells(rect, 2).len(), 2);
    assert_eq!(super::cover_cells(rect, 3).len(), 3);
    let four = super::cover_cells(rect, 4);
    assert_eq!(four.len(), 4);
    assert_eq!(
        super::cover_cells(rect, 9).len(),
        4,
        "four photos are the maximum, however many the album has"
    );
    for cell in &four {
        assert!(
            cell.left() >= rect.left() - 0.01
                && cell.top() >= rect.top() - 0.01
                && cell.right() <= rect.right() + 0.01
                && cell.bottom() <= rect.bottom() + 0.01,
            "the cell {cell:?} leaves the cover {rect:?}"
        );
    }
    assert!((four[0].width() - (rect.width() - 2.0) / 2.0).abs() < 0.01);
    assert!(!four[0].intersects(four[1]), "the columns overlap");
    assert!(!four[0].intersects(four[2]), "the rows overlap");
}

/// M22.21: the mosaic really paints four previews — a larger album is cut to four, not to one.
#[test]
fn the_album_cover_paints_four_previews() {
    let dir = std::env::temp_dir().join(format!(
        "photocat-album-mosaic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut rows = Vec::new();
    for i in 0..6 {
        let name = format!("p{i}.png");
        image::RgbImage::from_pixel(160, 120, image::Rgb([40 * i as u8, 120, 60]))
            .save(dir.join(&name))
            .unwrap();
        let mut f = file_row(i as i64 + 1, "image", &name);
        f.thumb = Some(name);
        rows.push(f);
    }
    let covers: Vec<&db::FileRow> = rows.iter().collect();
    let mut textures = std::collections::HashMap::new();
    let mut missing = std::collections::HashSet::new();
    let picked = BTreeSet::new();
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(400.0, 400.0),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |ui| {
        let mut cs = super::Cells {
            bg: egui::Color32::BLACK,
            cell_style: db::CellStyle::Tiles,
            time_only: false,
            hover_preview: false,
            notice: None,
            textures: &mut textures,
            missing: &mut missing,
            thumbs_dir: &dir,
            selected: None,
            picked: &picked,
            clicked: None,
            open_clicked: None,
            show_keep: false,
            keep_clicked: None,
            trash_mode: false,
            restore_clicked: None,
            tile: 150.0,
            lang: i18n::Lang::En,
            budget: 8,
        };
        let cover = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 100.0));
        let drawn =
            super::paint_cover_mosaic(ui, &ctx, &mut cs, &covers, cover, egui::Color32::BLACK);
        assert_eq!(drawn, 4, "four previews of the six are drawn");
    });
    let mut meshes = Vec::new();
    for c in &out.shapes {
        collect_meshes(&c.shape, &mut meshes);
    }
    out.drop_without_applying_deltas();
    assert_eq!(
        meshes.len(),
        4,
        "the cover is a mosaic of four pictures: {meshes:?}"
    );
    // M22.29: a cell has no margins — every preview covers its cell and is cut on the sides
    // that do not fit, so the `canvas` shows only through the seams.
    let cover = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 100.0));
    for (i, (mesh, cell)) in meshes.iter().zip(super::cover_cells(cover, 4)).enumerate() {
        assert!(
            mesh.left() <= cell.left() + 0.01
                && mesh.top() <= cell.top() + 0.01
                && mesh.right() >= cell.right() - 0.01
                && mesh.bottom() >= cell.bottom() - 0.01,
            "the preview {i} leaves a margin in its cell: {mesh:?} against {cell:?}"
        );
    }
}

/// M22.20: the album list row grows with the "Tiles" slider, like the file list.
#[test]
fn the_album_list_row_scales_with_the_slider() {
    assert!((super::album_row_height(100.0) - 38.0).abs() < 0.01);
    assert!((super::album_row_height(260.0) - 57.0).abs() < 0.01);
    // The clamps keep a row legible at both ends of the slider.
    assert!((super::album_row_height(20.0) - 36.0).abs() < 0.01);
    assert!((super::album_row_height(600.0) - 58.0).abs() < 0.01);
}
