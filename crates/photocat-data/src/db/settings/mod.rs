//! The application settings: the `settings` table, the values in it and the rules they carry.
//! The small enums live in `enums` (M33.1 split them out: this file crossed its budget).

mod enums;

pub use enums::*;

use anyhow::Result;
use rusqlite::{Connection, params};
use std::path::PathBuf;

use super::schema::cache_dir;

/// The application settings. Kept in the DB (next to the index), not in a file by the archive.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Where to download models to and read them from.
    pub models_dir: PathBuf,
    /// The catalogue model id; empty means the first available one.
    pub model_id: String,
    /// When the owner last verified the weights with the one "Check the model" of M35.2: epoch
    /// seconds from `db::now()`, 0 — never. The passes check the weights themselves; this is the
    /// moment of the owner's own press, and it survives a restart so the pane can say how old the
    /// answer is.
    pub model_checked_at: i64,
    /// The size ceiling of a downloaded model, MiB.
    pub max_model_mb: u64,
    /// Indexing threads by default.
    pub index_jobs: usize,
    /// The default dHash similarity threshold.
    pub max_dist: u32,
    /// The confident-tag threshold (raw cosine) and the margin over the second tag.
    /// This is about the card, OCR and `{tag}` in the showcase, not about the filter.
    pub tag_show: f32,
    pub tag_margin: f32,
    /// The threshold of the tag filter — a percentile 0–100 (ADR 0032).
    /// 100% — the strongest photo of this tag, 0% — all; 70% — the top 30%.
    pub tag_show_pct: i32,
    /// The tesseract languages for text recognition, for instance `rus+eng`.
    pub ocr_lang: String,
    /// Paths to external programs; empty means a lookup in `PATH` (ADR 0020).
    pub tools: photocat_core::tools::Tools,
    /// The cosine threshold for merging faces into one person (ADR 0021).
    pub face_threshold: f32,
    /// The cosine an automatically matched face needs to reach a named person (M26.11).
    pub face_match: f32,
    /// How far the best named person must lead the second one (M26.11): a relative's face is
    /// left alone rather than guessed.
    pub face_match_margin: f32,
    /// The grid tile size, px (docs/UI.md).
    pub tile_size: f32,
    /// The preview cache: the long side of a preview (M33.1) and its JPEG quality.
    pub preview_size: PreviewSize,
    pub preview_quality: u8,
    /// The window scale the previews are sized for (`Auto`), written by the window itself like
    /// `ui_renderer`: a pass started from the CLI uses the scale of the screen the owner works on.
    pub ui_scale: f32,
    /// The grid layout: months or a flat ribbon (M17).
    pub grid_layout: GridLayout,
    /// The tile order: date, name or size (M17).
    pub grid_sort: GridSort,
    /// How files are shown: the mock-up tile, proportion rows or a list (M22).
    pub cell_style: CellStyle,
    /// The preview and the path on hover over a tile (M38.2). Off by default: the large preview
    /// covered the neighbours and the owner reads the path in the card instead.
    pub hover_preview: bool,
    /// The order of the album cards and the album look: cards or a list (M22.20).
    pub album_sort: AlbumSort,
    pub album_list: bool,
    /// Folders indexed with one button; empty means the path from the top bar.
    pub roots: Vec<String>,
    /// Folders switched off (M26.1): their files are hidden from every view, the rows, the
    /// previews and the files on disk stay. The same newline-separated form as `roots`.
    pub roots_off: Vec<String>,
    /// Passes switched off per catalog (M26.9): only the exceptions, keyed by the root path. A
    /// root that is not listed runs every pass; a root that is gone keeps no key.
    pub root_passes: std::collections::BTreeMap<String, Vec<Pass>>,
    /// The integrity reminder (M10): the folder and the manifest the term belongs to,
    /// the interval in days (0 — the reminder is off) and the result of the last pass.
    pub verify_root: String,
    pub verify_manifest: String,
    pub verify_interval_days: u32,
    /// RFC3339 UTC of the last complete pass over the archive (a manifest or a check).
    pub verify_last_at: String,
    pub verify_last_ok: bool,
    /// The same report text that goes to `<cache>/photocat/verify-last.txt`.
    pub verify_last_report: String,
    /// The interface language (M21, ADR 0040): `en` is the main one, `ru` the second.
    pub lang: photocat_core::i18n::Lang,
    /// The interface theme (M22, ADR 0044): dark by default, light at the owner's choice.
    pub theme: ThemeMode,
    /// The renderer the window last opened with, written by the window itself (M37.4): the backend,
    /// the device type and its name, so `doctor` can tell a GPU from a software rasterizer when a
    /// remote session makes video slow.
    pub ui_renderer: String,
    /// The update check (M34.3): how often the app looks for a newer release, whether the owner
    /// has answered the one-time question and what the last answer was. `update_etag` is sent back
    /// as `If-None-Match`, and `update_latest` holds the release the last check read, so a start
    /// shows what is known without another request.
    pub update_check: photocat_core::update::Check,
    pub update_asked: bool,
    pub update_consent: bool,
    pub update_etag: String,
    pub update_checked_at: String,
    pub update_latest: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            models_dir: cache_dir().join("models"),
            model_id: String::new(),
            model_checked_at: 0,
            max_model_mb: 250,
            index_jobs: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(8)
                .clamp(2, 16),
            max_dist: 6,
            tag_show: 0.22,
            tag_margin: 0.01,
            tag_show_pct: 70,
            ocr_lang: "rus+eng".into(),
            tools: photocat_core::tools::Tools::default(),
            face_threshold: 0.45,
            face_match: 0.50,
            face_match_margin: 0.03,
            tile_size: 150.0,
            preview_size: PreviewSize::Auto,
            preview_quality: 75,
            ui_scale: 1.0,
            grid_layout: GridLayout::Months,
            grid_sort: GridSort::DateDesc,
            cell_style: CellStyle::Tiles,
            hover_preview: false,
            album_sort: AlbumSort::Position,
            album_list: false,
            roots: Vec::new(),
            roots_off: Vec::new(),
            root_passes: std::collections::BTreeMap::new(),
            verify_root: String::new(),
            verify_manifest: String::new(),
            // 30 days is a calm term for a family archive; 0 switches the reminder off.
            verify_interval_days: 30,
            verify_last_at: String::new(),
            verify_last_ok: false,
            verify_last_report: String::new(),
            // The project continues in English; Russian stays a choice in the settings.
            ui_renderer: String::new(),
            // The update check looks once a day after the owner has agreed to it (M34.3).
            update_check: photocat_core::update::Check::Daily,
            update_asked: false,
            update_consent: false,
            update_etag: String::new(),
            update_checked_at: String::new(),
            update_latest: String::new(),
            lang: photocat_core::i18n::Lang::En,
            // The mock-up paints the dark palette as the main one: a family archive is looked at in the evening.
            theme: ThemeMode::Dark,
        }
    }
}

