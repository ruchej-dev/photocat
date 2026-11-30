//! Folder indexing: the walk, parallel processing, writes into SQLite.

use photocat_data::db::{self, FileRow, Progress};
use photocat_core::derive;
use photocat_core::i18n::{self, Lang};
use photocat_core::sysinfo::{self, Budget};
use photocat_core::tools;
use anyhow::Result;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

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

pub struct Stats {
    pub total: usize,
    pub indexed: usize,
    /// Files with the same path, size and mtime: the content was not read again.
    pub skipped: usize,
    pub errors: usize,
    pub bytes: i64,
    pub seconds: f64,
    /// The pass was stopped by the owner: the remaining files were not processed.
    pub cancelled: bool,
    /// The memory the pass held and the time its workers waited for it (M30.2).
    pub spend: sysinfo::Spend,
    /// The language of the report (M21.6): the caller sets it before printing; English by default.
    pub lang: Lang,
}

impl std::fmt::Display for Stats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = i18n::t(
            self.lang,
            if self.cancelled {
                "stopped: "
            } else {
                ""
            },
        );
        let body = i18n::fill(
            self.lang,
            "indexed {}/{} files ({}), unchanged {}, errors {}, {} s",
            &[
                self.indexed.to_string(),
                self.total.to_string(),
                db::human_in(self.lang, self.bytes),
                self.skipped.to_string(),
                self.errors.to_string(),
                format!("{:.1}", self.seconds),
            ],
        );
        write!(f, "{prefix}{body}")?;
        f.write_str(&self.spend.note(self.lang))?;
        Ok(())
    }
}

pub fn run(
    root: &Path,
    jobs: usize,
    db_path: &Path,
    tools: &tools::Tools,
    lang: i18n::Lang,
    progress: Option<Arc<Progress>>,
) -> Result<Stats> {
    let t0 = std::time::Instant::now();
    // One spelling of a path (M36.1): `canonicalize` on Windows answers with a verbatim path and
    // every row written from this walk used to carry `\\?\` — a row no folder the owner picked
    // could match, and a string the file card showed as-is.
    let root = std::fs::canonicalize(root)?;
    let root = std::path::PathBuf::from(photocat_core::path::display(&root.to_string_lossy()).into_owned());
    let thumbs_dir = db::cache_dir().join("thumbs");
    std::fs::create_dir_all(&thumbs_dir)?;
    // A killed run leaves `<name>.part` behind; it is never read as a preview and goes now (M29.5).
    photocat_core::atomic::sweep_parts(&thumbs_dir);
    // The mark of this run (M29.6): a window opened after `kill -9` reads it and tells the owner
    // what happened. It is written once the walk and the pool are ready — a run that fails before
    // that point is a failure the caller reports itself, not an interruption to guess at.
    let mark = db::RunMark::start(&root);
    // A repeated indexing does not re-read unchanged files: the key is path + size + mtime.
    let existing: std::collections::HashMap<String, Existing> = {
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
                        thumb: preview_ok(&thumbs_dir, r.thumb.as_deref()),
                        duration: r.duration_s.is_some(),
                        kind: r.kind,
                    },
                )
            })
            .collect()
    };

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
    if let Some(p) = &progress {
        p.set_total(total);
        p.set_msg(i18n::t(lang, "the walk over the folder is done"));
    }

    let budget = Budget::for_machine(Some(jobs));
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(budget.threads())
        .build()?;
    // From here on nothing returns early: the writer owns the mark and `clear_mark` takes it away
    // whatever the writer answered.
    mark.save(&db::open(db_path)?)?;
    // The row of this pass (M31.1): `interrupted` until the writer commits the last batch and the
    // result together.
    let root_text = root.display().to_string();
    let run = db::runs::Run::start(
        db_path,
        db::runs::Start {
            kind: "index",
            root: Some(&root_text),
            media: Some("photo+video"),
            threads: budget.threads(),
            lang,
        },
    )?;
    let walk_seconds = t0.elapsed().as_secs_f64();
    // The steps the writer cannot see (the walk and the pool) and the memory the pass held.
    let phases = Arc::new(std::sync::Mutex::new(Phases::default()));
    let (ready_tx, ready_rx) = mpsc::channel::<()>();

    let (tx, rx) = mpsc::channel::<FileRow>();
    // Files the pool has finished with — indexed, unchanged or failed: the count in the mark
    // (M29.6). It is read by the writer, so a resumed run that writes few rows still moves it.
    let done = Arc::new(AtomicUsize::new(0));
    let bytes = Arc::new(AtomicI64::new(0));
    let errors = Arc::new(AtomicUsize::new(0));
    let skipped = Arc::new(AtomicUsize::new(0));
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
        };
        std::thread::spawn(move || write_batches(&db_path, rx, batch, mark, run, finish))
    };

    pool.install(|| {
        files.par_iter().for_each_with(tx, |tx, path| {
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
            // machine into swap. A video's frame is decoded by `ffmpeg` in another process, so
            // only its bytes are ours; a photo also holds its frame.
            let dims = if kind == "image" {
                derive::image_dimensions(path)
            } else {
                None
            };
            let reserve = if kind == "video" {
                size.max(0) as u64
            } else {
                sysinfo::photo_reserve(size.max(0) as u64, dims)
            };
            let _permit = budget.acquire(reserve);
            let res = process(path, &root, &thumbs_dir, tools, lang);
            match res {
                Ok((rec, size, soft_error)) => {
                    bytes.fetch_add(size, Ordering::Relaxed);
                    let _ = tx.send(rec);
                    if soft_error {
                        // The file is in the index but without a preview or metadata: the counter shows the error.
                        errors.fetch_add(1, Ordering::Relaxed);
                        if let Some(p) = &progress {
                            p.error();
                        }
                    }
                }
                Err(e) => {
                    errors.fetch_add(1, Ordering::Relaxed);
                    eprintln!("\n{}", i18n::fill(lang, "error {}: {}", &[path.display().to_string(), e.to_string()]));
                    if let Some(p) = &progress {
                        p.error();
                    }
                }
            }
            done.fetch_add(1, Ordering::Relaxed);
            if let Some(p) = &progress {
                p.tick();
            }
        })
    });

    // The pool is done: the writer can now build the report. It waits for this signal because it
    // reads the two steps it could not measure itself.
    {
        let mut p = phases.lock().unwrap();
        p.walk = walk_seconds;
        p.process = t0.elapsed().as_secs_f64() - walk_seconds;
        p.spend = budget.spend();
    }
    let _ = ready_tx.send(());
    let stats = writer
        .join()
        .map_err(|_| anyhow::anyhow!(i18n::t(lang, "the writing thread died")))??;
    // The run is over — complete or stopped — so the mark goes. A process that dies before this
    // line keeps it, and that is exactly what the next window reports (M29.6).
    clear_mark(db_path);
    if let Some(p) = &progress {
        p.set_msg(i18n::t(lang, "done"));
        p.finish();
    }
    Ok(stats)
}

