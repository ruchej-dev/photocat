//! The writing thread of an index run (M29.1): rows in batches, the mark of the run and the row of
//! the pass moving with them.

use super::diag::Diag;
use super::{Batch, HAND_OVER, PhaseStats, Stats};

use anyhow::Result;
use photocat_core::i18n::Lang;
use photocat_core::sysinfo;
use photocat_data::db::{self, FileRow, Progress};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Instant;

/// The steps the writer cannot measure: the walk and the pool.
#[derive(Clone, Default)]
pub(super) struct Phases {
    pub(super) walk: f64,
    pub(super) process: f64,
    pub(super) spend: sysinfo::Spend,
    /// What each phase of the pass did, in the order it ran (M32.2).
    pub(super) by_phase: Vec<PhaseStats>,
    /// The catalogue was re-read because its hashes came from another algorithm (M32.5).
    pub(super) rehash: bool,
    /// How fast the folder read and how many readers that gave (M32.3).
    pub(super) medium: Option<(photocat_core::media::Reading, usize)>,
    /// Where the time went (M40.1): `None` unless the pass was asked for the diagnostics.
    pub(super) diag: Option<Arc<std::sync::Mutex<Diag>>>,
}

/// What the pool sends the writer (M32.2): a row, or the end of a phase.
///
/// A row travels once per file and never lives in a collection, so the size difference between the
/// two variants is not worth a box per file.
#[allow(clippy::large_enum_variant)]
pub(super) enum Msg {
    Row(FileRow),
    /// The phase is over: commit what the writer holds and answer, so the next phase starts on a
    /// catalogue that already shows everything the previous one found.
    Flush(mpsc::Sender<()>),
}

/// Everything the writer needs for the last commit: the counters it cannot read from the rows it
/// writes, and the row of the pass (M31.1).
pub(super) struct WriterFinish {
    pub(super) t0: Instant,
    pub(super) total: usize,
    pub(super) lang: Lang,
    pub(super) progress: Option<Arc<Progress>>,
    pub(super) phases: Arc<std::sync::Mutex<Phases>>,
    pub(super) ready: mpsc::Receiver<()>,
    pub(super) done: Arc<AtomicUsize>,
    pub(super) bytes: Arc<AtomicI64>,
    pub(super) errors: Arc<AtomicUsize>,
    pub(super) skipped: Arc<AtomicUsize>,
    pub(super) streamed: Arc<AtomicUsize>,
}

/// The writer: rows arrive from the pool and are committed in batches (M29.1), and the mark of the
/// run (M29.6) moves with them.
///
/// The last batch is committed when the pool drops the sender, and a `Stop` keeps every batch
/// that was already committed — the remaining files are simply not read.
pub(super) fn write_batches(
    db_path: &Path,
    rx: mpsc::Receiver<Msg>,
    batch: Batch,
    mut mark: db::RunMark,
    run: db::runs::Run,
    finish: WriterFinish,
) -> Result<Stats> {
    let mut conn = db::open(db_path)?;
    let rows = batch.rows.max(1);
    let mut total = 0usize;
    let mut in_batch = 0usize;
    let mut flush_ack: Option<mpsc::Sender<()>> = None;
    let mut deadline = Instant::now() + batch.every;
    let mut tx = conn.transaction()?;
    loop {
        // Sleep at most until the batch deadline: the timer wakes the writer even when the pool
        // is busy decoding one large file.
        let wait = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok(Msg::Row(rec)) => {
                db::insert(&tx, &rec)?;
                in_batch += 1;
                total += 1;
                if in_batch < rows {
                    continue;
                }
            }
            Ok(Msg::Flush(ack)) => {
                // The end of a phase (M32.2): the rows below are committed by the path every
                // full batch takes, and the answer comes after the commit.
                flush_ack = Some(ack);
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
        if let Some(ack) = flush_ack.take() {
            let _ = ack.send(());
        }
        std::thread::sleep(HAND_OVER);
        tx = conn.transaction()?;
        in_batch = 0;
        deadline = Instant::now() + batch.every;
    }
    // The last batch and the row of the pass are one commit (M31.1): a crash before it leaves
    // the `interrupted` row written at the start, never a half-written report.
    let _ = finish.ready.recv();
    let phases = finish.phases.lock().unwrap().clone();
    let skipped = finish.skipped.load(Ordering::Relaxed);
    let errors = finish.errors.load(Ordering::Relaxed);
    let bytes = finish.bytes.load(Ordering::Relaxed);
    let cancelled = finish.progress.as_ref().is_some_and(|p| p.cancelled());
    let stats = Stats {
        total: finish.total,
        indexed: total,
        skipped,
        errors,
        streamed: finish.streamed.load(Ordering::Relaxed),
        phases: phases.by_phase.clone(),
        rehashed: phases.rehash,
        medium: phases.medium,
        diag: phases
            .diag
            .as_ref()
            .map(|d| d.lock().unwrap().block(finish.lang)),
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
        phases: {
            let mut steps = vec![("walk", phases.walk)];
            steps.extend(phases.by_phase.iter().map(|p| (p.key, p.seconds)));
            steps.push(("process", phases.process));
            steps.push(("write", write_seconds));
            steps
        },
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