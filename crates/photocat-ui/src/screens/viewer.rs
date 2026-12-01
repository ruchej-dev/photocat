//! The full-screen viewer (M27.6): the list for paging, the steps, the series of the day and the
//! modal that draws one file over the grid.

use photocat_data::db::{self, FileRow};
use photocat_core::i18n::{self, t};
use photocat_core::tools;
use crate::app::{
    App, FaceFocus, StripItem, VideoError, View, Viewer, cmp_date_none_last,
};
use crate::frame::*;
use crate::screens::viewer_frame::{
    draw_series_strip, one_to_one_zoom, rotated_size,
};
use crate::screens::viewer_media::ViewerMedia;
use crate::screens::viewer_parts::{viewer_header, viewer_tools};
use crate::widgets::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;

impl App {
    /// The list for paging in the full-screen viewer: the current view and the current filter.
    pub(crate) fn viewer_ids(&self) -> Vec<i64> {
        match self.view {
            View::Faces if self.face_together && self.face_picked_clusters.len() >= 2 => {
                let mut per_file: HashMap<i64, HashSet<i64>> = HashMap::new();
                for f in &self.face_views {
                    if let Some(cid) = f.cluster_id
                        && self.face_picked_clusters.contains(&cid)
                    {
                        per_file.entry(f.file_id).or_default().insert(cid);
                    }
                }
                per_file
                    .into_iter()
                    .filter(|(_, set)| self.face_picked_clusters.iter().all(|c| set.contains(c)))
                    .map(|(id, _)| id)
                    .collect()
            }
            View::Faces => {
                let mut seen = HashSet::new();
                self.face_views
                    .iter()
                    .filter(|f| {
                        self.face_selected_cluster.is_none()
                            || f.cluster_id == self.face_selected_cluster
                    })
                    .filter(|f| seen.insert(f.file_id))
                    .map(|f| f.file_id)
                    .collect()
            }
            View::Trash => self.trash_items.iter().map(|r| r.id).collect(),
            View::Calendar => {
                let ids = self
                    .ordered(&self.filtered())
                    .into_iter()
                    .map(|i| self.items[i].id);
                match &self.cal_day {
                    Some(day) => ids
                        .filter(|id| {
                            self.items
                                .iter()
                                .find(|r| r.id == *id)
                                .and_then(|r| r.taken_at.as_deref())
                                .is_some_and(|d| d.starts_with(day.as_str()))
                        })
                        .collect(),
                    None => ids.collect(),
                }
            }
            _ => self
                .ordered(&self.filtered())
                .into_iter()
                .map(|i| self.items[i].id)
                .collect(),
        }
    }

    pub(crate) fn open_viewer(&mut self, file_id: i64) {
        self.stop_video();
        self.video_ended = false;
        let mut ids = self.viewer_ids();
        if !ids.contains(&file_id) {
            ids.push(file_id);
        }
        let idx = ids.iter().position(|&id| id == file_id).unwrap_or(0);
        self.request_around(&ids, idx);
        let mut viewer = Viewer {
            ids,
            idx,
            zoom: 1.0,
            pan: egui::Vec2::ZERO,
            rotation: 0,
            inspector: false,
            show_faces: false,
            face_focus: None,
            day: None,
            series: Vec::new(),
            show_text: false,
            slideshow: false,
            interval_s: 3,
            fullscreen: false,
            overlay_until: std::time::Instant::now(),
            overlay_rect: None,
            last_advance: std::time::Instant::now(),
        };
        self.set_series(&mut viewer);
        self.viewer = Some(viewer);
        self.viewer_tex = None;
    }

    /// Changing the file in the full-screen viewer.
    ///
    /// The video is stopped without fail: otherwise the frame of the old video stays on the
    /// screen over the new photo, and paging looks like "nothing is shown".
    pub(crate) fn viewer_step(&mut self, v: &mut Viewer, step: i32) {
        if step == 0 || v.ids.len() <= 1 {
            return;
        }
        self.stop_video();
        v.idx = (v.idx as i64 + step as i64).rem_euclid(v.ids.len() as i64) as usize;
        v.last_advance = std::time::Instant::now();
        // A new frame is shown from the centre: someone else's offset on another photo looks
        // like a cropped frame for no reason.
        v.pan = egui::Vec2::ZERO;
        // A sideways-looking frame was turned on purpose for one file; the next one is shown
        // as it is stored (M22.7).
        v.rotation = 0;
        // The panel lists the photos of the face picked on the previous frame: another photo is
        // another face, so the panel closes (M22.28).
        v.face_focus = None;
        self.set_series(v);
    }

