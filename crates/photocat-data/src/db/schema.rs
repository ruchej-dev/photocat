//! The database file and its schema: where it lives, how it opens, how it upgrades.
//!
//! `SCHEMA_VERSION`, the `CREATE`/`ALTER` statements and `init` live here and nowhere else
//! (M27.3): a table is found by its subject, the way it is created is found in this file.

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

use super::vectors::DTYPE_F32;

pub fn cache_dir() -> PathBuf {
    // A portable copy names its cache itself (the Windows release's launcher does): the database,
    // the previews, the faces and the models then lie next to the binary, and the folder is the
    // whole application. Without it the platform convention below applies.
    if let Some(dir) = std::env::var_os("PHOTOCAT_CACHE") {
        return PathBuf::from(dir);
    }
    // Linux — XDG, Windows — LOCALAPPDATA, macOS — the usual ~/.cache: no platform crates.
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("photocat")
}

pub fn resolve_db(explicit: Option<&Path>) -> Result<PathBuf> {
    let p = match explicit {
        Some(p) => p.to_path_buf(),
        None => cache_dir().join("photocat.db"),
    };
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    Ok(p)
}

pub fn open(db: &Path) -> Result<Connection> {
    let c = Connection::open(db).with_context(|| format!("cannot open the DB {}", db.display()))?;
    init(&c)?;
    Ok(c)
}

/// The schema version. It changes together with the DDL below: old DBs catch up once.
/// While the version matches, `open` writes nothing — the DB can be read in parallel
/// with a long pass (indexing, OCR) without hitting a lock.
pub(super) const SCHEMA_VERSION: i64 = 15;

pub(super) fn init(c: &Connection) -> Result<()> {
    // `busy_timeout` has to outlast an index batch (M29.1): the writer gives the write lock back at
    // most every 2 s, and a connection that arrives at the start of a batch waits that interval
    // plus the commit itself. 2 s was exactly the interval, so the wait was refused at the edge.
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         PRAGMA busy_timeout=5000;",
    )?;
    let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= SCHEMA_VERSION {
        return Ok(());
    }
    create_tables(c)?;
    migrate(c, version)?;
    c.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    Ok(())
}

