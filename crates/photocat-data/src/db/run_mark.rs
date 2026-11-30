//! The mark of an index run that is in progress (M29.6).
//!
//! A run that dies with the process — `kill -9`, a power cut — leaves nothing behind but the rows
//! it had committed, so the next window used to look exactly like a healthy one. The mark is that
//! missing fact: the started time, the folder and the count of files the run had finished with.
//! It is one `settings` key, like the check reminder, so the schema and the file's `user_version`
//! stay as they are and `db::open` still writes nothing while the version matches.
//!
//! The run itself owns the mark: `index::run` writes it once the walk and the pool are ready, the
//! writer thread moves the count with every batch inside the same transaction as the rows (and on
//! the batch timer when a resumed run writes no rows), and a run that ends — complete, stopped or
//! failed — clears it. What is left on disk therefore means one thing: the pass died.

use anyhow::Result;
use rusqlite::Connection;
use std::path::Path;

use super::settings::{get_setting, set_setting};

/// The key in the `settings` table.
pub const KEY: &str = "index_run";

/// What a running index tells a window that opens after it died.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunMark {
    /// RFC3339 UTC, the moment the run started.
    pub started: String,
    /// The canonical folder the run walks.
    pub root: String,
    /// Files the run has finished with: indexed, unchanged or failed.
    pub count: u64,
}

impl RunMark {
    /// The mark of a run that starts now over `root`.
    pub fn start(root: &Path) -> Self {
        RunMark {
            started: chrono::Utc::now().to_rfc3339(),
            root: root.display().to_string(),
            count: 0,
        }
    }

    /// The stored form: one JSON object, the same style as `root_passes`.
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "started": self.started,
            "root": self.root,
            "count": self.count,
        })
        .to_string()
    }

    /// A broken or foreign value means no mark: a note about a crash is never worth a panic.
    pub fn parse(value: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(value).ok()?;
        let started = v.get("started")?.as_str()?.to_string();
        let root = v.get("root")?.as_str()?.to_string();
        if started.is_empty() || root.is_empty() {
            return None;
        }
        Some(RunMark {
            started,
            root,
            count: v.get("count").and_then(serde_json::Value::as_u64).unwrap_or(0),
        })
    }

    /// The mark of a run that is still going, or `None` when the last run ended properly.
    pub fn load(conn: &Connection) -> Option<Self> {
        get_setting(conn, KEY).and_then(|v| RunMark::parse(&v))
    }

    /// Write or overwrite the mark. The connection may be an open transaction: the count and the
    /// rows it counts then reach the file together (M29.6).
    pub fn save(&self, conn: &Connection) -> Result<()> {
        set_setting(conn, KEY, &self.to_json())
    }

    /// A run that ended — complete or stopped — takes its mark with it.
    pub fn clear(conn: &Connection) -> Result<()> {
        conn.execute("DELETE FROM settings WHERE key=?1", [KEY])?;
        Ok(())
    }
}