/// A root without its trailing separator; a lone `/` or `C:\` stays as it is, so the whole
/// drive or the file system can still be named as a folder.
fn trim_root(root: &str) -> &str {
    let trimmed = root.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() { root } else { trimmed }
}

/// Whether `path` lies inside `root` (M26.1, M36.1). A component-wise prefix, not a string one:
/// `/archive2` is not inside `/archive`, and Windows' `\\?\` prefix on either side is the same
/// folder — before M36.1 a row stored as `\\?\C:\photos\a.jpg` never matched the folder the owner
/// picked (`C:\photos`), so the folder switch and the per-catalog passes matched no row at all.
pub fn under_root(path: &str, root: &str) -> bool {
    photocat_core::path::under(path, root)
}

impl Settings {
    /// Whether a file path lies in a folder that is switched off (M26.1). The switch is about
    /// showing, not about deleting: the rows stay in the DB.
    pub fn path_hidden(&self, path: &str) -> bool {
        self.roots_off.iter().any(|root| under_root(path, root))
    }

    /// The preview profile this install renders into (M33.1): the settings and the screen scale
    /// together name the cache folder — `thumbs/320-q75/`.
    pub fn preview_profile(&self) -> photocat_core::derive::Profile {
        photocat_core::derive::Profile::new(
            self.preview_size.side(self.ui_scale),
            self.preview_quality,
        )
    }

    /// Whether this very folder is switched off — the folder list and the catalog block.
    pub fn root_off(&self, root: &str) -> bool {
        let root = trim_root(root);
        self.roots_off.iter().any(|r| trim_root(r) == root)
    }

    /// Switch a folder on or off (M26.1): only the setting changes, no row is touched.
    pub fn set_root_off(&mut self, root: &str, off: bool) {
        let root = trim_root(root).to_string();
        if off {
            if !self.root_off(&root) {
                self.roots_off.push(root);
            }
        } else {
            self.roots_off.retain(|r| trim_root(r) != root);
        }
    }

