//! The rows the window shows: reload, the catalogs, the pins and the filters that decide
//! which of them reach the grid.

use photocat_data::db::{self, FileRow};
use photocat_core::tools::Tool;
use crate::app::*;
use photocat_ml::embed;
use photocat_core::i18n;
use photocat_ml::ocr;
use anyhow::Result;
use std::collections::{HashMap, HashSet};

/// The rows and counters one read of the database gives the window. The tuple it replaced
/// named sixteen fields by position; the names are the fields of the window.
struct Loaded {
    settings: db::Settings,
    rows: Vec<db::FileRow>,
    trashed: Vec<db::FileRow>,
    tags: HashMap<i64, Vec<(String, f32)>>,
    user_tags: HashMap<i64, Vec<String>>,
    hidden: HashMap<i64, usize>,
    ocr_files: i64,
    ocr_chars: i64,
    face_clusters: Vec<db::FaceCluster>,
    face_views: Vec<db::FaceView>,
    face_faces: i64,
    face_photos: i64,
    face_images: usize,
    face_skipped: usize,
    face_todo: usize,
    face_proposals: Vec<db::FaceProposal>,
    /// The mark of a run that died with the process (M29.6); `None` when the last run ended.
    run_mark: Option<db::RunMark>,
}

impl App {
    pub(crate) fn reload(&mut self) {
        // The sizes of “Settings → Storage” are measured when the pane opens and never kept
        // across a change of the rows (M31.4): a pass that ended, a cleaning or a switch of the
        // catalogue moved them, so the cached numbers leave with the rows they described.
        self.storage_usage = None;
        // The estimate of the preview cache describes the same rows (M33.1).
        self.preview_estimate = None;
        self.db_space = None;
        // While the database is rebuilt the window must not read it (M26.8): `VACUUM` needs the
        // file to itself. The pass reloads once at its end, so nothing is lost by waiting.
        if self.compact_rx.is_some() {
            return;
        }
        let lang = self.settings.lang;
        self.forget_views();
        match self.load_index() {
            Ok(loaded) => self.apply_loaded(loaded),
            Err(e) => {
                self.fail(i18n::fill(lang, "index read error: {}", &[e.to_string()]));
            }
        }
        self.refresh_albums();
        self.refresh_root_counts();
        self.note_hidden_roots();
        // The known release is parsed once here, not on every frame (M34.4): the status bar asks
        // this field, not the JSON in `settings`.
        self.available_update = self.settings.update_available();
    }

    /// The views of the previous read go with the rows they showed. The textures and the
    /// background jobs of the old set are dropped; the files on disk are not touched.
    fn forget_views(&mut self) {
        self.textures.clear();
        self.missing.clear();
        self.photo_cache.clear();
        self.photo_jobs.clear();
        self.photo_loading.clear();
        self.viewer_tex = None;
        self.stop_video();
        self.face_textures.clear();
        self.face_missing.clear();
        self.semantic_hits = None;
        self.file_albums_for = None;
        self.ocr_text.clear();
        self.ocr_snippets.clear();
    }

