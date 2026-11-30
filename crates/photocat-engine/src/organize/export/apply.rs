//! Applying a plan: the copies, the collision handling, the cache of the target and the report.

use photocat_data::db::{self, Progress};
use photocat_core::derive;
use photocat_core::i18n::{self, Lang};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use super::cache::{load_export_cache, path_hash, save_export_cache, ExportCache};
use super::names::{same_name, split_name};

#[derive(Clone, Debug)]
pub struct ExportDir {
    pub album_id: i64,
    /// The path relative to `out`; includes the name of the album root folder.
    pub rel: PathBuf,
    pub depth: usize,
    pub files: usize,
}

#[derive(Clone, Debug)]
pub struct ExportItem {
    pub album_id: i64,
    pub src: PathBuf,
    pub rel: PathBuf,
    pub sha256: String,
    pub size: i64,
}

/// The export plan: a folder tree and file copies. Nothing is written to disk.
#[derive(Clone, Debug, Default)]
pub struct ExportPlan {
    pub root_id: i64,
    pub out: PathBuf,
    /// The name of the album root folder (relative to `out`).
    pub root: PathBuf,
    pub dirs: Vec<ExportDir>,
    pub items: Vec<ExportItem>,
    /// Files in the app trash: they stay in the album but are not exported to disk.
    pub trashed: usize,
    /// Files whose full path is longer than `MAX_PATH`: skipped with a reason.
    pub too_long: usize,
    /// Names that got a `-2` collision already at the plan stage.
    pub renamed: usize,
    pub bytes: i64,
}

impl ExportPlan {
    pub fn files(&self) -> usize {
        self.items.len()
    }

    /// The summary line for the GUI and the CLI; numbers with units go through `db::human_in`.
    pub fn summary(&self, lang: Lang) -> String {
        let mut s = i18n::fill(
            lang,
            "folders {} · files {} · {}; in the trash and not exported: {}; names with a collision: {}; paths too long: {}",
            &[
                self.dirs.len().to_string(),
                self.items.len().to_string(),
                db::human_in(lang, self.bytes),
                self.trashed.to_string(),
                self.renamed.to_string(),
                self.too_long.to_string(),
            ],
        );
        let empty = self.dirs.iter().filter(|d| d.files == 0).count();
        if empty > 0 {
            s.push_str(&i18n::fill(
                lang,
                "; empty folders: {}",
                &[empty.to_string()],
            ));
        }
        if self.too_long > 0 {
            s.push_str(i18n::t(lang, "; those files are skipped"));
        }
        s
    }

    /// The plan tree: folders with indents and file names. `limit` lines for the window;
    /// the CLI prints everything.
    pub fn outline(&self, limit: usize) -> String {
        let mut by_album: HashMap<i64, Vec<&ExportItem>> = HashMap::new();
        for item in &self.items {
            by_album.entry(item.album_id).or_default().push(item);
        }
        let mut s = String::new();
        let mut used = 0usize;
        for dir in &self.dirs {
            if used >= limit {
                s.push_str("  …\n");
                break;
            }
            let name = dir
                .rel
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| dir.rel.to_string_lossy().to_string());
            let indent = "  ".repeat(dir.depth + 1);
            s.push_str(&format!("{indent}{name}/\n"));
            used += 1;
            if let Some(items) = by_album.get(&dir.album_id) {
                for item in items {
                    if used >= limit {
                        s.push_str(&format!("{indent}  …\n"));
                        break;
                    }
                    let file = item
                        .rel
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    s.push_str(&format!("{indent}  {file}\n"));
                    used += 1;
                }
            }
        }
        s
    }
}

/// The export report. Not a single file in the target was overwritten or deleted.
#[derive(Clone, Debug, Default)]
pub struct ExportReport {
    pub copied: usize,
    /// Files exported already, including under an old number (`stale`).
    pub skipped: usize,
    /// How many skipped files lie in the target under another name: the order is stale.
    pub stale: usize,
    /// Copied under a `-2` name because the name was taken.
    pub renamed: usize,
    pub failed: usize,
    pub bytes: u64,
    pub dirs_created: usize,
    pub cancelled: bool,
    /// What exactly was created — for the report and the "cancel in the middle" test.
    pub created: Vec<PathBuf>,
    pub errors: Vec<String>,
    /// The language of the report (M21.6): the caller sets it before printing; English by default.
    pub lang: Lang,
}

impl fmt::Display for ExportReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = i18n::fill(
            self.lang,
            "exported {} files · {}; {} already exported skipped ({} stale order in the target); {} renamed because of a collision; {} folders created; {} errors",
            &[
                self.copied.to_string(),
                db::human_in(self.lang, self.bytes as i64),
                self.skipped.to_string(),
                self.stale.to_string(),
                self.renamed.to_string(),
                self.dirs_created.to_string(),
                self.failed.to_string(),
            ],
        );
        let tail = if self.cancelled {
            i18n::t(self.lang, "; stopped")
        } else {
            ""
        };
        write!(f, "{text}{tail}")
    }
}


