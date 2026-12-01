//! Used space and cache cleanup. The archive is untouched: only `<cache>/photocat/` and the DB.
//!
//! This is the only module allowed to delete files, and only inside the application cache.
//! Paths are checked: anything outside `db::cache_dir()` is not deleted.

use crate::db;
use anyhow::{Context, Result, bail};
use photocat_core::derive::Profile;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Usage {
    pub db_bytes: u64,
    pub thumbs_bytes: u64,
    pub faces_bytes: u64,
    pub models_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Cleared {
    pub files: usize,
    pub bytes: u64,
}

impl std::fmt::Display for Cleared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "removed {} files, {}",
            self.files,
            db::human(self.bytes as i64)
        )
    }
}

/// The size of a folder without following symlinks; read errors are skipped.
pub fn dir_size(dir: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    for e in walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if e.file_type().is_file()
            && let Ok(meta) = e.metadata()
        {
            files += 1;
            bytes += meta.len();
        }
    }
    (files, bytes)
}

/// The used space. `db_bytes` is the size of the database file as "Settings → Storage" measures
/// it once for both of its rows (M31.4), so "Database" and "Database file" cannot disagree.
pub fn usage(db_bytes: u64, models_dir: &Path) -> Usage {
    let cache = db::cache_dir();
    let (_, thumbs_bytes) = dir_size(&cache.join("thumbs"));
    let (_, faces_bytes) = dir_size(&cache.join("faces"));
    let (_, models_bytes) = dir_size(models_dir);
    let (_, total_bytes) = dir_size(&cache);
    Usage {
        db_bytes,
        thumbs_bytes,
        faces_bytes,
        models_bytes,
        total_bytes,
    }
}

/// What a preview profile would cost for this index, measured on a sample (M33.1). The bytes are
/// the JPEGs the pass would write — the same encoder the cache is written with — so the estimate is
/// a measurement of twenty files, not a guess from a table.
#[derive(Debug, Clone, Copy, Default)]
pub struct PreviewEstimate {
    pub profile: Profile,
    /// How many previews were rendered in memory for the estimate.
    pub sampled: usize,
    /// Their bytes.
    pub bytes: u64,
    /// The files of the index that have a preview: photos and videos.
    pub files: usize,
}

impl PreviewEstimate {
    pub fn per_file(&self) -> u64 {
        if self.sampled == 0 {
            0
        } else {
            self.bytes / self.sampled as u64
        }
    }

    /// The whole cache this profile would take for this index.
    pub fn total(&self) -> u64 {
        self.per_file() * self.files as u64
    }
}

