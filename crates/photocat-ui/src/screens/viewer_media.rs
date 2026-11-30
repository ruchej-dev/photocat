//! The photo and video plumbing of the full screen (M27.6): the queue of frames decoded in the
//! background, the texture of the current frame and the built-in player.

use photocat_data::db;
use photocat_data::db::FileRow;
use photocat_core::derive;
use photocat_core::i18n;
use photocat_core::i18n::t;
use photocat_player::player;
use crate::app::{App, VideoError, Viewer};
use crate::image::load_texture;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// The frame on screen and the textures around it (M27.6): the current frame, the previous sharp
/// one, the thumbnail, the player frame and the faces of the file.
pub(super) struct ViewerMedia {
    pub(super) full: Option<(i64, egui::TextureHandle)>,
    pub(super) stale: Option<egui::TextureHandle>,
    pub(super) preview: Option<egui::TextureHandle>,
    pub(super) video: Option<egui::TextureHandle>,
    pub(super) paused: bool,
    pub(super) faces: Vec<db::FaceBox>,
}


impl App {
    /// Queue a frame for background decoding. `front` — the current frame matters more than its neighbours.
    pub(crate) fn request_photo(&mut self, id: i64, front: bool) {
        if self.photo_cache.contains_key(&id) || self.photo_loading.contains(&id) {
            return;
        }
        let Some(f) = self
            .items
            .iter()
            .chain(self.trash_items.iter())
            .find(|r| r.id == id)
        else {
            return;
        };
        if f.kind != "image" {
            return;
        }
        self.photo_loading.insert(id);
        if front {
            self.photo_jobs.push_front(id);
        } else {
            self.photo_jobs.push_back(id);
        }
        while self.photo_jobs.len() > 8 {
            if let Some(old) = self.photo_jobs.pop_back() {
                self.photo_loading.remove(&old);
            }
        }
        self.pump_photo();
    }

    /// One background decoder at a time: the queue does not let dozens of threads eat the memory.
    pub(crate) fn pump_photo(&mut self) {
        if self.photo_rx.is_some() {
            return;
        }
        while let Some(id) = self.photo_jobs.pop_front() {
            if self.photo_cache.contains_key(&id) {
                self.photo_loading.remove(&id);
                continue;
            }
            let Some(f) = self
                .items
                .iter()
                .chain(self.trash_items.iter())
                .find(|r| r.id == id)
            else {
                self.photo_loading.remove(&id);
                continue;
            };
            let path = PathBuf::from(&f.path);
            let (tx, rx) = mpsc::channel();
            self.photo_rx = Some(rx);
            std::thread::spawn(move || {
                let res = derive::fast_view(&path, 1920);
                let _ = tx.send((id, res));
            });
            return;
        }
    }

    /// The current frame, the next, the previous and one past the next — for paging and the slideshow.
    pub(crate) fn request_around(&mut self, ids: &[i64], idx: usize) {
        if ids.is_empty() {
            return;
        }
        let n = ids.len();
        self.request_photo(ids[idx], true);
        if n > 1 {
            self.request_photo(ids[(idx + 1) % n], false);
        }
        if n > 2 {
            self.request_photo(ids[(idx + n - 1) % n], false);
        }
        if n > 3 {
            self.request_photo(ids[(idx + 2) % n], false);
        }
    }

    /// Preloading the selected file (a click on a tile before the double click).
    pub(crate) fn prefetch_photo(&mut self, id: i64) {
        self.request_photo(id, true);
    }

    pub(crate) fn trim_photo_cache(&mut self) {
        let current = self.viewer.as_ref().and_then(|v| v.ids.get(v.idx)).copied();
        while self.photo_cache.len() > 4 {
            let Some(k) = self
                .photo_cache
                .keys()
                .find(|k| Some(**k) != current)
                .copied()
            else {
                break;
            };
            self.photo_cache.remove(&k);
        }
    }