    /// Whether the pass runs over this file (M26.9). One helper for the GUI and the CLI: the most
    /// specific root that holds the path decides; a file outside every root and a root without an
    /// exception allow the pass. A catalog switched off for display (M26.1) allows no pass at all —
    /// switching it back on lets the passes catch up.
    pub fn pass_allows(&self, path: &str, pass: Pass) -> bool {
        if self.path_hidden(path) {
            return false;
        }
        self.root_passes
            .iter()
            .filter(|(root, _)| under_root(path, root))
            .max_by_key(|(root, _)| trim_root(root).len())
            .is_none_or(|(_, off)| !off.contains(&pass))
    }

    /// Whether this catalog runs a pass — the three boxes of the folder list. A path that is not
    /// a root itself is looked up by the same rule as `pass_allows`.
    pub fn root_pass(&self, root: &str, pass: Pass) -> bool {
        self.root_passes
            .iter()
            .filter(|(key, _)| trim_root(key) == trim_root(root))
            .max_by_key(|(key, _)| trim_root(key).len())
            .is_none_or(|(_, off)| !off.contains(&pass))
    }

    /// Switch one pass off or on for one catalog (M26.9): only the exception list changes, nothing
    /// derived is deleted — the vectors, tags, text and faces stay until the owner forgets them.
    pub fn set_root_pass(&mut self, root: &str, pass: Pass, on: bool) {
        let key = trim_root(root).to_string();
        let list = self.root_passes.entry(key.clone()).or_default();
        if on {
            list.retain(|p| *p != pass);
        } else if !list.contains(&pass) {
            list.push(pass);
        }
        if list.is_empty() {
            self.root_passes.remove(&key);
        }
    }

    /// The release the last check read, when it is newer than the running build (M34.3): the
    /// chip in the status bar and the “What's new” card stand on this one answer.
    pub fn update_available(&self) -> Option<photocat_core::update::Release> {
        let release = photocat_core::update::Release::from_json(&self.update_latest)?;
        photocat_core::update::is_newer(&release.version, photocat_core::version::VERSION)
            .then_some(release)
    }

    /// When the last check answered, in the window's clock; `None` means never.
    pub fn last_update_check(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        parse_stamp(&self.update_checked_at)
    }

    /// The newest release this build knows about, newer or not: the “About” card names it even when
    /// it is the running one, so the answer is not lost to a comparison.
    pub fn known_release(&self) -> Option<photocat_core::update::Release> {
        photocat_core::update::Release::from_json(&self.update_latest)
    }

    /// Drop the exceptions of roots that are no longer in `roots` (M26.9): a catalog that is gone
    /// keeps no key. Returns whether anything left.
    pub fn prune_root_passes(&mut self) -> bool {
        let before = self.root_passes.len();
        self.root_passes.retain(|key, _| {
            self.roots
                .iter()
                .any(|root| trim_root(root) == trim_root(key))
        });
        before != self.root_passes.len()
    }
}

