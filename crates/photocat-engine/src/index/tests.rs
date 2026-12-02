//! The tests of the index pass: the batching, the mark of a run, and the one read of a photo
//! (M29.1–M32.1).

use super::can_skip;
use super::photo::{index_one, process};
use super::writer::{Msg, write_batches, WriterFinish};
use super::{Batch, Existing};

use photocat_core::i18n::Lang;
use photocat_core::sysinfo;
use photocat_data::db::{self, FileRow};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize};
use std::sync::mpsc;
use std::time::{Duration, Instant};


fn e() -> Existing {
    Existing {
        size: 10,
        mtime: 100,
        sha_ok: true,
        thumb: true,
        duration: true,
        kind: "image".into(),
    }
}

/// M29.5: a row names a preview only while that preview is a whole file on disk.
#[test]
fn a_row_whose_preview_is_gone_is_read_again() {
    let dir = std::env::temp_dir().join(format!(
        "photocat-index-preview-{}",
        std::process::id()
    ));
    let thumbs = dir.join("thumbs");
    let profile = photocat_core::derive::Profile::default();
    let rel = profile.rel("0123456789abcdef01234567");
    let path = thumbs.join(&rel);
    std::fs::create_dir_all(path.parent().expect("the profile folder")).expect("a cache folder");
    assert!(!super::preview_ok(&thumbs, None, profile), "no row, no preview");
    assert!(
        !super::preview_ok(&thumbs, Some(&rel), profile),
        "a name without a file is not a preview"
    );
    std::fs::write(&path, b"").expect("a zero-length file: the bytes were lost with the power");
    assert!(
        !super::preview_ok(&thumbs, Some(&rel), profile),
        "an empty file is not a preview"
    );
    std::fs::write(&path, b"jpeg").expect("a whole preview");
    assert!(super::preview_ok(&thumbs, Some(&rel), profile));
    // M33.1: a preview of another profile is not this pass's preview — the file is rendered again
    // into the new folder while the old one stays where it is.
    let other = photocat_core::derive::Profile::new(480, 70);
    assert!(
        !super::preview_ok(&thumbs, Some(&rel), other),
        "the profile is a folder, not a number inside one file"
    );
}

