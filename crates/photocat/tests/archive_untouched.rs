//! M29.7: the archive is only read — the dynamic half of the rule `check.sh` states statically.
//!
//! §1 of `AGENTS.md` says the originals are untouchable, and until now that promise rested on a
//! grep: no `remove_file`, no `rename` outside the cache. This runs the app over a real tree and
//! compares every path, size, mtime and sha256 afterwards, folder mtimes included (a `.part` that
//! was created and removed beside an original changes the mtime of the folder it was in), and it
//! fails on any `.part` or `.tmp` left anywhere under the tree.
//!
//! The weights are 217.5 MiB of CLIP and 182.4 MiB of faces; a test cannot ship them, so the two
//! passes are stubbed: their planning forms (`embed --retag`, `faces --dry-run`) need no weights,
//! and the full runs are started too. A pass that finds no model must refuse by naming the folder
//! of the weights it lacks — not by crashing, and never by writing into the archive.
//!
//! The second test is the M29.1 scenario again: the run is `SIGKILL`ed at a random point, and the
//! archive must come back exactly as it was, with no half-file beside an original and no part left
//! once the next pass has swept the cache.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Files in the tree of the first test: enough to walk three folders, small enough for a second.
const SMALL: usize = 24;

/// Files in the tree of the kill test: the run has to last long enough to be hit mid-way.
const KILLED: usize = 120;

fn temp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("photocat-m297-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a temp folder");
    p
}

/// An archive, the cache beside it and the database inside the cache: nothing of the run may land
/// anywhere but the cache.
struct Tree {
    base: PathBuf,
    archive: PathBuf,
    cache: PathBuf,
    db: PathBuf,
}

impl Tree {
    fn new(name: &str) -> Self {
        let base = temp_dir(name);
        let archive = base.join("archive");
        let cache = base.join("cache");
        std::fs::create_dir_all(&archive).expect("the archive folder");
        std::fs::create_dir_all(&cache).expect("the cache folder");
        let db = cache.join("photocat.db");
        Self { base, archive, cache, db }
    }

    /// A photo with its own content: two identical files would share one preview path and one
    /// sha256, and the snapshot then says less about which file was read.
    fn fixture(path: &Path, seed: u32, side: u32) {
        let img = image::RgbImage::from_fn(side, side, |x, y| {
            let n = (x ^ seed.wrapping_mul(0x9e37_79b9))
                .wrapping_mul(2_654_435_761)
                .wrapping_add(y.wrapping_mul(40_503))
                ^ seed.wrapping_mul(0x85eb_ca6b);
            image::Rgb([(n & 0xff) as u8, ((n >> 8) & 0xff) as u8, ((n >> 16) & 0xff) as u8])
        });
        img.save(path).expect("the fixture is encoded");
    }

    /// The shape of a family archive: a year, a folder inside it, files at the top, and a name with
    /// a space in it — the case where a crafted path is easiest to get wrong.
    fn fill(&self, files: usize, side: u32) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for i in 0..files {
            let dir = match i % 3 {
                0 => self.archive.join("2019"),
                1 => self.archive.join("2019").join("summer"),
                _ => self.archive.clone(),
            };
            std::fs::create_dir_all(&dir).expect("a folder of the tree");
            let name = if i == 1 {
                "a photo with a space.png".to_string()
            } else {
                format!("p{i:04}.png")
            };
            let path = dir.join(name);
            Self::fixture(&path, i as u32 + 1, side);
            out.push(path);
        }
        out
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_photocat"));
        cmd.env("PHOTOCAT_CACHE", &self.cache)
            // The language is pinned so a refusal is written in English whatever the locale of the
            // machine that runs the suite.
            .env("LC_ALL", "C")
            .env("LANG", "C");
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command()
            .args(args)
            .arg("--db")
            .arg(&self.db)
            .output()
            .expect("the binary runs")
    }

    fn run_ok(&self, args: &[&str]) -> Output {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?} failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.filter_map(|e| e.ok()) {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if ft.is_file() {
                out.push(e.path());
            }
        }
    }
    out.sort();
    out
}

/// A file the app itself would write while it works: a part of an unfinished file, or a temporary
/// of the same kind. Neither may ever appear beside an original.
fn is_part_or_tmp(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("part") || e.eq_ignore_ascii_case("tmp"))
}

/// One entry of the tree as it must come back. A folder carries its mtime too: creating and
/// removing a file inside it moves the mtime, which is how a `.part` swept after the fact is caught.
struct Entry {
    path: PathBuf,
    dir: bool,
    size: u64,
    mtime: std::time::SystemTime,
    sha: String,
}

