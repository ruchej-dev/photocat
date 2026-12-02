//! The passes a screen starts: indexing, CLIP, OCR and the word search.

use photocat_data::db::{self, Progress};
use photocat_core::i18n::t;
use crate::app::*;
use photocat_ml::embed;
use photocat_core::i18n;
use photocat_engine::index;
use photocat_ml::ocr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

impl App {
    /// The one place that says what a running pass blocks (M29.4). `None` means the action works
    /// now; otherwise the reason names the pass, what is left of it and the way out.
    ///
    /// The list is short on purpose: since M29.1 the database is writable during a run, so a pass
    /// blocks only the four actions that write the same data it is writing. A button that is
    /// unavailable for any other reason (nothing selected, no model) keeps its own hint.
    pub(crate) fn busy_reason(&self, action: BusyAction) -> Option<String> {
        let lang = self.settings.lang;
        let (pass, progress) = self
            .running_pass_list()
            .into_iter()
            .find(|(pass, _)| action.blocked_by(*pass))?;
        let name = pass.label(lang).to_string();
        // `VACUUM` reports nothing and cannot be stopped: promising a count or a "Stop" there
        // would be a lie (M26.8).
        if !pass.stoppable() {
            return Some(i18n::fill(
                lang,
                "“{}” is running — this pass cannot be stopped, wait for it",
                &[name],
            ));
        }
        // The progress is known once the pass counted its work: before that the reason names the
        // pass alone rather than inventing a number.
        let left = progress
            .map(|p| p.total().saturating_sub(p.done()))
            .filter(|n| *n > 0);
        Some(match left {
            Some(n) => {
                let noun = pass.noun().unwrap_or("file");
                i18n::fill(
                    lang,
                    "“{}” is running, {} to go — wait, or press Stop",
                    &[name, i18n::count(lang, n, noun)],
                )
            }
            None => i18n::fill(
                lang,
                "“{}” is running — wait, or press Stop",
                &[name],
            ),
        })
    }

    pub(crate) fn start_embed(&mut self) {
        let lang = self.settings.lang;
        if self.embed_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.embed_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.embed_rx = Some(rx);
        self.status = t(lang, "CLIP: computing the embeddings and the tags…").into();
        std::thread::spawn(move || {
            let r = embed::embed_and_retag(&db_path, 8, 8, Some(progress));
            let _ = tx.send(r);
        });
    }

    /// `Some(id)` — this photo only (the main action), `None` — a batch pass over the candidates.
    pub(crate) fn start_ocr(&mut self, file: Option<i64>) {
        let lang = self.settings.lang;
        if self.ocr_rx.is_some() || self.tesseract.is_none() {
            return;
        }
        let db_path = self.db_path.clone();
        let progress = Arc::new(Progress::default());
        self.ocr_progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.ocr_rx = Some(rx);
        self.status = match file {
            Some(id) => {
                let name = self
                    .items
                    .iter()
                    .find(|r| r.id == id)
                    .and_then(|r| {
                        Path::new(&r.path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| t(lang, "the selected photo").into());
                i18n::fill(lang, "OCR: recognizing the text of {}…", &[name])
            }
            None => i18n::fill(
                lang,
                "OCR: a batch pass over {} candidates…",
                &[self.ocr_candidates.to_string()],
            ),
        };
        std::thread::spawn(move || {
            let r = match file {
                Some(id) => ocr::run_files(&db_path, &[id], Some(progress)),
                None => {
                    let jobs = std::thread::available_parallelism()
                        .map(|n| n.get())
                        .unwrap_or(4)
                        .clamp(2, 8);
                    ocr::run(&db_path, jobs, false, Some(progress))
                }
            };
            let _ = tx.send(r);
        });
    }

    pub(crate) fn start_search(&mut self) {
        let lang = self.settings.lang;
        let q = self.semantic_query.trim().to_string();
        if q.is_empty() {
            self.semantic_hits = None;
            self.ocr_snippets.clear();
            return;
        }
        self.ocr_snippets.clear();
        if self.search_ocr {
            let t = std::time::Instant::now();
            let res = db::open(&self.db_path).and_then(|c| db::search_ocr(&c, &q, 200));
            match res {
                Ok(hits) => {
                    self.status = i18n::fill(
                        lang,
                        "text search “{}”: {} files in {} ms",
                        &[
                            q.to_string(),
                            hits.len().to_string(),
                            t.elapsed().as_millis().to_string(),
                        ],
                    );
                    self.ocr_snippets = hits.iter().cloned().collect();
                    self.semantic_hits = Some(hits.into_iter().map(|(id, _)| id).collect());
                }
                Err(e) => self.fail(i18n::fill(
                    lang,
                    "the text search failed: {}",
                    &[e.to_string()],
                )),
            }
            return;
        }
        if !embed::model_present(&self.settings) {
            self.fail(t(
                lang,
                "the word search is unavailable: the model is not downloaded (see the Settings)",
            ).to_string());
            return;
        }
        if let Some(model) = self.ml_model.as_mut() {
            let t = std::time::Instant::now();
            match embed::search(&self.db_path, model, &q, 200) {
                Ok(hits) => {
                    self.status = i18n::fill(
                        lang,
                        "word search “{}”: {} files in {} ms",
                        &[
                            q.to_string(),
                            hits.len().to_string(),
                            t.elapsed().as_millis().to_string(),
                        ],
                    );
                    self.semantic_hits = Some(hits.into_iter().map(|(id, _)| id).collect());
                }
                Err(e) => self.fail(i18n::fill(lang, "the search failed: {}", &[e.to_string()])),
            }
            return;
        }
        if self.search_rx.is_some() {
            return;
        }
        let db_path = self.db_path.clone();
        let settings = self.settings.clone();
        let (tx, rx) = mpsc::channel();
        self.search_rx = Some(rx);
        self.status = i18n::fill(
            lang,
            "CLIP: loading the model for the query “{}”…",
            std::slice::from_ref(&q),
        );
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let res = embed::Model::load(&settings, 8).and_then(|mut model| {
                let hits = embed::search(&db_path, &mut model, &q, 200)?;
                let ms = t.elapsed().as_secs_f32() * 1000.0;
                Ok((model, hits, ms))
            });
            let _ = tx.send(res);
        });
    }

