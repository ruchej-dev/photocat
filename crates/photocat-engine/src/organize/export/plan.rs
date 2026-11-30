//! The export plan: the album tree, the numbering and the name of every copy. Nothing is
//! written to disk here.

use photocat_data::db::{self, FileRow};
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::super::plan::validate_tokens;
use super::apply::{ExportDir, ExportItem, ExportPlan};
use super::names::{dir_component, export_name, name_key, number_width, split_name};
use super::{EXPORT_PLACEHOLDERS, EXPORT_TEMPLATE, MAX_PATH};

/// An album ready for export: a tree node and its files in album order.
#[derive(Clone, Debug)]
pub struct ExportAlbum {
    pub id: i64,
    pub parent_id: i64,
    pub name: String,
    pub files: Vec<FileRow>,
}

/// Data from the DB (`db::album_export_data`) turned into what `plan_album` understands.
pub fn export_albums(data: Vec<(db::AlbumNode, Vec<FileRow>)>) -> Vec<ExportAlbum> {
    data.into_iter()
        .map(|(node, files)| ExportAlbum {
            id: node.id,
            parent_id: node.parent_id,
            name: node.name,
            files,
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct ExportOptions {
    /// The folder inside which the root folder of the album is created.
    pub out: PathBuf,
    /// The file name template; `{n}_{orig}` by default.
    pub name: String,
    pub tags: HashMap<i64, Vec<(String, f32)>>,
    pub tag_show: f32,
    pub tag_margin: f32,
}

impl ExportOptions {
    pub fn new(out: impl Into<PathBuf>) -> Self {
        Self {
            out: out.into(),
            name: EXPORT_TEMPLATE.to_string(),
            tags: HashMap::new(),
            tag_show: 0.22,
            tag_margin: 0.01,
        }
    }
}


pub fn validate_export_template(tpl: &str) -> Result<()> {
    validate_tokens(tpl, &EXPORT_PLACEHOLDERS)
}

/// `--out` must exist, be a folder and not lie inside the archive folder.
pub fn check_out_dir(out: &Path, roots: &[String]) -> Result<()> {
    if !out.exists() {
        anyhow::bail!(
            "the target folder does not exist: {} — create it yourself",
            out.display()
        );
    }
    if !out.is_dir() {
        anyhow::bail!("the target is not a folder: {}", out.display());
    }
    // The one spelling (M36.1): `canonicalize` on Windows answers with `\\?\C:\…` and the roots
    // come from the folder list as the owner typed them.
    let canon = out.canonicalize().unwrap_or_else(|_| out.to_path_buf());
    for root in roots {
        if photocat_core::path::under(&canon.to_string_lossy(), root) {
            anyhow::bail!(
                "an export inside the archive folder is forbidden: {} — choose a folder outside {}",
                out.display(),
                root
            );
        }
    }
    Ok(())
}

/// The export plan: the folder tree of the album and file copies. Creates nothing.
pub fn plan_album(albums: &[ExportAlbum], opts: &ExportOptions) -> Result<ExportPlan> {
    let Some(root) = albums.first() else {
        anyhow::bail!("the album is empty — there is nothing to export");
    };
    let root_name = dir_component(&root.name, root.id);
    let root_rel = PathBuf::from(&root_name);
    let root_path = opts.out.join(&root_rel);
    if root_path.exists() && !root_path.is_dir() {
        anyhow::bail!(
            "{} already holds a file “{root_name}” where a folder is needed",
            opts.out.display()
        );
    }
    let mut plan = ExportPlan {
        root_id: root.id,
        out: opts.out.clone(),
        root: root_rel.clone(),
        ..Default::default()
    };
    let mut dir_rel: HashMap<i64, PathBuf> = HashMap::new();
    dir_rel.insert(root.id, root_rel.clone());
    // Names among siblings: compared case-insensitively everywhere, not only on Windows
    // and macOS. Albums in the DB already ignore case, so being stricter means being
    // more predictable.
    let mut used: HashMap<i64, HashSet<String>> = HashMap::new();
    used.entry(root.id)
        .or_default()
        .insert(name_key(&root_name));

    for album in albums {
        let rel = if album.id == root.id {
            root_rel.clone()
        } else {
            let Some(parent) = dir_rel.get(&album.parent_id).cloned() else {
                continue;
            };
            let base = dir_component(&album.name, album.id);
            let taken = used.entry(album.parent_id).or_default();
            let mut name = base.clone();
            let mut k = 2;
            while taken.contains(&name_key(&name)) {
                name = format!("{base}-{k}");
                k += 1;
                plan.renamed += 1;
            }
            taken.insert(name_key(&name));
            parent.join(name)
        };
        dir_rel.insert(album.id, rel.clone());
        let live: Vec<&FileRow> = album
            .files
            .iter()
            .filter(|r| r.trashed_at.is_none())
            .collect();
        plan.trashed += album.files.len() - live.len();
        let depth = rel.components().count().saturating_sub(1);
        plan.dirs.push(ExportDir {
            album_id: album.id,
            rel: rel.clone(),
            depth,
            files: live.len(),
        });
        let width = number_width(live.len());
        let mut used_names: HashSet<String> = HashSet::new();
        for (position, row) in live.iter().enumerate() {
            let mut name = export_name(&opts.name, row, opts, position + 1, width);
            let (stem, ext) = split_name(&name);
            let mut k = 2;
            while used_names.contains(&name_key(&name)) {
                name = if ext.is_empty() {
                    format!("{stem}-{k}")
                } else {
                    format!("{stem}-{k}.{ext}")
                };
                k += 1;
                plan.renamed += 1;
            }
            used_names.insert(name_key(&name));
            let file_rel = rel.join(&name);
            let full = opts.out.join(&file_rel);
            if full.as_os_str().len() > MAX_PATH {
                plan.too_long += 1;
                continue;
            }
            plan.items.push(ExportItem {
                album_id: album.id,
                src: PathBuf::from(&row.path),
                rel: file_rel,
                sha256: row.sha256.clone(),
                size: row.size,
            });
            plan.bytes += row.size;
        }
    }
    Ok(plan)
}