/// M29.5: a preview is written into `<name>.part` and renamed. A write that cannot be put
/// into place leaves no `thumb` in the row, so the next pass rebuilds it instead of showing a
/// broken picture forever.
#[test]
fn a_preview_that_is_not_written_is_not_registered() {
    let dir = std::env::temp_dir().join(format!(
        "photocat-index-thumb-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    let img = dir.join("shot.png");
    image::RgbImage::from_pixel(30, 20, image::Rgb([9, 9, 9]))
        .save(&img)
        .expect("the fixture");
    // A file where the cache folder should be: `create_dir_all` refuses, so nothing is written.
    let blocker = dir.join("not-a-folder");
    std::fs::write(&blocker, b"x").expect("a file in the way");
    let (row, _, soft, _) = process(
        &img,
        &blocker.join("thumbs"),
        photocat_core::derive::Profile::default(),
        &photocat_core::tools::Tools::default(),
        photocat_core::i18n::Lang::En,
        None,
    )
    .expect("the file is indexed even when its preview is not");
    assert!(
        row.thumb.is_none(),
        "a preview that was not put into place is not registered"
    );
    assert!(soft.is_some(), "the failure is counted as a soft error, with its text");
}

/// A budget of the given memory and threads: the tests that need a small share of one worker.
fn budget(memory: u64, threads: usize) -> sysinfo::Budget {
    sysinfo::Budget::new(
        sysinfo::MachineFacts {
            cores: threads,
            ram_total: memory.saturating_mul(4),
            ram_available: memory.saturating_mul(4),
        },
        Some(threads),
        Some(memory),
    )
}

/// A photo the index can read: the bytes and the file name of a 30×20 PNG.
fn fixture(name: &str) -> (PathBuf, Vec<u8>) {
    let dir = std::env::temp_dir().join(format!("photocat-index-once-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    let img = dir.join("shot.png");
    if !img.exists() {
        image::RgbImage::from_pixel(30, 20, image::Rgb([7, 8, 9]))
            .save(&img)
            .expect("the fixture");
    }
    let bytes = std::fs::read(&img).expect("the fixture's bytes");
    (img, bytes)
}

/// M32.1: one open of a photo. A FIFO can be read exactly once — a second `open` waits for a
/// writer that will never come — so a pass that read the file twice would hang here instead of
/// finishing with the row.
#[cfg(unix)]
#[test]
fn a_photo_is_read_once() {
    let (png, bytes) = fixture("fifo");
    let dir = png.parent().expect("the fixture's folder").to_path_buf();
    let fifo = dir.join("shot-fifo.png");
    // The name carries the process, so a previous run cannot have left it behind — and the
    // source may not delete a file anyway (the archive rule of `check.sh`).
    let made = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "the fixture is a FIFO");
    let sha = photocat_core::derive::sha256_bytes(&bytes);
    let size = bytes.len() as i64;
    let feeder = {
        let fifo = fifo.clone();
        std::thread::spawn(move || {
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .open(&fifo)
                .expect("the writer opens the FIFO");
            f.write_all(&bytes).expect("the bytes go in");
        })
    };
    let (tx, rx) = mpsc::channel();
    let work = {
        let thumbs = dir.join("thumbs");
        std::thread::spawn(move || {
            let budget = budget(1 << 30, 2);
            let tools = photocat_core::tools::Tools::default();
            let _ = tx.send(index_one(
                &fifo,
                size,
                "image",
                &budget,
                &thumbs,
                photocat_core::derive::Profile::default(),
                &tools,
                Lang::En,
            ));
        })
    };
    let row = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("the photo is opened once: a second open waits for a writer that never comes")
        .expect("the bytes are a photo")
        .row;
    feeder.join().expect("the writer finished");
    work.join().expect("the worker finished");
    assert_eq!(row.sha256, sha, "the hash comes from the bytes that were read");
    assert_eq!((row.width, row.height), (30, 20));
    assert!(row.dhash.is_some(), "the dHash comes from the same read");
    assert!(row.thumb.is_some(), "the preview comes from the same read");
}

/// M32.1: the buffer path and the streaming path answer the same row, so a file that cannot be
/// held does not lose a fact the index promises.
#[test]
fn the_bytes_and_the_file_give_the_same_row() {
    let (img, bytes) = fixture("same");
    let thumbs = img.parent().expect("the fixture's folder").join("thumbs");
    let tools = photocat_core::tools::Tools::default();
    let (from_bytes, _, _, _) = process(
        &img,
        &thumbs,
        photocat_core::derive::Profile::default(),
        &tools,
        Lang::En,
        Some(&bytes),
    )
        .expect("the bytes are indexed");
    let (from_file, _, _, _) = process(
        &img,
        &thumbs,
        photocat_core::derive::Profile::default(),
        &tools,
        Lang::En,
        None,
    )
        .expect("the file is indexed");
    assert_eq!(from_bytes.sha256, from_file.sha256);
    assert_eq!((from_bytes.width, from_bytes.height), (30, 20));
    assert_eq!(from_bytes.dhash, from_file.dhash);
    assert_eq!(from_bytes.sharpness, from_file.sharpness);
    assert_eq!(from_bytes.thumb, from_file.thumb);
    assert_eq!(from_bytes.taken_at, from_file.taken_at);
}

/// M32.1: a photo larger than one worker's share of the budget keeps the streaming path, and
/// the report counts it instead of pretending the run read each file once.
#[test]
fn a_photo_over_one_workers_share_is_read_twice() {
    let (img, bytes) = fixture("big");
    let thumbs = img.parent().expect("the fixture's folder").join("thumbs");
    let tiny = budget(1, 1);
    assert!(bytes.len() as u64 > tiny.mem_limit(), "the fixture is larger than the share");
    let item = index_one(
        &img,
        bytes.len() as i64,
        "image",
        &tiny,
        &thumbs,
        photocat_core::derive::Profile::default(),
        &photocat_core::tools::Tools::default(),
        Lang::En,
    )
    .expect("the file is indexed");
    assert!(
        item.read_twice,
        "a file above the share is read the streaming way"
    );
    assert!(item.soft.is_none(), "the file indexes cleanly either way");
    assert!(item.video.is_none(), "a photo has no video steps");
    let row = item.row;
    assert_eq!(row.sha256, photocat_core::derive::sha256_bytes(&bytes));
    assert_eq!((row.width, row.height), (30, 20));
}

/// M32.2: the phase is over when the writer says so — the rows of the phase are in the file while
/// the channel is still open, so the next phase starts on a catalogue that already shows everything
/// the previous one found.
#[test]
fn a_flush_commits_the_phase() {
    let path = temp_db("flush");
    let (tx, rx) = mpsc::channel();
    let (run, finish, ready) = start_writer(&path);
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            write_batches(
                &path,
                rx,
                Batch {
                    rows: 1000,
                    every: Duration::from_secs(30),
                },
                mark(),
                run,
                finish,
            )
        })
    };
    tx.send(Msg::Row(row("/photo.jpg"))).unwrap();
    // The batch is far from full and its timer is 30 s away: only the flush can commit it.
    let (ack, wait) = mpsc::channel();
    tx.send(Msg::Flush(ack)).unwrap();
    wait.recv_timeout(Duration::from_secs(5))
        .expect("the writer answers the flush");
    assert_eq!(
        count_rows(&path),
        1,
        "the photo is in the catalogue before the videos start"
    );
    tx.send(Msg::Row(row("/video.mp4"))).unwrap();
    drop(tx);
    ready.send(()).unwrap();
    assert_eq!(writer.join().unwrap().unwrap().indexed, 2);
    assert_eq!(count_rows(&path), 2);
}

