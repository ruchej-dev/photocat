//! M29.5: a crash never leaves a half-file.
//!
//! Every file the app creates — a preview, a video cover, a face crop, a showcase copy, an export
//! copy — is written into `<name>.part` beside the target and renamed into place once it is whole.
//! So a killed run leaves either nothing or a complete file, and the next pass removes the parts.
//!
//! A real process is needed: the test freezes the run with `SIGSTOP` at the moment a `.part`
//! appears (there is no portable way to stop a process, so the file is POSIX-only — the mechanism
//! itself, `atomic::commit_part`, is covered by its own unit tests on every platform), looks at
//! what a crash would leave, then kills it. Everything in the target must be whole, the source
//! tree must be identical, and the next run must finish the job without a single `.part` left.

#![cfg(unix)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Copies per run. Enough that the kill meets one of them, small enough not to weigh on the suite.
const FILES: usize = 8;

fn temp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "photocat-m295-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a temp folder");
    p
}

/// The tree and the database the runs share: an archive of distinct PNGs, a cache and an out
/// folder beside them.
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

    /// A photo close to 12 MB: the copy of one takes a few milliseconds, which is the window the
    /// stop has to land in. A gradient compresses to nothing, so the pixels are noise.
    fn fixture(path: &Path, seed: u32) {
        let img = image::RgbImage::from_fn(2000, 2000, |x, y| {
            let n = (x ^ seed.wrapping_mul(0x9e37))
                .wrapping_mul(2_654_435_761)
                .wrapping_add(y.wrapping_mul(40_503))
                ^ seed.wrapping_mul(0x85eb_ca6b);
            image::Rgb([(n & 0xff) as u8, ((n >> 8) & 0xff) as u8, ((n >> 16) & 0xff) as u8])
        });
        img.save(path).expect("the fixture is encoded");
    }

    fn fill_archive(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for i in 0..FILES {
            let p = self.archive.join(format!("p{i:03}.png"));
            Self::fixture(&p, i as u32 + 1);
            out.push(p);
        }
        out
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_photocat"));
        cmd.env("PHOTOCAT_CACHE", &self.cache)
            .env("LC_ALL", "C")
            .env("LANG", "C");
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        let out = self
            .command()
            .args(args)
            .arg("--db")
            .arg(&self.db)
            .output()
            .expect("the binary runs");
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
    out
}

fn parts_under(dir: &Path) -> Vec<PathBuf> {
    files_under(dir)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "part"))
        .collect()
}

/// The content of every file under `dir` is what a copy is compared by: an export renames what
/// it copies, so the name says nothing.
fn sha(path: &Path) -> String {
    photocat_core::derive::sha256_file(path).expect("the file is readable")
}

/// A source file as the crash must find it afterwards.
struct Snapshot {
    path: PathBuf,
    size: u64,
    mtime: std::time::SystemTime,
    sha: String,
}

fn snapshot(paths: &[PathBuf]) -> Vec<Snapshot> {
    paths
        .iter()
        .map(|p| {
            let md = std::fs::metadata(p).expect("the source is there");
            Snapshot {
                path: p.clone(),
                size: md.len(),
                mtime: md.modified().expect("a modification time"),
                sha: sha(p),
            }
        })
        .collect()
}

fn assert_sources_untouched(before: &[Snapshot]) {
    for s in before {
        let md = std::fs::metadata(&s.path).expect("the source is still there");
        assert_eq!(md.len(), s.size, "the size changed: {}", s.path.display());
        assert_eq!(
            md.modified().expect("a modification time"),
            s.mtime,
            "the mtime changed: {}",
            s.path.display()
        );
        assert_eq!(sha(&s.path), s.sha, "the content changed: {}", s.path.display());
    }
}

fn signal(pid: u32, sig: &str) {
    let _ = Command::new("kill")
        .args([sig, &pid.to_string()])
        .status();
}

