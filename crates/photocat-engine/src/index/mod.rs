//! Folder indexing: the walk, parallel processing, writes into SQLite.
//!
//! Split by subject (M32.1): `run` here, the writing thread in `writer`, the one read of a photo in
//! `photo`.

mod photo;
mod writer;

#[cfg(test)]
mod tests;

use photo::index_one;
use writer::{Phases, WriterFinish, write_batches};

use anyhow::Result;
use photocat_core::derive;
use photocat_core::i18n::{self, Lang};
use photocat_core::sysinfo::{self, Budget};
use photocat_core::tools;
use photocat_data::db::{self, FileRow, Progress};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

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
    /// Photos bigger than one worker's share of the budget: they keep the streaming path (M32.1).
    pub streamed: usize,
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
        if self.streamed > 0 {
            // Said out loud: these files were read twice, and the number is the reason the run's
            // read count is not the file count (M32.1).
            f.write_str(&i18n::fill(
                self.lang,
                " ({} read twice: larger than one worker's share)",
                &[self.streamed.to_string()],
            ))?;
        }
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
            // machine into swap. A photo is read once — the head tells the budget the size of
            // the frame, the rest of the bytes serve the hash, the decode and the EXIF (M32.1).
            let res = index_one(path, size, kind, &budget, &thumbs_dir, tools, lang);
            match res {
                Ok((rec, size, soft_error, read_twice)) => {
                    if read_twice {
                        streamed.fetch_add(1, Ordering::Relaxed);
                    }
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