/// M32.2: a folder is indexed photos first and videos second, and the report carries both phases
/// with their own counters.
#[test]
fn the_phases_are_photos_then_videos() {
    let dir = std::env::temp_dir().join(format!("photocat-index-phases-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    for i in 0..3u8 {
        let img = dir.join(format!("photo{i}.png"));
        if !img.exists() {
            image::RgbImage::from_pixel(30, 20, image::Rgb([i, 8, 9]))
                .save(&img)
                .expect("the fixture");
        }
    }
    // A file the index accepts as a video that no program can decode: it still reaches the
    // catalogue, without a cover frame (the soft error of M4).
    let video = dir.join("clip.mp4");
    std::fs::write(&video, b"not a video").expect("the fixture");
    let db_path = temp_db("phases");
    let thumbs = dir.join("thumbs");
    let progress = Arc::new(photocat_data::db::Progress::default());
    let stats = super::run_with(
        &dir,
        1,
        &db_path,
        &thumbs,
        photocat_core::derive::Profile::default(),
        &photocat_core::tools::Tools::default(),
        Lang::En,
        Some(progress),
    )
    .expect("the folder is indexed");
    assert_eq!(stats.total, 4);
    let keys: Vec<&str> = stats.phases.iter().map(|p| p.key).collect();
    assert_eq!(keys, vec!["photos", "videos"], "photos first, videos second");
    assert_eq!(stats.phases[0].files, 3, "every photo belongs to the first phase");
    assert_eq!(stats.phases[1].files, 1, "the video belongs to the second");
    let conn = db::open(&db_path).expect("the database opens");
    let photos: i64 = conn
        .query_row("SELECT COUNT(*) FROM files WHERE kind=1", [], |r| r.get(0))
        .expect("the photos are counted");
    let videos: i64 = conn
        .query_row("SELECT COUNT(*) FROM files WHERE kind=2", [], |r| r.get(0))
        .expect("the videos are counted");
    assert_eq!((photos, videos), (3, 1), "both phases reach the catalogue");
    let report = stats.to_string();
    assert!(report.contains("Photos: 3 files"), "{report}");
    assert!(report.contains("Videos: 1 file"), "{report}");
}

/// M40.1: the pass takes the readers it is given, runs them, and says in the diagnostics that the
/// number was forced — the one thing that makes “3 of 12” measurable on a machine nobody sits at.
#[test]
fn the_readers_can_be_forced_and_the_diagnostics_say_so() {
    let dir = std::env::temp_dir().join(format!("photocat-index-readers-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    for i in 0..2u8 {
        let img = dir.join(format!("photo{i}.png"));
        if !img.exists() {
            image::RgbImage::from_pixel(30, 20, image::Rgb([i, 3, 9]))
                .save(&img)
                .expect("the fixture");
        }
    }
    let db_path = temp_db("readers");
    let thumbs = dir.join("thumbs");
    let stats = super::run_with_opts(
        &dir,
        2,
        &db_path,
        &thumbs,
        photocat_core::derive::Profile::default(),
        &photocat_core::tools::Tools::default(),
        Lang::En,
        None,
        super::Options {
            readers: Some(7),
            diagnose: true,
        },
    )
    .expect("the folder is indexed");
    let block = stats.diag.clone().expect("the pass was asked to diagnose itself");
    assert!(block.contains("readers: 7 of"), "{block}");
    assert!(block.contains("forced"), "{block}");
    assert!(block.contains("timed 2 files"), "{block}");
    assert!(block.contains("scattered"), "the second medium number: {block}");
    // The line stays one line and the block follows it: a script that reads the report keeps
    // reading one sentence.
    let report = stats.to_string();
    assert!(report.lines().count() > 1, "{report}");
    assert!(
        report.lines().next().is_some_and(|l| l.starts_with("indexed 2/2")),
        "{report}"
    );

    // A pass that was not asked for the diagnostics keeps its one line.
    let quiet = super::run_with(
        &dir,
        2,
        &db_path,
        &thumbs,
        photocat_core::derive::Profile::default(),
        &photocat_core::tools::Tools::default(),
        Lang::En,
        None,
    )
    .expect("the folder is indexed again");
    assert!(quiet.diag.is_none(), "the block is opt-in");
    assert_eq!(quiet.to_string().lines().count(), 1);
}

/// M32.5: a catalogue whose hashes came from another algorithm is read again once — two hash
/// spaces in one duplicate scan would be a quiet lie — and the report says so. The marker is stored
/// with the run, so the next pass trusts the rows.
#[test]
fn a_catalogue_of_another_algorithm_is_read_again() {
    let dir = std::env::temp_dir().join(format!("photocat-index-algo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    let img = dir.join("photo.png");
    if !img.exists() {
        image::RgbImage::from_pixel(30, 20, image::Rgb([4, 5, 6]))
            .save(&img)
            .expect("the fixture");
    }
    let db_path = temp_db("algo");
    // The previews live outside the folder that is indexed, or the next run finds them there.
    let thumbs = std::env::temp_dir().join(format!("photocat-index-algo-thumbs-{}", std::process::id()));
    let tools = photocat_core::tools::Tools::default();
    let first = super::run_with(&dir, 1, &db_path, &thumbs, photocat_core::derive::Profile::default(), &tools, Lang::En, None)
        .expect("the folder is indexed");
    assert!(!first.rehashed, "a fresh catalogue has nothing to re-read");
    // The same folder, but the catalogue was written by another build's hashes.
    {
        let conn = db::open(&db_path).expect("the database opens");
        db::set_setting(&conn, super::HASH_ALGO_KEY, "another-build").expect("the marker is stored");
    }
    let second = super::run_with(&dir, 1, &db_path, &thumbs, photocat_core::derive::Profile::default(), &tools, Lang::En, None)
        .expect("the folder is indexed again");
    assert!(second.rehashed, "the row was written by another algorithm");
    assert_eq!(second.skipped, 0, "every file is read again, not skipped by size and time");
    assert_eq!(second.indexed, 1);
    assert!(second.to_string().contains("the hashes changed"), "{second}");
    let third = super::run_with(&dir, 1, &db_path, &thumbs, photocat_core::derive::Profile::default(), &tools, Lang::En, None)
        .expect("the folder is indexed a third time");
    assert!(!third.rehashed, "the marker now names this build's algorithm");
    assert_eq!(third.skipped, 1, "and the rows are trusted again");
}

/// M32.3: the medium of the folder is measured once, stored with its moment, and the next pass reads
/// the stored number instead of touching the disk again — and the report carries it either way.
#[test]
fn the_medium_is_measured_once() {
    let dir = std::env::temp_dir().join(format!("photocat-index-medium-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    let img = dir.join("photo.png");
    if !img.exists() {
        image::RgbImage::from_pixel(30, 20, image::Rgb([1, 2, 3]))
            .save(&img)
            .expect("the fixture");
    }
    let db_path = temp_db("medium");
    let thumbs = std::env::temp_dir()
        .join(format!("photocat-index-medium-thumbs-{}", std::process::id()));
    let tools = photocat_core::tools::Tools::default();
    let first = super::run_with(&dir, 1, &db_path, &thumbs, photocat_core::derive::Profile::default(), &tools, Lang::En, None)
        .expect("the folder is indexed");
    let (reading, readers) = first.medium.expect("a folder with a file can be measured");
    assert!(reading.bytes > 0 && readers >= 1);
    assert!(
        first.to_string().contains("the medium reads"),
        "the report says how fast the folder came: {first}"
    );
    assert!(
        db::get_setting(&db::open(&db_path).expect("the database opens"), &format!("media:{path}", path = dir.canonicalize().expect("the folder").display())).is_some(),
        "the reading is stored with its moment for the next pass"
    );
    let second = super::run_with(&dir, 1, &db_path, &thumbs, photocat_core::derive::Profile::default(), &tools, Lang::En, None)
        .expect("the folder is indexed again");
    let (again, _) = second.medium.expect("the stored reading answers");
    assert_eq!(
        again.bytes, reading.bytes,
        "the second pass used the stored reading, not a new probe"
    );
}

#[test]
fn an_unchanged_file_is_skipped() {
    assert!(can_skip(Some(&e()), 10, 100, "image"));
}

#[test]
fn a_changed_size_or_time_is_reread() {
    assert!(!can_skip(Some(&e()), 11, 100, "image"));
    assert!(!can_skip(Some(&e()), 10, 101, "image"));
    assert!(!can_skip(None, 10, 100, "image"));
}

#[test]
fn a_video_without_a_cover_or_duration_is_reread() {
    let mut v = e();
    v.kind = "video".into();
    v.thumb = false;
    assert!(!can_skip(Some(&v), 10, 100, "video"));
    v.thumb = true;
    v.duration = false;
    assert!(!can_skip(Some(&v), 10, 100, "video"));
    v.duration = true;
    assert!(can_skip(Some(&v), 10, 100, "video"));
}

// M29.1: the writing thread commits in batches, so the database is writable during a run and a
// power cut costs a batch. The three tests below are the three promises of that rule.

/// A fresh database per test: the file name carries the process, and nothing is deleted
/// (the archive guard of `check.sh` allows no `fs::remove_*` in a production source).
fn temp_db(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "photocat-index-batch-{name}-{}.db",
        std::process::id()
    ))
}

fn row(path: &str) -> FileRow {
    FileRow {
        id: 0,
        path: path.into(),
        size: 1,
        mtime: 1,
        sha256: "0".repeat(64),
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
    }
}

fn count_rows(db_path: &Path) -> i64 {
    let conn = db::open(db_path).expect("the database opens");
    conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
        .expect("the rows are counted")
}

/// The mark the writer carries here: a run that started over `/archive` (M29.6).
fn mark() -> db::RunMark {
    db::RunMark {
        started: "2026-11-30T12:00:00+00:00".into(),
        root: "/archive".into(),
        count: 0,
    }
}

/// The counter of the files the pool has finished with.
fn done() -> Arc<AtomicUsize> {
    Arc::new(AtomicUsize::new(0))
}

/// The row and the report the writer finishes with (M31.1), and the signal that the pool is
/// done: the writer waits for it before it builds the report.
fn start_writer(path: &Path) -> (db::runs::Run, WriterFinish, mpsc::Sender<()>) {
    let run = db::runs::Run::start(
        path,
        db::runs::Start {
            kind: "index",
            root: Some("/archive"),
            media: Some("photo+video"),
            threads: 1,
            lang: Lang::En,
        },
    )
    .expect("the row of the run starts");
    let (ready_tx, ready) = mpsc::channel();
    (
        run,
        WriterFinish {
            t0: Instant::now(),
            total: 0,
            lang: Lang::En,
            progress: None,
            phases: Arc::default(),
            ready,
            done: done(),
            bytes: Arc::new(AtomicI64::new(0)),
            errors: Arc::new(AtomicUsize::new(0)),
            skipped: Arc::new(AtomicUsize::new(0)),
            streamed: Arc::new(AtomicUsize::new(0)),
        },
        ready_tx,
    )
}

#[test]
fn a_batch_is_committed_before_the_run_ends() {
    let path = temp_db("lands");
    let (tx, rx) = mpsc::channel();
    let (run, finish, ready) = start_writer(&path);
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            write_batches(
                &path,
                rx,
                Batch {
                    rows: 1000,
                    every: Duration::from_millis(50),
                },
                mark(),
                run,
                finish,
            )
        })
    };
    tx.send(Msg::Row(row("/a.jpg"))).unwrap();
    tx.send(Msg::Row(row("/b.jpg"))).unwrap();
    // The timer alone commits them: the pool is still running and the channel is still open.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(count_rows(&path), 2, "the rows are readable during the run");
    drop(tx);
    ready.send(()).unwrap();
    assert_eq!(writer.join().unwrap().unwrap().indexed, 2);
}

#[test]
fn a_second_connection_writes_between_batches() {
    let path = temp_db("waits");
    let (tx, rx) = mpsc::channel();
    let feeder = std::thread::spawn(move || {
        for i in 0..60 {
            std::thread::sleep(Duration::from_millis(5));
            if tx.send(Msg::Row(row(&format!("/f{i}.jpg")))).is_err() {
                break;
            }
        }
    });
    let (run, finish, ready) = start_writer(&path);
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            write_batches(
                &path,
                rx,
                Batch {
                    rows: 1000,
                    every: Duration::from_millis(20),
                },
                mark(),
                run,
                finish,
            )
        })
    };
    // The owner saving a name while the run goes: the same write, from another connection.
    let mut slowest = Duration::ZERO;
    let mut written = 0usize;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(10));
        let conn = db::open(&path).expect("a second connection opens");
        let t0 = Instant::now();
        written += conn
            .execute("UPDATE files SET decision='keep' WHERE path LIKE '/f%'", [])
            .expect("the write is not refused with 'database is locked'");
        slowest = slowest.max(t0.elapsed());
    }
    feeder.join().unwrap();
    ready.send(()).unwrap();
    writer.join().unwrap().unwrap();
    assert!(written > 0, "the write lands on the rows that were committed");
    assert!(
        slowest < Duration::from_secs(2),
        "the write waits out one batch, not the run: {slowest:?}"
    );
}