    /// One read of the database: the visible rows, the counters and the plans of the passes.
    fn load_index(&mut self) -> Result<Loaded> {
        db::open(&self.db_path).and_then(|c| {
            let settings = db::load_settings(&c);
            let run_mark = db::RunMark::load(&c);
            let source = embed::tag_source(embed::active_entry(&settings));
            // A switched-off folder is hidden from every view (M26.1). The rows are dropped here,
            // before they reach `items`, so the grid, the calendar, the albums, the duplicates,
            // the faces, the trash, the search and the counters all see one visible set. Nothing
            // is deleted: the rows, the previews and the files on disk stay, and switching the
            // folder back on needs no pass.
            let all_rows = db::load_all(&c)?;
            let hidden_ids: std::collections::HashSet<i64> = all_rows
                .iter()
                .filter(|r| settings.path_hidden(&r.path))
                .map(|r| r.id)
                .collect();
            let visible: Vec<db::FileRow> = all_rows
                .into_iter()
                .filter(|r| !hidden_ids.contains(&r.id))
                .collect();
            // The catalog scope of the window (M26.7) is a filter like the others: it lives in
            // memory and drops the rows of the other roots before they reach `items`, so the grid,
            // the calendar, the trash, the faces and every counter see one set. The facts of every
            // catalog are read here, before the scope, so the pill and its menu can name them all.
            self.catalog_visible = (visible.len(), visible.iter().map(|r| r.size).sum::<i64>());
            self.catalog_facts = settings
                .roots
                .iter()
                .map(|root| {
                    let (n, b) = visible
                        .iter()
                        .filter(|r| db::under_root(&r.path, root))
                        .fold((0usize, 0i64), |(n, b), r| (n + 1, b + r.size));
                    (root.clone(), n, b)
                })
                .collect();
            if let Some(scope) = &self.catalog_scope
                && !settings.roots.iter().any(|r| r == scope)
            {
                self.catalog_scope = None;
            }
            let in_scope = |path: &str| match &self.catalog_scope {
                None => true,
                Some(scope) => db::under_root(path, scope),
            };
            let rows: Vec<db::FileRow> =
                visible.into_iter().filter(|r| in_scope(&r.path)).collect();
            let trashed: Vec<db::FileRow> = db::load_trashed(&c)?
                .into_iter()
                .filter(|r| !settings.path_hidden(&r.path) && in_scope(&r.path))
                .collect();
            let mut tags = db::load_tags(&c, &source)?;
            let mut user_tags = db::load_user_tags(&c)?;
            let mut hidden = db::load_hidden_counts(&c)?;
            tags.retain(|id, _| !hidden_ids.contains(id));
            user_tags.retain(|id, _| !hidden_ids.contains(id));
            hidden.retain(|id, _| !hidden_ids.contains(id));
            // The counters that come from the DB alone are recomputed over the visible set (M26.1).
            let (ocr_files, ocr_chars) = {
                let per = db::ocr_file_counts(&c)?;
                let mut n = 0i64;
                let mut chars = 0i64;
                for r in &rows {
                    if let Some(&c2) = per.get(&r.id) {
                        n += 1;
                        chars += c2;
                    }
                }
                (n, chars)
            };
            let face_views: Vec<db::FaceView> = db::load_face_views(&c, None)?
                .into_iter()
                .filter(|v| !settings.path_hidden(&v.path) && in_scope(&v.path))
                .collect();
            let visible_clusters: std::collections::HashSet<i64> =
                face_views.iter().filter_map(|v| v.cluster_id).collect();
            // A named group stays even when its photos are all hidden: the name is the owner's.
            let face_clusters: Vec<db::FaceCluster> = db::load_face_clusters(&c)?
                .into_iter()
                .filter(|cl| !cl.label.is_empty() || visible_clusters.contains(&cl.id))
                .collect();
            // The quarantine (M26.17): a proposal about a hidden file is not shown, so a
            // switched-off catalog takes its faces out of the list as it does everywhere else.
            let face_proposals: Vec<db::FaceProposal> = db::load_face_proposals(&c)?
                .into_iter()
                .filter(|p| !settings.path_hidden(&p.face.path) && in_scope(&p.face.path))
                .collect();
            let face_faces = face_views.len() as i64;
            let face_photos = face_views
                .iter()
                .map(|v| v.file_id)
                .collect::<std::collections::HashSet<i64>>()
                .len() as i64;
            let scans = db::face_scan_shas(&c)?;
            // A catalog with the face pass off is counted apart and not planned for (M26.9).
            let face_allowed = |r: &db::FileRow| settings.pass_allows(&r.path, db::Pass::Faces);
            let face_images = rows
                .iter()
                .filter(|r| r.kind == "image" && face_allowed(r))
                .count();
            let face_skipped = rows
                .iter()
                .filter(|r| r.kind == "image" && !face_allowed(r))
                .count();
            let face_todo = rows
                .iter()
                .filter(|r| {
                    r.kind == "image" && face_allowed(r) && scans.get(&r.id) != Some(&r.sha256)
                })
                .count();
            Ok(Loaded {
                settings,
                rows,
                trashed,
                tags,
                user_tags,
                hidden,
                ocr_files,
                ocr_chars,
                face_clusters,
                face_views,
                face_faces,
                face_photos,
                face_images,
                face_skipped,
                face_todo,
                face_proposals,
                run_mark,
            })
        })
    }

