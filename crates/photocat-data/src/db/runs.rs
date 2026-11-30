//! The report of a pass: one row per run, written by the pass itself (M31.1).
//!
//! “Very long” becomes a number the owner can compare between two runs: what ran, over what, how
//! many files, how many bytes, how many seconds, what failed, and where the time went. The row is
//! begun before the pass does its work with `outcome = 'interrupted'`, so a process that dies
//! leaves a row that says what happened instead of no row at all; the pass replaces it with the
//! real outcome in one transaction when it ends.
//!
//! The table keeps the last [`KEEP`] rows: a pass prunes it after its own row is written.

use anyhow::Result;
use photocat_core::i18n::Lang;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

/// How many rows the table keeps. Older runs are dropped by the next finished pass.
pub const KEEP: usize = 200;

/// How a pass ended. A process that died leaves `interrupted`; a pass that returned an error
/// leaves `failed` (`Run::drop`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Done,
    Stopped,
    Interrupted,
    Failed,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Done => "done",
            Outcome::Stopped => "stopped",
            Outcome::Interrupted => "interrupted",
            Outcome::Failed => "failed",
        }
    }

    /// An unknown value is read as `interrupted`: a row is never worse than its word.
    pub fn parse(s: &str) -> Outcome {
        match s {
            "done" => Outcome::Done,
            "stopped" => Outcome::Stopped,
            "failed" => Outcome::Failed,
            _ => Outcome::Interrupted,
        }
    }
}

/// What the pass is and what it works over, known before it starts.
#[derive(Clone, Copy, Debug)]
pub struct Start<'a> {
    /// The kind of pass: `index`, `embed`, `retag`, `ocr`, `faces`, `recluster`, `trash`,
    /// `export`, `verify`, `manifest`, `compact`.
    pub kind: &'a str,
    /// The folder the pass ran over, when it took one.
    pub root: Option<&'a str>,
    /// What it read: `photo`, `video`, `photo+video`, or `None` when it is not about media.
    pub media: Option<&'a str>,
    /// The threads the pass started with (the budget may have lowered it).
    pub threads: usize,
    /// The language of the report line.
    pub lang: Lang,
}

/// What a finished pass did. The caller builds it from the pass's own report.
#[derive(Clone, Debug, Default)]
pub struct End {
    pub total: i64,
    pub done: i64,
    pub skipped: i64,
    pub errors: i64,
    pub bytes: i64,
    pub seconds: f64,
    /// The per-step cost, as `(name, seconds)`; stored as one JSON object.
    pub phases: Vec<(&'static str, f64)>,
    pub outcome: Outcome,
    /// The report line of the pass, byte for byte what the CLI prints.
    pub detail: String,
}

impl End {
    /// A finished pass with its report line and its total time.
    pub fn done(detail: String, seconds: f64) -> End {
        End {
            seconds,
            phases: vec![("total", seconds)],
            detail,
            ..End::default()
        }
    }
}

/// The row a running pass owns. `start` writes it as `interrupted`; `finish` writes the truth.
/// A pass that returns an error (and drops the guard) is marked `failed`.
#[derive(Debug)]
pub struct Run {
    db: PathBuf,
    id: i64,
    finished: bool,
}

impl Run {
    /// Begin the row of a pass. The pass is `interrupted` until it calls `finish`.
    pub fn start(db_path: &Path, start: Start<'_>) -> Result<Run> {
        let conn = super::schema::open(db_path)?;
        let id = conn.query_row(
            "INSERT INTO runs(kind, root, media, threads, total, done, skipped, errors, bytes,
                              seconds, phases, outcome, started_at, finished_at, detail, lang)
             VALUES(?1, ?2, ?3, ?4, 0, 0, 0, 0, 0, 0, '{}', ?5, ?6, NULL, '', ?7)
             RETURNING id",
            params![
                start.kind,
                start.root,
                start.media,
                start.threads as i64,
                Outcome::Interrupted.as_str(),
                now(),
                start.lang.code(),
            ],
            |r| r.get(0),
        )?;
        // A row that is dropped by a process death is a row nobody pruned: the bound is kept on
        // the way in as well as on the way out.
        prune(&conn)?;
        Ok(Run {
            db: db_path.to_path_buf(),
            id,
            finished: false,
        })
    }