#[test]
fn a_stopped_run_keeps_the_rows_it_committed() {
    let path = temp_db("stop");
    let (tx, rx) = mpsc::channel();
    let (run, finish, ready) = start_writer(&path);
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            write_batches(
                &path,
                rx,
                Batch {
                    rows: 1000,
                    every: Duration::from_millis(20),
                },
                mark(),
                run,
                finish,
            )
        })
    };
    tx.send(Msg::Row(row("/a.jpg"))).unwrap();
    tx.send(Msg::Row(row("/b.jpg"))).unwrap();
    std::thread::sleep(Duration::from_millis(120));
    // "Stop": the pool sends nothing more and the channel closes.
    drop(tx);
    ready.send(()).unwrap();
    assert_eq!(writer.join().unwrap().unwrap().indexed, 2);
    assert_eq!(count_rows(&path), 2, "the committed batches survive a stop");
}

/// M29.6: a run that ends — complete or stopped — takes the mark away. `run` calls this on both
/// paths, right after the writer joined.
#[test]
fn the_mark_leaves_when_the_run_is_over() {
    let path = temp_db("over");
    let mark = mark();
    {
        let conn = db::open(&path).expect("the database opens");
        mark.save(&conn).unwrap();
        assert_eq!(db::RunMark::load(&conn), Some(mark.clone()));
    }
    super::clear_mark(&path);
    let conn = db::open(&path).expect("the database opens");
    assert!(
        db::RunMark::load(&conn).is_none(),
        "a finished run leaves nothing for the next window to report"
    );
}

