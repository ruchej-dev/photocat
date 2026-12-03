//! Folder indexing: the walk, parallel processing, writes into SQLite.
//!
//! Split by subject (M32.1): `run` here, the writing thread in `writer`, the one read of a photo in
//! `photo`.

mod diag;
mod photo;
mod report;
mod writer;

#[cfg(test)]
mod tests;

use diag::{Diag, Facts};
use photo::index_one;
pub use report::{media_rate, media_sentence, probe_sentence, PhaseStats, Stats};
use writer::{Msg, Phases, WriterFinish, write_batches};

use anyhow::Result;
use photocat_core::derive;
use photocat_core::i18n;
use photocat_core::sysinfo;
use photocat_core::tools;
use photocat_data::db::{self, Progress};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The key of the setting that names the algorithm behind `files.dhash`, `files.sharpness` and
/// the previews (M32.5).
pub const HASH_ALGO_KEY: &str = "hash_algo";

/// The algorithm this build computes the hashes with. A row's hashes are only comparable with
/// another row's when both were computed the same way, so a value that differs from the stored one
/// makes the next pass re-read every file instead of trusting `path + size + mtime`.
///
/// Linux decodes a JPEG at a fraction of its pixels (M32.5, ADR 0061) and every other system
/// decodes it whole (ADR 0028), so the two produce different bits for the same photo and the value
/// names the system as well.
#[cfg(target_os = "linux")]
pub const HASH_ALGO: &str = "dct8/linux";
#[cfg(not(target_os = "linux"))]
pub const HASH_ALGO: &str = "full";

/// How long the write lock stays free after a batch (M29.1).
///
/// A commit alone frees the lock for microseconds: the next row is already queued, so the writer
/// takes it back at once and a second connection is left waiting. SQLite's busy handler retries at
/// most every 100 ms, so a shorter window is a lottery — 250 ms is several retries. The pause costs
/// the run nothing, because decoding and not writing sets the pace (measured on the corpus:
/// 57.1 s in one transaction, 56.6 s in one-second batches with it).
const HAND_OVER: Duration = Duration::from_millis(250);

/// How the writing thread commits (M29.1): `rows` rows or `every`, whichever comes first.
///
/// One transaction for the whole run held the write lock for minutes, so a name saved from the
/// window waited `busy_timeout` and failed, and a crash lost the whole run. A batch gives the lock
/// back: a second connection writes within one interval (measured on the corpus: at most 1.04 s),
/// and a power cut costs the batch being written, never the run. The interval is what that wait is
/// — 1 s keeps it under the two seconds the plan asks for — and the row limit bounds a single
/// transaction on a machine that commits slower than it indexes.
#[derive(Clone, Copy, Debug)]
pub struct Batch {
    pub rows: usize,
    pub every: Duration,
}

impl Default for Batch {
    fn default() -> Self {
        Batch {
            rows: 500,
            every: Duration::from_secs(1),
        }
    }
}

impl Batch {
    /// A commit rate instead of the row limit: `per_second` commits a second (a measurement hook).
    pub fn per_second(per_second: u32) -> Self {
        let per_second = per_second.max(1) as u64;
        Batch {
            rows: Batch::default().rows,
            // Never a zero interval: `recv_timeout(0)` would spin on an idle pool.
            every: Duration::from_millis((1000 / per_second).max(1)),
        }
    }