    /// The rows and counters of a fresh read reach the window, and the selection keeps
    /// only the files that still exist.
    fn apply_loaded(&mut self, loaded: Loaded) {
        let Loaded {
            settings,
            rows,
            trashed,
            tags,
            user_tags,
            hidden,
            ocr_files,
            ocr_chars,
            face_clusters,
            face_views,
            face_faces,
            face_photos,
            face_images,
            face_skipped,
            face_todo,
            face_proposals,
            run_mark,
        } = loaded;
        // The language comes from the settings that have just been read: the `lang` of
        // this frame is still the default one on the first load, and the first status line
        // stayed English in a Russian window (M22.12).
        let loaded_lang = settings.lang;
        // M29.2: a reload is not an action of the owner, so it never talks over a failure that is
        // still waiting for an answer. Every other message gives way to the count line.
        if !self.status_failed() {
            self.status = i18n::fill(
                loaded_lang,
                "{} in the index, {}",
                &[
                    i18n::count(loaded_lang, rows.len(), "file"),
                    db::human_in(loaded_lang, rows.iter().map(|r| r.size).sum()),
                ],
            );
        }
        self.settings = settings;
        self.tag_defs =
            embed::ensure_tag_defs(&self.db_path, embed::active_entry(&self.settings))
                .unwrap_or_default();
        self.tools_input = self.settings.tools.clone();
        // Check tesseract and the other programs by the paths from the settings — once.
        self.tesseract = self.settings.tools.probe(Tool::Tesseract);
        self.refresh_tool_states();
        self.models_dir_input = self.settings.models_dir.to_string_lossy().to_string();
        self.max_dist = self.settings.max_dist;
        self.tile_size = self.settings.tile_size.clamp(100.0, 260.0);
        self.roots = self.settings.roots.clone();
        // The "Integrity" screen knows the archive and the place for the manifest by default:
        // one press instead of three fields typed by hand. If the owner has already configured
        // a reminder (M10) — take exactly its folder and manifest.
        if !self.settings.verify_root.trim().is_empty() {
            self.integrity_a = self.settings.verify_root.clone();
        }
        if self.integrity_a.trim().is_empty()
            && let Some(first) = self.roots.first()
        {
            self.integrity_a = first.clone();
        }
        if !self.settings.verify_manifest.trim().is_empty() {
            self.integrity_manifest = self.settings.verify_manifest.clone();
        }
        if self.integrity_manifest.trim().is_empty() {
            self.integrity_manifest = db::cache_dir()
                .join("manifest.sha256")
                .to_string_lossy()
                .into_owned();
        }
        // "Time to check" is recomputed on load and after every pass, not on every frame:
        // the term changes once a day.
        self.verify_due = db::verify_due(&self.settings, chrono::Utc::now());
        // M29.6: the mark belongs to a run that is over. While this window runs a pass, the pass
        // row is the news and the mark on disk is that very run.
        if self.rx.is_none() {
            self.interrupted = run_mark;
        }
        self.items = rows;
        self.refresh_missing_previews();
        self.trash_items = trashed;
        self.tag_dists = embed::tag_distributions(&tags);
        self.tags = tags;
        self.user_tags = user_tags;
        self.hidden_tags = hidden;
        self.ocr_files = ocr_files;
        self.ocr_chars = ocr_chars;
        self.face_clusters = face_clusters;
        self.face_views = face_views;
        self.face_faces = face_faces;
        self.face_photos = face_photos;
        self.face_images = face_images;
        self.face_skipped = face_skipped;
        self.face_todo = face_todo;
        self.face_proposals = face_proposals;
        if !self
            .face_clusters
            .iter()
            .any(|c| Some(c.id) == self.face_selected_cluster)
        {
            self.face_selected_cluster = None;
            self.face_label_input.clear();
        }
        if let Ok(plan) = ocr::plan(&self.db_path, false) {
            self.ocr_candidates = plan.candidates;
            self.ocr_skipped = plan.pass_skipped;
            self.ocr_remaining = plan.todo;
        }
        self.groups.clear();
        self.init_calendar();
        // The selection lives in memory: after the index is re-read only the files that still
        // exist remain in it, and the comparison set is fresh.
        let alive: HashSet<i64> = self.items.iter().map(|r| r.id).collect();
        self.picked.retain(|id| alive.contains(id));
        self.pick_anchor = self.pick_anchor.filter(|id| alive.contains(id));
        if self.selected.is_some_and(|id| !alive.contains(&id)) {
            self.selected = None;
        }
        self.pick_scope = self.pick_scope_now();
    }

