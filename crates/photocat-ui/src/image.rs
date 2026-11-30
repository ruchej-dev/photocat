//! Previews in a frame: the texture cache lookup and the two ways to fit a picture.
//!
//! A picture is never stretched: either the whole frame keeps its margins or it fills the frame
//! and the sides that do not fit are cut evenly (M22.15). The caller owns the cache — `Cells`.

use photocat_data::db::FileRow;
use crate::frame::Cells;
use std::path::Path;

pub(crate) fn load_texture(ctx: &egui::Context, path: &Path, name: &str) -> Option<egui::TextureHandle> {
    let img = image::open(path).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, &img.into_raw());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}

/// Fit the picture into the tile square keeping its proportions: margins remain at the edges.
pub(crate) fn fit_rect(bounds: egui::Rect, size: egui::Vec2) -> egui::Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return bounds;
    }
    let scale = (bounds.width() / size.x).min(bounds.height() / size.y);
    egui::Rect::from_center_size(bounds.center(), size * scale)
}

/// The tile filling: the picture covers the whole frame keeping its proportions, so the sides that
/// do not fit are cut evenly on both edges (never stretched) — the mock-up's 4:3 crop (M22.15).
/// The result is wider or taller than the frame, so a painter of this picture clips it to the frame.
pub(crate) fn cover_rect(bounds: egui::Rect, size: egui::Vec2) -> egui::Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return bounds;
    }
    let scale = (bounds.width() / size.x).max(bounds.height() / size.y);
    egui::Rect::from_center_size(bounds.center(), size * scale)
}

/// How a preview sits in the frame it is drawn into.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThumbFit {
    /// The whole frame: the picture is fitted and the margins remain (the calendar, the series
    /// strip, the file card — a preview is never cropped there).
    Whole,
    /// The whole frame: the picture fills it edge to edge and the sides that do not fit are cut
    /// evenly (the grid tile, M22.15; a cell of an album cover, M22.29).
    Filling,
}

/// One way to draw a preview: the grid, the calendar and the day thumbnails all use it.
/// Returns `true` if the picture was drawn.
pub(crate) fn paint_thumb(
    ui: &egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    f: &FileRow,
    rect: egui::Rect,
) -> bool {
    paint_thumb_as(ui, ctx, cs, f, rect, ThumbFit::Whole)
}

/// A preview that fills its frame: used by the grid tile only (M22.15).
pub(crate) fn paint_thumb_filling(
    ui: &egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    f: &FileRow,
    rect: egui::Rect,
) -> bool {
    paint_thumb_as(ui, ctx, cs, f, rect, ThumbFit::Filling)
}

pub(crate) fn paint_thumb_as(
    ui: &egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    f: &FileRow,
    rect: egui::Rect,
    fit: ThumbFit,
) -> bool {
    if !cs.textures.contains_key(&f.id) && !cs.missing.contains(&f.id) {
        if cs.budget == 0 {
            ctx.request_repaint();
            return false;
        }
        cs.budget -= 1;
        match f
            .thumb
            .as_ref()
            .and_then(|rel| load_texture(ctx, &cs.thumbs_dir.join(rel), &format!("t{}", f.id)))
        {
            Some(t) => {
                cs.textures.insert(f.id, t);
            }
            None => {
                cs.missing.insert(f.id);
            }
        }
    }
    if let Some(t) = cs.textures.get(&f.id) {
        let size = t.size_vec2();
        let dst = match fit {
            ThumbFit::Whole => fit_rect(rect, size),
            ThumbFit::Filling => cover_rect(rect, size),
        };
        // A filling picture is bigger than the frame on one side: the frame clips the cut-off part.
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        painter.image(
            t.id(),
            dst,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        true
    } else {
        false
    }
}
