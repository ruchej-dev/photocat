//! The size of the database file, its page layout and the compaction (M26.8, M33.6).
//!
//! The archive is never touched here: `VACUUM` rewrites the one file in the cache and every row
//! stays. The layout — the page size and the auto-vacuum mode — is a property of the file, not of
//! the schema: it is set when the file is created and can only be changed by a rebuild, so the
//! window offers that rebuild once instead of doing it silently.

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// The page size a new file is built on (M33.6). A file row is 218 B and a tag row 22 B, so a
/// 4 KiB page is mostly b-tree bookkeeping: 8 KiB pages hold twice the rows and halve the number
/// of pages a scan touches. It only takes effect before the first table exists.
pub const PAGE_SIZE: i64 = 8192;

/// `auto_vacuum = INCREMENTAL` (2): the pages that deleted rows leave are given back by the next
/// pass instead of waiting for a `VACUUM` of the whole file. Like the page size it is fixed when
/// the file is created.
pub const AUTO_VACUUM: i64 = 2;

/// The size of the database file and the pages inside it that no row uses (M26.8). `VACUUM`
/// gives those pages back to the filesystem; `worth_compacting` is the honest "anything to
/// reclaim" test — under 1 MiB or under 5 % of the file it is not worth a rebuild.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DbSpace {
    pub file_bytes: u64,
    pub free_bytes: u64,
    /// The page the file was built with; 0 for a file that does not exist yet.
    pub page_size: i64,
    /// `PRAGMA auto_vacuum`: 0 none, 1 full, 2 incremental; 0 for a file that does not exist yet.
    pub auto_vacuum: i64,
}

impl DbSpace {
    pub fn worth_compacting(&self) -> bool {
        const MIN_FREE_BYTES: u64 = 1024 * 1024;
        self.free_bytes >= MIN_FREE_BYTES && self.free_bytes * 20 >= self.file_bytes
    }

    /// Whether the file is built the way M33.6 lays out a new one. A file that does not exist yet
    /// is not stale: it will be created with this layout.
    pub fn layout_current(&self) -> bool {
        self.file_bytes == 0 || (self.page_size == PAGE_SIZE && self.auto_vacuum == AUTO_VACUUM)
    }

    /// A file that exists, carries rows and keeps an older layout — its page size or its
    /// auto-vacuum is another one. Only a rebuild can change them.
    pub fn layout_stale(&self) -> bool {
        self.file_bytes > 0 && !self.layout_current()
    }

    /// Whether a rebuild does anything at all: free pages to give back, or a layout to convert.
    pub fn worth_rebuilding(&self) -> bool {
        self.worth_compacting() || self.layout_stale()
    }
}

/// What a compaction did: the file before and after. A call with nothing to reclaim reports the
/// same numbers twice and touches nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Compaction {
    pub before: DbSpace,
    pub after: DbSpace,
    /// Whether the file was written again (`VACUUM`) or only trimmed (`incremental_vacuum`).
    pub rebuilt: bool,
}

/// Read the file's size, its free pages and its layout without writing anything. A missing file
/// is an empty database rather than an error: the window asks before the first index.
pub fn db_space(path: &Path) -> Result<DbSpace> {
    if !path.exists() {
        return Ok(DbSpace::default());
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("cannot read the DB {}", path.display()))?;
    let free_pages: i64 = conn.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
    let page_size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    let auto_vacuum: i64 = conn.query_row("PRAGMA auto_vacuum", [], |r| r.get(0))?;
    Ok(DbSpace {
        file_bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        free_bytes: free_pages.max(0) as u64 * page_size.max(0) as u64,
        page_size,
        auto_vacuum,
    })
}