/// Wait until the run is copying one file, freeze it there and return the parts it had opened.
///
/// Without the freeze this would be a race; with it the state the crash would leave is exactly the
/// state on disk at the moment of the kill.
fn catch_a_copy(child: &mut Child, out: &Path) -> Vec<PathBuf> {
    let deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait().expect("the child is polled") {
            panic!("the run ended ({status}) before a copy was caught — the files are too small");
        }
        if !parts_under(out).is_empty() {
            signal(child.id(), "-STOP");
            let parts = parts_under(out);
            if !parts.is_empty() {
                return parts;
            }
            signal(child.id(), "-CONT");
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("no `<name>.part` was seen in {}: a copy must go through a part file", out.display());
}

/// Nothing under `out` may be a piece of a file: a complete name is a whole copy, a `.part` is the
/// one being written, and a truncated name is the defect this task fixes.
fn assert_no_half_file(out: &Path, sources: &[Snapshot]) {
    let whole: HashMap<&str, &Snapshot> =
        sources.iter().map(|s| (s.sha.as_str(), s)).collect();
    for p in files_under(out) {
        if p.extension().is_some_and(|e| e == "part") {
            continue;
        }
        let content = sha(&p);
        let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        let matches = whole
            .get(content.as_str())
            .is_some_and(|s| s.size == size);
        assert!(
            matches,
            "a half-written file under its final name: {} ({} bytes)",
            p.display(),
            size
        );
    }
}

/// The whole run finished: every source has exactly one copy and no part is left.
fn assert_finished(out: &Path, sources: &[Snapshot]) {
    assert!(
        parts_under(out).is_empty(),
        "a finished run leaves no part: {:?}",
        parts_under(out)
    );
    let copies = files_under(out);
    assert_eq!(copies.len(), sources.len(), "one copy per source");
    let hashes: HashMap<String, usize> = copies
        .iter()
        .map(|p| (sha(p), 1))
        .fold(HashMap::new(), |mut acc, (k, n)| {
            *acc.entry(k).or_insert(0) += n;
            acc
        });
    for s in sources {
        assert_eq!(
            hashes.get(&s.sha),
            Some(&1),
            "exactly one copy of {}: {:?}",
            s.path.display(),
            hashes
        );
    }
}

#[test]
fn a_killed_showcase_copy_leaves_no_half_file() {
    let tree = Tree::new("organize");
    let sources = tree.fill_archive();
    let before = snapshot(&sources);
    tree.run(&["index", tree.archive.to_str().expect("a path")]);
    let out = tree.base.join("showcase");

    let mut child = tree
        .command()
        .args(["organize", "--copy", "--apply", "--out"])
        .arg(&out)
        .arg("--db")
        .arg(&tree.db)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the binary starts");
    let parts = catch_a_copy(&mut child, &out);
    assert!(!parts.is_empty(), "the run was caught mid-copy");

    // The freeze is the crash: what is on disk now is what a power cut would leave.
    assert_no_half_file(&out, &before);
    signal(child.id(), "-KILL");
    let _ = child.wait();
    assert_sources_untouched(&before);

    // The next pass removes the leftover parts and finishes the job.
    tree.run(&["organize", "--copy", "--apply", "--out", out.to_str().expect("a path")]);
    assert_finished(&out, &before);
    assert_sources_untouched(&before);
    let _ = std::fs::remove_dir_all(&tree.base);
}

#[test]
fn a_killed_export_copy_leaves_no_half_file() {
    let tree = Tree::new("export");
    let sources = tree.fill_archive();
    let before = snapshot(&sources);
    tree.run(&["index", tree.archive.to_str().expect("a path")]);

    // An album of every indexed file; the export copies it with the position in the name.
    tree.run(&["albums", "new", "--name", "Crash test"]);
    let album = {
        let conn = rusqlite::Connection::open(&tree.db).expect("the database opens");
        conn.query_row("SELECT MAX(id) FROM albums", [], |r| r.get::<_, i64>(0))
            .expect("the album row")
    };
    let mut add = vec!["albums".to_string(), "add".to_string(), "--id".to_string(), album.to_string()];
    add.extend(sources.iter().map(|p| p.to_string_lossy().to_string()));
    let add: Vec<&str> = add.iter().map(String::as_str).collect();
    tree.run(&add);

    let out = tree.base.join("exported");
    std::fs::create_dir_all(&out).expect("the export target exists: the export creates no folder");
    let album_id = album.to_string();
    let out_arg = out.to_string_lossy().to_string();
    let mut child = tree
        .command()
        .args(["export", "--album", &album_id, "--out", &out_arg, "--apply", "--db"])
        .arg(&tree.db)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the binary starts");
    let parts = catch_a_copy(&mut child, &out);
    assert!(!parts.is_empty(), "the run was caught mid-copy");
    assert_no_half_file(&out, &before);
    signal(child.id(), "-KILL");
    let _ = child.wait();
    assert_sources_untouched(&before);

    // The second run sweeps the parts, copies what is missing and leaves the whole files alone.
    tree.run(&["export", "--album", &album_id, "--out", &out_arg, "--apply"]);
    assert_finished(&out, &before);
    assert_sources_untouched(&before);
    let _ = std::fs::remove_dir_all(&tree.base);
}
