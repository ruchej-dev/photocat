//! The chrome, the body and the bars of the full screen (M27.6): the header, the tools, the
//! refused-video card, the text pane and the playback bar.

use photocat_data::db;
use photocat_core::i18n::{self, t};
use crate::app::{App, Viewer, ViewerFrame, ViewerTextures, file_name};
use crate::buttons::*;
use crate::frame::*;
use crate::icon::*;
use crate::screens::viewer::{ViewerActions, ViewerCtx, ViewerView};
use crate::screens::viewer_frame::draw_viewer_image;
use crate::text::*;
use crate::theme::*;

/// The header of the full screen (M27.6): the way back, the name, the facts and the close.
pub(super) fn viewer_header(ui: &mut egui::Ui, c: &ViewerCtx<'_>, act: &mut ViewerActions) {
    // The header: the way back, the name, the facts in mono, the position in the
    // accent (M22.7).
    ui.horizontal(|ui| {
        if ui
            .add(WordButton::new(Icon::ArrowBack, t(c.lang, "Back to the grid")))
            .on_hover_text(t(c.lang, "close the full screen — Esc"))
            .clicked()
        {
            act.close = true;
        }
        ui.label(egui::RichText::new(file_name(&c.f.path)).size(14.0));
        let mut facts =
            format!("{} · {}×{}", db::human_in(c.lang, c.f.size), c.f.width, c.f.height);
        if c.f.kind == "video"
            && let Some(d) = c.f.duration_s
        {
            facts.push_str(&format!(" · ▶ {}", db::duration(d)));
        }
        let date = c.f
            .taken_at
            .as_deref()
            .map(|d| d.replace('T', " ").chars().take(16).collect::<String>())
            .unwrap_or_else(|| t(c.lang, "no date").into());
        ui.label(num(ui, format!("{date} · {facts}"), 11.0).color(dim(ui)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // The mock-up's "×": the close target of the whole screen, next to the
            // position counter (M22.28).
            if icon_button(
                ui,
                Icon::Close,
                22.0,
                t(c.lang, "close the full screen — Esc"),
            )
            .clicked()
            {
                act.close = true;
            }
            ui.label(
                num(ui, i18n::position(c.lang, c.v.idx + 1, c.v.ids.len()), 11.0)
                    .color(accent(ui)),
            );
        });
    });
}