    /// The state is visible, not guessed: the status line says how many files the
    /// switched-off folders keep out of the views (M26.1). The rows themselves are intact.
    fn note_hidden_roots(&mut self) {
    self.refresh_albums();
    self.refresh_root_counts();
    // The state is visible, not guessed: the status line says how many files the switched-off
    // folders keep out of the views (M26.1). The rows themselves are intact.
    let hidden: usize = self
        .settings
        .roots_off
        .iter()
        .map(|r| self.root_counts.get(r).copied().unwrap_or(0))
        .sum();
    if hidden > 0 && !self.status_failed() {
        let lang = self.settings.lang;
        self.status.push_str(&i18n::fill(
            lang,
            " · {} in switched-off folders",
            &[i18n::count(lang, hidden, "file")],
        ));
    }
    }


    /// The files of each root for the folder list: one pass over the index, not one per frame.
    /// A switched-off root is counted too — the switch hides, it does not delete (M26.1).
    pub(crate) fn refresh_root_counts(&mut self) {
        self.root_counts = db::root_file_counts(&self.db_path, &self.roots)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default();
    }

    /// The album tree and the files of the open node (M19). DB rows only.
    pub(crate) fn refresh_albums(&mut self) {
        let lang = self.settings.lang;
        // The album contents changed — the "Albums" row in the card is read anew.
        self.file_albums_for = None;
        let loaded = db::open(&self.db_path).and_then(|c| {
            let tree = db::albums_tree(&c)?;
            let items = match self.album_selected {
                Some(id) if tree.iter().any(|n| n.id == id) => Some(db::album_items(&c, id)?),
                _ => None,
            };
            Ok((tree, items))
        });
        match loaded {
            Ok((tree, items)) => {
                if self.album_expanded.is_empty() {
                    for node in tree.iter().filter(|n| n.parent_id == 0) {
                        self.album_expanded.insert(node.id);
                    }
                }
                self.albums = tree;
                match items {
                    Some(rows) => self.set_album_rows(rows),
                    None => {
                        self.album_selected = None;
                        self.album_files.clear();
                        self.album_set.clear();
                        self.album_trashed = 0;
                        if self.settings.grid_sort == db::GridSort::Album {
                            self.settings.grid_sort = db::GridSort::DateDesc;
                            self.save_settings();
                        }
                    }
                }
            }
            Err(e) => self.fail(i18n::fill(lang, "albums not read: {}", &[e.to_string()])),
        }
    }

    pub(crate) fn set_album_rows(&mut self, rows: Vec<FileRow>) {
        // The catalog scope reaches the open album too (M26.7): its photos come from the DB, not
        // from `items`, so the same filter is applied here.
        let rows: Vec<FileRow> = match &self.catalog_scope {
            None => rows,
            Some(scope) => rows
                .into_iter()
                .filter(|r| db::under_root(&r.path, scope))
                .collect(),
        };
        self.album_trashed = rows.iter().filter(|r| r.trashed_at.is_some()).count();
        self.album_files = rows
            .into_iter()
            .filter(|r| r.trashed_at.is_none())
            .map(|r| r.id)
            .collect();
        self.album_set = self.album_files.iter().copied().collect();
    }

