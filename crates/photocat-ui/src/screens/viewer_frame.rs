//! The drawing of the full screen (M27.6): the frame itself, the turn of the view, the face
//! chips over it and the series strip under it.

use photocat_data::db;
use photocat_data::db::FileRow;
use photocat_core::i18n::{self, t};
use crate::app::{StripItem, ViewerFrame};
use crate::frame::*;
use crate::icon::paint_play_overlay;
use crate::image::fit_rect;
use crate::text::*;
use crate::theme::*;
use std::collections::HashMap;

/// The offset of a zoomed frame: the frame does not leave the edges of the area, and when it
/// is fitted (one of the sides is not bigger than the area) it is centred along that side.
pub(crate) fn clamp_pan(pan: egui::Vec2, image: egui::Vec2, area: egui::Rect) -> egui::Vec2 {
    let room = ((image - area.size()) / 2.0).max(egui::Vec2::ZERO);
    egui::vec2(pan.x.clamp(-room.x, room.x), pan.y.clamp(-room.y, room.y))
}


/// One way to draw a frame in the full-screen viewer: 100% means fitted, more means
/// zoomed; a zoomed frame is dragged with the mouse (`pan`) and does not leave the edges
/// of the area (the wheel does not page the file).
/// `rot` turns the view by 90° steps, `faces` marks who is in the frame (M22.7) and makes every
/// box a target: a click lists the photos of that face (M22.28).
/// Returns the response of the frame area (a click on a video is play or pause) and the id of the
/// face clicked, if any.
pub(crate) fn draw_viewer_image(
    ui: &mut egui::Ui,
    frame: ViewerFrame<'_>,
    f: &FileRow,
    zoom: f32,
    pan: &mut egui::Vec2,
    size: egui::Vec2,
    lang: i18n::Lang,
) -> (egui::Response, Option<i64>) {
    let tex = frame.textures;
    let rot = frame.rot;
    let (area, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let mut resp = if f.kind == "video" {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    ui.painter()
        .rect_filled(area, 4.0, ui.visuals().extreme_bg_color);
    if let Some(t) = tex.video {
        // A playing frame: fitted into the area, without mush and without waiting.
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        p.image(
            t.id(),
            fit_rect(area.shrink(1.0), t.size_vec2()),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        if tex.paused {
            paint_play_overlay(ui, area, lang);
        }
        return (resp, None);
    }
    let mut shown: Option<(egui::Rect, egui::Rect)> = None;
    if let Some((tid, t)) = tex.full
        && *tid == f.id
    {
        let ts = rotated_size(t.size_vec2(), rot);
        let fit = (area.width() / ts.x).min(area.height() / ts.y);
        let size = ts * (fit * zoom);
        // A zoomed frame is dragged with the left button: without this, at a scale above 100%
        // only the centre was visible and a detail could not be examined.
        *pan = clamp_pan(*pan + resp.drag_delta(), size, area);
        if size.x > area.width() + 0.5 || size.y > area.height() + 0.5 {
            if resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
        }
        let disp = egui::Rect::from_center_size(area.center() + *pan, size);
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        paint_frame(&p, t.id(), disp, rot, egui::Color32::WHITE);
        // The box the picture occupies before the turn: the face chips are placed in it.
        shown = Some((
            egui::Rect::from_center_size(disp.center(), rotated_size(disp.size(), rot)),
            disp,
        ));
    } else if let Some(t) = tex.stale {
        // While the next frame is decoding the previous sharp one is held — without mush. The
        // chips stay away: they belong to the file that is opening, not to the frame on screen.
        let disp = fit_rect(area.shrink(1.0), rotated_size(t.size_vec2(), rot));
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        paint_frame(&p, t.id(), disp, rot, egui::Color32::WHITE);
        ui.painter().text(
            egui::pos2(area.left() + 8.0, area.bottom() - 8.0),
            egui::Align2::LEFT_BOTTOM,
            i18n::t(lang, "loading the next frame…"),
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(235),
        );
    } else if let Some(t) = tex.preview {
        // The native 320 px thumbnail in the centre, without stretching it over the whole screen.
        let native = rotated_size(t.size_vec2(), rot);
        let scale = (area.width() / native.x).min(area.height() / native.y).min(1.0);
        let disp = egui::Rect::from_center_size(area.center(), native * scale);
        let p = ui.painter().with_clip_rect(area.shrink(1.0));
        paint_frame(&p, t.id(), disp, rot, egui::Color32::from_gray(230));
        shown = Some((
            egui::Rect::from_center_size(disp.center(), rotated_size(disp.size(), rot)),
            disp,
        ));
        // A video never has a "full frame": that is the cover frame, there is nothing to wait for.
        if f.kind != "video" {
            ui.painter().text(
                egui::pos2(area.left() + 8.0, area.bottom() - 8.0),
                egui::Align2::LEFT_BOTTOM,
                i18n::t(lang, "the full frame is loading…"),
                egui::FontId::proportional(11.0),
                egui::Color32::from_gray(235),
            );
        }
    } else if f.kind != "video" {
        ui.painter().text(
            area.center(),
            egui::Align2::CENTER_CENTER,
            t(lang, "the full frame is loading…"),
            egui::FontId::proportional(14.0),
            dim(ui),
        );
    }
    let mut face_click = None;
    if let Some((content, disp)) = shown {
        face_click = paint_face_chips(ui, content, disp, rot, f, frame.faces, lang);
    }
    if f.kind == "video" {
        paint_play_overlay(ui, area, lang);
    }
    (resp, face_click)
}

/// The scale that shows one image pixel per screen pixel (M22.7): the frame is fitted into the
/// area at `fit`, so the frame as it is stored needs `1 / fit`. The smallest frame is still shown
/// at half size, the biggest at `MAX_ZOOM`.
pub(crate) fn one_to_one_zoom(frame: egui::Vec2, area: egui::Vec2) -> f32 {
    let fit = (area.x / frame.x.max(1.0))
        .min(area.y / frame.y.max(1.0))
        .max(0.01);
    (1.0 / fit).clamp(0.5, MAX_ZOOM)
}

/// The size of a frame as the view shows it: a 90° turn swaps the sides (M22.7).
pub(crate) fn rotated_size(size: egui::Vec2, rot: u8) -> egui::Vec2 {
    if rot % 2 == 1 {
        egui::vec2(size.y, size.x)
    } else {
        size
    }
}

/// A frame drawn into `disp` and turned by 90° steps about its centre. Only the view turns:
/// the file on disk and the DB are unchanged (M22.7).
pub(crate) fn paint_frame(
    p: &egui::Painter,
    tex: egui::TextureId,
    disp: egui::Rect,
    rot: u8,
    tint: egui::Color32,
) {
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    let rot = rot % 4;
    if rot == 0 {
        p.image(tex, disp, uv, tint);
        return;
    }
    let content = egui::Rect::from_center_size(disp.center(), rotated_size(disp.size(), rot));
    let mut mesh = egui::Mesh::with_texture(tex);
    mesh.add_rect_with_uv(content, uv, tint);
    mesh.rotate(
        egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_2 * rot as f32),
        disp.center(),
    );
    p.add(egui::Shape::mesh(mesh));
}

/// A box turned about a centre by 90° steps: the sides stay axis-aligned, so its corners are
/// enough to know the new rectangle (M22.7).
pub(crate) fn rotate_rect(r: egui::Rect, center: egui::Pos2, rot: u8) -> egui::Rect {
    let rot = rot % 4;
    if rot == 0 {
        return r;
    }
    let turn = egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_2 * rot as f32);
    egui::Rect::from_points(
        &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
            .map(|p| center + turn * (p - center)),
    )
}

/// The face chips over the frame: who is in the picture and with what confidence. Drawn only
/// when the face model has seen this file; the boxes are image pixels of the same oriented frame
/// the viewer shows, so a turn moves them with it (M22.7). Every box is a click target: it returns
/// the id of the face pressed, which opens the photos of that face (M22.28).
pub(crate) fn paint_face_chips(
    ui: &egui::Ui,
    content: egui::Rect,
    disp: egui::Rect,
    rot: u8,
    f: &FileRow,
    faces: &[db::FaceBox],
    lang: i18n::Lang,
) -> Option<i64> {
    if faces.is_empty() || f.width == 0 || f.height == 0 {
        return None;
    }
    let mut clicked = None;
    let p = ui.painter().with_clip_rect(disp);
    for face in faces {
        let r = egui::Rect::from_min_size(
            content.min
                + egui::vec2(
                    face.x as f32 / f.width as f32 * content.width(),
                    face.y as f32 / f.height as f32 * content.height(),
                ),
            egui::vec2(
                face.w as f32 / f.width as f32 * content.width(),
                face.h as f32 / f.height as f32 * content.height(),
            ),
        );
        let r = rotate_rect(r, disp.center(), rot);
        if r.width() < 8.0 || r.height() < 8.0 {
            continue;
        }
        let resp = ui
            .interact(
                r,
                ui.scope_id().with(("face-box", face.id)),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(t(lang, "all photos with this face"));
        if resp.clicked() {
            clicked = Some(face.id);
        }
        p.rect_stroke(
            r,
            2.0,
            egui::Stroke::new(1.5, accent(ui)),
            egui::StrokeKind::Outside,
        );
        let name: &str = if face.label.is_empty() {
            i18n::t(lang, "face")
        } else {
            &face.label
        };
        let text = format!("{name} ({:.0}%)", face.score * 100.0);
        let galley = p.layout_no_wrap(
            text,
            egui::FontId::proportional(10.0),
            egui::Color32::from_gray(235),
        );
        // The chip sits above the box and never leaves the frame.
        let pos = egui::pos2(
            r.left(),
            (r.top() - galley.size().y - 6.0).max(disp.top() + 2.0),
        );
        let plate = egui::Rect::from_min_size(pos, galley.size()).expand2(egui::vec2(4.0, 2.0));
        p.rect_filled(plate, 4.0, egui::Color32::from_black_alpha(180));
        p.rect_stroke(
            plate,
            4.0,
            egui::Stroke::new(1.0, accent(ui)),
            egui::StrokeKind::Inside,
        );
        p.galley(pos, galley, egui::Color32::from_gray(235));
    }
    clicked
}

/// The series strip under the frame: the day, the number of its snapshots and the neighbours
/// with their position inside the day. A click opens one; the current one has the accent frame
/// (M22.7).
pub(crate) fn draw_series_strip(
    ui: &mut egui::Ui,
    day: Option<&str>,
    series: &[StripItem],
    cur: usize,
    textures: &HashMap<i64, egui::TextureHandle>,
    lang: i18n::Lang,
) -> Option<usize> {
    let mut open = None;
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        caps_label(ui, t(lang, "Series"));
        ui.label(num(ui, day.unwrap_or_default(), 11.0));
        ui.label(
            egui::RichText::new(format!("· {}", i18n::count(lang, series.len(), "file")))
                .size(11.0)
                .color(dim(ui)),
        );
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for item in series {
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(SERIES_THUMB_W, SERIES_THUMB_H),
                egui::Sense::click(),
            );
            let picked = item.idx == cur;
            let th = theme(ui);
            ui.painter().rect_filled(rect, 4.0, th.card);
            if let Some(tex) = textures.get(&item.id) {
                ui.painter().with_clip_rect(rect.shrink(1.0)).image(
                    tex.id(),
                    fit_rect(rect.shrink(1.0), tex.size_vec2()),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            // The position inside the day: the number the owner walks by in the grid.
            let plate = egui::Rect::from_min_size(
                rect.left_bottom() + egui::vec2(3.0, -15.0),
                egui::vec2(20.0, 12.0),
            );
            ui.painter()
                .rect_filled(plate, 2.0, egui::Color32::from_black_alpha(150));
            ui.painter().text(
                plate.center(),
                egui::Align2::CENTER_CENTER,
                item.pos.to_string(),
                egui::FontId::monospace(10.0),
                if picked {
                    accent(ui)
                } else {
                    egui::Color32::from_gray(235)
                },
            );
            if item.video {
                ui.painter().text(
                    rect.right_top() + egui::vec2(-4.0, 3.0),
                    egui::Align2::RIGHT_TOP,
                    "▶",
                    egui::FontId::proportional(10.0),
                    egui::Color32::from_gray(235),
                );
            }
            let stroke = if picked {
                egui::Stroke::new(2.0, accent(ui))
            } else {
                egui::Stroke::new(1.0, th.border)
            };
            ui.painter()
                .rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
            let resp = resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(i18n::fill(
                    lang,
                    "photo {} of the day",
                    &[item.pos.to_string()],
                ));
            if resp.clicked() {
                open = Some(item.idx);
            }
        }
    });
    open
}