/// Writing the plan to disk: copies only, nothing is overwritten.
/// An existing file with the same sha256 is a skip (the pass is idempotent); with other
/// content it gets a new `-2` name; a file with the same content under an old number
/// means "the order in the target is stale".
pub fn apply_export(
    plan: &ExportPlan,
    lang: Lang,
    progress: Option<&Progress>,
    db: Option<&Path>,
) -> ExportReport {
    let t0 = std::time::Instant::now();
    // The row of this pass (M31.1). The export writes no row of its own, so a cache that cannot
    // be opened only costs the report, never the copies.
    let run = db.and_then(|p| {
        db::runs::Run::start(
            p,
            db::runs::Start {
                kind: "export",
                root: Some(&plan.out.to_string_lossy()),
                media: None,
                threads: 1,
                lang,
            },
        )
        .ok()
    });
    let report = apply_export_in(plan, lang, progress, &db::cache_dir().join("exports"));
    if let Some(run) = run {
        let seconds = t0.elapsed().as_secs_f64();
        let end = db::runs::End {
            total: (report.copied + report.skipped + report.failed) as i64,
            done: report.copied as i64,
            skipped: report.skipped as i64,
            errors: report.failed as i64,
            bytes: report.bytes as i64,
            seconds,
            phases: vec![("total", seconds)],
            outcome: if report.cancelled {
                db::runs::Outcome::Stopped
            } else {
                db::runs::Outcome::Done
            },
            detail: report.to_string(),
        };
        let _ = run.finish(end);
    }
    report
}

/// The same with an explicit cache folder: the tests do not write into the owner's cache.
pub(crate) fn apply_export_in(
    plan: &ExportPlan,
    lang: Lang,
    progress: Option<&Progress>,
    cache_dir: &Path,
) -> ExportReport {
    let mut report = ExportReport::default();
    if let Some(p) = progress {
        p.set_total(plan.items.len());
        p.set_msg(i18n::t(lang, "exporting the album"));
    }
    // A killed pass left `<name>.part` files in the target: they are ours and are removed first,
    // so the folder listing the decision reads is the real one (M29.5).
    photocat_core::atomic::sweep_parts(&plan.out);
    let cache_key = format!("{}-{:08x}", plan.root_id, path_hash(&plan.out));
    let mut cache = load_export_cache(cache_dir, &cache_key);
    let mut hashes: HashMap<PathBuf, String> = HashMap::new();
    let mut created: HashSet<PathBuf> = HashSet::new();
    let mut entries: HashMap<PathBuf, Vec<(String, u64)>> = HashMap::new();

    // The structure matters more than the content: an empty album gives an empty folder too.
    for dir in &plan.dirs {
        let path = plan.out.join(&dir.rel);
        if path.is_dir() {
            continue;
        }
        match std::fs::create_dir_all(&path) {
            Ok(()) => report.dirs_created += 1,
            Err(e) => note_export_error(
                &mut report,
                format!("folder {}: {e}", path.display()),
            ),
        }
    }

    for item in &plan.items {
        if progress.is_some_and(|p| p.cancelled()) {
            report.cancelled = true;
            break;
        }
        let failed_before = report.failed;
        'item: {
            let Ok(meta) = std::fs::metadata(&item.src) else {
                note_export_error(
                    &mut report,
                    format!("no such file: {}", item.src.display()),
                );
                break 'item;
            };
            if !meta.is_file() {
                note_export_error(
                    &mut report,
                    format!("not a regular file: {}", item.src.display()),
                );
                break 'item;
            }
            let parent_rel = item
                .rel
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default();
            let parent = plan.out.join(&parent_rel);
            let planned = plan.out.join(&item.rel);
            let outcome = {
                let list = entries
                    .entry(parent.clone())
                    .or_insert_with(|| read_entries(&parent));
                decide_export(item, &planned, list, &plan.out, &mut cache, &mut hashes, &created)
            };
            match outcome {
                ExportOutcome::Skip => report.skipped += 1,
                ExportOutcome::Stale => {
                    report.skipped += 1;
                    report.stale += 1;
                }
                ExportOutcome::Copy { dst, renamed } => match photocat_core::atomic::copy(&item.src, &dst) {
                    Ok(bytes) => {
                        report.copied += 1;
                        report.bytes += bytes;
                        if renamed {
                            report.renamed += 1;
                        }
                        report.created.push(dst.clone());
                        created.insert(dst.clone());
                        let name = dst
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        if let Some(list) = entries.get_mut(&parent) {
                            list.push((name, bytes));
                        }
                        if let Ok(rel) = dst.strip_prefix(&plan.out) {
                            cache.insert(
                                rel.to_string_lossy().to_string(),
                                (bytes, mtime_ms(&dst), item.sha256.clone()),
                            );
                        }
                    }
                    Err(e) => note_export_error(
                        &mut report,
                        format!("copy {}: {e}", dst.display()),
                    ),
                },
                ExportOutcome::Fail(msg) => note_export_error(&mut report, msg),
            }
        }
        if let Some(p) = progress {
            p.tick();
            if report.failed > failed_before {
                p.error();
            }
        }
    }

    // The "already exported" cache lives in the app cache, not in `--out`: the target stays clean.
    cache.retain(|rel, _| plan.out.join(rel).is_file());
    save_export_cache(cache_dir, &cache_key, &cache);
    if let Some(p) = progress {
        p.finish();
    }
    report
}