    /// Jump to a file of the series strip: the same as a step, but straight to the sixth
    /// neighbour; the video is stopped and the frame is centred and turned back (M22.7).
    pub(crate) fn viewer_goto(&mut self, v: &mut Viewer, idx: usize) {
        if idx >= v.ids.len() || idx == v.idx {
            return;
        }
        self.stop_video();
        v.idx = idx;
        v.last_advance = std::time::Instant::now();
        v.pan = egui::Vec2::ZERO;
        v.rotation = 0;
        v.face_focus = None;
        self.set_series(v);
    }

    /// The photos of the face picked in the full screen (M22.28): every photo of the same group,
    /// oldest first. A face that is not grouped yet lists only the frame on screen.
    pub(crate) fn face_focus_for(&self, face: &db::FaceBox, current: i64) -> FaceFocus {
        let mut file_ids: Vec<i64> = Vec::new();
        if let Some(cid) = face.cluster_id {
            for f in &self.face_views {
                if f.cluster_id == Some(cid) && !file_ids.contains(&f.file_id) {
                    file_ids.push(f.file_id);
                }
            }
        }
        if file_ids.is_empty() {
            file_ids.push(current);
        }
        let date_of = |id: i64| {
            self.items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
                .and_then(|r| r.taken_at.clone())
        };
        file_ids.sort_by(|a, b| {
            cmp_date_none_last(date_of(*a).as_deref(), date_of(*b).as_deref(), false)
                .then(a.cmp(b))
        });
        FaceFocus {
            label: face.label.clone(),
            cluster_id: face.cluster_id,
            file_ids,
        }
    }

    /// Keep the series strip of the viewer in step with the file on screen (M22.7).
    pub(crate) fn set_series(&self, v: &mut Viewer) {
        let (day, series) = self.viewer_series(v);
        v.day = day;
        v.series = series;
    }

    /// The neighbours of the current file inside its day — the "series" of the full screen
    /// (M22.7): the snapshots of one date, in the order of the viewer. The strip is a window
    /// around the current file, so it needs no scroll area of its own.
    ///
    /// A file without a date has no series: there is nothing to stand next to.
    pub(crate) fn viewer_series(&self, v: &Viewer) -> (Option<String>, Vec<StripItem>) {
        let day_of = |id: i64| {
            self.items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
                .and_then(|r| r.taken_at.as_deref())
                .map(|d| d.chars().take(10).collect::<String>())
        };
        let Some(day) = v.ids.get(v.idx).copied().and_then(day_of) else {
            return (None, Vec::new());
        };
        let mut all: Vec<StripItem> = Vec::new();
        let mut pos = 0usize;
        let mut cur_pos = 0usize;
        for (idx, id) in v.ids.iter().copied().enumerate() {
            if day_of(id).as_deref() != Some(day.as_str()) {
                continue;
            }
            let Some(f) = self
                .items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
            else {
                continue;
            };
            pos += 1;
            if idx == v.idx {
                cur_pos = pos;
            }
            all.push(StripItem {
                idx,
                id,
                thumb: f.thumb.clone(),
                video: f.kind == "video",
                pos,
            });
        }
        let start = cur_pos
            .saturating_sub(SERIES_WINDOW / 2)
            .min(all.len().saturating_sub(SERIES_WINDOW));
        let series = all.into_iter().skip(start).take(SERIES_WINDOW).collect();
        (Some(day), series)
    }

