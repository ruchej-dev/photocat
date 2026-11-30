//! Writing a file so that a crash leaves either the whole thing or nothing (M29.5).
//!
//! The bytes go into `<name>.<pid>-<n>.part` beside the target and the part is renamed into place —
//! one atomic step inside one folder, so the rename never crosses a filesystem. The part has a
//! name of its own because two identical photos share one preview path and two threads writing it
//! at once must not fight over one part file. A preview, a video
//! cover, a face crop and an exported copy are therefore missing or complete, never half-written,
//! and a leftover `.part` from a killed run is removed by the next pass ([`sweep_parts`]).
//!
//! The rename is not fsynced for the cache files: on the corpus an `fsync` per preview cost
//! **8–14 %** of an indexing run (measured 2026-11-30: 62.8 / 65.7 s without, 71.2 / 71.6 s with)
//! and the plan asks for a rename. A preview whose bytes were lost with the power is found zero
//! length by the next index (`index::preview_ok`) and rebuilt. A copy of an original is flushed
//! (`copy`), because that file is not derived data.
//!
//! This is the only place outside `photocat-data/src/storage.rs` that renames or removes a file,
//! and it never touches an original: the target is always something the app itself creates — a
//! cache preview, a face crop, a cover frame, a showcase copy or an export copy.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// The suffix of a file that is being written. Never read as a preview and never counted as a copy.
pub const PART: &str = "part";

/// `<name>.<pid>-<n>.part` next to the target: the same folder, so the rename stays inside one
/// filesystem, and a name of its own, so two threads that write the same preview (two identical
/// photos are one `sha256` and therefore one preview path) never fight over one part file — the
/// rename is atomic, so the last of them wins with the same bytes.
pub fn part_path(path: &Path) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{n}.part", std::process::id()));
    path.with_file_name(name)
}

/// Whether this path is a file a run was writing when it died.
pub fn is_part(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(PART))
}

/// Rename the part over the target. A rename that fails drops the part, so a refused write leaves
/// nothing behind. The cache paths do not fsync the bytes first: see the module comment.
pub fn commit_part(part: &Path, path: &Path) -> Result<()> {
    match std::fs::rename(part, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            discard(part);
            Err(e).with_context(|| format!("cannot put {} into place", path.display()))
        }
    }
}

/// Flush a file to the disk; a failure is not worth an error, it is a filesystem that says no.
fn sync(path: &Path) {
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) {
        let _ = file.sync_all();
    }
}

/// A copy of an original that is either complete or absent, and whose bytes reached the disk
/// before the name did. Returns the number of bytes copied.
pub fn copy(src: &Path, dst: &Path) -> Result<u64> {
    let part = part_path(dst);
    match std::fs::copy(src, &part) {
        Ok(bytes) => {
            sync(&part);
            commit_part(&part, dst)?;
            Ok(bytes)
        }
        Err(e) => {
            discard(&part);
            Err(e).with_context(|| format!("copy {} to {}", src.display(), dst.display()))
        }
    }
}

/// Drop a half-written part; a failure to remove it is not worth a second error.
pub fn discard(part: &Path) {
    let _ = std::fs::remove_file(part);
}

/// Remove the leftovers of an interrupted run under `dir`, folders and all. Returns how many
/// files were removed. Only `<name>.part` is touched: nothing the owner put there is at risk.
pub fn sweep_parts(dir: &Path) -> usize {
    let mut removed = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in rd.filter_map(|e| e.ok()) {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                stack.push(path);
            } else if is_part(&path) {
                discard(&path);
                removed += 1;
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "photocat-atomic-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("a temp folder");
        p
    }

    #[test]
    fn a_part_lies_next_to_its_target() {
        let p = part_path(Path::new("/cache/thumbs/ab/0123.jpg"));
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("0123.jpg."), "{name}");
        assert!(name.ends_with(".part"), "{name}");
        assert_eq!(p.parent(), Some(Path::new("/cache/thumbs/ab")));
        assert!(is_part(&p));
        assert!(!is_part(Path::new("/cache/thumbs/ab/0123.jpg")));
        // Two writers of one target never share a part file.
        assert_ne!(
            part_path(Path::new("/cache/thumbs/ab/0123.jpg")),
            part_path(Path::new("/cache/thumbs/ab/0123.jpg"))
        );
    }

    #[test]
    fn a_copy_is_either_there_or_not() {
        let dir = temp_dir("copy");
        let src = dir.join("src.bin");
        std::fs::write(&src, b"0123456789").expect("the source");
        let dst = dir.join("dst.bin");
        assert_eq!(copy(&src, &dst).expect("the copy"), 10);
        assert_eq!(std::fs::read(&dst).expect("the copy is readable"), b"0123456789");
        assert!(!part_path(&dst).exists(), "no part is left behind");

        // A source that disappeared halfway: the target is not created at all.
        let missing = dir.join("gone.bin");
        assert!(copy(&missing, &dir.join("never.bin")).is_err());
        assert!(!dir.join("never.bin").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sweep_removes_the_parts_of_an_interrupted_run() {
        let dir = temp_dir("sweep");
        std::fs::create_dir_all(dir.join("a/b")).expect("folders");
        std::fs::write(dir.join("a/one.jpg"), b"kept").expect("a real file");
        std::fs::write(dir.join("a/one.jpg.part"), b"half").expect("a part");
        std::fs::write(dir.join("a/b/two.jpg.part"), b"half").expect("a part");
        assert_eq!(sweep_parts(&dir), 2);
        assert!(dir.join("a/one.jpg").exists(), "a complete file survives the sweep");
        assert!(!dir.join("a/one.jpg.part").exists());
        assert!(!dir.join("a/b/two.jpg.part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restarted_write_leaves_no_part() {
        let dir = temp_dir("write");
        let dst = dir.join("thumb.jpg");
        let part = part_path(&dst);
        std::fs::write(&part, b"half").expect("a part");
        std::fs::write(&part, b"whole").expect("the same name is written again");
        commit_part(&part, &dst).expect("the part goes into place");
        assert_eq!(std::fs::read(&dst).expect("the preview"), b"whole");
        assert!(!part.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