    pub(crate) fn start_index(&mut self) {
        let roots = self.roots.clone();
        self.index_roots(roots);
    }

    /// The note about a run that died with the process leaves the window for good (M29.6): the mark
    /// is removed from the settings, so the next launch says nothing about it.
    pub(crate) fn dismiss_run_mark(&mut self) {
        let lang = self.settings.lang;
        self.interrupted = None;
        let res = db::open(&self.db_path).and_then(|c| db::RunMark::clear(&c));
        match res {
            Ok(()) => self.status = t(lang, "the note about the interrupted pass is gone").into(),
            Err(e) => self.fail(i18n::fill(
                lang,
                "the note about the interrupted pass is not removed: {}",
                &[e.to_string()],
            )),
        }
    }

    /// Index exactly these catalogs (M26.7): "Re-index" of the catalog menu passes every root and
    /// "Index this catalog" of the folder list passes one. Paths are typed nowhere any more — the
    /// picker and the folder list own them.
    pub(crate) fn index_roots(&mut self, roots: Vec<String>) {
        let lang = self.settings.lang;
        let mut roots: Vec<PathBuf> = roots.into_iter().map(PathBuf::from).collect();
        if roots.is_empty() {
            self.fail(t(
                lang,
                "connect a catalog first: the “+” above the catalog pill, or “Connect a catalog…” in its menu",
            ).to_string());
            return;
        }
        // A switched-off folder is skipped: no new rows, and switching it back on needs no pass
        // because the rows are still there (M26.1).
        let closed: Vec<String> = roots
            .iter()
            .filter(|r| self.settings.root_off(&r.to_string_lossy()))
            .map(|r| r.display().to_string())
            .collect();
        roots.retain(|r| !self.settings.root_off(&r.to_string_lossy()));
        if roots.is_empty() {
            self.fail(i18n::fill(
                lang,
                "every folder is switched off: {} — switch one on in the folder list",
                &[closed.join(", ")],
            ));
            return;
        }
        let missing: Vec<String> = roots
            .iter()
            .filter(|r| !r.is_dir())
            .map(|r| r.display().to_string())
            .collect();
        roots.retain(|r| r.is_dir());
        if roots.is_empty() {
            self.fail(i18n::fill(
                lang,
                "not a folder: {}",
                &[missing.join(", ").to_string()],
            ));
            return;
        }
        let db_path = self.db_path.clone();
        let tools = self.settings.tools.clone();
        // The preview profile is read here, in the window, because `Auto` needs the screen scale
        // the pass has no way to know (M33.1).
        let profile = self.settings.preview_profile();
        let jobs = self.settings.index_jobs;
        let lang = self.settings.lang;
        let progress = Arc::new(Progress::default());
        self.progress = Some(progress.clone());
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.status = if roots.len() == 1 {
            i18n::fill(lang, "indexing {}…", &[roots[0].display().to_string()])
        } else {
            i18n::fill(lang, "indexing {} folders…", &[roots.len().to_string()])
        };
        if !missing.is_empty() {
            self.status.push_str(&i18n::fill(
                lang,
                " (skipped: {})",
                &[missing.join(", ").to_string()],
            ));
        }
        if !closed.is_empty() {
            self.status.push_str(&i18n::fill(
                lang,
                " (switched off: {})",
                &[closed.join(", ")],
            ));
        }
        std::thread::spawn(move || {
            let t0 = std::time::Instant::now();
            let mut total = 0usize;
            let mut indexed = 0usize;
            let mut skipped = 0usize;
            let mut errors = missing.len();
            let mut bytes = 0i64;
            let mut cancelled = false;
            for root in roots {
                progress.reset();
                match index::run(
                    &root,
                    jobs,
                    &db_path,
                    profile,
                    &tools,
                    lang,
                    Some(progress.clone()),
                ) {
                    Ok(st) => {
                        total += st.total;
                        indexed += st.indexed;
                        skipped += st.skipped;
                        errors += st.errors;
                        bytes += st.bytes;
                        cancelled |= st.cancelled;
                        if st.cancelled {
                            break;
                        }
                    }
                    Err(e) => {
                        errors += 1;
                        eprintln!(
                            "{}",
                            i18n::fill(
                                lang,
                                "indexing {}: {}",
                                &[root.display().to_string(), e.to_string()],
                            )
                        );
                    }
                }
            }
            let _ = tx.send(Ok(index::Stats {
                total,
                indexed,
                skipped,
                errors,
                streamed: 0,
                rehashed: false,
                medium: None,
                diag: None,
                phases: Vec::new(),
                bytes,
                seconds: t0.elapsed().as_secs_f64(),
                cancelled,
                spend: Default::default(),
                lang,
            }));
        });
    }
}