    /// The full screen (M27.6): the frame over the whole window, with the tools, the playback
    /// bar, the series of the day and the right panel. One frame's worth of state is collected
    /// and written back after the drawing, so nothing changes under the pointer.
    pub(crate) fn viewer_modal(&mut self, ctx: &egui::Context) {
        let Some(mut v) = self.viewer.take() else {
            return;
        };
        if v.ids.is_empty() {
            return;
        }
        let lang = self.settings.lang;
        v.idx = v.idx.min(v.ids.len() - 1);
        let mut act = ViewerActions::default();
        self.viewer_advance(ctx, &mut v, &mut act);
        let id = v.ids[v.idx];
        let Some(f) = self
            .items
            .iter()
            .chain(self.trash_items.iter())
            .find(|r| r.id == id)
            .cloned()
        else {
            self.fail(t(lang, "file not found in the index — viewer closed").to_string());
            return;
        };
        let media = self.viewer_load(ctx, &v, id, &f);
        let video_active =
            self.video_id == Some(id) && (self.video.is_some() || self.video_child.is_some());
        let video_error = self.video_error.as_ref().filter(|e| e.file_id == id).cloned();
        let ffplay_found = tools::find_ffplay(&self.settings.tools).is_some();
        // Space is the same as ▶: play and pause for video, a slideshow for a photo.
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if f.kind == "video" {
                if video_active && self.video.is_some() {
                    act.toggle_video = true;
                } else if !video_active {
                    act.start_video = true;
                }
            } else {
                v.slideshow = !v.slideshow;
                v.last_advance = std::time::Instant::now();
            }
        }
        if v.slideshow || video_active {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let mut view = ViewerView {
            zoom: v.zoom,
            pan: v.pan,
            show_text: v.show_text,
            slideshow: v.slideshow,
            interval_s: v.interval_s,
            fullscreen: v.fullscreen,
            rotation: v.rotation,
            inspector: v.inspector,
            show_faces: v.show_faces,
            face_focus: v.face_focus.clone(),
            want_one_to_one: false,
        };
        if ctx.input(|i| i.key_pressed(egui::Key::I)) {
            view.inspector = !v.inspector;
        }
        // F11 — the system full screen (M38.2). In it the frame is the whole screen and the
        // controls lie over its bottom edge, away while the pointer rests (M39.2).
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
            view.fullscreen = !v.fullscreen;
            if view.fullscreen {
                v.overlay_until = std::time::Instant::now() + VIEWER_OVERLAY_S;
            }
        }
        let overlay = self.overlay_visible(ctx, &mut v, view.fullscreen);
        let c = ViewerCtx {
            lang,
            f: &f,
            id,
            v: &v,
            media: &media,
            video_active,
            video_error: video_error.as_ref(),
            ffplay_found,
            left_w: 0.0,
            frame_h: 0.0,
        };
        let screen = ctx.content_rect();
        let mut modal = egui::Modal::new(egui::Id::unique("photocat-viewer"));
        if view.fullscreen {
            // An honest full screen (M39.2): no dialog frame, no margin, no dim behind it — the
            // frame itself covers the screen and the controls lie over its bottom edge.
            modal = modal
                .frame(egui::Frame::NONE)
                .backdrop_color(egui::Color32::BLACK);
        }
        let resp = modal.show(ctx, |ui| {
            let air = if view.fullscreen {
                egui::Vec2::ZERO
            } else {
                egui::vec2(48.0, 48.0)
            };
            let min_size = screen.size() - air;
            ui.set_min_size(min_size);
            if view.fullscreen {
                // The whole screen is the frame: the header, the tools row, the series of the day
                // and the right column are not drawn — only the transport, and only while it is
                // asked for (M39.2).
                act.overlay_rect = self.viewer_fullscreen(ui, &c, &mut view, &mut act, overlay);
                return;
            }
            let avail = ui.available_size();
            let chrome_top = ui.cursor().top();
            // The column is decided by what is on the screen at the start of the frame: a face
            // picked now opens its panel on the next frame, when the body has made room for it
            // (M22.28).
            let insp_w = if view.inspector || view.face_focus.is_some() {
                RIGHT_W + 16.0
            } else {
                0.0
            };
            let left_w = (avail.x - insp_w).max(200.0);
            let strip_h = if v.series.len() > 1 {
                VIEWER_SERIES_H
            } else {
                0.0
            };
            // The chrome flows by itself, so a narrow window may wrap the tools row without
            // clipping it; the body takes what is left (M22.7).
            let c = ViewerCtx { left_w, ..c };
            viewer_header(ui, &c, &mut act);
            hairline(ui);
            viewer_tools(ui, &c, &mut view);
            // The chrome may take two rows on a narrow window: the body follows what it used up,
            // measured from the cursor, so nothing is clipped (M22.7).
            let chrome_h = ui.cursor().top() - chrome_top;
            ui.add_space(4.0);
            let body_h = (min_size.y - chrome_h - 4.0).max(120.0);
            let frame_h = (body_h - VIEWER_PLAYER_H - strip_h).max(120.0);
            let c = ViewerCtx { frame_h, ..c };
            // 1:1 — one image pixel per screen pixel: the frame is fitted at `fit`, so the scale
            // that shows it as it is stored is `1 / fit` (M22.7).
            if view.want_one_to_one
                && let Some((_, t)) = c.media.full.as_ref()
            {
                view.zoom = one_to_one_zoom(
                    rotated_size(t.size_vec2(), v.rotation),
                    egui::vec2(left_w, frame_h),
                );
            }
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, body_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.viewer_body(ui, &c, &mut view, &mut act);
                        self.viewer_playback_bar(ui, &c, &mut view, &mut act);
                        // The series of the day: the neighbours with their position in it.
                        if strip_h > 0.0 {
                            act.goto = draw_series_strip(
                                ui,
                                v.day.as_deref(),
                                &v.series,
                                v.idx,
                                &self.textures,
                                lang,
                            );
                        }
                    },
                );
                if insp_w > 0.0 {
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.set_width(RIGHT_W);
                        if let Some(focus) = &view.face_focus {
                            let (open, close_panel) = self.viewer_face_panel(ui, focus, id);
                            act.panel_open = open;
                            act.panel_close = close_panel;
                        } else if view.inspector {
                            panel_edge(ui, true);
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical()
                                .id_salt("viewer-card")
                                .auto_shrink([false, false])
                                .show(ui, |ui| self.file_card(ui, Some(id)));
                        }
                    });
                }
            });
        });
        if resp.backdrop_response.clicked() {
            act.close = true;
        }
        self.viewer_apply(ctx, &mut v, lang, &f, view, act);
    }

    /// The keyboard and the slideshow of the full screen (M27.6): Esc closes, the arrows page,
    /// a finished video gives way to the next file and the slideshow waits for a ready frame.
    fn viewer_advance(&mut self, ctx: &egui::Context, v: &mut Viewer, act: &mut ViewerActions) {
        let ended = std::mem::take(&mut self.video_ended);
        act.close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut step = 0i32;
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            step = 1;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            step = -1;
        }
        // An arrow pressed in the same frame wins: one step per frame.
        if step == 0 && ended && v.idx + 1 < v.ids.len() {
            step = 1;
        }
        self.viewer_step(v, step);
        if v.slideshow
            && v.last_advance.elapsed() >= std::time::Duration::from_secs(v.interval_s)
        {
            let next = v.ids[(v.idx + 1) % v.ids.len()];
            // The video needs no waiting: the cover frame is shown, there is no full decode.
            let is_video = self
                .items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == next)
                .is_some_and(|r| r.kind == "video");
            let ready = is_video
                || self.photo_cache.contains_key(&next)
                || self.viewer_tex.as_ref().is_some_and(|(t, _)| *t == next);
            if ready {
                self.viewer_step(v, 1);
            } else {
                // Do not show mush: wait for the ready next frame.
                self.request_photo(next, true);
            }
        }
    }
    /// Writing the frame's changes back and carrying out what the tools and the bars asked for
    /// (M27.6): the file changes and the close happen after the drawing, never during it.
    fn viewer_apply(
        &mut self,
        ctx: &egui::Context,
        v: &mut Viewer,
        lang: i18n::Lang,
        f: &FileRow,
        view: ViewerView,
        act: ViewerActions,
    ) {
        v.zoom = view.zoom;
        v.pan = view.pan;
        v.show_text = view.show_text;
        v.rotation = view.rotation;
        v.inspector = view.inspector;
        if v.slideshow != view.slideshow {
            v.last_advance = std::time::Instant::now();
        }
        v.slideshow = view.slideshow;
        v.interval_s = view.interval_s;
        if view.fullscreen != v.fullscreen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(view.fullscreen));
            v.overlay_rect = None;
            if view.fullscreen {
                // The way out stays visible for a moment after the screen is taken (M39.2).
                v.overlay_until = std::time::Instant::now() + VIEWER_OVERLAY_S;
            }
        }
        v.fullscreen = view.fullscreen;
        if let Some(rect) = act.overlay_rect {
            v.overlay_rect = Some(rect);
        }
        v.show_faces = view.show_faces;
        let mut new_focus = view.face_focus;
        if !v.show_faces || act.panel_close {
            new_focus = None;
        }
        v.face_focus = new_focus;
        if act.open_system {
            // One sound at a time: the built-in player stops before the system application starts.
            self.stop_video();
            match tools::open_path(Path::new(&f.path)) {
                Ok(()) => {
                    self.status = format!(
                        "{}: {}",
                        t(lang, "opening in the system viewer"),
                        f.path
                    )
                }
                Err(e) => self.fail(format!("{}: {e:#}", t(lang, "cannot open"))),
            }
        }
        if let Some(p) = self.video.as_ref() {
            if act.toggle_video {
                p.toggle();
            }
            if let Some(t) = act.seek_video {
                p.seek(t);
            }
            if let Some(volume) = act.volume_video {
                p.set_volume(volume);
            }
        }
        if act.stop_video {
            self.stop_video();
        }
        if act.start_video {
            self.start_video_playback(f);
        }
        if act.video_copy_reason
            && let Some(err) = self.video_error.as_ref()
        {
            ctx.copy_text(err.reason.clone());
            self.status = t(lang, "the reason is copied").into();
        }
        if act.video_system {
            match tools::open_path(Path::new(&f.path)) {
                Ok(()) => {
                    self.status = format!(
                        "{}: {}",
                        t(lang, "opening in the system player"),
                        f.path
                    )
                }
                Err(e) => self.fail(format!("{}: {e:#}", t(lang, "cannot open"))),
            }
        }
        if act.video_ffplay {
            match tools::ffplay(&self.settings.tools, Path::new(&f.path)) {
                Ok(child) => {
                    self.video_child = Some(child);
                    self.status = t(lang, "ffplay in its own window").into();
                }
                Err(e) => self.fail(format!("{}: {e:#}", t(lang, "ffplay did not start"))),
            }
        }
        // The ←/→ buttons page after the drawing: the frame of the new file comes next frame.
        if act.step != 0 {
            self.viewer_step(v, act.step);
            ctx.request_repaint();
        }
        // A click in the series strip opens that file at once.
        if let Some(idx) = act.goto {
            self.viewer_goto(v, idx);
            ctx.request_repaint();
        }
        // A photo picked in the face panel opens in place when the walk holds it, otherwise the
        // viewer is rebuilt around it (M22.28).
        if let Some(fid) = act.panel_open {
            match v.ids.iter().position(|&x| x == fid) {
                Some(idx) => {
                    self.viewer_goto(v, idx);
                    ctx.request_repaint();
                }
                None => {
                    self.open_viewer(fid);
                    return;
                }
            }
        }
        if act.close {
            // The full screen belongs to the viewer: closing it gives the window back.
            if v.fullscreen {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            self.stop_video();
            self.viewer = None;
            self.viewer_tex = None;
            self.viewer_faces = None;
        } else {
            self.request_around(&v.ids, v.idx);
            self.viewer = Some(v.clone());
        }
    }
}