/// The steps the writer cannot measure: the walk and the pool.
#[derive(Clone, Copy, Default)]
struct Phases {
    walk: f64,
    process: f64,
    spend: sysinfo::Spend,
}

/// Everything the writer needs for the last commit: the counters it cannot read from the rows it
/// writes, and the row of the pass (M31.1).
struct WriterFinish {
    t0: Instant,
    total: usize,
    lang: Lang,
    progress: Option<Arc<Progress>>,
    phases: Arc<std::sync::Mutex<Phases>>,
    ready: mpsc::Receiver<()>,
    done: Arc<AtomicUsize>,
    bytes: Arc<AtomicI64>,
    errors: Arc<AtomicUsize>,
    skipped: Arc<AtomicUsize>,
}

/// The writer: rows arrive from the pool and are committed in batches (M29.1), and the mark of the
/// run (M29.6) moves with them.
///
/// The last batch is committed when the pool drops the sender, and a `Stop` keeps every batch
/// that was already committed — the remaining files are simply not read.
fn write_batches(
    db_path: &Path,
    rx: mpsc::Receiver<FileRow>,
    batch: Batch,
    mut mark: db::RunMark,
    run: db::runs::Run,
    finish: WriterFinish,
) -> Result<Stats> {
    let mut conn = db::open(db_path)?;
    let rows = batch.rows.max(1);
    let mut total = 0usize;
    let mut in_batch = 0usize;
    let mut deadline = Instant::now() + batch.every;
    let mut tx = conn.transaction()?;
    loop {
        // Sleep at most until the batch deadline: the timer wakes the writer even when the pool
        // is busy decoding one large file.
        let wait = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(rec) => {
                db::insert(&tx, &rec)?;
                in_batch += 1;
                total += 1;
                if in_batch < rows {
                    continue;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // The timer is the other half of the rule: a slow pass still gives the lock back.
                if in_batch == 0 {
                    // Nothing to commit, but a resumed run writes few rows and still finishes
                    // files: the count of the mark (M29.6) is moved here, and only when it moved,
                    // so an idle writer does not touch the file every second.
                    let now = finish.done.load(Ordering::Relaxed) as u64;
                    if now != mark.count {
                        mark.count = now;
                        mark.save(&tx)?;
                        // The same point, in the row of the pass (M31.2): a crash leaves the
                        // count of finished files and the total it was walking.
                        run.progress_in(
                            &tx,
                            now as i64,
                            finish.total as i64,
                            finish.bytes.load(Ordering::Relaxed),
                            finish.t0.elapsed().as_secs_f64(),
                        )?;
                        // Committed on its own: a count that only the last commit of the run
                        // carried would be lost by the crash it is meant to describe.
                        tx.commit()?;
                        tx = conn.transaction()?;
                    }
                    deadline = Instant::now() + batch.every;
                    continue;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        // The batch is full or its time is up: commit, and keep the lock free long enough for a
        // writer that is waiting for it (HAND_OVER). The count of the mark is written inside the
        // same transaction as the rows, so the two never disagree after a crash (M29.6).
        mark.count = finish.done.load(Ordering::Relaxed) as u64;
        mark.save(&tx)?;
        // M31.2: the row of the pass moves with the batch, so an `interrupted` row knows how far
        // the run got. It is one `UPDATE` inside the transaction that is committed anyway.
        run.progress_in(
            &tx,
            mark.count as i64,
            finish.total as i64,
            finish.bytes.load(Ordering::Relaxed),
            finish.t0.elapsed().as_secs_f64(),
        )?;
        tx.commit()?;
        std::thread::sleep(HAND_OVER);
        tx = conn.transaction()?;
        in_batch = 0;
        deadline = Instant::now() + batch.every;
    }
    // The last batch and the row of the pass are one commit (M31.1): a crash before it leaves
    // the `interrupted` row written at the start, never a half-written report.
    let _ = finish.ready.recv();
    let phases = *finish.phases.lock().unwrap();
    let skipped = finish.skipped.load(Ordering::Relaxed);
    let errors = finish.errors.load(Ordering::Relaxed);
    let bytes = finish.bytes.load(Ordering::Relaxed);
    let cancelled = finish.progress.as_ref().is_some_and(|p| p.cancelled());
    let stats = Stats {
        total: finish.total,
        indexed: total,
        skipped,
        errors,
        bytes,
        seconds: finish.t0.elapsed().as_secs_f64(),
        cancelled,
        spend: phases.spend,
        lang: finish.lang,
    };
    let write_seconds = (stats.seconds - phases.walk - phases.process).max(0.0);
    let end = db::runs::End {
        total: finish.total as i64,
        done: total as i64,
        skipped: skipped as i64,
        errors: errors as i64,
        bytes,
        seconds: stats.seconds,
        phases: vec![
            ("walk", phases.walk),
            ("process", phases.process),
            ("write", write_seconds),
        ],
        outcome: if cancelled {
            db::runs::Outcome::Stopped
        } else {
            db::runs::Outcome::Done
        },
        detail: stats.to_string(),
    };
    run.finish_in(&tx, end)?;
    tx.commit()?;
    Ok(stats)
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

/// Whether the preview the row names is really there and not empty.
///
/// The row is written after the rename (M29.5), so a name in `files.thumb` means a complete file —
/// unless the bytes themselves were lost with the power or the cache was emptied by hand. Such a
/// file is processed again instead of showing a hole that no pass would ever fill.
fn preview_ok(thumbs_dir: &Path, rel: Option<&str>) -> bool {
    rel.is_some_and(|rel| {
        std::fs::metadata(thumbs_dir.join(rel))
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

fn process(
    p: &Path,
    _root: &Path,
    thumbs_dir: &Path,
    tools: &tools::Tools,
    lang: i18n::Lang,
) -> Result<(FileRow, i64, bool)> {
    let md = std::fs::metadata(p)?;
    let size = md.len() as i64;
    let mtime = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let kind = derive::kind_of(p).unwrap_or("other");
    let sha = derive::sha256_file(p)?;
    let key = &sha[..24.min(sha.len())];

    let mut width = 0u32;
    let mut height = 0u32;
    let mut dhash: Option<u64> = None;
    let mut sharpness: Option<f64> = None;
    let mut duration: Option<f64> = None;
    let mut thumb: Option<String> = None;
    let mut soft_error = false;

    if kind == "image" {
        match derive::analyze_image(p, thumbs_dir, key, 320) {
            Ok(info) => {
                width = info.width;
                height = info.height;
                dhash = Some(info.dhash);
                sharpness = Some(info.sharpness as f64);
                thumb = Some(info.thumb);
            }
            Err(e) => {
                // a broken or unreadable file: indexed without a hash or a preview
                soft_error = true;
                eprintln!(
                    "\n{}",
                    i18n::fill(lang, "does not decode {}: {}", &[p.display().to_string(), format!("{e:#}")])
                );
            }
        }
    } else if kind == "video" {
        match derive::analyze_video(tools, p, thumbs_dir, key, 320) {
            Ok(info) => {
                width = info.width;
                height = info.height;
                dhash = Some(info.dhash);
                sharpness = Some(info.sharpness as f64);
                duration = Some(info.duration_s);
                thumb = Some(info.thumb);
            }
            Err(e) => {
                // No ffmpeg or a broken file: the video stays in the index without a preview or a hash.
                soft_error = true;
                eprintln!(
                    "\n{}",
                    i18n::fill(lang, "a video without a preview {}: {}", &[p.display().to_string(), format!("{e:#}")])
                );
            }
        }
    }

    let meta = derive::exif_meta(p);
    let (taken_at, taken_src) = match meta.taken_at {
        Some(d) => (Some(d), "exif"),
        None => match derive::filename_date(p) {
            Some(d) => (Some(d), "filename"),
            None => (derive::mtime_date(p), "mtime"),
        },
    };

    let row = FileRow {
        id: 0,
        path: photocat_core::path::display(&p.to_string_lossy()).into_owned(),
        size,
        mtime,
        sha256: sha,
        kind: kind.to_string(),
        width: width as i64,
        height: height as i64,
        taken_at,
        taken_src: taken_src.to_string(),
        lat: meta.lat,
        lon: meta.lon,
        camera: meta.camera,
        dhash: dhash.map(|v| v as i64),
        sharpness,
        duration_s: duration,
        thumb,
        decision: None,
        trashed_at: None,
    };
    Ok((row, size, soft_error))
}

#[cfg(test)]
mod tests {
    use super::{Batch, Existing, WriterFinish, can_skip, write_batches};
    use photocat_core::i18n::Lang;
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
        let sub = thumbs.join("ab");
        std::fs::create_dir_all(&sub).expect("a cache folder");
        let rel = "ab/0123456789abcdef01234567.jpg";
        let path = thumbs.join(rel);
        assert!(!super::preview_ok(&thumbs, None), "no row, no preview");
        assert!(
            !super::preview_ok(&thumbs, Some(rel)),
            "a name without a file is not a preview"
        );
        std::fs::write(&path, b"").expect("a zero-length file: the bytes were lost with the power");
        assert!(
            !super::preview_ok(&thumbs, Some(rel)),
            "an empty file is not a preview"
        );
        std::fs::write(&path, b"jpeg").expect("a whole preview");
        assert!(super::preview_ok(&thumbs, Some(rel)));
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
        let (row, _, soft) = super::process(
            &img,
            &dir,
            &blocker.join("thumbs"),
            &photocat_core::tools::Tools::default(),
            photocat_core::i18n::Lang::En,
        )
        .expect("the file is indexed even when its preview is not");
        assert!(
            row.thumb.is_none(),
            "a preview that was not put into place is not registered"
        );
        assert!(soft, "the failure is counted as a soft error");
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
        tx.send(row("/a.jpg")).unwrap();
        tx.send(row("/b.jpg")).unwrap();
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
                if tx.send(row(&format!("/f{i}.jpg"))).is_err() {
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
        tx.send(row("/a.jpg")).unwrap();
        tx.send(row("/b.jpg")).unwrap();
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
        tx.send(row("/a.jpg")).unwrap();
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
}