    pub(crate) fn poll_photo(&mut self, ctx: &egui::Context) {
        let res = {
            let Some(rx) = &self.photo_rx else { return };
            rx.try_recv()
        };
        match res {
            Ok((id, Ok((w, h, raw)))) => {
                self.photo_loading.remove(&id);
                self.photo_rx = None;
                let current = self.viewer.as_ref().and_then(|v| v.ids.get(v.idx)).copied();
                if current == Some(id) {
                    let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
                    let tex = ctx.load_texture(
                        format!("viewer{id}"),
                        color,
                        egui::TextureOptions::LINEAR,
                    );
                    self.viewer_tex = Some((id, tex));
                } else {
                    self.photo_cache.insert(id, (w, h, raw));
                    self.trim_photo_cache();
                }
                if let Some(sel) = self.selected
                    && sel != id
                    && self.viewer.is_none()
                {
                    self.prefetch_photo(sel);
                }
                self.pump_photo();
            }
            Ok((id, Err(e))) => {
                self.photo_loading.remove(&id);
                self.photo_rx = None;
                self.fail(format!(
                    "{}: {e:#}",
                    t(self.settings.lang, "the frame was not decoded")
                ));
                self.pump_photo();
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(30));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.photo_rx = None;
                self.pump_photo();
            }
        }
    }

    /// The built-in player plays the video: the frame into a texture, the sound through cpal.
    /// If the file is beyond it (a codec out of scope, a broken container), nothing is started:
    /// the viewer names the reason and offers an external player only by an explicit press
    /// (M26.12).
    pub(crate) fn start_video_playback(&mut self, f: &FileRow) {
        let lang = self.settings.lang;
        self.stop_video();
        self.video_lag_shown = false;
        self.video_error = None;
        self.video_id = Some(f.id);
        match player::Player::open(Path::new(&f.path), player::Options::default()) {
            Ok(p) => {
                self.status = format!(
                    "{}: {}{}",
                    t(lang, "video"),
                    f.path,
                    // Three states, not two (M37.5): the sound plays, the file has no sound
                    // track, or the track is there and its format is out of scope.
                    if p.has_audio() {
                        t(lang, " (with sound)")
                    } else if p.has_audio_track() {
                        t(lang, " (without sound: this sound format is not supported)")
                    } else {
                        t(lang, " (without sound)")
                    }
                );
                self.video = Some(p);
            }
            Err(e) => {
                let reason = format!("{e:#}");
                self.fail(i18n::fill(
                    lang,
                    "the built-in player could not open it: {}",
                    std::slice::from_ref(&reason),
                ));
                self.video_error = Some(VideoError {
                    file_id: f.id,
                    path: f.path.clone(),
                    reason,
                });
            }
        }
    }

    pub(crate) fn stop_video(&mut self) {
        self.video_lag_shown = false;
        self.video_ended = false;
        if let Some(mut p) = self.video.take() {
            p.stop();
        }
        self.video_tex = None;
        if let Some(mut child) = self.video_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.video_id = None;
        self.video_error = None;
    }

    /// The player frame → a texture. While the video plays the window is repainted 30 times a second.
    pub(crate) fn poll_video(&mut self, ctx: &egui::Context) {
        let lang = self.settings.lang;
        if let Some(child) = &mut self.video_child
            && child.try_wait().ok().flatten().is_some()
        {
            self.video_child = None;
            self.video_id = None;
            self.status = t(lang, "ffplay: the video is closed").into();
        }
        let Some(p) = self.video.as_ref() else { return };
        // The file says how often it wants a frame (M37.4): a 60 fps clip was drawn at 30 because
        // the conversion was gated to one frame in 25 ms and the window repainted in 33. One
        // frame per repaint is the whole rule; the presentation thread already publishes them at
        // their own times.
        let interval_ms = p.frame_interval_ms();
        if let Some(frame) = p.take_frame() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width, frame.height],
                &frame.rgba,
            );
            match &mut self.video_tex {
                Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.video_tex = Some(ctx.load_texture(
                        "photocat-video",
                        image,
                        egui::TextureOptions::LINEAR,
                    ))
                }
            }
        }
        if p.audio_lag() && !self.video_lag_shown {
            self.video_lag_shown = true;
            self.status = t(
                lang,
                "the decoder cannot keep up with the sound: sound is off, the video runs slower",
            )
            .into();
        }
        if let Some(e) = p.error() {
            self.playback_failed(e);
            return;
        }
        if p.is_finished() {
            self.status = t(lang, "the video has finished").into();
            // A finished file gives way to the next one by itself (see `viewer_modal`).
            self.video_ended = self.viewer.is_some();
            self.video = None;
            self.video_id = None;
            self.video_tex = None;
            if self.video_ended {
                ctx.request_repaint();
            }
            return;
        }
        if p.is_playing() {
            ctx.request_repaint_after(std::time::Duration::from_millis(interval_ms));
        }
    }



    /// The player refused while playing — a frame format it cannot draw, a broken packet. The
    /// answer is the one a refused file gets at the start (M26.12/M37.3): the reason on screen
    /// and the external player only by an explicit press. A black window is never the outcome.
    pub(crate) fn playback_failed(&mut self, reason: String) {
        let lang = self.settings.lang;
        self.fail(format!("{}: {reason}", t(lang, "the video stopped")));
        let path = self
            .video_id
            .and_then(|id| {
                self.items
                    .iter()
                    .chain(self.trash_items.iter())
                    .find(|r| r.id == id)
                    .map(|r| r.path.clone())
            });
        if let (Some(file_id), Some(path)) = (self.video_id, path) {
            self.video_error = Some(VideoError {
                file_id,
                path,
                reason,
            });
        }
        self.video = None;
        self.video_id = None;
        self.video_tex = None;
        self.video_ended = false;
    }

    /// The textures of the full screen for this frame (M27.6): the current frame, the previous
    /// sharp one, the thumbnail, the player frame, the faces and the series thumbnails.
    pub(super) fn viewer_load(
        &mut self,
        ctx: &egui::Context,
        v: &Viewer,
        id: i64,
        f: &FileRow,
    ) -> ViewerMedia {
        self.request_around(&v.ids, v.idx);
        if v.show_text
            && !self.ocr_text.contains_key(&id)
            && let Ok(conn) = db::open(&self.db_path)
            && let Ok(text) = db::load_ocr(&conn, id)
        {
            self.ocr_text.insert(id, text.unwrap_or_default());
        }
        let need_full = self
            .viewer_tex
            .as_ref()
            .map(|(t, _)| *t != id)
            .unwrap_or(true);
        if need_full
            && let Some((w, h, raw)) = self.photo_cache.remove(&id)
        {
            let color = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
            let tex = ctx.load_texture(
                format!("viewer{id}"),
                color,
                egui::TextureOptions::LINEAR,
            );
            self.viewer_tex = Some((id, tex));
        }
        if !self.textures.contains_key(&id)
            && !self.missing.contains(&id)
            && let Some(rel) = f.thumb.as_ref()
            && let Some(t) = load_texture(
                ctx,
                &self.thumbs_dir.join(rel),
                &format!("t{id}"),
            )
        {
            self.textures.insert(id, t);
        }
        let video_active =
            self.video_id == Some(id) && (self.video.is_some() || self.video_child.is_some());
        // A player frame belongs to a particular file: without the check the old video is drawn
        // over the new photo and the file change is not visible.
        let video = self
            .video_tex
            .as_ref()
            .filter(|_| self.video_id == Some(id))
            .cloned();
        let paused = video_active && self.video.as_ref().is_some_and(|p| !p.is_playing());
        let full = self.viewer_tex.as_ref().filter(|(t, _)| *t == id).cloned();
        // A video has no "full frame": there it is the cover frame, not a loading state.
        let stale = self
            .viewer_tex
            .as_ref()
            .filter(|(t, _)| *t != id && f.kind != "video")
            .map(|(_, t)| t.clone());
        let preview = self.textures.get(&id).cloned();
        // The faces of the frame: read once per file, only when the model has run (M22.7).
        if self.viewer_faces.as_ref().map(|(fid, _)| *fid) != Some(id) {
            let boxes = db::open(&self.db_path)
                .and_then(|c| db::load_face_boxes(&c, id))
                .unwrap_or_default();
            self.viewer_faces = Some((id, boxes));
        }
        let faces = self
            .viewer_faces
            .as_ref()
            .filter(|(fid, _)| *fid == id)
            .map(|(_, b)| b.clone())
            .unwrap_or_default();
        // The neighbours of the same day: the strip under the frame, computed on a file change.
        // The thumbnails come from the same cache as the grid: a file that has just been on the
        // screen costs nothing.
        for item in &v.series {
            if self.textures.contains_key(&item.id) || self.missing.contains(&item.id) {
                continue;
            }
            let loaded = item.thumb.as_ref().and_then(|rel| {
                load_texture(ctx, &self.thumbs_dir.join(rel), &format!("t{}", item.id))
            });
            match loaded {
                Some(t) => {
                    self.textures.insert(item.id, t);
                }
                None => {
                    self.missing.insert(item.id);
                }
            }
        }
        ViewerMedia {
            full,
            stale,
            preview,
            video,
            paused,
            faces,
        }
    }

}