/// M29.6: the writer moves the count of the mark with the batch it commits, and a resumed run
/// that writes no rows still moves it — so what a killed run leaves says how far it got.
#[test]
fn the_mark_counts_the_files_the_writer_finished() {
    let path = temp_db("mark");
    let (tx, rx) = mpsc::channel();
    let done = done();
    let (run, mut finish, ready) = start_writer(&path);
    finish.done = done.clone();
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            write_batches(
                &path,
                rx,
                Batch {
                    rows: 1000,
                    every: Duration::from_millis(20),
                },
                mark(),
                run,
                finish,
            )
        })
    };
    // Two files finished, one row for them: the commit carries the count.
    done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    tx.send(Msg::Row(row("/a.jpg"))).unwrap();
    done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(120));
    let conn = db::open(&path).expect("the database opens during the run");
    let seen = db::RunMark::load(&conn).expect("the run left its mark");
    assert_eq!(seen.count, 2, "the mark names the files the commit covered");
    assert_eq!(seen.root, "/archive");
    assert!(!seen.started.is_empty(), "the start time is in the mark");
    // A resumed run finishes files without writing rows: the timer moves the mark on its own.
    // The wait covers `HAND_OVER` (250 ms), the pause the writer keeps after a commit.
    done.fetch_add(3, std::sync::atomic::Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        db::RunMark::load(&conn).expect("the mark stays").count,
        5,
        "the count follows the finished files, not only the rows"
    );
    drop(tx);
    ready.send(()).unwrap();
    writer.join().unwrap().unwrap();
}