pub fn load_settings(conn: &Connection) -> Settings {
    let mut s = Settings::default();
    let mut has_tag_pct = false;
    let Ok(mut st) = conn.prepare("SELECT key, value FROM settings") else {
        return s;
    };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
    else {
        return s;
    };
    for row in rows.flatten() {
        let (k, v) = row;
        match k.as_str() {
            "models_dir" => s.models_dir = PathBuf::from(v),
            "model_id" => s.model_id = v,
            "model_checked_at" => s.model_checked_at = v.parse().unwrap_or(0),
            "max_model_mb" => s.max_model_mb = v.parse().unwrap_or(s.max_model_mb),
            "index_jobs" => s.index_jobs = v.parse().unwrap_or(s.index_jobs),
            "max_dist" => s.max_dist = v.parse().unwrap_or(s.max_dist),
            "tag_show" => s.tag_show = v.parse().unwrap_or(s.tag_show),
            "tag_margin" => s.tag_margin = v.parse().unwrap_or(s.tag_margin),
            "tag_show_pct" => {
                s.tag_show_pct = v.parse().unwrap_or(s.tag_show_pct).clamp(0, 100);
                has_tag_pct = true;
            }
            "ocr_lang" if !v.trim().is_empty() => s.ocr_lang = v,
            "tool_ffmpeg" => s.tools.ffmpeg = v,
            "tool_ffprobe" => s.tools.ffprobe = v,
            "tool_tesseract" => s.tools.tesseract = v,
            "face_threshold" => s.face_threshold = v.parse().unwrap_or(s.face_threshold),
            "face_match" => s.face_match = v.parse().unwrap_or(s.face_match),
            "face_match_margin" => {
                s.face_match_margin = v.parse().unwrap_or(s.face_match_margin)
            }
            "tile_size" => s.tile_size = v.parse().unwrap_or(s.tile_size),
            "preview_size" => s.preview_size = PreviewSize::parse(&v),
            "preview_quality" => {
                let q = v.parse().unwrap_or(s.preview_quality as u32);
                s.preview_quality = q.clamp(60, 90) as u8;
            }
            "ui_scale" => s.ui_scale = v.parse().unwrap_or(s.ui_scale).clamp(0.5, 4.0),
            "grid_layout" => s.grid_layout = GridLayout::parse(&v),
            "grid_sort" => s.grid_sort = GridSort::parse(&v),
            "cell_style" => s.cell_style = CellStyle::parse(&v),
            "hover_preview" => s.hover_preview = v == "1" || v == "true",
            "album_sort" => s.album_sort = AlbumSort::parse(&v),
            "album_list" => s.album_list = v == "1" || v == "true",
            "roots_off" => {
                s.roots_off = v
                    .lines()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect()
            }
            // Passes switched off per catalog (M26.9): a JSON object root → disabled pass keys.
            "root_passes" => {
                let parsed = serde_json::from_str::<serde_json::Value>(&v)
                    .ok()
                    .and_then(|value| value.as_object().cloned());
                for (root, list) in parsed.unwrap_or_default() {
                    let off: Vec<Pass> = list
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().and_then(Pass::parse))
                                .collect()
                        })
                        .unwrap_or_default();
                    if !off.is_empty() {
                        s.root_passes.insert(trim_root(&root).to_string(), off);
                    }
                }
            }
            "roots" => {
                s.roots = v
                    .lines()
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .collect()
            }
            "verify_root" => s.verify_root = v,
            "verify_manifest" => s.verify_manifest = v,
            "verify_interval_days" => {
                s.verify_interval_days = v.parse().unwrap_or(s.verify_interval_days).min(3650)
            }
            "verify_last_at" => s.verify_last_at = v,
            "verify_last_ok" => s.verify_last_ok = v == "1" || v == "true",
            "verify_last_report" => s.verify_last_report = v,
            "lang" => s.lang = photocat_core::i18n::Lang::parse(&v),
            "theme" => s.theme = ThemeMode::parse(&v),
            "ui_renderer" => s.ui_renderer = v,
            "update_check" => s.update_check = photocat_core::update::Check::parse(&v),
            "update_asked" => s.update_asked = v == "1" || v == "true",
            "update_consent" => s.update_consent = v == "1" || v == "true",
            "update_etag" => s.update_etag = v,
            "update_checked_at" => s.update_checked_at = v,
            "update_latest" => s.update_latest = v,
            _ => {}
        }
    }
    if !has_tag_pct {
        // Migration M15.2: `tag_show` used to be both a filter and a confidence threshold,
        // so the slider drove it down to 0.50. The filter is in percentiles now (70% by
        // default) and confidence is back to ADR 0013 — 0.22 with a margin of 0.01.
        s.tag_show = 0.22;
        s.tag_show_pct = 70;
    }
    // A catalog that was removed from the index keeps no exception (M26.9).
    s.prune_root_passes();
    s
}

