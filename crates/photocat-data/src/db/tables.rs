//! `stats --tables` (M33.6): where the bytes of the database file actually lie.
//!
//! The number the window shows — the size of the file — says nothing about which table or index
//! took it. SQLite answers that with the `dbstat` virtual table, which is compiled into the
//! bundled SQLite (`SQLITE_ENABLE_DBSTAT_VTAB`), so the owner reads the split without installing
//! `sqlite3`. One row per b-tree: a table and each of its indexes are separate rows.

use anyhow::{Context, Result};
use photocat_core::i18n::{self, Lang};
use rusqlite::Connection;
use std::fmt::Write;
use std::path::Path;

use super::human_in;

/// One b-tree of the file: a table or one of its indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSize {
    /// The b-tree's name: a table, or an index such as `idx_sha` / `sqlite_autoindex_files_1`.
    pub name: String,
    pub pages: i64,
    pub bytes: i64,
}

/// Read the split of the file with `dbstat`. The rows come ordered by size, the largest first.
pub fn table_sizes(conn: &Connection) -> Result<Vec<TableSize>> {
    let mut st = conn
        .prepare(
            "SELECT name, COUNT(*), SUM(pgsize)
               FROM dbstat
              GROUP BY name
              ORDER BY SUM(pgsize) DESC",
        )
        .context("dbstat is not available in this SQLite build")?;
    let rows = st.query_map([], |r| {
        Ok(TableSize {
            name: r.get(0)?,
            pages: r.get(1)?,
            bytes: r.get(2)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// The text of `stats --tables`, in the interface language.
pub fn tables_text(lang: Lang, db_path: &Path) -> Result<String> {
    let mut out = String::new();
    if !db_path.exists() {
        let _ = writeln!(
            out,
            "{}: {}",
            i18n::t(lang, "the database is not created yet"),
            db_path.display()
        );
        return Ok(out);
    }
    let conn = super::schema::open(db_path)?;
    let tables = table_sizes(&conn)?;
    let space = super::space::db_space(db_path)?;
    let _ = writeln!(
        out,
        "{:<32} {:>8} {:>12} {:>7}",
        i18n::t(lang, "object"),
        i18n::t(lang, "pages"),
        i18n::t(lang, "size"),
        i18n::t(lang, "share")
    );
    for t in &tables {
        let share = if space.file_bytes > 0 {
            t.bytes.max(0) as f64 * 100.0 / space.file_bytes as f64
        } else {
            0.0
        };
        let _ = writeln!(
            out,
            "{:<32} {:>8} {:>12} {:>6.1} %",
            t.name,
            t.pages,
            human_in(lang, t.bytes),
            share
        );
    }
    let pages: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let page_size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    let _ = writeln!(out, "---");
    let _ = writeln!(
        out,
        "{}",
        i18n::fill(
            lang,
            "page {} B · {} pages · file {}, of which {} is free · auto-vacuum {}",
            &[
                page_size.to_string(),
                pages.to_string(),
                human_in(lang, space.file_bytes as i64),
                human_in(lang, space.free_bytes as i64),
                i18n::t(lang, vacuum_name(space.auto_vacuum)).to_string(),
            ]
        )
    );
    Ok(out)
}

/// The name of `PRAGMA auto_vacuum`'s three values.
fn vacuum_name(value: i64) -> &'static str {
    match value {
        1 => "full",
        2 => "incremental",
        _ => "none",
    }
}

/// Print `stats --tables` to stdout.
pub fn print_tables(lang: Lang, db_path: &Path) -> Result<()> {
    print!("{}", tables_text(lang, db_path)?);
    Ok(())
}