    /// The id of the row (the “Reports” window of M31.2 opens it).
    pub fn id(&self) -> i64 {
        self.id
    }

    /// Write the result in its own transaction and take the row out of the pass's hands.
    pub fn finish(mut self, end: End) -> Result<()> {
        let conn = super::schema::open(&self.db)?;
        write(&conn, self.id, &end)?;
        self.finished = true;
        Ok(())
    }

    /// The same, inside a transaction the pass already holds: the index writes its row in the
    /// same commit as its last batch (M31.1), so a crash leaves either the whole row or the
    /// `interrupted` one written at the start.
    pub fn finish_in(mut self, conn: &Connection, end: End) -> Result<()> {
        write(conn, self.id, &end)?;
        self.finished = true;
        Ok(())
    }

    /// Move the counters of a running pass inside a transaction the pass already holds (M31.2).
    /// The index calls it with every batch, next to the mark of the run (M29.6), so a process
    /// that dies leaves an `interrupted` row that says how far it got and how many files it left
    /// instead of four zeros. Only the row that is still `interrupted` is touched: the finished
    /// truth is never overwritten by a late batch.
    pub fn progress_in(
        &self,
        conn: &Connection,
        done: i64,
        total: i64,
        bytes: i64,
        seconds: f64,
    ) -> Result<()> {
        conn.execute(
            "UPDATE runs SET done=?2, total=?3, bytes=?4, seconds=?5
             WHERE id=?1 AND outcome=?6",
            params![
                self.id,
                done,
                total,
                bytes,
                seconds,
                Outcome::Interrupted.as_str()
            ],
        )?;
        Ok(())
    }
}

impl Drop for Run {
    /// A pass that returned an error before it finished: the row says `failed` and when it
    /// stopped. A process that died never reaches this, and the `interrupted` row stays.
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        if let Ok(conn) = super::schema::open(&self.db) {
            let _ = conn.execute(
                "UPDATE runs SET outcome=?2, finished_at=?3 WHERE id=?1 AND outcome=?4",
                params![
                    self.id,
                    Outcome::Failed.as_str(),
                    now(),
                    Outcome::Interrupted.as_str()
                ],
            );
            let _ = prune(&conn);
        }
    }
}

/// One stored run, as the report reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct RunRow {
    pub id: i64,
    pub kind: String,
    pub root: Option<String>,
    pub media: Option<String>,
    pub threads: i64,
    pub total: i64,
    pub done: i64,
    pub skipped: i64,
    pub errors: i64,
    pub bytes: i64,
    pub seconds: f64,
    pub phases: String,
    pub outcome: Outcome,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub detail: String,
    pub lang: Lang,
}

impl RunRow {
    /// How many files the pass left undone at the last written point (M31.2): `total` minus what
    /// was done and skipped, never negative. A row that never reported progress knows nothing and
    /// answers 0, which the window shows as "no count" rather than as "none left".
    pub fn left(&self) -> i64 {
        (self.total - self.done - self.skipped).max(0)
    }

    /// The per-step seconds of the row, the most expensive step first (M31.2) — `phases` is stored
    /// as a JSON object, whose keys come back in their own order, so the order that answers “where
    /// did the time go?” is made here. A row whose `phases` is not an object of numbers reads as an
    /// empty list: the window shows no phases instead of failing on a value an older build wrote.
    pub fn phases(&self) -> Vec<(String, f64)> {
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&self.phases) else {
            return Vec::new();
        };
        let mut steps: Vec<(String, f64)> = map
            .into_iter()
            .filter_map(|(name, value)| value.as_f64().map(|s| (name, s)))
            .collect();
        steps.sort_by(|a, b| b.1.total_cmp(&a.1));
        steps
    }
}