pub fn save_settings(conn: &Connection, s: &Settings) -> Result<()> {
    let mut pairs = vec![
        ("models_dir", s.models_dir.to_string_lossy().to_string()),
        ("model_id", s.model_id.clone()),
        ("model_checked_at", s.model_checked_at.to_string()),
        ("max_model_mb", s.max_model_mb.to_string()),
        ("index_jobs", s.index_jobs.to_string()),
        ("max_dist", s.max_dist.to_string()),
        ("tag_show", s.tag_show.to_string()),
        ("tag_margin", s.tag_margin.to_string()),
        ("tag_show_pct", s.tag_show_pct.to_string()),
        ("ocr_lang", s.ocr_lang.clone()),
        ("face_threshold", s.face_threshold.to_string()),
        ("face_match", s.face_match.to_string()),
        ("face_match_margin", s.face_match_margin.to_string()),
        ("tile_size", s.tile_size.to_string()),
        ("preview_size", s.preview_size.as_str().to_string()),
        ("preview_quality", s.preview_quality.to_string()),
        ("ui_scale", s.ui_scale.to_string()),
        ("grid_layout", s.grid_layout.as_str().to_string()),
        ("grid_sort", s.grid_sort.as_str().to_string()),
        ("cell_style", s.cell_style.as_str().to_string()),
        (
            "hover_preview",
            if s.hover_preview { "1" } else { "0" }.to_string(),
        ),
        ("album_sort", s.album_sort.as_str().to_string()),
        (
            "album_list",
            if s.album_list { "1" } else { "0" }.to_string(),
        ),
        ("ui_renderer", s.ui_renderer.clone()),
        ("update_check", s.update_check.as_str().to_string()),
        (
            "update_asked",
            if s.update_asked { "1" } else { "0" }.to_string(),
        ),
        (
            "update_consent",
            if s.update_consent { "1" } else { "0" }.to_string(),
        ),
        ("update_etag", s.update_etag.clone()),
        ("update_checked_at", s.update_checked_at.clone()),
        ("update_latest", s.update_latest.clone()),
        ("roots", s.roots.join("\n")),
        ("roots_off", s.roots_off.join("\n")),
        (
            "root_passes",
            {
                // Only the exceptions, and only for roots that are still in the list.
                let mut obj = serde_json::Map::new();
                for (root, off) in &s.root_passes {
                    if off.is_empty()
                        || !s
                            .roots
                            .iter()
                            .any(|r| trim_root(r) == trim_root(root))
                    {
                        continue;
                    }
                    obj.insert(
                        root.clone(),
                        serde_json::Value::Array(
                            off.iter()
                                .map(|p| serde_json::Value::String(p.key().into()))
                                .collect(),
                        ),
                    );
                }
                serde_json::Value::Object(obj).to_string()
            },
        ),
        ("verify_root", s.verify_root.clone()),
        ("verify_manifest", s.verify_manifest.clone()),
        ("verify_interval_days", s.verify_interval_days.to_string()),
        ("verify_last_at", s.verify_last_at.clone()),
        (
            "verify_last_ok",
            if s.verify_last_ok { "1" } else { "0" }.to_string(),
        ),
        ("verify_last_report", s.verify_last_report.clone()),
        ("lang", s.lang.code().to_string()),
        ("theme", s.theme.as_str().to_string()),
    ];
    for tool in photocat_core::tools::ALL {
        pairs.push((tool.setting_key(), s.tools.get(tool).to_string()));
    }
    for (k, v) in pairs {
        conn.execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![k, v],
        )?;
    }
    Ok(())
}

/// Whether it is time to check the archive against the manifest (M10). Computed from the
/// settings, not from a timer: the application starts nothing itself, it only says "due".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VerifyDue {
    /// No manifest is set — nothing to remind about.
    NoManifest,
    /// The interval is 0 — the owner switched the reminder off.
    Disabled,
    /// The term has not come yet; `days_left` is how many full days remain.
    NotYet { days_left: i64 },
    /// The term has passed; `days_over` is by how many days (0 — exactly due).
    Due { days_over: i64 },
}

/// RFC3339 → UTC. An empty or broken value means `None`.
pub fn parse_stamp(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|d| d.with_timezone(&chrono::Utc))
}

/// The "due / not due" decision in one function: the same for the banner and for the tests.
/// `now` is passed explicitly, so "exactly due" and "an hour ago" are checked without waiting.
///
/// * no manifest → `NoManifest`;
/// * interval 0 → `Disabled`;
/// * the manifest has never been checked (empty or broken date) → `Due`;
/// * a date in the future (the clock was turned back) → `NotYet`: not due yet, no panic;
/// * otherwise — by calendar days.
pub fn verify_due(s: &Settings, now: chrono::DateTime<chrono::Utc>) -> VerifyDue {
    if s.verify_manifest.trim().is_empty() {
        return VerifyDue::NoManifest;
    }
    if s.verify_interval_days == 0 {
        return VerifyDue::Disabled;
    }
    let interval = chrono::Duration::days(i64::from(s.verify_interval_days));
    let Some(last) = parse_stamp(&s.verify_last_at) else {
        return VerifyDue::Due { days_over: 0 };
    };
    let elapsed = now.signed_duration_since(last);
    if elapsed >= interval {
        VerifyDue::Due {
            days_over: (elapsed - interval).num_days(),
        }
    } else {
        let left = (interval - elapsed).num_seconds();
        VerifyDue::NotYet {
            days_left: (left + 86_399) / 86_400,
        }
    }
}

/// One value from `settings` — for service keys like the dictionary version.
/// The interface language on the first launch (M21, ADR 0040): if the owner has not chosen it
/// yet, the system locale is taken and stored — afterwards the language is read from the DB, not guessed again.
pub fn ensure_lang(conn: &Connection) -> Result<()> {
    if get_setting(conn, "lang").is_none() {
        set_setting(conn, "lang", photocat_core::i18n::Lang::from_env().code())?;
    }
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0))
        .ok()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}
