//! The export cache: the sha256, size and mtime of a target file, so a repeat does not read it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The export cache: relative path → (size, mtime ms, sha256).
pub(super) type ExportCache = HashMap<String, (u64, u64, String)>;

/// The cache is bound to the album and the target folder: another `--out` means another cache.
fn export_cache_path(cache_dir: &Path, key: &str) -> PathBuf {
    cache_dir.join(format!("{key}.txt"))
}

pub(super) fn path_hash(path: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    h.finish()
}

pub(super) fn load_export_cache(cache_dir: &Path, key: &str) -> ExportCache {
    let mut out = HashMap::new();
    let Ok(text) = std::fs::read_to_string(export_cache_path(cache_dir, key)) else {
        return out;
    };
    for line in text.lines() {
        let mut it = line.splitn(4, '\t');
        let (Some(sha), Some(size), Some(mtime), Some(rel)) =
            (it.next(), it.next(), it.next(), it.next())
        else {
            // The old format (sha, size, rel) is not trusted: the file is read once more.
            continue;
        };
        if sha.len() != 64 {
            continue;
        }
        if let (Ok(size), Ok(mtime)) = (size.parse::<u64>(), mtime.parse::<u64>()) {
            out.insert(rel.to_string(), (size, mtime, sha.to_string()));
        }
    }
    out
}

/// The cache speeds a repeat up: a known sha256 is not read from disk if the size matches.
/// A cache write error does not fail the export — the target is created already.
pub(super) fn save_export_cache(cache_dir: &Path, key: &str, cache: &ExportCache) {
    let path = export_cache_path(cache_dir, key);
    if let Some(dir) = path.parent()
        && std::fs::create_dir_all(dir).is_err()
    {
        return;
    }
    let mut lines: Vec<String> = cache
        .iter()
        .map(|(rel, (size, mtime, sha))| format!("{sha}\t{size}\t{mtime}\t{rel}"))
        .collect();
    lines.sort();
    let _ = std::fs::write(&path, lines.join("\n"));
}