/// Render up to `sample` photos at `profile` in memory and project the result over the whole index.
/// Reads the archive and writes nothing; a photo that cannot be decoded is skipped, so a broken file
/// costs the sample one entry and not the estimate.
pub fn preview_estimate(db_path: &Path, profile: Profile, sample: usize) -> Result<PreviewEstimate> {
    let conn = db::open(db_path)?;
    let files: i64 = conn.query_row(
        "SELECT COUNT(*) FROM files WHERE trashed_at IS NULL AND kind IN ('image','video') AND thumb IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    // Spread over the catalogue instead of the first twenty rows: neighbouring ids are often one
    // series of a phone, and a series is not the archive.
    let mut st = conn.prepare(
        "SELECT path FROM files WHERE trashed_at IS NULL AND kind = 'image' AND thumb IS NOT NULL
         ORDER BY (id * 1103515245 + 12345) % 9973 LIMIT ?1",
    )?;
    let paths: Vec<String> = st
        .query_map([sample as i64], |r| r.get::<_, String>(0))?
        .flatten()
        .collect();
    let mut bytes = 0u64;
    let mut sampled = 0usize;
    for path in paths {
        if let Ok(jpeg) = photocat_core::derive::preview_bytes(Path::new(&path), profile) {
            sampled += 1;
            bytes += jpeg.len() as u64;
        }
    }
    Ok(PreviewEstimate {
        profile,
        sampled,
        bytes,
        files: files.max(0) as usize,
    })
}

/// Delete a folder only inside the photocat cache. Returns the number of files and bytes.
fn clear_cache_dir(dir: &Path) -> Result<Cleared> {
    if !dir.exists() {
        return Ok(Cleared::default());
    }
    let cache = db::cache_dir();
    let dir = dir
        .canonicalize()
        .with_context(|| format!("cannot find {}", dir.display()))?;
    let cache = cache
        .canonicalize()
        .with_context(|| format!("cannot find {}", cache.display()))?;
    if dir == cache || !dir.starts_with(&cache) {
        bail!("refused: {} is outside the photocat cache", dir.display());
    }
    let (files, bytes) = dir_size(&dir);
    std::fs::remove_dir_all(&dir).with_context(|| format!("cannot clear {}", dir.display()))?;
    std::fs::create_dir_all(&dir)?;
    Ok(Cleared { files, bytes })
}

/// Previews of photos and video covers. The rows lose their preview path too, so the next index
/// rebuilds every preview instead of skipping the file (M25.4).
pub fn clear_thumbs(db_path: &Path) -> Result<Cleared> {
    let cleared = clear_cache_dir(&db::cache_dir().join("thumbs"))?;
    forget_thumbs(db_path)?;
    Ok(cleared)
}

/// One profile of the preview cache (M33.1): `thumbs/320-q75/` and the rows that name it. The other
/// profiles stay, and their rows keep the previews they point at.
pub fn clear_thumbs_profile(db_path: &Path, profile: Profile) -> Result<Cleared> {
    let name = profile.name();
    let cleared = clear_cache_dir(&db::cache_dir().join("thumbs").join(&name))?;
    let conn = db::open(db_path)?;
    conn.execute(
        "UPDATE files SET thumb = NULL WHERE substr(thumb, 1, ?1) = ?2",
        rusqlite::params![name.len() as i64 + 1, format!("{name}/")],
    )?;
    Ok(cleared)
}

/// Null the `thumb` column: `index::can_skip` asks it, so a cleared preview comes back with the
/// next pass. Split from the folder removal, which touches the owner's cache and is not called in
/// tests (M25.4).
pub fn forget_thumbs(db_path: &Path) -> Result<()> {
    let conn = db::open(db_path)?;
    conn.execute("UPDATE files SET thumb = NULL", [])?;
    Ok(())
}

/// Face crops together with the face rows: a repeated pass finds the faces again.
pub fn clear_faces(db_path: &Path) -> Result<Cleared> {
    let cleared = clear_cache_dir(&db::cache_dir().join("faces"))?;
    let conn = db::open(db_path)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM face_matches", [])?;
    tx.execute("DELETE FROM faces", [])?;
    tx.execute("DELETE FROM face_scans", [])?;
    tx.execute("DELETE FROM face_clusters", [])?;
    tx.commit()?;
    Ok(cleared)
}

/// Reset the index: file rows, tags, OCR, vectors and faces. The settings and the models stay.
pub fn reset_index(db_path: &Path) -> Result<()> {
    let conn = db::open(db_path)?;
    let tx = conn.unchecked_transaction()?;
    for table in [
        "ocr",
        "embeddings",
        "tags",
        "tag_hidden",
        "face_matches",
        "faces",
        "face_scans",
        "face_clusters",
        "album_files",
        "files",
    ] {
        tx.execute(&format!("DELETE FROM {table}"), [])
            .with_context(|| format!("cannot clear the table {table}"))?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, FileRow};

    fn temp_db(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "photocat-storage-{name}-{}.db",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&p);
        p
    }

    /// M33.1: the estimate renders the real encoder over the real photos and projects the result
    /// over the rows that have a preview — a measurement of a sample, not a table of constants.
    #[test]
    fn the_estimate_measures_the_photos_it_can_read() {
        let dir = std::env::temp_dir().join(format!(
            "photocat-storage-estimate-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("a temp folder");
        let img = dir.join("shot.png");
        // A 1×1 PNG: `image` is not a dependency of this crate, and the estimate only needs a
        // frame it can decode.
        const PNG: [u8; 67] = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        std::fs::write(&img, PNG).expect("the fixture");
        let db_path = temp_db("estimate");
        let conn = db::open(&db_path).expect("the database opens");
        let row = FileRow {
            id: 0,
            path: img.display().to_string(),
            size: std::fs::metadata(&img).map(|m| m.len() as i64).unwrap_or(0),
            mtime: 0,
            sha256: "a".repeat(64),
            kind: "image".into(),
            width: 1,
            height: 1,
            taken_at: None,
            taken_src: "mtime".into(),
            lat: None,
            lon: None,
            camera: None,
            dhash: Some(0),
            sharpness: Some(1.0),
            duration_s: None,
            thumb: Some("320-q75/aa/aaaaaaaaaaaaaaaaaaaaaaaa.jpg".into()),
            decision: None,
            trashed_at: None,
        };
        db::insert(&conn, &row).expect("the row is written");
        drop(conn);
        let small = preview_estimate(&db_path, Profile::default(), 20).expect("the estimate runs");
        assert_eq!(small.sampled, 1, "the one readable photo is the sample");
        assert_eq!(small.files, 1, "the row with a preview is the population");
        assert!(small.bytes > 0, "the encoder answered real bytes");
        assert_eq!(small.total(), small.per_file(), "one file, one preview");
        // A bigger profile is never cheaper: the estimate follows the requested side.
        let big = preview_estimate(&db_path, Profile::new(640, 90), 20).expect("the estimate runs");
        assert_eq!(big.profile.name(), "640-q90", "the answer names the profile it measured");
        let _ = std::fs::remove_file(&db_path);
    }

    /// A sample that found nothing still projects to nothing — no division by zero, no panic.
    #[test]
    fn an_empty_sample_projects_to_nothing() {
        let e = PreviewEstimate::default();
        assert_eq!(e.per_file(), 0);
        assert_eq!(e.total(), 0);
        assert_eq!(PreviewEstimate { files: 100, ..e }.total(), 0);
    }
}

/// The table of M33.1: what one preview costs at each profile and what it would make of the whole
/// cache — measured with the encoder the pass writes with, twenty photos a profile.
///
/// `PHOTOCAT_BENCH_DB=<copy of the corpus database> cargo test --release -p photocat-data -- --ignored the_profiles --nocapture`
#[test]
#[ignore = "needs PHOTOCAT_BENCH_DB: a copy of the corpus database"]
fn the_profiles_of_the_corpus_measured() {
    let Some(path) = std::env::var_os("PHOTOCAT_BENCH_DB").map(std::path::PathBuf::from) else {
        eprintln!("PHOTOCAT_BENCH_DB is not set: nothing to measure");
        return;
    };
    for profile in [
        Profile::new(320, 75),
        Profile::new(320, 70),
        Profile::new(256, 75),
        Profile::new(480, 75),
    ] {
        let t0 = std::time::Instant::now();
        let e = preview_estimate(&path, profile, 20).expect("the estimate runs");
        let wide = e.per_file() * 45_941;
        eprintln!(
            "{}: {} B each, {} for {} files of the corpus, {} for 45 941 files ({} sampled) in {:.0} ms",
            e.profile.name(),
            e.per_file(),
            e.total(),
            e.files,
            wide,
            e.sampled,
            t0.elapsed().as_secs_f64() * 1000.0
        );
    }
}