/// The tables and indexes of a fresh database (M27.3): `init` only decides when to run them.
fn create_tables(c: &Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS files(
            id         INTEGER PRIMARY KEY,
            path       TEXT NOT NULL UNIQUE,
            size       INTEGER NOT NULL,
            mtime      INTEGER,
            sha256     BLOB,
            kind       INTEGER NOT NULL,
            width      INTEGER,
            height     INTEGER,
            taken_at   TEXT,
            taken_src  INTEGER,
            lat        REAL,
            lon        REAL,
            camera     INTEGER,
            dhash      INTEGER,
            sharpness  REAL,
            decision   TEXT,
            indexed_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_sha   ON files(sha256);
         CREATE INDEX IF NOT EXISTS idx_taken ON files(taken_at);
         CREATE INDEX IF NOT EXISTS idx_dhash ON files(dhash);
         -- The camera is a dictionary id (M33.5): a phone writes the same string on every row.
         CREATE TABLE IF NOT EXISTS cameras(
            id   INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE
         );
         CREATE TABLE IF NOT EXISTS tag_names(
            id  INTEGER PRIMARY KEY,
            tag TEXT NOT NULL UNIQUE
         );
         CREATE TABLE IF NOT EXISTS tag_sources(
            id     INTEGER PRIMARY KEY,
            source TEXT NOT NULL UNIQUE
         );
         CREATE TABLE IF NOT EXISTS tags(
            file_id   INTEGER NOT NULL,
            tag_id    INTEGER NOT NULL,
            source_id INTEGER NOT NULL,
            score     REAL,
            PRIMARY KEY(source_id, file_id, tag_id)
         ) WITHOUT ROWID;
         -- No secondary index on purpose (M33.4): on a WITHOUT ROWID table an index carries the
         -- primary key columns, so it would be a second copy of every row, and nothing searches
         -- by a tag in SQL — the filter runs over the tags the window has loaded.
         CREATE TABLE IF NOT EXISTS tag_hidden(
            file_id INTEGER NOT NULL,
            tag     TEXT NOT NULL,
            hidden_at INTEGER NOT NULL,
            PRIMARY KEY(file_id, tag)
         );
         CREATE TABLE IF NOT EXISTS user_tags(
            file_id INTEGER NOT NULL,
            tag     TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            PRIMARY KEY(file_id, tag)
         );
         CREATE INDEX IF NOT EXISTS idx_user_tag ON user_tags(tag);
         CREATE TABLE IF NOT EXISTS settings(
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS tag_defs(
            model     TEXT NOT NULL,
            tag_id    TEXT NOT NULL,
            label     TEXT NOT NULL,
            prompts   TEXT NOT NULL,
            enabled   INTEGER NOT NULL DEFAULT 1,
            position  INTEGER NOT NULL DEFAULT 0,
            min_pct   INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY(model, tag_id)
         );
         CREATE UNIQUE INDEX IF NOT EXISTS tag_defs_label ON tag_defs(model, label);
         CREATE TABLE IF NOT EXISTS embeddings(
            file_id INTEGER NOT NULL,
            model   TEXT NOT NULL,
            dim     INTEGER NOT NULL,
            dtype   TEXT NOT NULL DEFAULT 'f16',
            vec     BLOB NOT NULL,
            PRIMARY KEY(file_id, model)
         );
         CREATE INDEX IF NOT EXISTS idx_emb_model ON embeddings(model);
         CREATE TABLE IF NOT EXISTS ocr(
            file_id    INTEGER PRIMARY KEY,
            lang       TEXT NOT NULL,
            text       TEXT NOT NULL,
            chars      INTEGER NOT NULL,
            created_at INTEGER NOT NULL
         );
         CREATE VIRTUAL TABLE IF NOT EXISTS ocr_fts USING fts5(
            text, content='ocr', content_rowid='file_id', tokenize='unicode61'
         );
         CREATE TRIGGER IF NOT EXISTS ocr_ai AFTER INSERT ON ocr BEGIN
            INSERT INTO ocr_fts(rowid, text) VALUES (new.file_id, new.text);
         END;
         CREATE TRIGGER IF NOT EXISTS ocr_ad AFTER DELETE ON ocr BEGIN
            INSERT INTO ocr_fts(ocr_fts, rowid, text)
            VALUES('delete', old.file_id, old.text);
         END;
         CREATE TRIGGER IF NOT EXISTS ocr_au AFTER UPDATE ON ocr BEGIN
            INSERT INTO ocr_fts(ocr_fts, rowid, text)
            VALUES('delete', old.file_id, old.text);
            INSERT INTO ocr_fts(rowid, text) VALUES (new.file_id, new.text);
         END;
         CREATE TABLE IF NOT EXISTS faces(
            id         INTEGER PRIMARY KEY,
            file_id    INTEGER NOT NULL,
            x          INTEGER NOT NULL,
            y          INTEGER NOT NULL,
            w          INTEGER NOT NULL,
            h          INTEGER NOT NULL,
            score      REAL NOT NULL,
            quality    REAL NOT NULL,
            thumb      TEXT,
            embedding  BLOB NOT NULL,
            dtype      TEXT NOT NULL DEFAULT 'f16',
            cluster_id INTEGER,
            manual     INTEGER NOT NULL DEFAULT 0,
            match_score REAL,
            created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_faces_file    ON faces(file_id);
         CREATE INDEX IF NOT EXISTS idx_faces_cluster ON faces(cluster_id);
         CREATE TABLE IF NOT EXISTS face_clusters(
            id         INTEGER PRIMARY KEY,
            label      TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS face_matches(
            face_id    INTEGER PRIMARY KEY,
            cluster_id INTEGER NOT NULL,
            score      REAL NOT NULL,
            created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_face_matches_cluster ON face_matches(cluster_id);
         CREATE TABLE IF NOT EXISTS face_scans(
            file_id    INTEGER PRIMARY KEY,
            faces      INTEGER NOT NULL,
            created_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS albums(
            id         INTEGER PRIMARY KEY,
            parent_id  INTEGER NOT NULL DEFAULT 0,
            position   INTEGER NOT NULL DEFAULT 0,
            name       TEXT NOT NULL,
            name_key   TEXT NOT NULL,
            note       TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
         );
         CREATE UNIQUE INDEX IF NOT EXISTS albums_sibling_name ON albums(parent_id, name_key);
         CREATE INDEX IF NOT EXISTS albums_tree ON albums(parent_id, position);
         CREATE TABLE IF NOT EXISTS album_files(
            album_id INTEGER NOT NULL,
            file_id  INTEGER NOT NULL,
            position INTEGER NOT NULL DEFAULT 0,
            added_at TEXT NOT NULL,
            PRIMARY KEY(album_id, file_id)
         );
         CREATE INDEX IF NOT EXISTS album_files_file ON album_files(file_id);",
    )?;
    create_runs(c)?;
    create_file_triggers(c)?;
    Ok(())
}

/// The four triggers that drop a file's derived rows when its content changes (M33.5). They read
/// `files.sha256` only: the derived tables stopped copying the hash, so a row that still exists is
/// current by construction. A rebuild of `files` drops them with the old table, so both
/// `create_tables` and the schema-15 migration create them from this one place.
fn create_file_triggers(c: &Connection) -> Result<()> {
    c.execute_batch(
        "DROP TRIGGER IF EXISTS invalidate_ocr_after_sha_change;
         DROP TRIGGER IF EXISTS clear_hidden_tags_after_sha_change;
         DROP TRIGGER IF EXISTS invalidate_clip_after_sha_change;
         DROP TRIGGER IF EXISTS invalidate_faces_after_sha_change;
         CREATE TRIGGER invalidate_ocr_after_sha_change
         AFTER UPDATE OF sha256 ON files
         WHEN old.sha256 IS NOT new.sha256
         BEGIN
            DELETE FROM ocr WHERE file_id = new.id;
         END;
         CREATE TRIGGER clear_hidden_tags_after_sha_change
         AFTER UPDATE OF sha256 ON files
         WHEN old.sha256 IS NOT new.sha256
         BEGIN
            DELETE FROM tag_hidden WHERE file_id = new.id;
         END;
         CREATE TRIGGER invalidate_clip_after_sha_change
         AFTER UPDATE OF sha256 ON files
         WHEN old.sha256 IS NOT new.sha256
         BEGIN
            DELETE FROM embeddings WHERE file_id = new.id;
            DELETE FROM tags WHERE file_id = new.id AND source_id IN
               (SELECT id FROM tag_sources WHERE source = 'clip' OR source LIKE 'clip:%');
         END;
         CREATE TRIGGER invalidate_faces_after_sha_change
         AFTER UPDATE OF sha256 ON files
         WHEN old.sha256 IS NOT new.sha256
         BEGIN
            DELETE FROM face_matches WHERE face_id IN (SELECT id FROM faces WHERE file_id = new.id);
            DELETE FROM faces WHERE file_id = new.id;
            DELETE FROM face_scans WHERE file_id = new.id;
         END;",
    )?;
    Ok(())
}

/// The report of a pass (M31.1). Kept beside `create_tables` rather than inside its one long
/// statement: the table is a subject of its own (`runs.rs` owns the writes).
fn create_runs(c: &Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS runs(
            id          INTEGER PRIMARY KEY,
            kind        TEXT NOT NULL,
            root        TEXT,
            media       TEXT,
            threads     INTEGER NOT NULL DEFAULT 1,
            total       INTEGER NOT NULL DEFAULT 0,
            done        INTEGER NOT NULL DEFAULT 0,
            skipped     INTEGER NOT NULL DEFAULT 0,
            errors      INTEGER NOT NULL DEFAULT 0,
            bytes       INTEGER NOT NULL DEFAULT 0,
            seconds     REAL NOT NULL DEFAULT 0,
            phases      TEXT NOT NULL DEFAULT '{}',
            outcome     TEXT NOT NULL,
            started_at  TEXT NOT NULL,
            finished_at TEXT,
            detail      TEXT NOT NULL DEFAULT '',
            lang        TEXT NOT NULL DEFAULT 'en'
         );
         CREATE INDEX IF NOT EXISTS idx_runs_started ON runs(started_at);",
    )?;
    Ok(())
}

/// Bring an older database up to `SCHEMA_VERSION` in place (M27.3): every step keeps the data
/// and touches no file on disk. A fresh database runs the same steps with `version = 0`.
fn migrate(c: &Connection, version: i64) -> Result<()> {
    // The schema of older DBs is extended in place: no data is lost on an upgrade.
    ensure_column(c, "files", "sharpness", "REAL")?;
    ensure_column(c, "files", "decision", "TEXT")?;
    ensure_column(c, "files", "duration_s", "REAL")?;
    ensure_column(c, "files", "trashed_at", "INTEGER")?;
    // Schema 9: the similarity that brought an automatically matched face into a named group
    // (M26.11). `NULL` means the face was not matched by the step — it is clustered or the owner
    // put it there by hand.
    ensure_column(c, "faces", "match_score", "REAL")?;
    // Schema 13: a vector lies as f16 (M33.2). The column is added with the old form as its
    // default — a row of a schema-12 database really does hold f32 — and the step below rewrites
    // those rows once.
    let old_form = format!("TEXT NOT NULL DEFAULT '{DTYPE_F32}'");
    ensure_column(c, "embeddings", "dtype", &old_form)?;
    ensure_column(c, "faces", "dtype", &old_form)?;
    // Schema 7: tags of different models do not mix — the key is (file_id, tag, source).
    // The old table is rebuilt in place and the data is kept; the trigger that resets
    // tags on a sha256 change is recreated, otherwise it would point at the old table
    // and delete only the legacy `clip` source. A table made by `create_tables` has no `tag`
    // column at all, so the step only runs on a database that still carries a text table.
    if version < 7 && has_column(c, "tags", "tag")? {
        c.execute_batch(
            "BEGIN;
             DROP TRIGGER IF EXISTS invalidate_clip_after_sha_change;
             ALTER TABLE tags RENAME TO tags_v6;
             CREATE TABLE tags(
                file_id INTEGER NOT NULL,
                tag     TEXT NOT NULL,
                score   REAL,
                source  TEXT,
                PRIMARY KEY(file_id, tag, source)
             );
             INSERT INTO tags(file_id,tag,score,source)
                SELECT file_id,tag,score,COALESCE(source,'') FROM tags_v6;
             DROP TABLE tags_v6;
             CREATE INDEX IF NOT EXISTS idx_tag ON tags(tag);
             CREATE INDEX IF NOT EXISTS idx_tag_source ON tags(source, file_id);
             COMMIT;",
        )?;
    }
    // Tags of older versions had no model in the source; they move to the current model id. This
    // runs before the rebuild of schema 14, while `source` is still a text column — a database that
    // already has the integer shape has nothing to rewrite.
    if has_column(c, "tags", "source")? {
        c.execute(
            "UPDATE tags SET source='clip:clip-vit-b32-multilingual' WHERE source='clip'",
            [],
        )?;
    }
    // Schema 14: a tag row is four small numbers (M33.4) — the label and the source live in two
    // dictionaries and the row keeps their ids. The rebuild happens before the trigger is
    // recreated below, because that trigger now reads `tag_sources`.
    if version < 14 {
        tag_ids(c)?;
    }
    // Schema 11: a path has one spelling (M36.1). `canonicalize` on Windows answers with a
    // verbatim path (`\\?\C:\Users\…`), and 0.1.0 stored it: those rows could not be compared
    // with the folder the owner picked (`C:\Users\…`), so the folder switch and the per-catalog
    // passes matched nothing. The rows are rewritten once, here, before anything reads them; a new
    // index writes the stripped form anyway.
    if version < 11 {
        normalize_paths(c)?;
    }
    // Schema 10: the matching step no longer moves a face into a named group by itself — it
    // leaves the face where it is and writes a proposal into `face_matches` that waits for the
    // owner's confirmation (M26.17). The faces an older version placed automatically stay where
    // they are and are pinned, so nothing jumps on the upgrade and the quarantine starts empty.
    if version < 10 {
        c.execute(
            "UPDATE faces SET manual=1, match_score=NULL WHERE match_score IS NOT NULL",
            [],
        )?;
    }
    // Schema 13: the vectors are stored as f16 (M33.2) — a 512-number vector is 1 KiB instead of
    // 2, and the archive gives back ~47 MB. One transaction in batches of a thousand rows: the
    // 380 MiB store of the owner's archive never stands in memory, and a process killed in the
    // middle rolls the whole step back, so no row is half-converted.
    if version < 13 {
        super::vectors::shrink_vectors(c)?;
    }
    // Schema 15: a file row stops repeating what can be derived (M33.5), and the four derived
    // tables stop copying the hash the trigger already guards. The rebuild keeps every id, so
    // tags, faces, text, albums and the owner's decisions point at the same files.
    if version < 15 {
        rebuild_files(c)?;
        drop_duplicate_shas(c)?;
    }
    // The rebuild of `files` drops its triggers with the old table; the derived tables no longer
    // carry a hash of their own, so all four are created once here, from the current body.
    create_file_triggers(c)?;
    Ok(())
}

/// Schema 15: a file row stops repeating words (M33.5). The hash becomes 32 bytes of BLOB, the
/// kind and the source of the date become one-byte codes, the camera moves into `cameras`, and the
/// preview path is derived from the hash and the profile, so the column goes.
///
/// The table is rebuilt in one transaction with its ids kept: every derived row still points at
/// the same file. A process killed in the middle leaves the old table exactly as it was.
fn rebuild_files(c: &Connection) -> Result<()> {
    if !has_column(c, "files", "thumb")? {
        return Ok(()); // made by `create_tables`: already the new shape
    }
    let tx = c.unchecked_transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cameras(
            id   INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE
         );
         INSERT OR IGNORE INTO cameras(name)
            SELECT DISTINCT camera FROM files WHERE camera IS NOT NULL AND camera <> '';
         CREATE TABLE files_v15(
            id         INTEGER PRIMARY KEY,
            path       TEXT NOT NULL UNIQUE,
            size       INTEGER NOT NULL,
            mtime      INTEGER,
            sha256     BLOB,
            kind       INTEGER NOT NULL,
            width      INTEGER,
            height     INTEGER,
            taken_at   TEXT,
            taken_src  INTEGER,
            lat        REAL,
            lon        REAL,
            camera     INTEGER,
            dhash      INTEGER,
            sharpness  REAL,
            duration_s REAL,
            decision   TEXT,
            indexed_at INTEGER NOT NULL,
            trashed_at INTEGER
         );
         INSERT INTO files_v15(id,path,size,mtime,sha256,kind,width,height,taken_at,taken_src,
                lat,lon,camera,dhash,sharpness,duration_s,decision,indexed_at,trashed_at)
            SELECT id,path,size,mtime,
                   CASE WHEN sha256 IS NULL OR length(sha256) <> 64 THEN NULL ELSE unhex(sha256) END,
                   CASE kind WHEN 'image' THEN 1 WHEN 'video' THEN 2 ELSE 0 END,
                   width,height,taken_at,
                   CASE taken_src WHEN 'exif' THEN 1 WHEN 'filename' THEN 2 WHEN 'mtime' THEN 3
                                  ELSE 0 END,
                   lat,lon,
                   (SELECT id FROM cameras c WHERE c.name = files.camera),
                   dhash,sharpness,duration_s,decision,indexed_at,trashed_at
              FROM files;
         DROP TABLE files;
         ALTER TABLE files_v15 RENAME TO files;
         CREATE INDEX idx_sha   ON files(sha256);
         CREATE INDEX idx_taken ON files(taken_at);
         CREATE INDEX idx_dhash ON files(dhash);",
    )?;
    tx.commit()?;
    Ok(())
}

/// Schema 15: the four derived tables stop copying the file's hash (M33.5). The trigger removes a
/// row when the hash changes, so a row that exists is current and needs no hash of its own.
fn drop_duplicate_shas(c: &Connection) -> Result<()> {
    for (table, column) in [
        ("embeddings", "sha256"),
        ("ocr", "sha256"),
        ("faces", "sha256"),
        ("face_scans", "sha256"),
    ] {
        if has_column(c, table, column)? {
            c.execute_batch(&format!("ALTER TABLE {table} DROP COLUMN {column}"))?;
        }
    }
    Ok(())
}

/// The size of the database file and the pages inside it that no row uses (M26.8). `VACUUM`
/// gives those pages back to the filesystem; `worth_compacting` is the honest "anything to
/// reclaim" test — under 1 MiB or under 5 % of the file it is not worth a rebuild.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DbSpace {
    pub file_bytes: u64,
    pub free_bytes: u64,
}

impl DbSpace {
    pub fn worth_compacting(&self) -> bool {
        const MIN_FREE_BYTES: u64 = 1024 * 1024;
        self.free_bytes >= MIN_FREE_BYTES && self.free_bytes * 20 >= self.file_bytes
    }
}

/// What a compaction did: the file before and after. A call with nothing to reclaim reports the
/// same numbers twice and touches nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Compaction {
    pub before: DbSpace,
    pub after: DbSpace,
}

/// Read the file's size and `freelist_count × page_size` without writing anything. A missing file
/// is an empty database rather than an error: the window asks before the first index.
pub fn db_space(path: &Path) -> Result<DbSpace> {
    if !path.exists() {
        return Ok(DbSpace::default());
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("cannot read the DB {}", path.display()))?;
    let free_pages: i64 = conn.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
    let page_size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    Ok(DbSpace {
        file_bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        free_bytes: free_pages.max(0) as u64 * page_size.max(0) as u64,
    })
}

/// Rebuild the database in place (M26.8): `VACUUM` writes a fresh file and moves every row in,
/// so the free pages leave the disk. The archive, the previews, the faces and the models are not
/// touched. It cannot be stopped once started; a second call with nothing to reclaim is a no-op.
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
    if before.free_bytes == 0 || !path.exists() {
        finish_compaction(run, before, before, t0, lang);
        return Ok(Compaction {
            before,
            after: before,
        });
    }
    let conn = Connection::open(path)
        .with_context(|| format!("cannot open the DB {}", path.display()))?;
    // The window is told not to read while the pass runs; a CLI or another window may still hold
    // a reader, so the pass waits for it instead of failing at once.
    conn.busy_timeout(std::time::Duration::from_secs(30))?;
    conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
    drop(conn);
    let after = db_space(path)?;
    finish_compaction(run, before, after, t0, lang);
    Ok(Compaction { before, after })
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

fn ensure_column(c: &Connection, table: &str, column: &str, decl: &str) -> Result<()> {
    if !has_column(c, table, column)? {
        c.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"))?;
    }
    Ok(())
}

/// Whether a table already carries a column. `ensure_column` adds one, and the rebuild of schema 14
/// asks it whether the table is still the text one.
fn has_column(c: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut st = c.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut names = st.query_map([], |r| r.get::<_, String>(1))?;
    for n in names.by_ref() {
        if n? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Strip Windows' verbatim prefix from every stored path once (M36.1). The archive keeps its
/// files; only the spelling in the DB changes, and only where it differs.
fn normalize_paths(c: &Connection) -> Result<()> {
    let rows: Vec<(i64, String)> = {
        let mut st = c.prepare("SELECT id, path FROM files WHERE path LIKE '\\\\?\\%'")?;
        let mapped = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        mapped.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (id, path) in rows {
        let clean = photocat_core::path::strip_verbatim(&path).into_owned();
        if clean != path {
            c.execute("UPDATE files SET path=?2 WHERE id=?1", rusqlite::params![id, clean])?;
        }
    }
    Ok(())
}

/// Schema 14: the label and the source of a tag move into two integer dictionaries, so a row is
/// four numbers instead of two strings (M33.4). Both dictionaries keep the value a row ever had:
/// ids are never reused and never removed, so the `tags` rows and the dictionary cannot drift.
/// The whole rebuild is one transaction — an interrupted upgrade leaves the text table as it was.
fn tag_ids(c: &Connection) -> Result<()> {
    if !has_column(c, "tags", "tag")? {
        // Made by `create_tables`: already the integer shape, and empty.
        return Ok(());
    }
    let tx = c.unchecked_transaction()?;
    // The trigger names the old `source` column; it is recreated below, after the swap.
    tx.execute_batch("DROP TRIGGER IF EXISTS invalidate_clip_after_sha_change;")?;
    tx.execute_batch(
        "INSERT OR IGNORE INTO tag_names(tag) SELECT DISTINCT tag FROM tags;
         INSERT OR IGNORE INTO tag_sources(source) SELECT DISTINCT COALESCE(source,'') FROM tags;",
    )?;
    tx.execute_batch(
        "CREATE TABLE tags_ids(
            file_id   INTEGER NOT NULL,
            tag_id    INTEGER NOT NULL,
            source_id INTEGER NOT NULL,
            score     REAL,
            PRIMARY KEY(source_id, file_id, tag_id)
         ) WITHOUT ROWID;
         INSERT INTO tags_ids(file_id,tag_id,source_id,score)
            SELECT t.file_id, n.id, s.id, t.score
            FROM tags t
            JOIN tag_names n ON n.tag = t.tag
            JOIN tag_sources s ON s.source = COALESCE(t.source,'');
         DROP TABLE tags;
         ALTER TABLE tags_ids RENAME TO tags;",
    )?;
    tx.commit()?;
    Ok(())
}