fn snapshot(dir: &Path) -> Vec<Entry> {
    let mut paths = vec![dir.to_path_buf()];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.filter_map(|e| e.ok()) {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
                paths.push(e.path());
            } else if ft.is_file() {
                paths.push(e.path());
            }
        }
    }
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let md = std::fs::metadata(&path).expect("the tree reads back");
            let dir = md.is_dir();
            Entry {
                sha: if dir {
                    String::new()
                } else {
                    photocat_core::derive::sha256_file(&path).expect("the file is readable")
                },
                path,
                dir,
                size: md.len(),
                mtime: md.modified().expect("a modification time"),
            }
        })
        .collect()
}

/// The whole acceptance: same entries, same order, same sizes, same mtimes, same bytes, and not one
/// part or temporary beside an original.
fn assert_untouched(before: &[Entry], archive: &Path, after_what: &str) {
    let now = snapshot(archive);
    assert_eq!(
        now.len(),
        before.len(),
        "the set of files changed after {after_what}: {} entries became {}",
        before.len(),
        now.len()
    );
    for (was, is) in before.iter().zip(now.iter()) {
        assert_eq!(is.path, was.path, "a path changed after {after_what}");
        assert_eq!(
            is.dir,
            was.dir,
            "a file became a folder or the other way round after {after_what}: {}",
            was.path.display()
        );
        assert_eq!(
            is.size,
            was.size,
            "the size changed after {after_what}: {}",
            was.path.display()
        );
        assert_eq!(
            is.mtime,
            was.mtime,
            "the modification time changed after {after_what}: {}",
            was.path.display()
        );
        assert_eq!(
            is.sha,
            was.sha,
            "the content changed after {after_what}: {}",
            was.path.display()
        );
    }
    let leftovers: Vec<PathBuf> = files_under(archive)
        .into_iter()
        .filter(|p| is_part_or_tmp(p))
        .collect();
    assert!(
        leftovers.is_empty(),
        "a part or a temporary was left beside an original after {after_what}: {leftovers:?}"
    );
}

/// A pass that needs weights or an external program refuses by naming what is missing; anything
/// else is a defect this test has no business swallowing. `tesseract` is optional (AGENTS.md §8):
/// a machine without it is a legitimate refusal, not a broken pass.
fn assert_ran_or_refused(args: &[&str], out: &Output) {
    if out.status.success() {
        return;
    }
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("panicked"), "{args:?} panicked: {err}");
    assert!(
        err.contains("models") || err.contains("tesseract does not start"),
        "{args:?} failed with something other than a missing dependency: {err}"
    );
}

#[test]
fn every_pass_leaves_the_archive_as_it_was() {
    let tree = Tree::new("passes");
    tree.fill(SMALL, 400);
    let before = snapshot(&tree.archive);

    // Indexing writes previews, and the preview path is derived from the sha256 of the original —
    // the pass that touches the most files, and the one that could write beside them by mistake.
    tree.run_ok(&["index", tree.archive.to_str().expect("a path")]);
    assert_untouched(&before, &tree.archive, "index");

    // The tag pass without weights: it recomputes the tags from the vectors already in the database.
    assert_ran_or_refused(&["embed", "--retag"], &tree.run(&["embed", "--retag"]));
    assert_untouched(&before, &tree.archive, "embed --retag");

    // The plan of the text pass, and the pass itself when `tesseract` is installed.
    tree.run_ok(&["ocr", "--dry-run"]);
    assert_untouched(&before, &tree.archive, "ocr --dry-run");
    assert_ran_or_refused(&["ocr"], &tree.run(&["ocr"]));
    assert_untouched(&before, &tree.archive, "ocr");

    // The plan of the face pass without weights, and the pass itself: it is refused while the
    // 182.4 MiB are not on the disk.
    tree.run_ok(&["faces", "--dry-run"]);
    assert_untouched(&before, &tree.archive, "faces --dry-run");
    assert_ran_or_refused(&["faces"], &tree.run(&["faces"]));
    assert_untouched(&before, &tree.archive, "faces");

    // The duplicate pass reads every row and compares the hashes; it writes only the cache.
    tree.run_ok(&["dupes"]);
    assert_untouched(&before, &tree.archive, "dupes");

    // The date plan of "organize" is a dry run without `--apply`, and its target is outside the
    // archive: neither may create a single file.
    let out = tree.base.join("showcase");
    tree.run_ok(&["organize", "--out", out.to_str().expect("a path")]);
    assert_untouched(&before, &tree.archive, "organize");
    assert!(
        !out.exists() || files_under(&out).is_empty(),
        "a dry run of organize created files: {:?}",
        files_under(&out)
    );

    let _ = std::fs::remove_dir_all(&tree.base);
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

/// `None` while the file cannot be opened, the number of rows otherwise: the run is read the way a
/// second window would read it, from the file it has already committed.
fn rows(db: &Path) -> i64 {
    let Ok(conn) = rusqlite::Connection::open(db) else {
        return -1;
    };
    conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))
        .unwrap_or(-1)
}