/// Rebuild the database in place (M26.8, M33.6): `VACUUM` writes a fresh file and moves every row
/// in, so the free pages leave the disk and the layout becomes the one M33.6 wants — 8 KiB pages
/// and incremental auto-vacuum. The archive, the previews, the faces and the models are not
/// touched. It cannot be stopped once started; a second call with nothing to reclaim and the
/// current layout is a no-op.
pub fn vacuum(path: &Path) -> Result<Compaction> {
    let t0 = std::time::Instant::now();
    // Measured before the row is written: the caller's “is it worth it” answer is about the file
    // it saw, not about the row this pass adds.
    let before = db_space(path)?;
    let lang = if path.exists() {
        super::schema::open(path)
            .map(|c| super::settings::load_settings(&c).lang)
            .unwrap_or_default()
    } else {
        photocat_core::i18n::Lang::default()
    };
    let run = if path.exists() {
        super::runs::Run::start(
            path,
            super::runs::Start {
                kind: "compact",
                root: Some(&path.to_string_lossy()),
                media: None,
                threads: 1,
                lang,
            },
        )
        .ok()
    } else {
        None
    };
    if !before.worth_rebuilding() || !path.exists() {
        finish_compaction(run, before, before, t0, lang);
        return Ok(Compaction {
            before,
            after: before,
            rebuilt: false,
        });
    }
    let conn = Connection::open(path)
        .with_context(|| format!("cannot open the DB {}", path.display()))?;
    // The window is told not to read while the pass runs; a CLI or another window may still hold
    // a reader, so the pass waits for it instead of failing at once.
    conn.busy_timeout(std::time::Duration::from_secs(30))?;
    let mut rebuilt = before.layout_stale();
    if rebuilt {
        // Both pragmas only take effect through a rebuild: the page size is written into the file
        // when the rows are copied, and `auto_vacuum` moves from "requested" to "in effect" at
        // the same moment. An older file therefore converts here, in one `VACUUM` (M33.6). The
        // journal has to be a rollback one for it: SQLite ignores a new page size while WAL is on,
        // because the `-wal` file carries the old one.
        conn.execute_batch(&format!(
            "PRAGMA journal_mode=DELETE;
             PRAGMA page_size={PAGE_SIZE};
             PRAGMA auto_vacuum={AUTO_VACUUM};
             VACUUM;
             PRAGMA journal_mode=WAL;
             PRAGMA wal_checkpoint(TRUNCATE);"
        ))?;
    } else {
        // The current layout needs no rebuild: the pages the deleted rows left are given back by
        // `incremental_vacuum`, the one operation `auto_vacuum=INCREMENTAL` makes cheap (M33.6).
        trim(&conn)?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    }
    drop(conn);
    let mut after = db_space(path)?;
    if after.free_bytes > 0 {
        // A trim that left pages behind still owes the file a reclaim: one rebuild does it.
        let conn = Connection::open(path)
            .with_context(|| format!("cannot open the DB {}", path.display()))?;
        conn.busy_timeout(std::time::Duration::from_secs(30))?;
        conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        drop(conn);
        after = db_space(path)?;
        rebuilt = true;
    }
    finish_compaction(run, before, after, t0, lang);
    Ok(Compaction {
        before,
        after,
        rebuilt,
    })
}

/// Give the free pages back without a rebuild (M33.6). `PRAGMA incremental_vacuum` returns one
/// row per page it gives back, and reading the rows to the end is what makes it run to the end:
/// `execute_batch` steps a statement once, which would take exactly one page and leave the rest.
fn trim(conn: &Connection) -> Result<()> {
    let mut st = conn.prepare("PRAGMA incremental_vacuum")?;
    let mut rows = st.query([])?;
    while rows.next()?.is_some() {}
    Ok(())
}

/// The row the `compact` pass leaves (M31.1): the pages it gave back and the file's two sizes.
fn finish_compaction(
    run: Option<super::runs::Run>,
    before: DbSpace,
    after: DbSpace,
    t0: std::time::Instant,
    lang: photocat_core::i18n::Lang,
) {
    let Some(run) = run else {
        return;
    };
    let seconds = t0.elapsed().as_secs_f64();
    let reclaimed = before.free_bytes.saturating_sub(after.free_bytes);
    let end = super::runs::End {
        total: 1,
        done: 1,
        bytes: reclaimed as i64,
        seconds,
        phases: vec![("total", seconds)],
        detail: photocat_core::i18n::fill(
            lang,
            "database compacted: {} → {}, {} given back, {} s",
            &[
                super::human_in(lang, before.file_bytes as i64),
                super::human_in(lang, after.file_bytes as i64),
                super::human_in(lang, reclaimed as i64),
                format!("{seconds:.3}"),
            ],
        ),
        ..super::runs::End::default()
    };
    let _ = run.finish(end);
}