/// The tools row of the full screen (M27.6): zoom, 1:1, the turn, the text, the faces and the
/// inspector, each a word with a hint.
pub(super) fn viewer_tools(
    ui: &mut egui::Ui,
    c: &ViewerCtx<'_>,
    view: &mut ViewerView,
) {
        // The tools row: a word and a hint for every tool, no icon-only path (M22.7).
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(WordButton::new(Icon::ZoomOut, t(c.lang, "Zoom out")))
                .on_hover_text(t(c.lang, "100 % fits the frame into the window"))
                .clicked()
            {
                view.zoom = (c.v.zoom - 0.25).max(0.5);
            }
            ui.label(num(ui, format!("{:.0} %", c.v.zoom * 100.0), 11.0));
            if ui
                .add(WordButton::new(Icon::ZoomIn, t(c.lang, "Zoom in")))
                .on_hover_text(t(c.lang, "above 100 % the frame is dragged with the mouse"))
                .clicked()
            {
                view.zoom = (c.v.zoom + 0.25).min(MAX_ZOOM);
            }
            if ui
                .add(WordButton::new(Icon::FitScreen, t(c.lang, "Fit")))
                .on_hover_text(t(c.lang, "the whole frame in the window"))
                .clicked()
            {
                view.zoom = 1.0;
                view.pan = egui::Vec2::ZERO;
            }
            if ui
                .add_enabled(
                    c.media.full.is_some(),
                    WordButton::new(Icon::OneToOne, t(c.lang, "1:1")),
                )
                .on_hover_text(t(c.lang, "one image pixel per screen pixel"))
                .clicked()
            {
                view.want_one_to_one = true;
            }
            if ui
                .add(WordButton::new(Icon::Rotate, t(c.lang, "Rotate")))
                .on_hover_text(t(
                    c.lang,
                    "turn the view by 90°; the file on disk is unchanged",
                ))
                .clicked()
            {
                view.rotation = (c.v.rotation + 1) % 4;
            }
            if c.v.zoom > 1.0 {
                ui.label(
                    egui::RichText::new(t(c.lang, "drag to move the frame"))
                        .size(11.0)
                        .color(dim(ui)),
                );
            }
            if ui
                .add(WordButton::picked(
                    Icon::TextFields,
                    t(c.lang, "Text on the photo"),
                    c.v.show_text,
                ))
                .clicked()
            {
                view.show_text = !c.v.show_text;
            }
            // The face boxes are a tool, not a permanent overlay: off by default, one
            // word and the silhouette glyph turn them on (M22.28).
            let faces_hint = if c.media.faces.is_empty() {
                t(c.lang, "no faces found in this file")
            } else {
                t(c.lang, "the boxes of the found faces — a click on a face lists its photos")
            };
            if ui
                .add_enabled(
                    !c.media.faces.is_empty(),
                    WordButton::picked(Icon::Face, t(c.lang, "Show faces"), c.v.show_faces),
                )
                .on_hover_text(faces_hint)
                .clicked()
            {
                view.show_faces = !c.v.show_faces;
            }
            // The system full screen (M38.2): the frame fills the screen, the header, the tools
            // and the playback bar stay over it.
            if ui
                .add(WordButton::picked(
                    Icon::Fullscreen,
                    if view.fullscreen {
                        t(c.lang, "Leave full screen")
                    } else {
                        t(c.lang, "Full screen")
                    },
                    view.fullscreen,
                ))
                .on_hover_text(t(
                    c.lang,
                    "F11 — the frame alone on the screen; the controls come back when the pointer moves",
                ))
                .clicked()
            {
                view.fullscreen = !view.fullscreen;
            }
            if ui
                .add(WordButton::picked(
                    Icon::Info,
                    t(c.lang, "Inspector"),
                    c.v.inspector,
                ))
                .on_hover_text(t(c.lang, "the file card next to the frame — I"))
                .clicked()
            {
                view.inspector = !c.v.inspector;
            }
        });
    // The chrome may take two rows on a narrow window: the body follows what it used up,
    // measured from the cursor, so nothing is clipped (M22.7).
}