/// The decision on one file: what to do with a name that already exists in the target.
enum ExportOutcome {
    Skip,
    Stale,
    Copy { dst: PathBuf, renamed: bool },
    Fail(String),
}

fn decide_export(
    item: &ExportItem,
    planned: &Path,
    list: &[(String, u64)],
    out: &Path,
    cache: &mut ExportCache,
    hashes: &mut HashMap<PathBuf, String>,
    created: &HashSet<PathBuf>,
) -> ExportOutcome {
    let name = item
        .rel
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let exact = list.iter().find(|(n, _)| same_name(n, &name));
    if let Some((_, size)) = exact
        && *size == item.size as u64
    {
        match target_sha(planned, *size, out, cache, hashes) {
            Some(sha) if sha == item.sha256 => return ExportOutcome::Skip,
            Some(_) => {}
            None => {
                return ExportOutcome::Fail(format!(
                    "cannot read the content of the target: {}",
                    planned.display()
                ));
            }
        }
    }
    // The same photo lies in the folder under another number: the order in the target is stale.
    if find_same_content(item, &name, planned, list, out, cache, hashes, created) {
        return ExportOutcome::Stale;
    }
    if exact.is_some() {
        return ExportOutcome::Copy {
            dst: free_numbered(planned, list),
            renamed: true,
        };
    }
    ExportOutcome::Copy {
        dst: planned.to_path_buf(),
        renamed: false,
    }
}

/// Whether this folder holds the same sha256 under another name (and it is not a file
/// created in this very pass: two identical copies in an album are two rows).
#[allow(clippy::too_many_arguments)]
fn find_same_content(
    item: &ExportItem,
    own_name: &str,
    planned: &Path,
    list: &[(String, u64)],
    out: &Path,
    cache: &mut ExportCache,
    hashes: &mut HashMap<PathBuf, String>,
    created: &HashSet<PathBuf>,
) -> bool {
    let parent = planned.parent().unwrap_or(Path::new(""));
    for (name, size) in list {
        if same_name(name, own_name) || *size != item.size as u64 {
            continue;
        }
        let path = parent.join(name);
        if created.contains(&path) {
            continue;
        }
        if target_sha(&path, *size, out, cache, hashes).as_deref() == Some(item.sha256.as_str()) {
            return true;
        }
    }
    false
}


/// The sha256 of a file in the target: the export cache first (if size and mtime match),
/// otherwise an honest read. A content swap that keeps the mtime costs the same as in
/// indexing (AGENTS §8).
fn target_sha(
    path: &Path,
    size: u64,
    out: &Path,
    cache: &mut ExportCache,
    hashes: &mut HashMap<PathBuf, String>,
) -> Option<String> {
    if let Some(sha) = hashes.get(path) {
        return Some(sha.clone());
    }
    let mtime = mtime_ms(path);
    let rel = path.strip_prefix(out).ok()?.to_string_lossy().to_string();
    if let Some((cached_size, cached_mtime, sha)) = cache.get(&rel)
        && *cached_size == size
        && (*cached_mtime == mtime || mtime == 0)
    {
        hashes.insert(path.to_path_buf(), sha.clone());
        return Some(sha.clone());
    }
    let sha = derive::sha256_file(path).ok()?;
    hashes.insert(path.to_path_buf(), sha.clone());
    cache.insert(rel, (size, mtime, sha.clone()));
    Some(sha)
}

fn mtime_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn read_entries(dir: &Path) -> Vec<(String, u64)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.filter_map(|e| e.ok())
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            Some((e.file_name().to_string_lossy().to_string(), meta.len()))
        })
        .collect()
}

/// The first free `name-2.ext`, `name-3.ext`, … in this folder.
fn free_numbered(planned: &Path, list: &[(String, u64)]) -> PathBuf {
    let name = planned
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let (stem, ext) = split_name(&name);
    for k in 2..10_000 {
        let candidate = if ext.is_empty() {
            format!("{stem}-{k}")
        } else {
            format!("{stem}-{k}.{ext}")
        };
        if !list.iter().any(|(n, _)| same_name(n, &candidate)) {
            return planned.with_file_name(candidate);
        }
    }
    planned.to_path_buf()
}

fn note_export_error(report: &mut ExportReport, msg: String) {
    report.failed += 1;
    if report.errors.len() < 20 {
        report.errors.push(msg);
    }
}