/// The newest runs, newest first (M31.2 reads them).
pub fn recent(conn: &Connection, limit: usize) -> Result<Vec<RunRow>> {
    let mut st = conn.prepare(
        "SELECT id, kind, root, media, threads, total, done, skipped, errors, bytes, seconds,
                phases, outcome, started_at, finished_at, detail, lang
         FROM runs ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = st.query_map([limit as i64], |r| {
        Ok(RunRow {
            id: r.get(0)?,
            kind: r.get(1)?,
            root: r.get(2)?,
            media: r.get(3)?,
            threads: r.get(4)?,
            total: r.get(5)?,
            done: r.get(6)?,
            skipped: r.get(7)?,
            errors: r.get(8)?,
            bytes: r.get(9)?,
            seconds: r.get(10)?,
            phases: r.get(11)?,
            outcome: Outcome::parse(&r.get::<_, String>(12)?),
            started_at: r.get(13)?,
            finished_at: r.get(14)?,
            detail: r.get(15)?,
            lang: Lang::parse(&r.get::<_, String>(16)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// How many rows the table holds (the “Reports” window and the tests).
pub fn count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM runs", [], |r| r.get(0))?)
}

fn write(conn: &Connection, id: i64, end: &End) -> Result<()> {
    conn.execute(
        "UPDATE runs SET total=?2, done=?3, skipped=?4, errors=?5, bytes=?6, seconds=?7,
                        phases=?8, outcome=?9, finished_at=?10, detail=?11
         WHERE id=?1",
        params![
            id,
            end.total,
            end.done,
            end.skipped,
            end.errors,
            end.bytes,
            end.seconds,
            phases_json(&end.phases),
            end.outcome.as_str(),
            now(),
            end.detail,
        ],
    )?;
    prune(conn)?;
    Ok(())
}

fn phases_json(phases: &[(&'static str, f64)]) -> String {
    let mut map = serde_json::Map::new();
    for (name, seconds) in phases {
        let rounded = (*seconds * 1000.0).round() / 1000.0;
        map.insert(name.to_string(), serde_json::json!(rounded));
    }
    serde_json::Value::Object(map).to_string()
}

/// Keep the last [`KEEP`] rows. One statement, so it runs inside the pass's own transaction.
fn prune(conn: &Connection) -> Result<usize> {
    Ok(conn.execute(
        "DELETE FROM runs WHERE id NOT IN (SELECT id FROM runs ORDER BY id DESC LIMIT ?1)",
        [KEEP as i64],
    )?)
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn temp_db(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "photocat-runs-{}-{name}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("runs.db")
    }

    fn start(kind: &'static str) -> Start<'static> {
        Start {
            kind,
            root: Some("/archive"),
            media: Some("photo"),
            threads: 4,
            lang: Lang::En,
        }
    }

    /// M31.1: a pass is `interrupted` from its first moment and the truth after `finish`; the
    /// report line and the phases are stored as they were given.
    #[test]
    fn a_run_is_interrupted_until_it_finishes() {
        let db = temp_db("finished");
        let run = Run::start(&db, start("index")).unwrap();
        let conn = Connection::open(&db).unwrap();
        let row = recent(&conn, 1).unwrap().remove(0);
        assert_eq!(row.outcome, Outcome::Interrupted);
        assert!(row.finished_at.is_none());
        assert_eq!(row.root.as_deref(), Some("/archive"));
        assert_eq!(row.lang, Lang::En);
        drop(conn);

        let mut end = End::done("indexed 10/10 files, 1 errors, 2.0 s".into(), 2.0);
        end.total = 10;
        end.done = 10;
        end.errors = 1;
        end.bytes = 4096;
        end.phases = vec![("walk", 0.5), ("process", 1.5)];
        run.finish(end).unwrap();

        let conn = Connection::open(&db).unwrap();
        let row = recent(&conn, 1).unwrap().remove(0);
        assert_eq!(row.outcome, Outcome::Done);
        assert!(row.finished_at.is_some());
        assert_eq!(row.detail, "indexed 10/10 files, 1 errors, 2.0 s");
        assert_eq!(row.bytes, 4096);
        let phases: serde_json::Value = serde_json::from_str(&row.phases).unwrap();
        assert_eq!(phases["walk"], 0.5);
        assert_eq!(phases["process"], 1.5);
    }

    /// A pass that returns an error takes its `interrupted` row to `failed` on the way out.
    #[test]
    fn a_dropped_run_is_failed() {
        let db = temp_db("failed");
        {
            let _run = Run::start(&db, start("ocr")).unwrap();
        }
        let conn = Connection::open(&db).unwrap();
        let row = recent(&conn, 1).unwrap().remove(0);
        assert_eq!(row.outcome, Outcome::Failed);
        assert!(row.finished_at.is_some());
    }

    /// The index writes its row inside its last batch: the transaction commits both.
    #[test]
    fn finish_in_shares_the_transaction() {
        let db = temp_db("shared");
        let run = Run::start(&db, start("index")).unwrap();
        let mut conn = Connection::open(&db).unwrap();
        {
            let tx = conn.transaction().unwrap();
            run.finish_in(&tx, End::done("done".into(), 1.0)).unwrap();
            tx.rollback().unwrap();
        }
        let conn2 = Connection::open(&db).unwrap();
        let row = recent(&conn2, 1).unwrap().remove(0);
        assert_eq!(row.outcome, Outcome::Interrupted, "the rollback kept the start row");
    }

    /// M31.2: a killed pass leaves the last point it reached — the files done, the total, the
    /// bytes and the seconds — so the report says what was left. A finished row ignores a late
    /// batch, and a value that is not a JSON object reads as no phases rather than a panic.
    #[test]
    fn an_interrupted_row_says_how_far_it_got() {
        let db = temp_db("progress");
        let run = Run::start(&db, start("index")).unwrap();
        let conn = Connection::open(&db).unwrap();
        run.progress_in(&conn, 3421, 45_941, 4 << 30, 754.5).unwrap();
        let row = recent(&conn, 1).unwrap().remove(0);
        assert_eq!(row.outcome, Outcome::Interrupted);
        assert_eq!(row.done, 3421);
        assert_eq!(row.total, 45_941);
        assert_eq!(row.bytes, 4 << 30);
        assert_eq!(row.seconds, 754.5);
        assert_eq!(row.left(), 42_520);
        drop(conn);

        let mut end = End::done("done".into(), 900.0);
        end.total = 45_941;
        end.done = 45_941;
        run.finish(end).unwrap();
        let conn = Connection::open(&db).unwrap();
        let row = recent(&conn, 1).unwrap().remove(0);
        run_progress_after_finish(&conn);
        let again = recent(&conn, 1).unwrap().remove(0);
        assert_eq!(again.done, 45_941, "a late batch overwrote a finished row");
        assert_eq!(row.left(), 0);
        assert!(row.phases().iter().any(|(name, s)| name == "total" && *s == 900.0));

        // A row from an older build is not a reason to fail: no phases, no left count.
        conn.execute(
            "INSERT INTO runs(kind, threads, outcome, started_at, phases, detail, lang)
             VALUES('index', 1, 'done', '0', 'not json', '', 'en')",
            [],
        )
        .unwrap();
        let broken = recent(&conn, 1).unwrap().remove(0);
        assert!(broken.phases().is_empty());
        assert_eq!(broken.left(), 0);
    }

    /// A batch that arrives after `finish` cannot move a finished row: its id no longer carries
    /// an `interrupted` outcome.
    fn run_progress_after_finish(conn: &Connection) {
        let id: i64 = conn
            .query_row("SELECT MAX(id) FROM runs", [], |r| r.get(0))
            .unwrap();
        let late = Run {
            db: PathBuf::new(),
            id,
            finished: true,
        };
        late.progress_in(conn, 1, 2, 3, 4.0).unwrap();
    }

    /// The table never grows past `KEEP`: a pass prunes it as it writes its own row.
    #[test]
    fn the_table_keeps_the_last_rows() {
        let db = temp_db("prune");
        let conn = super::super::schema::open(&db).unwrap();
        for i in 0..(KEEP + 5) {
            conn.execute(
                "INSERT INTO runs(kind, threads, outcome, started_at, detail, lang)
                 VALUES('index', 1, 'done', ?1, '', 'en')",
                [format!("{i}")],
            )
            .unwrap();
        }
        assert_eq!(count(&conn).unwrap(), (KEEP + 5) as i64);
        prune(&conn).unwrap();
        assert_eq!(count(&conn).unwrap(), KEEP as i64);
        let newest = recent(&conn, 1).unwrap().remove(0);
        assert_eq!(newest.started_at, format!("{}", KEEP + 4));
    }
}