impl App {
    /// The body of the full screen (M27.6): the refused video, the text pane or the frame itself,
    /// and the click that follows it.
    pub(super) fn viewer_body(
        &self,
        ui: &mut egui::Ui,
        c: &ViewerCtx<'_>,
        view: &mut ViewerView,
        act: &mut ViewerActions,
    ) {
    let shown_faces: &[db::FaceBox] = if c.v.show_faces { &c.media.faces } else { &[] };
    let mut image_resp = None;
    if c.video_error.is_some() {
            viewer_video_error_card(ui, c, act);
        } else if c.v.show_text {
        ui.horizontal(|ui| {
            let img_w = (c.left_w * 0.62).max(160.0);
            ui.allocate_ui(egui::vec2(img_w, c.frame_h), |ui| {
                let (r, face) = draw_viewer_image(
                    ui,
                    ViewerFrame {
                        textures: ViewerTextures {
                            full: c.media.full.as_ref(),
                            preview: c.media.preview.as_ref(),
                            stale: c.media.stale.as_ref(),
                            video: c.media.video.as_ref(),
                            paused: c.media.paused,
                        },
                        rot: c.v.rotation,
                        faces: shown_faces,
                    },
                    c.f,
                    c.v.zoom,
                    &mut view.pan,
                    egui::vec2(img_w, c.frame_h),
                    c.lang,
                );
                image_resp = Some(r);
                if face.is_some() {
                    act.face_click = face;
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("viewer-text")
                .max_height(c.frame_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(t(c.lang, "Text on the photo"))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                    let text =
                        self.ocr_text.get(&c.id).cloned().unwrap_or_default();
                    if text.trim().is_empty() {
                        ui.label(
                            egui::RichText::new(t(
                                c.lang,
                                "No text recognized. The “Recognize text” button is in the file card.",
                            ))
                            .size(12.0)
                            .color(dim(ui)),
                        );
                    } else {
                        ui.add(egui::Label::new(text).wrap());
                    }
                });
        });
    } else {
        let (r, face) = draw_viewer_image(
            ui,
            ViewerFrame {
                textures: ViewerTextures {
                    full: c.media.full.as_ref(),
                    preview: c.media.preview.as_ref(),
                    stale: c.media.stale.as_ref(),
                    video: c.media.video.as_ref(),
                    paused: c.media.paused,
                },
                rot: c.v.rotation,
                faces: shown_faces,
            },
            c.f,
            c.v.zoom,
            &mut view.pan,
            egui::vec2(c.left_w, c.frame_h),
            c.lang,
        );
        image_resp = Some(r);
        if face.is_some() {
            act.face_click = face;
        }
    }
    // A click on the video frame is like a big ▶ button: play or pause.
    if c.f.kind == "video" && image_resp.as_ref().is_some_and(|r| r.clicked()) {
        if c.video_active {
            act.toggle_video = true;
        } else {
            act.start_video = true;
        }
    }
    act.image_clicked = image_resp.as_ref().is_some_and(|r| r.clicked());
    // A click on a face opens its photos in the right panel; a click on the
    // empty part of the frame closes the panel (M22.28).
    if let Some(fid) = act.face_click.take() {
        if let Some(face) = shown_faces.iter().find(|b| b.id == fid) {
            view.face_focus = Some(self.face_focus_for(face, c.id));
        }
    } else if act.image_clicked && c.f.kind != "video" {
        view.face_focus = None;
    }
    }

    /// The playback bar of the full screen (M27.6, tidied in M38.2): paging, play and pause, one
    /// stop for a video and a slideshow alike in the control cluster, the volume next to the
    /// controls, then the seek or the slideshow interval, and the way to the system application.
    pub(super) fn viewer_playback_bar(
        &self,
        ui: &mut egui::Ui,
        c: &ViewerCtx<'_>,
        view: &mut ViewerView,
        act: &mut ViewerActions,
    ) {
        let video = c.f.kind == "video";
        let playing =
            c.video_active && self.video.as_ref().is_some_and(|p| p.is_playing());
        ui.horizontal_wrapped(|ui| {
            // In the system full screen the tools row is gone, so the way back stands here, at the
            // head of the transport that lies over the frame (M39.2).
            if c.v.fullscreen
                && ui
                    .add(WordButton::picked(
                        Icon::Fullscreen,
                        t(c.lang, "Leave full screen"),
                        true,
                    ))
                    .on_hover_text(t(c.lang, "F11 — the window back as it was"))
                    .clicked()
            {
                view.fullscreen = false;
            }
            // The transport: ⏮ ▶/⏸ ■ ⏭ — one order for a photo and a video.
            if icon_button(ui, Icon::Prev, 32.0, t(c.lang, "previous file — ←")).clicked() {
                act.step = -1;
            }
            if video {
                if c.video_active && self.video.is_none() {
                    ui.label(
                        egui::RichText::new(t(c.lang, "ffplay in its own window"))
                            .size(11.0)
                            .color(dim(ui)),
                    );
                } else if icon_button(
                    ui,
                    if playing { Icon::Pause } else { Icon::Play },
                    32.0,
                    if c.video_active {
                        t(c.lang, "pause and resume — space")
                    } else {
                        t(c.lang, "play the video — space")
                    },
                )
                .clicked()
                {
                    if c.video_active {
                        act.toggle_video = true;
                    } else {
                        act.start_video = true;
                    }
                }
            } else if icon_button(
                ui,
                if c.v.slideshow { Icon::Pause } else { Icon::Play },
                32.0,
                t(c.lang, "slideshow — space"),
            )
            .clicked()
            {
                view.slideshow = !c.v.slideshow;
            }
            // One stop for both: it stands in the cluster, not at the far right (M38.2).
            let stoppable = if video { c.video_active } else { c.v.slideshow };
            ui.add_enabled_ui(stoppable, |ui| {
                let hint = if video {
                    t(c.lang, "Stop the video")
                } else {
                    t(c.lang, "Stop the slideshow")
                };
                if icon_button(ui, Icon::Stop, 32.0, hint).clicked() {
                    if video {
                        act.stop_video = true;
                    } else {
                        view.slideshow = false;
                    }
                }
            });
            if icon_button(ui, Icon::Next, 32.0, t(c.lang, "next file — →")).clicked() {
                act.step = 1;
            }
            if video {
                if c.video_active && let Some(p) = self.video.as_ref() {
                    // The volume is part of the transport, not a tail after the seek bar.
                    icon_mark(ui, Icon::Volume, 18.0);
                    let mut vol = p.volume();
                    if ui
                        .add_sized(
                            [90.0, 18.0],
                            egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false),
                        )
                        .changed()
                    {
                        act.volume_video = Some(vol);
                    }
                    if !p.has_audio() {
                        ui.label(
                            egui::RichText::new(t(c.lang, "no device"))
                                .size(11.0)
                                .color(dim(ui)),
                        );
                    }
                    let dur = p.duration_s().max(0.001);
                    let mut pos = p.position_s().min(dur);
                    ui.label(
                        num(
                            ui,
                            format!("{} / {}", db::duration(pos), db::duration(dur)),
                            11.0,
                        )
                        .color(dim(ui)),
                    );
                    let w = (ui.available_width() - 160.0).max(120.0);
                    let resp = ui.add_sized(
                        [w, 18.0],
                        egui::Slider::new(&mut pos, 0.0..=dur)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if resp.dragged() || resp.clicked() {
                        act.seek_video = Some(pos);
                    }
                }
            } else {
                ui.label(
                    egui::RichText::new(t(c.lang, "interval:"))
                        .size(11.0)
                        .color(dim(ui)),
                );
                for secs in [3u64, 5, 10] {
                    if ui
                        .selectable_label(c.v.interval_s == secs, i18n::seconds(c.lang, secs))
                        .clicked()
                    {
                        view.interval_s = secs;
                    }
                }
            }
            // The way out of the app for a photo and a video alike (M38.2).
            if word_button(ui, Icon::OpenInNew, t(c.lang, "In the system viewer"))
                .on_hover_text(t(c.lang, "the file leaves the app — the system application"))
                .clicked()
            {
                act.open_system = true;
            }
        });
    }

    /// Whether the controls of the system full screen are drawn this frame (M39.2): a moving
    /// pointer, a key press or a pointer resting on the controls themselves gives them another
    /// `VIEWER_OVERLAY_S`; nothing happens and the frame is left alone.
    pub(super) fn overlay_visible(
        &self,
        ctx: &egui::Context,
        v: &mut Viewer,
        fullscreen: bool,
    ) -> bool {
        if !fullscreen {
            return false;
        }
        let now = std::time::Instant::now();
        let touched = ctx.input(|i| !i.events.is_empty());
        let over_controls = ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| v.overlay_rect.is_some_and(|r| r.contains(p)));
        if touched || over_controls {
            v.overlay_until = now + VIEWER_OVERLAY_S;
        }
        if now < v.overlay_until {
            // The frame that takes them away still has to be drawn.
            ctx.request_repaint_after(v.overlay_until - now);
        }
        now < v.overlay_until
    }

    /// The system full screen itself (M39.2): the frame covers the whole screen and the controls
    /// lie over its bottom edge. Returns where they lay this frame, if they were drawn at all.
    pub(super) fn viewer_fullscreen(
        &self,
        ui: &mut egui::Ui,
        c: &ViewerCtx<'_>,
        view: &mut ViewerView,
        act: &mut ViewerActions,
        overlay: bool,
    ) -> Option<egui::Rect> {
        let area = ui.available_rect_before_wrap();
        let c = ViewerCtx {
            left_w: area.width(),
            frame_h: area.height(),
            ..*c
        };
        self.viewer_body(ui, &c, view, act);
        if overlay {
            return self.viewer_overlay(ui, &c, view, act);
        }
        None
    }

    /// The controls of the system full screen (M39.2): one plate lying over the bottom edge of the
    /// frame with the transport of the full screen and the way out of it. The plate is the `card`
    /// tone over the photograph — the ground under it is the frame, not the window — and it goes
    /// away with the controls. It is an area of its own, anchored to the bottom edge, so it lies
    /// over the picture without making the screen any bigger. Returns where it lay, so a pointer
    /// resting on it keeps it there.
    pub(super) fn viewer_overlay(
        &self,
        ui: &mut egui::Ui,
        c: &ViewerCtx<'_>,
        view: &mut ViewerView,
        act: &mut ViewerActions,
    ) -> Option<egui::Rect> {
        let th = theme(ui);
        let plate =
            egui::Color32::from_rgba_unmultiplied(th.card.r(), th.card.g(), th.card.b(), 235);
        // The plate keeps the 12 px of air of the transport and its 1 px line, so it reaches the
        // edges of the screen.
        let room = (ui.ctx().content_rect().width() - 26.0).max(240.0);
        Some(
            egui::Area::new(egui::Id::unique("photocat-viewer-controls"))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::Vec2::ZERO)
                .order(egui::Order::Foreground)
                // The controls are a move of the pointer, not a window: no fade.
                .fade_in(false)
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE
                        .fill(plate)
                        .stroke(egui::Stroke::new(1.0, th.border))
                        .inner_margin(egui::Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(room);
                            self.viewer_playback_bar(ui, c, view, act);
                        })
                        .response
                        .rect
                })
                .inner,
        )
    }
}

