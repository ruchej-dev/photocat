//! The names of the copies: the template placeholders, the path-safe components and the
//! comparison that makes a repeat idempotent.

use photocat_data::db::FileRow;

use super::super::plan::{component, confident_tag, tidy};
use std::path::Path;

use super::{ExportOptions, MAX_NAME};

pub(super) fn split_name(name: &str) -> (String, String) {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = path
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    (stem, ext)
}

/// The width of the position number: 2 digits up to 99, 3 up to 999, then by the digit count.
pub(crate) fn number_width(count: usize) -> usize {
    if count <= 99 {
        2
    } else if count <= 999 {
        3
    } else {
        count.to_string().len()
    }
}

/// A file name by the export template. An empty name is replaced with `{hash8}` (and without
/// a hash with `file`); the component is no longer than `MAX_NAME`.
pub(crate) fn export_name(tpl: &str, r: &FileRow, opts: &ExportOptions, n: usize, width: usize) -> String {
    let src = Path::new(&r.path);
    let ext = src
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let camera = r.camera.as_deref().map(component).unwrap_or_default();
    let tag = opts
        .tags
        .get(&r.id)
        .and_then(|list| confident_tag(list, opts.tag_show, opts.tag_margin))
        .map(|(tag, _)| component(tag))
        .unwrap_or_default();
    let (date, time) = taken_parts(r.taken_at.as_deref());
    let hash8: String = r.sha256.chars().take(8).collect();
    let mut name = tpl
        .replace("{n}", &format!("{n:0width$}"))
        .replace("{date}", &date)
        .replace("{time}", &time)
        .replace("{camera}", &camera)
        .replace("{tag}", &tag)
        .replace("{orig}", &component(&stem))
        .replace("{ext}", &ext)
        .replace("{hash8}", &hash8);
    name = tidy(&name);
    if name.is_empty() {
        name = if hash8.is_empty() {
            "file".to_string()
        } else {
            hash8
        };
    }
    let explicit_ext = tpl.contains("{ext}") || ext.is_empty();
    if explicit_ext {
        return name.chars().take(MAX_NAME).collect();
    }
    let suffix = format!(".{ext}");
    let keep = MAX_NAME.saturating_sub(suffix.chars().count());
    let base: String = name.chars().take(keep).collect();
    format!("{}{suffix}", base.trim_end_matches(['_', '-', '.']))
}

/// The date and time from `taken_at` for the substitutions: `20240517` and `144243`.
fn taken_parts(taken: Option<&str>) -> (String, String) {
    let Some(taken) = taken else {
        return (String::new(), String::new());
    };
    let (date, time) = taken.split_once('T').unwrap_or((taken, ""));
    let date: String = date.chars().filter(|c| c.is_ascii_digit()).collect();
    let time: String = time
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(6)
        .collect();
    (date, time)
}

/// The folder name of an album: safe characters, ≤ `MAX_NAME`, empty means `album-<id>`.
pub(super) fn dir_component(name: &str, id: i64) -> String {
    let clean = safe_component(name, MAX_NAME);
    if clean.is_empty() {
        format!("album-{id}")
    } else {
        clean
    }
}

fn safe_component(s: &str, max: usize) -> String {
    let name: String = tidy_sep(s).chars().take(max).collect();
    let name = name.trim_end_matches(['_', '-', '.']).to_string();
    if is_windows_reserved(&name) {
        format!("_{name}")
    } else {
        name
    }
}

/// Like `tidy`, but a forbidden character becomes a separator instead of disappearing:
/// "Dacha/2024" and "Dacha:2024" give one name `Dacha_2024`, and the collision is visible
/// instead of silently turning into another name.
fn tidy_sep(s: &str) -> String {
    let mut out = String::new();
    let mut sep = false;
    for c in s.chars() {
        let c = if c.is_alphanumeric() || "-_.()[]".contains(c) {
            c
        } else {
            '_'
        };
        if c == '_' || c == '-' {
            if sep || out.is_empty() {
                continue;
            }
            sep = true;
        } else {
            sep = false;
        }
        out.push(c);
    }
    out.trim_end_matches(['_', '-', '.']).to_string()
}

/// Windows device names cannot be used as a file or folder name.
fn is_windows_reserved(name: &str) -> bool {
    let upper = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim()
        .to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit())
}

/// The comparison key of names: case-insensitive on every OS.
pub(super) fn name_key(s: &str) -> String {
    s.to_lowercase()
}

/// Comparing a name with an entry in the target: on Windows and macOS the file system
/// ignores case, on Linux it does not.
pub(super) fn same_name(a: &str, b: &str) -> bool {
    #[cfg(any(windows, target_os = "macos"))]
    {
        name_key(a) == name_key(b)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        a == b
    }
}
