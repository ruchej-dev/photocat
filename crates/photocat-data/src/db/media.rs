//! The measured speed of a folder's medium (M32.3, ADR 0062): what a probe saw, how long ago, and
//! the rule that a reading older than a week is not trusted.

use anyhow::Result;
use rusqlite::Connection;

use super::{get_setting, set_setting};

/// How long a measured read of a folder is trusted: a week. A disk gets slower, a
/// network share gets better, and the owner may have moved the archive — but a pass does not need to
/// wait two seconds on every run to learn what it learnt last week.
pub const MEDIA_FRESH_DAYS: i64 = 7;

/// The measured read speed of a folder, if it is younger than [`MEDIA_FRESH_DAYS`].
pub fn media_reading(conn: &Connection, root: &str) -> Option<photocat_core::media::Reading> {
    let key = media_key(root);
    let value = get_setting(conn, &key)?;
    let v: serde_json::Value = serde_json::from_str(&value).ok()?;
    let at = chrono::DateTime::parse_from_rfc3339(v.get("at")?.as_str()?).ok()?;
    let age = chrono::Utc::now().signed_duration_since(at.with_timezone(&chrono::Utc));
    if age > chrono::Duration::days(MEDIA_FRESH_DAYS) {
        return None;
    }
    Some(photocat_core::media::Reading {
        bytes: v.get("bytes")?.as_u64()?,
        seconds: v.get("seconds")?.as_f64()?,
    })
}

/// Store what a probe measured, with the moment it measured it.
pub fn set_media_reading(
    conn: &Connection,
    root: &str,
    reading: &photocat_core::media::Reading,
) -> Result<()> {
    let value = serde_json::json!({
        "bytes": reading.bytes,
        "seconds": reading.seconds,
        "at": chrono::Utc::now().to_rfc3339(),
    });
    set_setting(conn, &media_key(root), &value.to_string())
}

/// One key per folder: two folders of one disk measure the same, but a folder that moves to another
/// disk must be measured again, and the path is what names it.
fn media_key(root: &str) -> String {
    format!("media:{root}")
}
