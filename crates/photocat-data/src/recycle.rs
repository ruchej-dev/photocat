//! The trash: a file goes to the OS trash only after an explicit confirmation.
//!
//! This is the only place where the archive leaves its folder. There is no permanent deletion
//! inside the application: the OS keeps the file in its trash until the owner empties it.
//! The DB row is removed only after a successful move.

use crate::db::{self, Progress};
use photocat_core::i18n::{self, Lang};
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

pub struct Report {
    pub lang: Lang,
    pub moved: usize,
    pub errors: usize,
    pub bytes: i64,
    pub cancelled: bool,
    pub details: Vec<String>,
}

impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let stopped = if self.cancelled {
            i18n::t(self.lang, "stopped: ")
        } else {
            ""
        };
        let body = i18n::fill(
            self.lang,
            "to the OS trash: {}, errors {}, {}",
            &[
                self.moved.to_string(),
                self.errors.to_string(),
                db::human(self.bytes),
            ],
        );
        write!(f, "{stopped}{body}")?;
        if let Some(first) = self.details.first() {
            write!(f, " · {first}")?;
        }
        Ok(())
    }
}

/// Move the marked files into the OS trash and drop their rows from the index.
/// `items` is `(file_id, path, size)`.
pub fn empty(
    db_path: &Path,
    items: &[(i64, String, i64)],
    lang: Lang,
    progress: Option<Arc<Progress>>,
) -> Result<Report> {
    let t0 = std::time::Instant::now();
    let run = db::runs::Run::start(
        db_path,
        db::runs::Start {
            kind: "trash",
            root: None,
            media: None,
            threads: 1,
            lang,
        },
    )?;
    if let Some(p) = &progress {
        p.set_total(items.len());
        p.set_msg(i18n::t(lang, "trash: moving to the OS trash…"));
    }
    let mut report = Report {
        lang,
        moved: 0,
        errors: 0,
        bytes: 0,
        cancelled: false,
        details: Vec::new(),
    };
    for (id, path, size) in items {
        if progress.as_ref().is_some_and(|p| p.cancelled()) {
            report.cancelled = true;
            break;
        }
        match trash::delete(Path::new(path)) {
            Ok(()) => {
                // The file is in the OS trash already; only now is the index row dropped.
                if let Err(e) = db::purge_file(db_path, *id) {
                    report.errors += 1;
                    if report.details.len() < 3 {
                        report
                            .details
                            .push(format!("{path}: the index was not cleared: {e}"));
                    }
                } else {
                    report.moved += 1;
                    report.bytes += *size;
                }
            }
            Err(e) => {
                report.errors += 1;
                if report.details.len() < 3 {
                    report.details.push(format!("{path}: {e}"));
                }
            }
        }
        if let Some(p) = &progress {
            p.tick();
            if report.errors > 0 {
                p.error();
            }
        }
    }
    if let Some(p) = &progress {
        p.set_msg(i18n::t(lang, "trash: done"));
        p.finish();
    }
    if report.moved == 0 && report.errors > 0 && !report.cancelled {
        let _ = run.finish(trash_end(&report, t0, db::runs::Outcome::Failed));
        anyhow::bail!(
            "{}",
            i18n::fill(
                lang,
                "not a single file was moved: {}",
                &[report.details.join("; ")]
            )
        );
    }
    let outcome = if report.cancelled {
        db::runs::Outcome::Stopped
    } else {
        db::runs::Outcome::Done
    };
    run.finish(trash_end(&report, t0, outcome))?;
    Ok(report)
}

/// The row the `trash` pass leaves (M31.1).
fn trash_end(report: &Report, t0: std::time::Instant, outcome: db::runs::Outcome) -> db::runs::End {
    let seconds = t0.elapsed().as_secs_f64();
    db::runs::End {
        total: report.moved as i64 + report.errors as i64,
        done: report.moved as i64,
        errors: report.errors as i64,
        bytes: report.bytes,
        seconds,
        phases: vec![("total", seconds)],
        outcome,
        detail: report.to_string(),
        ..db::runs::End::default()
    }
}