    pub(crate) fn filtered(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        let album_scope =
            self.view == View::Albums && self.album_selected.is_some() && !self.album_browse_all;
        let mut out: Vec<usize> =
            self.items
                .iter()
                .enumerate()
                .filter(|(_, r)| !album_scope || self.album_set.contains(&r.id))
                .filter(|(_, r)| match self.kind_filter {
                    KindFilter::All => true,
                    KindFilter::Images => r.kind == "image",
                    KindFilter::Videos => r.kind == "video",
                })
                .filter(|(_, r)| {
                    q.is_empty()
                        || r.path.to_lowercase().contains(&q)
                        || r.taken_at.clone().unwrap_or_default().contains(&q)
                })
                .filter(|(_, r)| match &self.year_filter {
                    None => true,
                    Some(pick) => pick.matches(r.taken_at.as_deref()),
                })
                .filter(|(_, r)| !self.only_no_date || r.taken_at.is_none())
                .filter(|(_, r)| !self.only_no_preview || self.has_no_preview(r))
                .filter(|(_, r)| {
                    self.tag_filters.iter().all(|want| {
                        self.user_tags
                            .get(&r.id)
                            .is_some_and(|tags| tags.iter().any(|t| t == want))
                            || self.tags.get(&r.id).is_some_and(|t| {
                                embed::tag_above(t, want, self.tag_threshold(want))
                            })
                    })
                })
                .map(|(i, _)| i)
                .collect();
        if let Some(hits) = &self.semantic_hits {
            let rank: HashMap<i64, usize> =
                hits.iter().enumerate().map(|(n, id)| (*id, n)).collect();
            out.retain(|&i| rank.contains_key(&self.items[i].id));
            out.sort_by_key(|&i| rank.get(&self.items[i].id).copied().unwrap_or(usize::MAX));
        }
        out
    }

    /// The only place where the tile order is decided (M17).
    /// In a semantic search the search sets the order, otherwise `settings.grid_sort` does.
    /// The key is total and stable: the date (or the name or size), then `id`, so equal dates
    /// are not reshuffled between frames. The grid, the full screen and the selection (M18)
    /// take their order only from here.
    pub(crate) fn ordered(&self, visible: &[usize]) -> Vec<usize> {
        let mut out = visible.to_vec();
        if self.semantic_hits.is_some() {
            // `filtered()` has already given the indices in descending similarity.
            return out;
        }
        let items = &self.items;
        match self.settings.grid_sort {
            db::GridSort::DateDesc => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                cmp_date_none_last(ra.taken_at.as_deref(), rb.taken_at.as_deref(), true)
                    .then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::DateAsc => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                cmp_date_none_last(ra.taken_at.as_deref(), rb.taken_at.as_deref(), false)
                    .then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::Name => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                file_name(&ra.path)
                    .to_lowercase()
                    .cmp(&file_name(&rb.path).to_lowercase())
                    .then(ra.path.cmp(&rb.path))
                    .then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::SizeDesc => out.sort_by(|&a, &b| {
                let (ra, rb) = (&items[a], &items[b]);
                rb.size.cmp(&ra.size).then(ra.id.cmp(&rb.id))
            }),
            db::GridSort::Album => {
                // Album order is data (M19). Outside an open album or in the temporary "All files"
                // look it reads as the date ↓.
                if self.view == View::Albums
                    && self.album_selected.is_some()
                    && !self.album_browse_all
                {
                    let rank: HashMap<i64, usize> = self
                        .album_files
                        .iter()
                        .enumerate()
                        .map(|(n, id)| (*id, n))
                        .collect();
                    out.sort_by_key(|&i| {
                        (
                            rank.get(&items[i].id).copied().unwrap_or(usize::MAX),
                            items[i].id,
                        )
                    });
                } else {
                    out.sort_by(|&a, &b| {
                        let (ra, rb) = (&items[a], &items[b]);
                        cmp_date_none_last(ra.taken_at.as_deref(), rb.taken_at.as_deref(), true)
                            .then(ra.id.cmp(&rb.id))
                    });
                }
            }
        }
        out
    }

    /// Whether this file has no preview (M25.4): either the index never built one, or the preview
    /// it names is no longer on disk.
    pub(crate) fn has_no_preview(&self, r: &db::FileRow) -> bool {
        r.thumb.is_none() || self.previews_missing.contains(&r.id)
    }

    /// The files whose preview is recorded but missing on disk. Read once per `reload`, so the
    /// filter does not stat the cache on every frame (M25.4).
    pub(crate) fn refresh_missing_previews(&mut self) {
        let thumbs = self.thumbs_dir.clone();
        self.previews_missing = self
            .items
            .iter()
            .filter(|r| {
                r.thumb
                    .as_deref()
                    .is_some_and(|rel| !thumbs.join(rel).exists())
            })
            .map(|r| r.id)
            .collect();
    }
}
