//! M29.1: an index run that is killed mid-way keeps the rows it had committed, and the next run
//! treats them as unchanged instead of decoding those files a second time.
//!
//! M29.6: the same kill leaves the mark of the run in `settings` — the folder, the started time and
//! the count — and the next run that ends takes it away. That is the test of the window's line
//! "the last pass was interrupted after N files".
//!
//! A real process is needed — `SIGKILL` cannot be delivered in-process — so the test starts the
//! binary and kills it as soon as a batch has landed in the database file.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The tree: 100 copies of one 2000 px PNG. The run takes about a second — ten times the polling
/// window — so the kill finds it running, and the folder stays at ~19 MB.
const FILES: usize = 100;

/// Rows that must be in the file before the kill: one batch of the overridden 50-a-second rate.
const BATCH: i64 = 10;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("photocat-m291-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a temp folder");
    p
}

/// The index call both runs share. The first one commits 50 batches a second, so that the kill
/// meets committed rows and not one transaction for the whole run (M29.1).
fn index(archive: &Path, cache: &Path, db: &Path, batch_hz: Option<u32>) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_photocat"));
    cmd.arg("index")
        .arg(archive)
        .arg("--db")
        .arg(db)
        .env("PHOTOCAT_CACHE", cache)
        // The report line is asserted, so the language is pinned instead of detected.
        .env("LC_ALL", "C")
        .env("LANG", "C");
    if let Some(hz) = batch_hz {
        cmd.env("PHOTOCAT_INDEX_BATCH_HZ", hz.to_string());
    }
    cmd
}

/// Nothing of ours is called here: the file is read the way it is left on disk after a crash.
fn rows(db: &Path) -> i64 {
    let Ok(conn) = rusqlite::Connection::open(db) else {
        return -1;
    };
    conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
        .unwrap_or(-1)
}