/// What the tools and the bars of the full screen ask for this frame; applied after the drawing,
/// so nothing changes under the pointer (M27.6).
#[derive(Default)]
pub(super) struct ViewerActions {
    pub(super) close: bool,
    pub(super) step: i32,
    pub(super) open_system: bool,
    pub(super) start_video: bool,
    pub(super) stop_video: bool,
    pub(super) toggle_video: bool,
    pub(super) seek_video: Option<f64>,
    pub(super) volume_video: Option<f32>,
    pub(super) video_copy_reason: bool,
    pub(super) video_system: bool,
    pub(super) video_ffplay: bool,
    pub(super) goto: Option<usize>,
    pub(super) face_click: Option<i64>,
    pub(super) panel_open: Option<i64>,
    pub(super) panel_close: bool,
    pub(super) image_clicked: bool,
    /// Where the controls of the system full screen lay this frame (M39.2).
    pub(super) overlay_rect: Option<egui::Rect>,
}

/// The view as this frame's widgets change it, written back into the viewer after the drawing
/// (M27.6).
pub(super) struct ViewerView {
    pub(super) zoom: f32,
    pub(super) pan: egui::Vec2,
    pub(super) show_text: bool,
    pub(super) slideshow: bool,
    pub(super) interval_s: u64,
    pub(super) fullscreen: bool,
    pub(super) rotation: u8,
    pub(super) inspector: bool,
    pub(super) show_faces: bool,
    pub(super) face_focus: Option<FaceFocus>,
    pub(super) want_one_to_one: bool,
}

/// The full screen as its widgets read it (M27.6): the file, the viewer, the media and the two
/// column widths the body is drawn into.
pub(super) struct ViewerCtx<'a> {
    pub(super) lang: i18n::Lang,
    pub(super) f: &'a FileRow,
    pub(super) id: i64,
    pub(super) v: &'a Viewer,
    pub(super) media: &'a ViewerMedia,
    pub(super) video_active: bool,
    pub(super) video_error: Option<&'a VideoError>,
    pub(super) ffplay_found: bool,
    pub(super) left_w: f32,
    pub(super) frame_h: f32,
}