#[test]
fn a_killed_run_leaves_the_archive_as_it_was() {
    let tree = Tree::new("killed");
    tree.fill(KILLED, 1600);
    let before = snapshot(&tree.archive);
    let db = tree.db.clone();

    let mut child = tree
        .command()
        .args(["index", tree.archive.to_str().expect("a path")])
        .arg("--db")
        .arg(&db)
        // Committed rows every 20 ms, so the kill lands mid-run and not on an empty file.
        .env("PHOTOCAT_INDEX_BATCH_HZ", "50")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the binary starts");

    // A random point of the run: the row count is read from the file, so the kill lands after a
    // batch that was really committed and before the last one.
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(7);
    let target = 1 + seed % (KILLED / 3);
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut committed = 0;
    while Instant::now() < deadline {
        committed = rows(&db);
        if committed >= target as i64 {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        committed >= target as i64,
        "no batch reached {target} rows before the kill: {committed} rows"
    );
    let running = child.try_wait().expect("the child is polled").is_none();
    kill(child.id());
    let _ = child.wait();
    assert!(running, "the run ended before the kill: index more files");

    // What the crash left: the originals exactly as they were, and not one part beside them.
    assert_untouched(&before, &tree.archive, "the kill");

    // The next pass finishes the job, sweeps the parts a killed run may have left in the cache and
    // leaves nothing behind: not beside an original, not in the cache.
    tree.run_ok(&["index", tree.archive.to_str().expect("a path")]);
    assert_untouched(&before, &tree.archive, "the second run");
    let leftovers: Vec<PathBuf> = files_under(&tree.base)
        .into_iter()
        .filter(|p| is_part_or_tmp(p))
        .collect();
    assert!(
        leftovers.is_empty(),
        "a finished run leaves no part or temporary behind: {leftovers:?}"
    );

    let _ = std::fs::remove_dir_all(&tree.base);
}

/// The same acceptance on the owner's archive: 2 230 files, 21.2 GiB, a real index run killed at a
/// random point and finished by the next one.
///
/// ```text
/// PHOTOCAT_BENCH_CORPUS="~/Documents/nasty/mail_media/Фотографии с телефона" \
///   cargo test --release --test archive_untouched -- --ignored --nocapture the_corpus_survives
/// ```
#[test]
#[ignore = "measurement: needs PHOTOCAT_BENCH_CORPUS and a release build"]
fn the_corpus_survives_a_killed_run() {
    let Ok(corpus) = std::env::var("PHOTOCAT_BENCH_CORPUS") else {
        return;
    };
    let archive = PathBuf::from(shellexpand_home(&corpus));
    assert!(archive.is_dir(), "the corpus is not there: {}", archive.display());
    let base = temp_dir("corpus");
    let cache = base.join("cache");
    std::fs::create_dir_all(&cache).expect("the cache folder");
    let db = cache.join("photocat.db");

    let t0 = Instant::now();
    let before = snapshot(&archive);
    println!(
        "the corpus: {} entries hashed in {:?}",
        before.len(),
        t0.elapsed()
    );

    let mut child = Command::new(env!("CARGO_BIN_EXE_photocat"))
        .args(["index"])
        .arg(&archive)
        .arg("--db")
        .arg(&db)
        .env("PHOTOCAT_CACHE", &cache)
        .env("PHOTOCAT_INDEX_BATCH_HZ", "10")
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the binary starts");

    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(7);
    // A third to two thirds of the archive: a point the run certainly passes and certainly does
    // not reach the end of.
    let target = 700 + seed % 800;
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut committed = 0;
    while Instant::now() < deadline {
        committed = rows(&db);
        if committed >= target as i64 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let running = child.try_wait().expect("the child is polled").is_none();
    kill(child.id());
    let _ = child.wait();
    assert!(running, "the run ended before the kill: {committed} rows");
    println!("the run was killed at {committed} rows after {:?}", t0.elapsed());

    assert_untouched(&before, &archive, "the kill");

    let out = Command::new(env!("CARGO_BIN_EXE_photocat"))
        .args(["index"])
        .arg(&archive)
        .arg("--db")
        .arg(&db)
        .env("PHOTOCAT_CACHE", &cache)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .output()
        .expect("the second run finishes");
    assert!(
        out.status.success(),
        "the second run fails: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    println!("the second run finished after {:?}: {}", t0.elapsed(), String::from_utf8_lossy(&out.stdout).trim());
    assert_untouched(&before, &archive, "the second run");
    let leftovers: Vec<PathBuf> = files_under(&base)
        .into_iter()
        .filter(|p| is_part_or_tmp(p))
        .collect();
    assert!(
        leftovers.is_empty(),
        "a finished run leaves no part or temporary behind: {leftovers:?}"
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