/// The card of a video the built-in player refused (M26.12): the reason, and the external
/// players only as an explicit press (M27.6).
fn viewer_video_error_card(ui: &mut egui::Ui, c: &ViewerCtx<'_>, act: &mut ViewerActions) {
    let Some(err) = c.video_error else {
        return;
    };

    let th = theme(ui);
    let card = egui::Rect::from_min_size(
        ui.available_rect_before_wrap().min,
        egui::vec2(c.left_w, c.frame_h),
    );
    ui.painter()
        .rect_filled(card, RADIUS_CARD, th.card);
    ui.painter().rect_stroke(
        card,
        RADIUS_CARD,
        egui::Stroke::new(1.0, th.border),
        egui::StrokeKind::Inside,
    );
    ui.allocate_ui_with_layout(
        card.shrink(16.0).size(),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_max_width((card.width() - 32.0).max(120.0));
            ui.horizontal(|ui| {
                icon_mark(ui, Icon::Warning, 16.0);
                ui.label(
                    egui::RichText::new(t(
                        c.lang,
                        "The built-in player cannot open this video",
                    ))
                    .size(14.0)
                    .strong(),
                );
            });
            ui.add_space(4.0);
            ui.label(
                num(ui, file_name(&err.path), 11.0)
                    .color(dim(ui)),
            );
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&err.reason)
                        .monospace()
                        .size(11.0)
                        .color(dim(ui)),
                )
                .wrap(),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(WordButton::new(
                        Icon::ContentCopy,
                        t(c.lang, "Copy the reason"),
                    ))
                    .clicked()
                {
                    act.video_copy_reason = true;
            }
                if c.ffplay_found
                    && ui
                        .add(WordButton::new(
                            Icon::Play,
                            t(c.lang, "Play with ffplay in a separate window"),
                        ))
                        .on_hover_text(t(
                            c.lang,
                            "the video leaves the app — a separate window",
                        ))
                        .clicked()
                {
                    act.video_ffplay = true;
                }
                if ui
                    .add(WordButton::new(
                        Icon::OpenInNew,
                        t(c.lang, "Open in the system player"),
                    ))
                    .on_hover_text(t(
                        c.lang,
                        "the video leaves the app — a separate window",
                    ))
                    .clicked()
                {
                    act.video_system = true;
                }
            });
        },
    );
    }
