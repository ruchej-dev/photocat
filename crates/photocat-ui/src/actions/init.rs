//! The construction of the whole state (`App::new`): every field in one place.

use photocat_data::db;
use crate::app::*;
use crate::theme::*;
use photocat_engine::organize;
use photocat_core::tools;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

impl App {
    /// Remember what draws the window (M37.4) — one `settings` row, written only when it changed,
    /// so `doctor` can name a software rasterizer without opening a window of its own.
    pub(crate) fn note_renderer(&mut self, name: String) {
        if name.is_empty() || name == self.settings.ui_renderer {
            return;
        }
        self.settings.ui_renderer = name;
        if let Ok(conn) = db::open(&self.db_path) {
            let _ = db::save_settings(&conn, &self.settings);
        }
    }

    /// Remember the scale of the screen (M33.1): `Auto` sizes a preview at 320 px × this number, so
    /// the window that sees the screen writes it down and a pass started from the CLI renders for
    /// the same screen. Like the renderer's name it is written only when it changed.
    pub(crate) fn note_scale(&mut self, scale: f32) {
        if scale <= 0.0 || (scale - self.settings.ui_scale).abs() < 0.01 {
            return;
        }
        self.settings.ui_scale = scale;
        if let Ok(conn) = db::open(&self.db_path) {
            let _ = db::save_settings(&conn, &self.settings);
        }
    }

    pub(crate) fn new(db_path: PathBuf) -> Self {
        let thumb_dir = db::cache_dir().join("thumbs");
        let mut me = Self {
            db_path,
            thumbs_dir: thumb_dir,
            items: Vec::new(),
            trash_items: Vec::new(),
            albums: Vec::new(),
            album_selected: None,
            album_expanded: BTreeSet::new(),
            album_files: Vec::new(),
            album_set: HashSet::new(),
            album_trashed: 0,
            album_browse_all: false,
            album_dialog: None,
            album_name_input: String::new(),
            album_move_parent: 0,
            album_delete_text: String::new(),
            album_delete_facts: String::new(),
            file_albums: Vec::new(),
            file_albums_for: None,
            album_filter: String::new(),
            album_pick: None,
            export_open: false,
            export_album: None,
            export_out: String::new(),
            export_name: organize::EXPORT_TEMPLATE.to_string(),
            export_error: String::new(),
            export_plan: None,
            export_plan_for: None,
            export_report: None,
            export_progress: None,
            export_rx: None,
            integrity_a: String::new(),
            integrity_b: String::new(),
            integrity_manifest: String::new(),
            integrity_show_all: false,
            integrity_result: None,
            integrity_error: String::new(),
            integrity_progress: None,
            integrity_rx: None,
            integrity_overwrite: false,
            verify_due: db::VerifyDue::NoManifest,
            verify_banner_hidden: false,
            interrupted: None,
            mark_tex: None,
            textures: HashMap::new(),
            missing: HashSet::new(),
            selected: None,
            picked: BTreeSet::new(),
            pick_anchor: None,
            pick_scope: PickScope::default(),
            view: View::Grid,
            groups: Vec::new(),
            max_dist: 6,
            catalog_scope: None,
            catalog_facts: Vec::new(),
            catalog_visible: (0, 0),
            roots_focus: None,
            forget_root: None,
            query: String::new(),
            kind_filter: KindFilter::All,
            year_filter: None,
            only_no_date: false,
            only_no_preview: false,
            previews_missing: HashSet::new(),
            progress: None,
            rx: None,
            tags: HashMap::new(),
            tag_defs: Vec::new(),
            tag_dict_dirty: false,
            tag_new_label: String::new(),
            tag_new_prompts: String::new(),
            tag_json_path: String::new(),
            retag_rx: None,
            tag_dists: HashMap::new(),
            user_tags: HashMap::new(),
            user_tag_input: String::new(),
            tag_filters: Vec::new(),
            semantic_query: String::new(),
            semantic_hits: None,
            ml_model: None,
            search_rx: None,
            embed_progress: None,
            embed_rx: None,
            settings: db::Settings::default(),
            models_dir_input: String::new(),
            download_consent: false,
            download_progress: None,
            download_rx: None,
            model_check_rx: None,
            model_check: None,
            cal_year: 0,
            cal_month: 1,
            cal_day: None,
            face_clusters: Vec::new(),
            face_views: Vec::new(),
            face_proposals: Vec::new(),
            face_quarantine: false,
            face_tuning_open: false,
            face_plan: None,
            face_plan_at: None,
            face_plan_rx: None,
            face_textures: HashMap::new(),
            face_missing: HashSet::new(),
            face_selected_cluster: None,
            face_label_input: String::new(),
            face_images: 0,
            face_skipped: 0,
            face_todo: 0,
            face_faces: 0,
            face_photos: 0,
            face_progress: None,
            face_rx: None,
            face_name_rx: None,
            face_download_consent: false,
            face_download_progress: None,
            face_download_rx: None,
            hidden_tags: HashMap::new(),
            ocr_text: HashMap::new(),
            ocr_snippets: HashMap::new(),
            search_ocr: false,
            ocr_files: 0,
            ocr_chars: 0,
            ocr_candidates: 0,
            ocr_skipped: 0,
            ocr_remaining: 0,
            ocr_progress: None,
            ocr_rx: None,
            tesseract: None,
            tools_input: tools::Tools::default(),
            tool_states: vec![String::new(); tools::ALL.len()],
            tools_missing: Vec::new(),
            limited_open: false,
            tool_search_rx: None,
            tool_search: None,
            settings_open: false,
            settings_tab: SettingsTab::Interface,
            details_open: true,
            tile_size: 150.0,
            viewer: None,
            viewer_tex: None,
            viewer_faces: None,
            photo_cache: HashMap::new(),
            photo_loading: HashSet::new(),
            photo_jobs: VecDeque::new(),
            photo_rx: None,
            video: None,
            video_tex: None,
            video_child: None,
            video_error: None,
            video_id: None,
            video_lag_shown: false,
            video_ended: false,
            cal_scale: CalScale::Month,
            cal_week: chrono::Local::now().date_naive(),
            face_picked: HashSet::new(),
            face_group_input: String::new(),
            face_picked_clusters: HashSet::new(),
            face_together: false,
            trash_confirm: false,
            trash_progress: None,
            trash_rx: None,
            roots: Vec::new(),
            root_counts: BTreeMap::new(),
            roots_open: false,
            reports_open: false,
            reports_runs: Vec::new(),
            reports_selected: None,
            picker_role: crate::app::FolderPick::AddRoot,
            picker_open: false,
            picker_current: picker_home(),
            picker_path_input: String::new(),
            picker_entries: Vec::new(),
            picker_error: String::new(),
            storage_usage: None,
            preview_estimate: None,
            preview_estimate_rx: None,
            storage_confirm: None,
            db_space: None,
            compact_progress: None,
            compact_rx: None,
            status_error: None,
            status: String::new(),
            update_open: false,
            update_started: false,
            update_rx: None,
            available_update: None,
            about_open: false,
            about_facts: None,
            help_open: false,
            help_topic: HelpTopic::default(),
            tour: None,
            tour_rects: Vec::new(),
            theme_key: None,
            scroll: Scroll::default(),
        };
        me.reload();
        me
    }
}

/// The folder the built-in picker opens on: the home directory, or the working one, or the root.
/// A separate function because `App::new` is at the module budget's edge (M41).
fn picker_home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}