    /// The default, or the rate `PHOTOCAT_INDEX_BATCH_HZ` names (the cost check of M29.1).
    pub fn from_env() -> Self {
        match std::env::var("PHOTOCAT_INDEX_BATCH_HZ")
            .ok()
            .and_then(|hz| hz.parse::<u32>().ok())
        {
            Some(hz) => Batch::per_second(hz),
            None => Batch::default(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    root: &Path,
    jobs: usize,
    db_path: &Path,
    profile: derive::Profile,
    tools: &tools::Tools,
    lang: i18n::Lang,
    progress: Option<Arc<Progress>>,
) -> Result<Stats> {
    run_opts(root, jobs, db_path, profile, tools, lang, progress, Options::default())
}

/// The same pass with what the caller can decide about it (M40.1): the readers and the
/// diagnostics. Everything else stays out of the pass, so a run from the window and a run from a
/// script are the same code with a different [`Options`].
#[allow(clippy::too_many_arguments)]
pub fn run_opts(
    root: &Path,
    jobs: usize,
    db_path: &Path,
    profile: derive::Profile,
    tools: &tools::Tools,
    lang: i18n::Lang,
    progress: Option<Arc<Progress>>,
    options: Options,
) -> Result<Stats> {
    let thumbs_dir = db::cache_dir().join("thumbs");
    run_with_opts(
        root,
        jobs,
        db_path,
        &thumbs_dir,
        profile,
        tools,
        lang,
        progress,
        options,
    )
}

/// The same pass with the preview cache named by the caller: the app points it at the cache of
/// `db::cache_dir`, and a test points it at its own folder, so no test writes into the owner's.
#[allow(clippy::too_many_arguments)]
pub fn run_with(
    root: &Path,
    jobs: usize,
    db_path: &Path,
    thumbs_dir: &Path,
    profile: derive::Profile,
    tools: &tools::Tools,
    lang: i18n::Lang,
    progress: Option<Arc<Progress>>,
) -> Result<Stats> {
    run_with_opts(
        root,
        jobs,
        db_path,
        thumbs_dir,
        profile,
        tools,
        lang,
        progress,
        Options::default(),
    )
}

/// What the caller may decide about a pass (M40.1). Both fields are measurement hooks: a run from
/// the window leaves them at their defaults and is the pass of M32 exactly.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// The readers the pool starts, instead of the number the medium gives: the lever that tells
    /// one run from another on a machine that is slow for a reason nobody has measured yet.
    pub readers: Option<usize>,
    /// Print the diagnostic block and keep it in the row of the pass (M40.1).
    pub diagnose: bool,
}

/// The readers the pool of a pass has (M40.1): what the caller forced, or `PHOTOCAT_READERS`, or
/// what the medium gives out of the budget. The environment variable is there for the same reason
/// [`Batch::from_env`] is — a machine one does not sit at is measured with one word in front of a
/// command. The number is capped at [`MAX_READERS`]: more workers than that only add context
/// switches, and the memory budget still decides how many of them can hold a photo.
pub const MAX_READERS: usize = 64;

fn readers_of(options: Options, choice: usize) -> (usize, bool) {
    let forced = options.readers.or_else(|| {
        std::env::var("PHOTOCAT_READERS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|n| *n > 0)
    });
    match forced {
        Some(n) => (n.clamp(1, MAX_READERS), true),
        None => (choice.max(1), false),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_with_opts(
    root: &Path,
    jobs: usize,
    db_path: &Path,
    thumbs_dir: &Path,
    profile: derive::Profile,
    tools: &tools::Tools,
    lang: i18n::Lang,
    progress: Option<Arc<Progress>>,
    options: Options,
) -> Result<Stats> {
    let t0 = std::time::Instant::now();
    // One spelling of a path (M36.1): `canonicalize` on Windows answers with a verbatim path and
    // every row written from this walk used to carry `\\?\` — a row no folder the owner picked
    // could match, and a string the file card showed as-is.
    let root = std::fs::canonicalize(root)?;
    let root = std::path::PathBuf::from(photocat_core::path::display(&root.to_string_lossy()).into_owned());
    let thumbs_dir = thumbs_dir.to_path_buf();
    std::fs::create_dir_all(&thumbs_dir)?;
    // A killed run leaves `<name>.part` behind; it is never read as a preview and goes now (M29.5).
    photocat_core::atomic::sweep_parts(&thumbs_dir);
    // The mark of this run (M29.6): a window opened after `kill -9` reads it and tells the owner
    // what happened. It is written once the walk and the pool are ready — a run that fails before
    // that point is a failure the caller reports itself, not an interruption to guess at.
    let mark = db::RunMark::start(&root);
    // A repeated indexing does not re-read unchanged files: the key is path + size + mtime.
    let mut existing: std::collections::HashMap<String, Existing> = {
        let conn = db::open(db_path)?;
        let mut rows = db::load_all(&conn)?;
        rows.extend(db::load_trashed(&conn)?);
        rows.into_iter()
            .map(|r| {
                (
                    r.path.clone(),
                    Existing {
                        size: r.size,
                        mtime: r.mtime,
                        sha_ok: !r.sha256.is_empty(),
                        thumb: preview_ok(&thumbs_dir, r.thumb.as_deref(), profile),
                        duration: r.duration_s.is_some(),
                        kind: r.kind,
                    },
                )
            })
            .collect()
    };
    // The hashes of another algorithm are not comparable with the ones this build writes
    // (M32.5): the catalogue is re-read once instead of mixing two hash spaces in one duplicate
    // scan. A fresh catalogue has nothing to re-read, and says nothing.
    let stored_algo = db::open(db_path)
        .ok()
        .and_then(|c| db::get_setting(&c, HASH_ALGO_KEY));
    let mut rehash = false;
    if stored_algo.as_deref() != Some(HASH_ALGO) {
        rehash = !existing.is_empty();
        existing.clear();
        if !rehash {
            // Nothing to mix: every row this pass writes is this build's algorithm, so a run that
            // dies half-way leaves a catalogue that is still of one kind and is not re-read.
            if let Ok(conn) = db::open(db_path) {
                let _ = db::set_setting(&conn, HASH_ALGO_KEY, HASH_ALGO);
            }
        }
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for e in walkdir::WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !e.file_type().is_file() {
            continue;
        }
        if derive::kind_of(e.path()).is_some() {
            files.push(e.path().to_path_buf());
        }
    }
    let total = files.len();
    // Photos first, videos second (M32.2): a photo is a decode of its own and a video is an
    // `ffmpeg` process that serves one cover frame, so the grid is usable long before the last
    // video is read. The order inside a group does not change a row.
    let (photos, videos): (Vec<PathBuf>, Vec<PathBuf>) = files
        .into_iter()
        .partition(|p| derive::kind_of(p) == Some("image"));
    if let Some(p) = &progress {
        p.set_total(total);
        p.set_msg(i18n::t(lang, "the walk over the folder is done"));
    }

    let machine = sysinfo::MachineFacts::read();
    let budget = sysinfo::Budget::new(machine, Some(jobs), None);
    // The medium is measured, not asked from the OS (M32.3, ADR 0062): one short read of this
    // folder says how fast it comes, and the readers follow — a page cache or an SSD reads with the
    // budget's threads, a spinning disk with a quarter of them, a slow link with two. A reading
    // younger than a week answers without touching the disk; a stored one is refreshed by the pass
    // that measured it.
    let root_text = root.display().to_string();
    let reading = match db::open(db_path).ok().and_then(|c| db::media_reading(&c, &root_text)) {
        Some(r) => r,
        None => {
            let r = photocat_core::media::probe(&root);
            if let (Some(r), Ok(conn)) = (r, db::open(db_path)) {
                let _ = db::set_media_reading(&conn, &root_text, &r);
            }
            r.unwrap_or(photocat_core::media::Reading {
                bytes: 0,
                seconds: 1.0,
            })
        }
    };
    let choice = if reading.bytes == 0 {
        // Nothing to measure: the pass falls back to the budget, exactly as before M32.3.
        budget.threads()
    } else {
        reading.medium().readers(budget.threads())
    };
    // M40.1: the readers are a decision the pass owns, and the owner may take it over.
    let (readers, forced) = readers_of(options, choice);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(readers)
        .build()?;
    // From here on nothing returns early: the writer owns the mark and `clear_mark` takes it away
    // whatever the writer answered.
    mark.save(&db::open(db_path)?)?;
    // The row of this pass (M31.1): `interrupted` until the writer commits the last batch and the
    // result together.
    let media_text = if reading.bytes == 0 {
        "photo+video".to_string()
    } else {
        format!("photo+video · {}", media_sentence(lang, &reading, readers))
    };
    let run = db::runs::Run::start(
        db_path,
        db::runs::Start {
            kind: "index",
            root: Some(&root_text),
            media: Some(&media_text),
            threads: budget.threads(),
            lang,
        },
    )?;
    let walk_seconds = t0.elapsed().as_secs_f64();
    // The steps the writer cannot see (the walk and the pool) and the memory the pass held.
    let phases = Arc::new(std::sync::Mutex::new(Phases::default()));
    // M40.1: the diagnostics are opt-in, and they cost one clock read a file. The scattered reading
    // is only taken then, because it is the number that explains a slow medium and it is not worth
    // a second on every ordinary pass.
    let diag = options.diagnose.then(|| {
        let facts = Facts {
            root: root_text.clone(),
            readers,
            readers_forced: forced,
            choice,
            threads: budget.threads(),
            machine,
            medium: (reading.bytes > 0).then_some(reading),
            scattered: photocat_core::media::probe_random(&root),
            profile,
            stored_algo: stored_algo.clone(),
            build_algo: HASH_ALGO,
            ffmpeg: tools
                .version(tools::Tool::Ffmpeg)
                .map(|v| first_line(&v))
                .unwrap_or_else(|e| format!("not found ({e})")),
            os: std::env::consts::OS,
        };
        Arc::new(std::sync::Mutex::new(Diag::new(facts)))
    });
    let (ready_tx, ready_rx) = mpsc::channel::<()>();

    let (tx, rx) = mpsc::channel::<Msg>();
    // Files the pool has finished with — indexed, unchanged or failed: the count in the mark
    // (M29.6). It is read by the writer, so a resumed run that writes few rows still moves it.
    let done = Arc::new(AtomicUsize::new(0));
    let bytes = Arc::new(AtomicI64::new(0));
    let errors = Arc::new(AtomicUsize::new(0));
    let skipped = Arc::new(AtomicUsize::new(0));
    let streamed = Arc::new(AtomicUsize::new(0));
    let writer = {
        let db_path = db_path.to_path_buf();
        let batch = Batch::from_env();
        let mark = mark.clone();
        let finish = WriterFinish {
            t0,
            total,
            lang,
            progress: progress.clone(),
            phases: phases.clone(),
            ready: ready_rx,
            done: done.clone(),
            bytes: bytes.clone(),
            errors: errors.clone(),
            skipped: skipped.clone(),
            streamed: streamed.clone(),
        };
        std::thread::spawn(move || write_batches(&db_path, rx, batch, mark, run, finish))
    };

    let by_phase = pool.install(|| {
        let mut by_phase: Vec<PhaseStats> = Vec::new();
        // The two phases carry their own word for the progress line (M32.2).
        for (key, label, progress_label, group) in [
            (
                "photos",
                i18n::t(lang, "Photos"),
                i18n::t(lang, "Photos 1/2"),
                photos.as_slice(),
            ),
            (
                "videos",
                i18n::t(lang, "Videos"),
                i18n::t(lang, "Videos 2/2"),
                videos.as_slice(),
            ),
        ] {
            // Nothing to do, or the owner pressed "Stop": the files already in the catalogue stay.
            if group.is_empty() || progress.as_ref().is_some_and(|p| p.cancelled()) {
                continue;
            }
            if let Some(p) = &progress {
                p.start_phase(progress_label, group.len());
            }
            let (done_before, bytes_before) =
                (done.load(Ordering::Relaxed), bytes.load(Ordering::Relaxed));
            let started = Instant::now();
            group.par_iter().for_each_with((tx.clone(), diag.clone()), |(tx, diag), path| {
            // "Stop": the files already started are finished, the rest are left alone.
            if progress.as_ref().is_some_and(|p| p.cancelled()) {
                return;
            }
            let key = photocat_core::path::display(&path.to_string_lossy()).into_owned();
            let meta = std::fs::metadata(path);
            let size = meta.as_ref().map(|m| m.len() as i64).unwrap_or(0);
            let mtime = meta
                .as_ref()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let kind = derive::kind_of(path).unwrap_or("other");
            if meta.is_ok() && can_skip(existing.get(&key), size, mtime, kind) {
                skipped.fetch_add(1, Ordering::Relaxed);
                done.fetch_add(1, Ordering::Relaxed);
                if let Some(p) = &progress {
                    p.tick();
                }
                return;
            }
            // The memory of one file, held while it is decoded (M30.2): the pool has the
            // budget's threads, and a worker that does not fit waits instead of forcing the
            // machine into swap. A photo is read once — the head tells the budget the size of
            // the frame, the rest of the bytes serve the hash, the decode and the EXIF (M32.1).
            // The clock around it is what M40.1's slowest-file list is made of: two reads of a
            // counter a file, against a decode that takes milliseconds.
            let started = Instant::now();
            let res = index_one(path, size, kind, &budget, &thumbs_dir, profile, tools, lang);
            let took = started.elapsed().as_secs_f64();
            match res {
                Ok(item) => {
                    if item.read_twice {
                        streamed.fetch_add(1, Ordering::Relaxed);
                    }
                    bytes.fetch_add(item.size, Ordering::Relaxed);
                    if let Some(d) = &diag {
                        d.lock()
                            .unwrap()
                            .file(&key, took, item.video.as_ref());
                    }
                    let soft = item.soft;
                    let _ = tx.send(Msg::Row(item.row));
                    if let Some(text) = soft {
                        // The file is in the index but without a preview or metadata: the counter
                        // shows the error, the report says what it was (M40.1).
                        errors.fetch_add(1, Ordering::Relaxed);
                        if let Some(p) = &progress {
                            p.error();
                        }
                        eprintln!("\n{text}");
                        if let Some(d) = &diag {
                            d.lock().unwrap().failure(text);
                        }
                    }
                }
                Err(e) => {
                    errors.fetch_add(1, Ordering::Relaxed);
                    let text = i18n::fill(lang, "error {}: {}", &[path.display().to_string(), e.to_string()]);
                    eprintln!("\n{text}");
                    if let Some(p) = &progress {
                        p.error();
                    }
                    if let Some(d) = &diag {
                        d.lock().unwrap().failure(text);
                    }
                }
            }
            done.fetch_add(1, Ordering::Relaxed);
            if let Some(p) = &progress {
                p.tick();
            }
            });
            // The rows of this phase reach the catalogue before the next phase starts (M32.2): the
            // writer commits what it holds and answers, so a photo is never waiting behind a video.
            flush(&tx);
            by_phase.push(PhaseStats {
                key,
                label: label.to_string(),
                files: done.load(Ordering::Relaxed) - done_before,
                bytes: bytes.load(Ordering::Relaxed) - bytes_before,
                seconds: started.elapsed().as_secs_f64(),
            });
        }
        by_phase
    });
    // The pool has nothing more to say: the writer sees the channel close and commits the last
    // batch together with the row of the pass.
    drop(tx);

    // The pool is done: the writer can now build the report. It waits for this signal because it
    // reads the two steps it could not measure itself.
    {
        let mut p = phases.lock().unwrap();
        p.walk = walk_seconds;
        p.process = t0.elapsed().as_secs_f64() - walk_seconds;
        p.spend = budget.spend();
        p.by_phase = by_phase;
        p.rehash = rehash;
        p.medium = (reading.bytes > 0).then_some((reading, readers));
        p.diag = diag.clone();
    }
    let _ = ready_tx.send(());
    let stats = writer
        .join()
        .map_err(|_| anyhow::anyhow!(i18n::t(lang, "the writing thread died")))??;
    // The run is over — complete or stopped — so the mark goes. A process that dies before this
    // line keeps it, and that is exactly what the next window reports (M29.6).
    clear_mark(db_path);
    // The catalogue is now written by this build's algorithm (M32.5). Stored after the run, so a
    // pass that dies half-way re-reads the folder again instead of leaving two hash spaces behind.
    if let Ok(conn) = db::open(db_path) {
        let _ = db::set_setting(&conn, HASH_ALGO_KEY, HASH_ALGO);
    }
    if let Some(p) = &progress {
        p.set_msg(i18n::t(lang, "done"));
        p.finish();
    }
    Ok(stats)
}

/// The version number out of a program's answer (M40.1): `ffmpeg` prints “ffmpeg version n9.1
/// Copyright (c) …” in one long line, and the diagnostics need `n9.1` — the word after `version`,
/// or the first word when the program says something else.
fn first_line(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim();
    let mut words = line.split_whitespace();
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("version") {
            if let Some(number) = words.next() {
                return number.chars().take(40).collect();
            }
            break;
        }
    }
    line.split_whitespace().next().unwrap_or("").chars().take(40).collect()
}

/// The rows of a phase reach the catalogue before the next phase starts (M32.2): the writer
/// commits what it holds and answers, so the grid holds every photo while the videos are still
/// ahead. A writer that is gone needs no answer — the pass is over anyway.
fn flush(tx: &mpsc::Sender<Msg>) {
    let (ack, wait) = mpsc::channel();
    if tx.send(Msg::Flush(ack)).is_ok() {
        let _ = wait.recv();
    }
}

/// The mark of a run that is over. A failure to remove it is not worth failing the run for: a stale
/// mark says the truth about what happened (the process died), only later than it could.
fn clear_mark(db_path: &Path) {
    if let Ok(conn) = db::open(db_path) {
        let _ = db::RunMark::clear(&conn);
    }
}

/// What the index already holds for this path.
pub struct Existing {
    pub size: i64,
    pub mtime: i64,
    pub sha_ok: bool,
    pub thumb: bool,
    pub duration: bool,
    pub kind: String,
}

/// Whether the preview this row derives is really there and not empty.
///
/// Since schema 15 the path is not stored (M33.5): it is `<profile>/<2>/<sha[..24]>.jpg`, so the
/// row names a preview only in the sense that one could exist. A file written after its rename
/// (M29.5) is complete — unless the bytes were lost with the power or the cache was emptied by
/// hand; such a file is processed again instead of showing a hole that no pass would ever fill.
///
/// The preview must also belong to the profile this pass writes (M33.1): a changed size or quality
/// is a new set of previews beside the old one, so every file is rendered once into the new folder
/// while the old previews stay where they are until the owner clears them.
fn preview_ok(thumbs_dir: &Path, rel: Option<&str>, profile: derive::Profile) -> bool {
    rel.is_some_and(|rel| {
        rel.starts_with(&format!("{}/", profile.name()))
            && std::fs::metadata(thumbs_dir.join(rel))
                .map(|m| m.is_file() && m.len() > 0)
                .unwrap_or(false)
    })
}

/// The file is unchanged — no need to read and decode it again.
/// A video without a cover frame or a duration is processed again: that is an old index.
pub fn can_skip(e: Option<&Existing>, size: i64, mtime: i64, kind: &str) -> bool {
    let Some(e) = e else {
        return false;
    };
    e.size == size
        && e.mtime == mtime
        && e.sha_ok
        && e.kind == kind
        && e.thumb
        && (kind != "video" || e.duration)
}