fn count_after(report: &str, label: &str) -> usize {
    let at = report
        .find(label)
        .unwrap_or_else(|| panic!("no '{label}' in the report: {report}"))
        + label.len();
    report[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or_else(|_| panic!("no number after '{label}' in the report: {report}"))
}

/// The end of the process, not a request: the point is that nothing gets a chance to clean up.
#[cfg(unix)]
fn kill(pid: u32) {
    let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
}

#[cfg(windows)]
fn kill(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .status();
}

#[test]
fn a_killed_run_keeps_the_batch_it_committed() {
    let base = temp_dir("killed");
    let archive = base.join("archive");
    let cache = base.join("cache");
    std::fs::create_dir_all(&archive).expect("the archive folder");
    std::fs::create_dir_all(&cache).expect("the cache folder");
    let fixture = base.join("one.png");
    let img = image::RgbImage::from_fn(2000, 2000, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8])
    });
    img.save(&fixture).expect("the fixture is encoded");
    for i in 0..FILES {
        std::fs::copy(&fixture, archive.join(format!("p{i:04}.png"))).expect("the fixture is copied");
    }
    let db = cache.join("photocat.db");

    let mut child = index(&archive, &cache, &db, Some(50))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the binary starts");

    // Kill as soon as a batch has landed: the run must still be going at that moment.
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut committed = 0;
    while Instant::now() < deadline {
        committed = rows(&db);
        if committed >= BATCH {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        committed >= BATCH,
        "no batch was committed before the kill: {committed} rows"
    );
    let running = child.try_wait().expect("the child is polled").is_none();
    kill(child.id());
    let _ = child.wait();
    assert!(running, "the run ended before the kill: index more files");

    // What the crash left: a readable file and the committed rows, nothing half-written.
    let (verdict, kept) = {
        let conn = rusqlite::Connection::open(&db).expect("the file opens after the kill");
        let verdict: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .expect("integrity_check answers");
        let kept: i64 = conn
            .query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
            .expect("the rows are counted");
        (verdict, kept)
    };
    assert_eq!(verdict, "ok", "the database is consistent after the kill");
    assert!(kept >= BATCH, "the committed rows survived: {kept}");
    assert!(
        (kept as usize) < FILES,
        "the run was interrupted by the kill, but {kept} of {FILES} rows are in"
    );
    // M29.6: the dead run left its mark — the folder, the started time and the count of files it
    // had finished with — so a window opened on this database can say what happened.
    let mark = {
        let conn = rusqlite::Connection::open(&db).expect("the file opens after the kill");
        photocat_data::db::RunMark::load(&conn).expect("the dead run left a mark")
    };
    let root = std::fs::canonicalize(&archive).expect("the archive reads back");
    assert_eq!(mark.root, root.display().to_string(), "the mark names the folder");
    assert!(
        !mark.started.is_empty(),
        "the mark names the moment the run started: {mark:?}"
    );
    assert!(
        mark.count >= kept as u64,
        "the mark counts the finished files, not fewer than the rows that landed: {mark:?} against {kept}"
    );

    // M31.1: the killed run left its row, and the row says `interrupted` — not a half-written
    // report and not nothing.
    let (outcome, finished_at): (String, Option<String>) = {
        let conn = rusqlite::Connection::open(&db).expect("the file opens after the kill");
        conn.query_row(
            "SELECT outcome, finished_at FROM runs ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("the dead run left a row")
    };
    assert_eq!(outcome, "interrupted", "a killed run is not a finished one");
    assert!(finished_at.is_none(), "the interrupted row has no end time");

    // The next run finishes the job and does not decode the rows the kill kept.
    let out = index(&archive, &cache, &db, None)
        .output()
        .expect("the second run finishes");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        out.status.success(),
        "the second run fails: {text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let indexed = count_after(&text, "indexed ");
    let unchanged = count_after(&text, "unchanged ");
    assert_eq!(
        unchanged as i64, kept,
        "the kept rows are skipped, not decoded again: {text}"
    );
    assert_eq!(indexed + unchanged, FILES, "the run completes: {text}");
    // M31.1: the run that finished wrote its report in the same commit as its last batch, and
    // the line is the one the CLI printed.
    let (outcome, detail, phases): (String, String, String) = {
        let conn = rusqlite::Connection::open(&db).expect("the file opens after the run");
        conn.query_row(
            "SELECT outcome, detail, phases FROM runs ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .expect("the finished run wrote its row")
    };
    assert_eq!(outcome, "done", "the run ended whole");
    assert_eq!(detail, text.trim(), "the row carries the printed line");
    for step in ["walk", "process", "write"] {
        assert!(
            phases.contains(&format!("\"{step}\":")),
            "the phases name {step}: {phases}"
        );
    }
    // M29.6: a run that ended — this one, and every run that was stopped — takes its mark with it,
    // so the next window stays quiet.
    assert!(
        photocat_data::db::RunMark::load(
            &rusqlite::Connection::open(&db).expect("the file opens after the run")
        )
        .is_none(),
        "the finished run left its mark behind"
    );

    let _ = std::fs::remove_dir_all(&base);
}

/// The acceptance of M29.1 on a real archive: while `index` writes, another connection saves a
/// decision and is never refused, and the longest wait is one batch, not the run.
///
/// ```text
/// PHOTOCAT_BENCH_CORPUS="~/Documents/nasty/mail_media/Фотографии с телефона" \
///   cargo test --release --test index_batches -- --ignored --nocapture the_wait_of_a_second_connection
/// ```
#[test]
#[ignore = "measurement: needs PHOTOCAT_BENCH_CORPUS and a release build"]
fn the_wait_of_a_second_connection_is_one_batch() {
    let Ok(corpus) = std::env::var("PHOTOCAT_BENCH_CORPUS") else {
        return;
    };
    let corpus = std::path::PathBuf::from(shellexpand_home(&corpus));
    let base = temp_dir("wait");
    let cache = base.join("cache");
    std::fs::create_dir_all(&cache).expect("the cache folder");
    let db = cache.join("photocat.db");
    let mut child = index(&corpus, &cache, &db, None)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the binary starts");

    // The owner's press in the window: a decision on a real row, from its own connection.
    let mut slowest = Duration::ZERO;
    let mut writes = 0usize;
    let mut target: Option<i64> = None;
    let mut finished = false;
    while !finished {
        finished = child.try_wait().expect("the child is polled").is_some();
        let Ok(conn) = rusqlite::Connection::open(&db) else {
            continue;
        };
        // `db::open` gives every connection of the app this setting; the probe matches it.
        conn.busy_timeout(Duration::from_secs(5)).expect("a timeout");
        // One row, chosen once: the same decision saved again and again is what the window does.
        if target.is_none() {
            target = conn
                .query_row("SELECT MAX(id) FROM files", [], |r| r.get(0))
                .ok()
                .flatten();
        }
        let Some(id) = target else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let t0 = Instant::now();
        if let Ok(1) = conn.execute("UPDATE files SET decision='keep' WHERE id=?1", [id]) {
            slowest = slowest.max(t0.elapsed());
            writes += 1;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.wait();
    let marked: i64 = rusqlite::Connection::open(&db)
        .expect("the file opens")
        .query_row("SELECT COUNT(*) FROM files WHERE decision='keep'", [], |r| r.get(0))
        .expect("the decision is counted");
    println!("the second connection wrote {writes} times, the longest wait {slowest:?}, marked {marked}");
    assert!(writes > 0, "the run was too short to write during it");
    assert_eq!(marked, 1, "the decision is written once, not once per loop");
    assert!(
        slowest < Duration::from_secs(2),
        "the wait is one batch, not the run: {slowest:?}"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// `~` is not expanded by a shell in an env var read by the test.
fn shellexpand_home(path: &str) -> String {
    match path.strip_prefix("~/") {
        Some(rest) if std::env::var_os("HOME").is_some() => {
            format!("{}/{rest}", std::env::var("HOME").unwrap_or_default())
        }
        _ => path.to_string(),
    }
}
