//! The harness of the window tests (M27.6): the frame helpers (`window_frame`, `window_layout`,
//! `dialog_parts`, `strict_overlap`, the shape collectors and the event builders) and the small
//! builders of rows, albums, settings and calendars that more than one screen's tests use. One file
//! per screen lies next to this one; every test there starts with `use *;`.
//!
//! The folder is test code from the first line: `scripts/budget.awk` counts nothing under `tests/`.

use photocat_data::db;
use photocat_ml::embed;
use photocat_ml::faces as face_pass;
use photocat_core::i18n::{self, t};
use photocat_core::tools;
use crate::app::{
    caption_name, file_name, first_lang, month_groups, score_percentile, window_icon, AlbumDialog,
    App, CalScale, IntegrityJob, IntegrityOutcome, IntegrityPlan, KindFilter, SettingsTab,
    StorageAction, View, Viewer,
};
use crate::buttons::WordButton;
use crate::frame::*;
use crate::icon::{paint_icon, Icon};
use crate::image::{cover_rect, fit_rect, ThumbFit};
use crate::model::*;
use crate::screens::album_cards::{
    album_card_size, album_cards_of, album_date, album_row_height, cover_cells, draw_album_cell,
    paint_cover_mosaic,
};
use crate::screens::calendar::{
    days_in_month, first_weekday_monday, monday_of, nearest_file_month, parse_date, shift_month,
    shift_to_file_month, weeks_of_month,
};
use crate::screens::cards::draw_cell;
use crate::screens::folders::REFRESH_HINT;
use crate::screens::grid::{
    draw_list, frame_aspect, list_meta_px, list_name_px, list_row_height, row_fit,
};
use crate::screens::viewer_frame::{clamp_pan, one_to_one_zoom, rotate_rect, rotated_size};
use crate::screens::month_heading::{draw_sticky_month, MonthHead};
use crate::shell::catalog::catalog_name;
use crate::shell::chips::shorten;
use crate::theme::*;
use crate::widgets::{card_chip, ChipClick};
use std::collections::BTreeSet;


fn file_row(id: i64, kind: &str, name: &str) -> db::FileRow {
    db::FileRow {
        id,
        path: format!("/tmp/{name}"),
        size: 1,
        mtime: 0,
        sha256: String::new(),
        kind: kind.into(),
        width: 320,
        height: 240,
        taken_at: Some("2024-05-01T10:00".into()),
        taken_src: "exif".into(),
        lat: None,
        lon: None,
        camera: None,
        dhash: None,
        sharpness: None,
        duration_s: (kind == "video").then_some(22.0),
        thumb: None,
        decision: None,
        trashed_at: None,
    }
}

/// A models folder with the active model's files present but empty (M25.6): the panel draws the
/// model block and the tag cloud without loading any weights, and the test does not depend on
/// the machine's cache.
fn fake_model_dir(app: &mut App) {
    let dir = std::env::temp_dir().join("photocat-test-models-present");
    let entry = embed::active_entry(&app.settings);
    let model_dir = dir.join(entry.dir);
    std::fs::create_dir_all(&model_dir).expect("the test models folder is made");
    for f in entry.files {
        std::fs::write(model_dir.join(f.name), b"").expect("the test model file is written");
    }
    app.settings.models_dir = dir;
}

fn collect_text(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
        egui::Shape::Vec(v) => {
            for s in v {
                collect_text(s, out);
            }
        }
        _ => {}
    }
}

/// The drawn pictures: a textured rectangle and the tint it is multiplied by (M26.20).
fn collect_pictures(
    shape: &egui::Shape,
    out: &mut Vec<(egui::Rect, egui::TextureId, egui::Color32)>,
) {
    match shape {
        egui::Shape::Rect(r) => {
            if let Some(brush) = &r.brush {
                out.push((r.rect, brush.fill_texture_id, r.fill));
            }
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_pictures(s, out);
            }
        }
        _ => {}
    }
}

/// The boxes of the drawn pictures: a preview is a mesh on the texture, and its box says
/// whether it was fitted into the frame or covers it (M22.15).
fn collect_meshes(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Mesh(m) => {
            let mut r = egui::Rect::NOTHING;
            for v in &m.vertices {
                r.extend_with(v.pos);
            }
            out.push(r);
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_meshes(s, out);
            }
        }
        _ => {}
    }
}

/// The drawn text with where it landed: a panel budget is checked by places, not by words.
fn collect_text_pos(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.pos)),
        egui::Shape::Vec(v) => {
            for s in v {
                collect_text_pos(s, out);
            }
        }
        _ => {}
    }
}

/// The drawn text with its rectangle: a row wider than its panel pushes the panel out of the
/// window, and the words are the first thing to tell (M22.12).
fn collect_text_rects(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => {
            // A galley may be anchored at its left, its right or its centre: a right-to-left
            // row places the words by their right edge, and `pos` is that edge, not the left
            // one.
            let size = t.galley.size();
            let rect = match t.galley.job.halign {
                egui::Align::Min => egui::Rect::from_min_size(t.pos, size),
                egui::Align::Max => {
                    egui::Rect::from_min_size(t.pos - egui::vec2(size.x, 0.0), size)
                }
                egui::Align::Center => {
                    egui::Rect::from_center_size(t.pos + egui::vec2(0.0, size.y * 0.5), size)
                }
            };
            out.push((t.galley.text().to_owned(), rect));
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_text_rects(s, out);
            }
        }
        _ => {}
    }
}

/// Every drawn text section with its font and colour: the screens without a mock-up must put
/// their numbers in the numeric family and take their colours from the palette (M22.9).
fn collect_text_formats(shape: &egui::Shape, out: &mut Vec<(String, egui::FontId, egui::Color32)>) {
    match shape {
        egui::Shape::Text(t) => {
            let job = &t.galley.job;
            for s in &job.sections {
                let text = job
                    .text
                    .get(usize::from(s.byte_range.start)..usize::from(s.byte_range.end))
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                if !text.is_empty() {
                    // A galley may leave the colour unset, so the frame's fallback and an
                    // override decide what is painted; both are the palette's doing.
                    let color = if s.format.color == egui::Color32::PLACEHOLDER {
                        t.fallback_color
                    } else {
                        s.format.color
                    };
                    out.push((
                        text,
                        s.format.font_id.clone(),
                        t.override_text_color.unwrap_or(color),
                    ));
                }
            }
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_text_formats(s, out);
            }
        }
        _ => {}
    }
}

/// The bounding box of every painted non-text shape: an icon is geometry, so "is there an
/// icon and where does it sit" is answered by the shapes and not by pixels (M22.8).
fn collect_bounds(shape: &egui::Shape, out: &mut Option<egui::Rect>) {
    let mut add = |r: egui::Rect| {
        *out = Some(out.map_or(r, |b: egui::Rect| b.union(r)));
    };
    match shape {
        egui::Shape::Rect(r) => add(r.rect),
        egui::Shape::Circle(c) => add(egui::Rect::from_center_size(
            c.center,
            egui::vec2(c.radius * 2.0, c.radius * 2.0),
        )),
        egui::Shape::Path(p) => {
            for pt in &p.points {
                add(egui::Rect::from_min_max(*pt, *pt));
            }
        }
        egui::Shape::LineSegment { points, .. } => {
            for pt in points {
                add(egui::Rect::from_min_max(*pt, *pt));
            }
        }
        egui::Shape::QuadraticBezier(q) => {
            for pt in [q.points[0], q.points[1], q.points[2]] {
                add(egui::Rect::from_min_max(pt, pt));
            }
        }
        egui::Shape::CubicBezier(c) => {
            for pt in c.points {
                add(egui::Rect::from_min_max(pt, pt));
            }
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_bounds(s, out);
            }
        }
        // Text is not an icon; a mesh or a callback is not used by `paint_icon`.
        _ => {}
    }
}

/// Every filled rectangle of a frame with its colour: the 2 px accent edge of the active
/// settings section is a fill, not a stroke (M22.8).
fn collect_fills(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Color32)>) {
    match shape {
        egui::Shape::Rect(r) if r.fill != egui::Color32::TRANSPARENT => {
            out.push((r.rect, r.fill));
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_fills(s, out);
            }
        }
        _ => {}
    }
}

/// Every outlined rectangle of a frame with its stroke: the calendar check needs to know which
/// cell carries the accent frame, and that nothing else does (M22.5).
fn collect_strokes(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Stroke)>) {
    match shape {
        egui::Shape::Rect(r) if r.stroke != egui::Stroke::NONE => {
            out.push((r.rect, r.stroke));
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_strokes(s, out);
            }
        }
        _ => {}
    }
}

/// Every drawn path with its stroke: the spinner of a button in flight is a line of the accent,
/// not a glyph (M29.3).
fn collect_paths(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Stroke)>) {
    match shape {
        egui::Shape::Path(p) => {
            let mut r = egui::Rect::NOTHING;
            for v in &p.points {
                r.extend_with(*v);
            }
            if let egui::epaint::ColorMode::Solid(color) = p.stroke.color {
                out.push((r, egui::Stroke::new(p.stroke.width, color)));
            }
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_paths(s, out);
            }
        }
        _ => {}
    }
}

/// Every rectangle of a frame with its fill, its line and its rounding: a dialog is a card,
/// so its frame is recognised by the tone, the 1 px line and the 8 px radius together (M22.10).
fn collect_rect_styles(
    shape: &egui::Shape,
    out: &mut Vec<(egui::Rect, egui::Color32, egui::Stroke, egui::CornerRadius)>,
) {
    match shape {
        egui::Shape::Rect(r) => out.push((r.rect, r.fill, r.stroke, r.corner_radius)),
        egui::Shape::Vec(v) => {
            for s in v {
                collect_rect_styles(s, out);
            }
        }
        _ => {}
    }
}

/// One frame of the whole window with every outlined rectangle: the accent frame of a picked
/// calendar cell is a 1 px stroke of the palette accent, so its colour and width are checkable.
fn window_strokes(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(egui::Rect, egui::Stroke)> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut rects = Vec::new();
    for c in &out.shapes {
        collect_strokes(&c.shape, &mut rects);
    }
    out.drop_without_applying_deltas();
    rects
}

/// One frame of the whole window with every drawn path: the spinner of a pending button is a
/// 2 px line in the accent, and no glyph is drawn that way (M29.3).
fn window_paths(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(egui::Rect, egui::Stroke)> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut paths = Vec::new();
    for c in &out.shapes {
        collect_paths(&c.shape, &mut paths);
    }
    out.drop_without_applying_deltas();
    paths
}

/// One frame of the whole window with every filled rectangle: the accent edge of the active
/// section of the settings dialog is a 2 px fill, and a fill is not a stroke (M22.8).
fn window_fills(app: &mut App, ctx: &egui::Context) -> Vec<(egui::Rect, egui::Color32)> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1240.0, 840.0),
        )),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut fills = Vec::new();
    for c in &out.shapes {
        collect_fills(&c.shape, &mut fills);
    }
    out.drop_without_applying_deltas();
    fills
}

/// One frame of the whole window at a given size with the position of every word: that is how
/// the panel budget (M22.3) is checked without a window.
fn window_layout(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(String, egui::Pos2)> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text_pos(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// The tag chips of the left panel drawn in a frame without a window: the size of the row and
/// the place of every chip. Two runs compare the row before and after a click.
fn chips_layout(app: &mut App, width: f32) -> (egui::Vec2, Vec<(String, egui::Pos2)>) {
    let ctx = egui::Context::default();
    style(&ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, 400.0),
        )),
        ..Default::default()
    };
    let mut used = egui::Vec2::ZERO;
    let out = ctx.run_ui(raw, |ui| {
        let counts = app.tag_counts();
        app.tag_chips(ui, &counts);
        used = ui.min_rect().size();
    });
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text_pos(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    (used, texts)
}

/// A click on a chip of the cloud drawn alone: the press and the release in two frames of
/// the same context, as `click_at` does for the whole window.
fn chips_click(app: &mut App, width: f32, at: egui::Pos2) {
    let ctx = egui::Context::default();
    style(&ctx);
    // Frames in order: the chips under the pointer, the press, the release.
    let frames: Vec<Vec<egui::Event>> = vec![
        vec![egui::Event::PointerMoved(at)],
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
    ];
    for events in frames {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 400.0),
            )),
            events,
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| {
            let counts = app.tag_counts();
            app.tag_chips(ui, &counts);
        });
        out.drop_without_applying_deltas();
    }
}

/// The "Tags" heading drawn alone: every filled rectangle of the row, so a test can see
/// whether the 20 px reset target is there or not.
fn tags_heading_frame(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<egui::Rect> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(236.0, 100.0),
        )),
        events,
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |ui| {
        ui.set_width(236.0);
        app.tags_heading(ui);
    });
    let mut fills = Vec::new();
    for c in &out.shapes {
        collect_fills(&c.shape, &mut fills);
    }
    out.drop_without_applying_deltas();
    fills.into_iter().map(|(r, _)| r).collect()
}

/// The whole window with the wheel turned over the left panel: the pinned threshold must stay
/// and the cloud above which it sits must move (M25.6). The clock is shared, as in
/// `scrolled_grid`.
fn scrolled_left_panel(
    app: &mut App,
    ctx: &egui::Context,
    clock: &mut f64,
    notches: f32,
) -> Vec<(String, egui::Pos2)> {
    // A tall window: the cloud and the years under it are both on screen before the scroll.
    scrolled_panel_at(app, ctx, clock, notches, egui::vec2(1240.0, 1100.0))
}

/// The whole window with the wheel turned over the left panel, at any window size (M26.6).
fn scrolled_panel_at(
    app: &mut App,
    ctx: &egui::Context,
    clock: &mut f64,
    notches: f32,
    size: egui::Vec2,
) -> Vec<(String, egui::Pos2)> {
    style(ctx);
    let mut drawn = Vec::new();
    for pass in 0..24 {
        let mut events = Vec::new();
        if pass == 0 && notches != 0.0 {
            // The wheel moves the area under the pointer: the scrolling part of the panel.
            // Over the scrolling part: the cloud starts under the pinned 660 px of the
            // panel, and at a short window the whole panel scrolls.
            events.push(egui::Event::PointerMoved(egui::pos2(
                130.0,
                (size.y * 0.75).clamp(200.0, 800.0),
            )));
            events.push(wheel_event(-notches));
        }
        let raw = egui::RawInput {
            time: Some(*clock),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut window = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut window));
        drawn.clear();
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut drawn);
        }
        out.drop_without_applying_deltas();
        *clock += 1.0 / 60.0;
    }
    drawn
}

/// One frame of the full-screen viewer without a window: returns all the drawn text.
/// The only way to check that "paging shows the next file" without a GUI.
fn viewer_frame(app: &mut App, ctx: &egui::Context, key: Option<egui::Key>) -> Vec<String> {
    let raw = |key: Option<egui::Key>| {
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1240.0, 840.0),
            )),
            ..Default::default()
        };
        if let Some(key) = key {
            raw.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
        }
        raw
    };
    // A modal window (an anchored area) does not know its size on the first frame and draws
    // only the background. So the frame is run twice: the event in the first one, the ready
    // shapes from the second.
    let first = ctx.run_ui(raw(key), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(None), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// One frame of the full-screen viewer with input events: the event in the first of the two frames,
/// the settled shapes in the second (M39.2, the controls of the system full screen take a press).
fn viewer_frame_with(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<String> {
    let raw = |events: Vec<egui::Event>| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1240.0, 840.0),
        )),
        events,
        ..Default::default()
    };
    let first = ctx.run_ui(raw(events), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(Vec::new()), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// The filled rectangles of one full-screen frame: the picture area is checked by its ground, not
/// by words (M39.2). The same two frames as `viewer_frame`: a modal knows its size on the second.
fn viewer_frame_rects(app: &mut App, ctx: &egui::Context) -> Vec<(egui::Rect, egui::Color32)> {
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1240.0, 840.0),
        )),
        ..Default::default()
    };
    let first = ctx.run_ui(raw(), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    let mut rects = Vec::new();
    for c in &out.shapes {
        collect_fills(&c.shape, &mut rects);
    }
    out.drop_without_applying_deltas();
    rects
}

/// The text of a full-screen frame with where it landed: the strip budget is checked by places,
/// not by words (M22.7).
fn viewer_frame_positions(app: &mut App, ctx: &egui::Context) -> Vec<(String, egui::Pos2)> {
    viewer_frame_positions_at(app, ctx, egui::vec2(1240.0, 840.0))
}

/// The same at any window size: the tools row wraps on a narrow window, the body must follow.
fn viewer_frame_positions_at(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(String, egui::Pos2)> {
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let first = ctx.run_ui(raw(), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| {
        let ctx = ui.ctx().clone();
        app.viewer_modal(&ctx);
    });
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text_pos(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// One frame of the file card without a window: it checks the "not sure" text and the top 3.
fn card_frame(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(320.0, 840.0),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |ui| app.details_panel(ui));
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// One frame of a "Settings" section without a window: it checks the captions of the section.
/// The modal window is not drawn: the section is the same function called inside it.
fn settings_frame(app: &mut App, ctx: &egui::Context, tab: SettingsTab) -> Vec<String> {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(560.0, 1400.0),
        )),
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |ui| app.settings_section(ui, tab));
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// One frame of a modal dialog without a window: `picker_modal`, `storage_modal`, `roots_modal`.
/// Like `viewer_frame`, the frame is run twice: a modal window on the first frame does not
/// know its size yet and draws only the background.
fn modal_frame(
    app: &mut App,
    ctx: &egui::Context,
    draw: fn(&mut App, &egui::Context),
) -> Vec<String> {
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1240.0, 840.0),
        )),
        ..Default::default()
    };
    let first = ctx.run_ui(raw(), |ui| {
        let ctx = ui.ctx().clone();
        draw(app, &ctx);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| {
        let ctx = ui.ctx().clone();
        draw(app, &ctx);
    });
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// One dialog frame with the words and their fonts, the fills and every rectangle (fill, line,
/// rounding): a dialog is a card with one accent button and mono numbers, and all of that is
/// checkable without a window (M22.10).
#[derive(Default)]
struct DialogParts {
    texts: Vec<(String, egui::FontId, egui::Color32)>,
    fills: Vec<(egui::Rect, egui::Color32)>,
    rects: Vec<(egui::Rect, egui::Color32, egui::Stroke, egui::CornerRadius)>,
}

/// The dialogs the window has: the folder list, the picker, the three storage confirmations,
/// the album dialog, the export dialog, the trash confirmation and the settings dialog.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Dialog {
    Roots,
    Picker,
    Storage,
    Album,
    Export,
    Trash,
    Settings,
    /// M26.2: the info dialog of a limited feature (a program that does not start).
    Limited,
    /// M31.2: the table of the last runs, read from an empty catalogue.
    Reports,
}

/// The state a dialog needs and the function that draws it: one place for both, so a test
/// walks over every dialog of the window.
fn open_dialog(app: &mut App, which: Dialog) -> fn(&mut App, &egui::Context) {
    match which {
        Dialog::Roots => {
            app.roots_open = true;
            App::roots_modal
        }
        Dialog::Picker => {
            app.picker_open = true;
            app.refresh_picker();
            App::picker_modal
        }
        Dialog::Storage => {
            app.storage_confirm = Some(StorageAction::Thumbs);
            App::storage_modal
        }
        Dialog::Album => {
            app.album_selected = app.albums.first().map(|n| n.id);
            app.album_open_dialog(AlbumDialog::Delete);
            App::album_modal
        }
        Dialog::Export => {
            if let Some(id) = app.albums.first().map(|n| n.id) {
                app.export_dialog_open(id);
            }
            App::export_modal
        }
        Dialog::Trash => {
            let mut row = file_row(1, "image", "trashed.jpg");
            row.trashed_at = Some(1_700_000_000);
            app.trash_items = vec![row];
            app.trash_confirm = true;
            App::trash_modal
        }
        Dialog::Settings => {
            app.settings_open = true;
            App::settings_modal
        }
        Dialog::Reports => {
            app.open_reports();
            App::reports_modal
        }
        Dialog::Limited => {
            // A path that does not start: the same state the status bar reports on a machine
            // without tesseract, and the mark and the dialog are built from it.
            app.settings.tools.tesseract = "/nonexistent/photocat-tesseract".into();
            app.refresh_tool_states();
            app.limited_open = true;
            App::limited_modal
        }
    }
}

fn dialog_parts(
    app: &mut App,
    ctx: &egui::Context,
    draw: fn(&mut App, &egui::Context),
) -> DialogParts {
    // The palette of the window: a modal inherits the style of the context it is shown in, so
    // the dialog is looked at in the theme the app carries (M22.11).
    apply_theme(ctx, app.settings.theme);
    let raw = |t: f64| egui::RawInput {
        time: Some(t),
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1240.0, 840.0),
        )),
        ..Default::default()
    };
    // A modal does not know its size on the first frame and fades in over a fifth of a second:
    // the colours of the last frame are the palette's only when the clock has run.
    let mut t = 0.0_f64;
    for _ in 0..20 {
        let out = ctx.run_ui(raw(t), |ui| {
            let ctx = ui.ctx().clone();
            draw(app, &ctx);
        });
        out.drop_without_applying_deltas();
        t += 1.0 / 60.0;
    }
    let out = ctx.run_ui(raw(t), |ui| {
        let ctx = ui.ctx().clone();
        draw(app, &ctx);
    });
    let mut parts = DialogParts::default();
    for c in &out.shapes {
        collect_text_formats(&c.shape, &mut parts.texts);
        collect_fills(&c.shape, &mut parts.fills);
        collect_rect_styles(&c.shape, &mut parts.rects);
    }
    out.drop_without_applying_deltas();
    parts
}

/// One frame of the whole window without a window: it checks the month groups and their order.
/// `eframe::Frame::_new_kittest` is the standard test frame of eframe, no window is opened.
fn window_frame(app: &mut App, ctx: &egui::Context) -> Vec<String> {
    window_frame_with(app, ctx, Vec::new())
}

/// The same frame with keyboard events: that is how Esc and Ctrl+A are checked without a GUI.
fn window_frame_with(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) -> Vec<String> {
    window_frame_at(app, ctx, events, egui::vec2(1240.0, 840.0))
}

/// A frame at a given window size: a tall window is needed so that the blocks of the left
/// panel (the list of face groups) are not cut off and land in the drawn text.
fn window_frame_at(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    size: egui::Vec2,
) -> Vec<String> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// One frame of the whole window with every drawn word, its font and its colour: the screens
/// without a mock-up are checked for the numeric family and for the palette (M22.9).
fn window_text_formats(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(String, egui::FontId, egui::Color32)> {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text_formats(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// The rectangles of the frame (fills and strokes): a row that does not fit its panel paints
/// past the window, and a word alone can hide inside the padding of a button (M22.12).
fn collect_rect_bounds(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Rect(r) => out.push(r.rect),
        egui::Shape::Vec(v) => {
            for s in v {
                collect_rect_bounds(s, out);
            }
        }
        _ => {}
    }
}

/// One frame of the whole window with every rectangle it painted.
fn window_rects_at(app: &mut App, ctx: &egui::Context, size: egui::Vec2) -> Vec<egui::Rect> {
    style(ctx);
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    let mut rects = Vec::new();
    for c in &out.shapes {
        collect_rect_bounds(&c.shape, &mut rects);
    }
    out.drop_without_applying_deltas();
    rects
}

/// One frame of the whole window with every word and where it landed, at any window size.
fn window_word_rects_at(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    style(ctx);
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    let mut texts = Vec::new();
    for c in &out.shapes {
        collect_text_rects(&c.shape, &mut texts);
    }
    out.drop_without_applying_deltas();
    texts
}

/// The whole window with the wheel turned over the grid: egui smooths a notch over ~10 frames,
/// so the clock has to run and several frames are needed for the grid to move (M22.4). The
/// clock is shared between the calls: egui reads a step backwards as no time at all.
fn scrolled_grid(
    app: &mut App,
    ctx: &egui::Context,
    clock: &mut f64,
    notches: f32,
) -> Vec<(String, egui::Pos2)> {
    style(ctx);
    let size = egui::vec2(1240.0, 840.0);
    let mut drawn = Vec::new();
    for pass in 0..24 {
        let mut events = Vec::new();
        if pass == 0 && notches != 0.0 {
            // The wheel moves the area under the pointer, so it has to lie over the grid.
            events.push(egui::Event::PointerMoved(egui::pos2(700.0, 400.0)));
            events.push(wheel_event(-notches));
        }
        let raw = egui::RawInput {
            time: Some(*clock),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut window = eframe::Frame::_new_kittest();
        let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut window));
        drawn.clear();
        for c in &out.shapes {
            collect_text_pos(&c.shape, &mut drawn);
        }
        out.drop_without_applying_deltas();
        *clock += 1.0 / 60.0;
    }
    drawn
}

/// A key press without modifiers — for the headless check of Esc and Ctrl+A.
fn key_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }
}

/// A touchpad event: on Linux and Windows winit gives exact deltas without a source.
fn trackpad_event(dy: f32) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Default::default(),
    }
}

/// A touchpad event with a modifier (Ctrl/Cmd is a scale gesture, not a scroll).
fn trackpad_event_mod(dy: f32, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers,
    }
}

/// A wheel event: one "notch" is one line (winit), egui converts it into points itself.
fn wheel_event(dy: f32) -> egui::Event {
    egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Default::default(),
    }
}

/// One frame of the scrolling profile: feed the events, run `Scroll::pump` and return how
/// many points it added to the frame scroll and whether it asks for the next frame.
fn scroll_frame(
    scroll: &mut Scroll,
    ctx: &egui::Context,
    t: f64,
    events: Vec<egui::Event>,
) -> (bool, egui::Vec2) {
    scroll_frame_mod(scroll, ctx, t, events, Default::default())
}

/// The same with the modifier held: that is how "Ctrl + scroll is a zoom" is checked.
fn scroll_frame_mod(
    scroll: &mut Scroll,
    ctx: &egui::Context,
    t: f64,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) -> (bool, egui::Vec2) {
    let mut events = events;
    if modifiers != egui::Modifiers::NONE {
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
    }
    let raw = egui::RawInput {
        time: Some(t),
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        events,
        ..Default::default()
    };
    let mut wants = false;
    let mut added = egui::Vec2::ZERO;
    let out = ctx.run_ui(raw, |ui| {
        let ctx = ui.ctx().clone();
        let before = ctx.input(|i| i.smooth_scroll_delta);
        wants = scroll.pump(&ctx);
        added = ctx.input(|i| i.smooth_scroll_delta) - before;
    });
    out.drop_without_applying_deltas();
    (wants, added)
}

/// A six-frame touchpad gesture and the coast to a stop: returns the distance travelled and
/// how many frames it took.
fn swipe_and_coast(scroll: &mut Scroll, ctx: &egui::Context) -> (f32, usize) {
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    // The gesture: 6 frames of 20 px — 1200 px/s, a usual short fling speed.
    for _ in 0..6 {
        let (wants, _) = scroll_frame(scroll, ctx, t, vec![trackpad_event(-20.0)]);
        assert!(!wants, "coasting does not start during a gesture");
        t += dt;
    }
    // The pause between the fingers lifting and the coast starting is not a scroll.
    let mut waited = 0;
    while waited < 20 {
        let (wants, _) = scroll_frame(scroll, ctx, t, Vec::new());
        t += dt;
        waited += 1;
        if wants {
            break;
        }
    }
    assert!(waited < 20, "coasting did not start after the fingers lift");
    let mut coasted = 0.0;
    let mut frames = 0;
    loop {
        let (wants, added) = scroll_frame(scroll, ctx, t, Vec::new());
        t += dt;
        frames += 1;
        coasted -= added.y;
        if !wants {
            break;
        }
        assert!(frames < 600, "coasting never ends");
    }
    (coasted, frames)
}

/// A month heading as `month_header` draws it: a month name, a space, a four-digit year.
fn is_month_heading(text: &str, lang: i18n::Lang) -> bool {
    let year = text.split_whitespace().last().unwrap_or("");
    year.len() == 4
        && year.chars().all(|c| c.is_ascii_digit())
        && (1..=12).any(|m| text.starts_with(&format!("{} ", i18n::month_name(lang, m))))
}

fn viewer_with(ids: Vec<i64>, idx: usize) -> Viewer {
    Viewer {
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
    }
}

/// The colours a screen may use: the tokens of one palette plus white (an image tint); a
/// colour with transparency is a tone of the palette over something else and is allowed too.
fn palette(p: Theme) -> Vec<egui::Color32> {
    vec![
        p.canvas,
        p.panel,
        p.card,
        p.field,
        p.border,
        p.border_strong,
        p.text,
        p.text_med,
        p.text_dim,
        p.accent,
        p.accent_hover,
        p.on_accent,
        p.accent_soft,
        p.danger,
        egui::Color32::WHITE,
    ]
}

/// The WCAG 2.1 contrast ratio of two opaque tones: 1.0 is the same colour, 21.0 is black on
/// white. M22.11 checks the palette with it instead of judging by eye.
fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
    let luminance = |c: egui::Color32| {
        let channel = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let [r, g, b, _] = c.to_srgba_unmultiplied();
        0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
    };
    let (a, b) = (luminance(a), luminance(b));
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// What the eye sees when a translucent token is laid over a ground. egui keeps colours
/// premultiplied, so the fill is already weighted by its alpha and is added to the ground.
fn over(fill: egui::Color32, ground: egui::Color32) -> egui::Color32 {
    let [fr, fg, fb, fa] = fill.to_array();
    let [br, bg, bb, _] = ground.to_array();
    let k = 1.0 - fa as f32 / 255.0;
    let mix = |f: u8, b: u8| (f as f32 + b as f32 * k).round().min(255.0) as u8;
    egui::Color32::from_rgb(mix(fr, br), mix(fg, bg), mix(fb, bb))
}

/// One frame of the whole window in a chosen palette with every word, fill and line. The theme
/// is set as a restart would set it: `settings.theme`, and the window applies it itself. Two
/// frames, because a modal does not know its size on the first one.
fn window_parts_in(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
    mode: db::ThemeMode,
) -> DialogParts {
    app.settings.theme = mode;
    app.theme_key = None;
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut window = eframe::Frame::_new_kittest();
    let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut window));
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut window));
    let mut parts = DialogParts::default();
    for c in &out.shapes {
        collect_text_formats(&c.shape, &mut parts.texts);
        collect_fills(&c.shape, &mut parts.fills);
        collect_rect_styles(&c.shape, &mut parts.rects);
    }
    out.drop_without_applying_deltas();
    parts
}

/// M22.9, M22.11: a screen writes no colour of its own — every drawn word, fill and stroke is a
/// token of the palette of the theme in use, in both themes. (Text over a darkened photograph
/// is the documented exception; it is the grey of a mark on a tile, never a theme tone.)
fn assert_palette(app: &mut App, ctx: &egui::Context, screen: &str, p: Theme) {
    let size = egui::vec2(1240.0, 1400.0);
    let mode = if p.dark {
        db::ThemeMode::Dark
    } else {
        db::ThemeMode::Light
    };
    let allowed = palette(p);
    let theme = if p.dark { "dark" } else { "light" };
    let ok = |c: &egui::Color32, what: &str| {
        assert!(
            allowed.iter().any(|q| q == c) || c.a() < 255,
            "the {screen} screen paints {what} off the {theme} palette: {c:?}"
        );
    };
    let parts = window_parts_in(app, ctx, size, mode);
    for (text, _, color) in &parts.texts {
        // Text on a dimmed frame is the documented exception: the background there is a
        // photograph, not the theme. The marks on a tile keep gray(235)/gray(210).
        if *color == egui::Color32::from_gray(235) || *color == egui::Color32::from_gray(210) {
            continue;
        }
        ok(color, &format!("“{text}”"));
    }
    for (_, color) in &parts.fills {
        ok(color, "a fill");
    }
    for (_, _, stroke, _) in &parts.rects {
        if *stroke != egui::Stroke::NONE {
            ok(&stroke.color, "a stroke");
        }
    }
}

fn bounds() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(150.0, 150.0))
}

/// A press and a release at one point: egui registers a click on the release, so the two
/// frames are needed (M22.17).
fn click_at(app: &mut App, ctx: &egui::Context, at: egui::Pos2) {
    for pressed in [true, false] {
        window_frame_with(
            app,
            ctx,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
}

fn months(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|s| s.to_string()).collect()
}

/// Two files on one day of May, one in April and nothing else in 2024.
/// A models folder that holds the face model's files (empty ones): the People page then draws
/// the "downloaded" state, which is the state its layout numbers were measured in, without
/// reading the machine's `~/.cache`.
fn model_dir_with_files() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("photocat-test-models-{}", std::process::id()));
    let faces = dir.join(face_pass::MODEL_DIR);
    std::fs::create_dir_all(&faces).unwrap();
    for name in ["det.onnx", "rec.onnx"] {
        std::fs::write(faces.join(name), b"").unwrap();
    }
    dir
}

fn calendar_app() -> App {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-cal-m22.db"));
    let mut first = file_row(1, "image", "breakfast.jpg");
    first.taken_at = Some("2024-05-01T09:10".into());
    first.size = 2048;
    let mut second = file_row(2, "image", "walk.jpg");
    second.taken_at = Some("2024-05-01T14:23".into());
    second.size = 3072;
    let mut april = file_row(3, "image", "garden.jpg");
    april.taken_at = Some("2024-04-30T18:05".into());
    april.size = 1024;
    app.items = vec![first, second, april];
    app.settings.lang = i18n::Lang::En;
    app.view = View::Calendar;
    app.cal_year = 2024;
    app.cal_month = 5;
    app
}

/// Files for M17: two in May, one in April and a photo without a date.
fn m17_rows() -> Vec<db::FileRow> {
    let mut may_old = file_row(1, "image", "may-old.jpg");
    may_old.taken_at = Some("2024-05-01T08:00".into());
    may_old.size = 10;
    let mut may_new = file_row(2, "image", "may-new.jpg");
    may_new.taken_at = Some("2024-05-09T10:00".into());
    may_new.size = 30;
    let mut april = file_row(3, "image", "april.jpg");
    april.taken_at = Some("2024-04-30T09:00".into());
    april.size = 20;
    let mut undated = file_row(4, "image", "undated.jpg");
    undated.taken_at = None;
    undated.size = 40;
    vec![may_old, may_new, april, undated]
}

fn m17_app() -> App {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-m17.db"));
    app.items = m17_rows();
    app
}

/// M18: the grid order is the same `App::ordered`, so Shift+click takes a range by the
/// screen, not by ascending id.
fn m18_order(app: &App) -> Vec<i64> {
    let visible: Vec<usize> = (0..app.items.len()).collect();
    app.ordered(&visible)
        .iter()
        .map(|&i| app.items[i].id)
        .collect()
}

/// Draws `draw_list` in a frame without a window and returns the height the two rows took:
/// that is how the list scale is checked on the real drawing code.
fn list_frame_height(tile: f32) -> f32 {
    let ctx = egui::Context::default();
    let rows = m17_rows();
    let files: Vec<&db::FileRow> = rows.iter().take(2).collect();
    let picked = BTreeSet::new();
    let mut textures = std::collections::HashMap::new();
    let mut missing = std::collections::HashSet::new();
    let mut cells = Cells {
        bg: egui::Color32::BLACK,
        cell_style: db::CellStyle::List,
        textures: &mut textures,
        missing: &mut missing,
        thumbs_dir: std::path::Path::new("/nonexistent/thumbs"),
        selected: None,
        picked: &picked,
        clicked: None,
        open_clicked: None,
        show_keep: false,
        keep_clicked: None,
        trash_mode: false,
        restore_clicked: None,
        tile,
        lang: i18n::Lang::Ru,
        budget: 4,
        time_only: false,
        hover_preview: false,
        notice: None,
    };
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 400.0),
        )),
        ..Default::default()
    };
    let mut used = 0.0;
    let out = ctx.run_ui(raw, |ui| {
        let ctx = ui.ctx().clone();
        draw_list(ui, &ctx, &mut cells, &files);
        used = ui.min_rect().height();
    });
    out.drop_without_applying_deltas();
    used
}

/// Two months of snapshots, each taller than one screen and shorter than three.
fn sticky_rows() -> Vec<db::FileRow> {
    let mut rows = Vec::new();
    let mut id = 1;
    for month in ["05", "04"] {
        for n in 0..25 {
            let mut r = file_row(id, "image", &format!("m{month}-{n:02}.jpg"));
            r.taken_at = Some(format!("2024-{month}-{:02}T08:00", 1 + n % 28));
            r.size = 1024;
            rows.push(r);
            id += 1;
        }
    }
    rows
}

/// Runs a background pass to the result through window frames: that is how the writing of the
/// outcome into the settings is checked, not just the thread itself.
fn poll_integrity_to_end(app: &mut App) {
    let ctx = egui::Context::default();
    for _ in 0..300 {
        let _ = window_frame(app, &ctx);
        if app.integrity_rx.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the pass did not finish within 3 s");
}

fn album_node(id: i64, parent: i64, name: &str, files: i64, subs: i64) -> db::AlbumNode {
    db::AlbumNode {
        id,
        parent_id: parent,
        position: 0,
        name: name.into(),
        note: String::new(),
        updated_at: "1714557600".into(),
        depth: usize::from(parent != 0),
        files,
        trashed: 0,
        subalbums: subs,
        bytes: 2 * 1024 * 1024,
        covers: Vec::new(),
    }
}

/// Draws one sub-album card in a frame without a window and returns the height it took: the
/// card model is checked on the real drawing code, not on the formula alone.
fn album_card_frame_height(tile: f32) -> f32 {
    let ctx = egui::Context::default();
    let node = album_node(2, 1, "May", 12, 0);
    let picked = BTreeSet::new();
    let mut textures = std::collections::HashMap::new();
    let mut missing = std::collections::HashSet::new();
    let mut cells = Cells {
        bg: egui::Color32::BLACK,
        cell_style: db::CellStyle::Tiles,
        textures: &mut textures,
        missing: &mut missing,
        thumbs_dir: std::path::Path::new("/nonexistent/thumbs"),
        selected: None,
        picked: &picked,
        clicked: None,
        open_clicked: None,
        show_keep: false,
        keep_clicked: None,
        trash_mode: false,
        restore_clicked: None,
        tile,
        lang: i18n::Lang::En,
        budget: 4,
        time_only: false,
        hover_preview: false,
        notice: None,
    };
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 400.0),
        )),
        ..Default::default()
    };
    let mut used = 0.0;
    let out = ctx.run_ui(raw, |ui| {
        let ctx = ui.ctx().clone();
        draw_album_cell(
            ui,
            &ctx,
            &mut cells,
            &node,
            &[],
            tile,
            false,
            i18n::Lang::En,
        );
        used = ui.min_rect().height();
    });
    out.drop_without_applying_deltas();
    used
}

/// The inventory of the icon set: every glyph paints inside its box. `Icon` has no `ALL` in the
/// production code (the compiler would warn it is never read), so the list lives here and the
/// test below compares it with the variants of the enum in the source: a new glyph cannot be
/// added without being drawn by a test (M22.8).
fn all_icons() -> Vec<Icon> {
    use Icon::*;
    vec![
        Search,
        Close,
        Settings,
        DockToRight,
        Folder,
        FolderSpecial,
        CreateNewFolder,
        Sync,
        Refresh,
        PhotoLibrary,
        Photo,
        Videocam,
        CollectionsBookmark,
        CalendarMonth,
        CalendarToday,
        Face,
        BurstMode,
        Verified,
        Apps,
        GridView,
        ViewAgenda,
        ViewList,
        Sort,
        Add,
        Remove,
        Edit,
        MoveTo,
        ContentCopy,
        Download,
        Upload,
        Check,
        CheckCircle,
        Pick,
        NotHim,
        Delete,
        Restore,
        Stop,
        ArrowUp,
        ArrowDown,
        ArrowBack,
        ChevronLeft,
        ChevronRight,
        ZoomIn,
        ZoomOut,
        FitScreen,
        Fullscreen,
        OneToOne,
        Rotate,
        OpenInNew,
        Info,
        Help,
        Warning,
        Location,
        TextFields,
        Preview,
        CompareArrows,
        Description,
        Psychology,
        Label,
        Inventory,
        Terminal,
        AutoAwesome,
        Cleaning,
        Prev,
        Next,
        Play,
        Pause,
        Volume,
    ]
}

/// One dictionary row of the M26.13 tests: a 47-character label and a 200-character prompt,
/// the state that used to be able to resize the dialog.
fn many_tag_defs(settings: &db::Settings, i: i64) -> db::TagDef {
    db::TagDef {
            model: embed::active_entry(settings).id.to_string(),
            id: format!("tag{i}"),
            label: "a very long label that no column can hold".into(),
            prompts: vec![
                "a photo of something that is described with a long sentence, written on one line                  and never wrapped by the editor, which is exactly the case that used to break the                  column of the dialog and push the whole window to the left"
                    .into(),
            ],
            enabled: true,
            position: i,
            min_percentile: 0,
        }
}

/// The frame of the settings dialog and the words it paints: two frames, because a modal knows
/// its size only on the second one. The raw word rects are kept — a clipped word is a word the
/// pane could not hold (M26.13).
fn settings_card(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> (egui::Rect, Vec<(String, egui::Rect)>) {
    style(ctx);
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let first = ctx.run_ui(raw(), |ui| {
        let c = ui.ctx().clone();
        app.settings_modal(&c);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| {
        let c = ui.ctx().clone();
        app.settings_modal(&c);
    });
    let mut words = Vec::new();
    let mut rects = Vec::new();
    for c in &out.shapes {
        collect_text_rects(&c.shape, &mut words);
        collect_rect_styles(&c.shape, &mut rects);
    }
    out.drop_without_applying_deltas();
    let card = rects
        .iter()
        .filter(|(_, _, stroke, radius)| {
            stroke.width > 0.0 && radius.nw == RADIUS_CARD as u8
        })
        .map(|(r, _, _, _)| *r)
        .max_by(|a, b| a.width().total_cmp(&b.width()))
        .expect("the settings dialog is not a card");
    (card, words)
}

/// An app with an album tree of two nodes, a root with two indexed files and one file outside
/// it: the dialogs need albums, counted folders and a trash row (M22.10).
fn dialog_app(name: &str) -> App {
    // A fresh DB per run: an album is unique among its siblings, and a test may not delete a
    // file (check.sh), so the name of the file carries the process and the moment.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "photocat-dialogs-{}-{stamp}-{name}.db",
        std::process::id()
    ));
    let root = format!("/tmp/photocat-dialogs-archive-{stamp}-{name}");
    {
        let conn = db::open(&path).expect("a temporary DB");
        let mut a = file_row(0, "image", "a.jpg");
        a.path = format!("{root}/2024/a.jpg");
        let mut b = file_row(0, "image", "b.jpg");
        b.path = format!("{root}/2024/b.jpg");
        let mut outside = file_row(0, "image", "c.jpg");
        outside.path = "/tmp/photocat-dialogs-elsewhere/c.jpg".into();
        for row in [&a, &b, &outside] {
            db::insert(&conn, row).expect("a file row");
        }
        let id_of = |p: &str| -> i64 {
            conn.query_row("SELECT id FROM files WHERE path=?1", [p], |r| r.get(0))
                .expect("a file id")
        };
        let (first, second) = (id_of(&a.path), id_of(&b.path));
        let parent = db::create_album(&conn, 0, "Dacha 2024", "").expect("an album");
        let child = db::create_album(&conn, parent, "May", "").expect("an album");
        db::add_to_album(&conn, parent, &[first]).expect("an album row");
        db::add_to_album(&conn, child, &[second]).expect("an album row");
    }
    let mut app = App::new(path);
    app.settings.lang = i18n::Lang::En;
    app.roots = vec![root.clone()];
    app.settings.roots = vec![root];
    app.refresh_root_counts();
    app
}

/// One interactive target of a frame (M26.6): where it landed and whether it can be pressed. The
/// enabled flag is what makes a dead button findable without a window (M29.4).
pub(super) struct Target {
    pub text: String,
    pub rect: egui::Rect,
    pub enabled: bool,
}

thread_local! {
    /// Every interactive target of the last frame a layout check asked for (M26.6).
    static TARGETS: std::cell::RefCell<Option<Vec<Target>>> =
        const { std::cell::RefCell::new(None) };
}

/// Records one interactive target while a layout check runs (M26.6). A window without a GUI has
/// no other way to say where a button landed, so the widgets report their own rects.
pub(super) fn note_target(text: &str, rect: egui::Rect, enabled: bool) {
    // Only the visible part of a target counts: a row scrolled out of its area is not there.
    if rect.width() < 0.5 || rect.height() < 0.5 {
        return;
    }
    TARGETS.with_borrow_mut(|t| {
        if let Some(v) = t {
            v.push(Target {
                text: text.to_owned(),
                rect,
                enabled,
            });
        }
    });
}

/// The boxes of the drawn words, cut to what the frame actually shows: a word scrolled out of
/// its area is not painted, and a word cut by the edge of its panel is only as wide as shown.
fn clipped_words_at(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    style(ctx);
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    let mut words = Vec::new();
    for c in &out.shapes {
        let mut inner = Vec::new();
        collect_text_rects(&c.shape, &mut inner);
        for (text, r) in inner {
            let vis = r.intersect(c.clip_rect);
            if vis.width() > 0.5 && vis.height() > 0.5 {
                words.push((text, vis));
            }
        }
    }
    out.drop_without_applying_deltas();
    words
}

fn strict_overlap(a: &(String, egui::Rect), b: &(String, egui::Rect)) -> bool {
    let i = a.1.intersect(b.1);
    i.width() > 1.0 && i.height() > 1.0
}

fn modal_card(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
    draw: impl Fn(&mut App, &egui::Context),
) -> (Option<egui::Rect>, Vec<(String, egui::Rect)>) {
    style(ctx);
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let first = ctx.run_ui(raw(), |ui| {
        let c = ui.ctx().clone();
        draw(app, &c);
    });
    first.drop_without_applying_deltas();
    let out = ctx.run_ui(raw(), |ui| {
        let c = ui.ctx().clone();
        draw(app, &c);
    });
    let mut words = Vec::new();
    let mut rects = Vec::new();
    for c in &out.shapes {
        let mut inner = Vec::new();
        collect_text_rects(&c.shape, &mut inner);
        for (text, r) in inner {
            let vis = r.intersect(c.clip_rect);
            if vis.width() > 0.5 && vis.height() > 0.5 {
                words.push((text, vis));
            }
        }
        collect_rect_styles(&c.shape, &mut rects);
    }
    out.drop_without_applying_deltas();
    // The card: radius 8 and a 1 px line, the biggest of them.
    let card = rects
        .iter()
        .filter(|(_, _, stroke, radius)| {
            stroke.width > 0.0 && radius.nw == RADIUS_CARD as u8
        })
        .map(|(r, _, _, _)| *r)
        .next_back();
    (card, words)
}

/// Every interactive target of one frame at a given window size (M26.6): the widgets record
/// themselves while the check runs, because a layout without a GUI has no other way to say
/// where a button landed.
fn targets_at(app: &mut App, ctx: &egui::Context, size: egui::Vec2) -> Vec<(String, egui::Rect)> {
    target_states_at(app, ctx, size)
        .into_iter()
        .map(|t| (t.text, t.rect))
        .collect()
}

/// The same frame with the enabled state of every target: a button a pass disables is found by
/// comparing a frame with the pass off and a frame with it on (M29.4).
fn target_states_at(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> Vec<Target> {
    style(ctx);
    let raw = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let first = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    first.drop_without_applying_deltas();
    TARGETS.with_borrow_mut(|t| *t = Some(Vec::new()));
    let out = ctx.run_ui(raw(), |ui| eframe::App::ui(app, ui, &mut frame));
    out.drop_without_applying_deltas();
    TARGETS.with_borrow_mut(|t| t.take().unwrap_or_default())
}

/// A dialog is a card inside the window: at 700×600 it is at most the window minus the margins
/// and every word of it stays within (M26.6).
fn assert_dialog_fits(
    app: &mut App,
    size: egui::Vec2,
    what: &str,
    draw: impl Fn(&mut App, &egui::Context),
) {
    let ctx = egui::Context::default();
    let (card, words) = modal_card(app, &ctx, size, draw);
    let win = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let card = card.unwrap_or_else(|| panic!("the {what} dialog is not a card"));
    assert!(
        win.contains_rect(card),
        "the {what} dialog leaves the window: {card:?}"
    );
    assert!(
        card.width() <= size.x - DIALOG_MARGIN,
        "the {what} dialog is wider than the window minus the margins: {card:?}"
    );
    for (text, r) in &words {
        assert!(
            win.contains_rect(*r),
            "the {what} dialog paints “{text}” outside the window: {r:?}"
        );
    }
    for i in 0..words.len() {
        for j in (i + 1)..words.len() {
            assert!(
                !strict_overlap(&words[i], &words[j]),
                "the {what} dialog: “{}” {:?} overlaps “{}” {:?}",
                words[i].0,
                words[i].1,
                words[j].0,
                words[j].1
            );
        }
    }
}

/// Every drawn word with its box: a word that does not fit its button is a defect the strings
/// alone cannot show (M26.20).
fn text_rects(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((
            t.galley.text().to_owned(),
            egui::Rect::from_min_size(t.pos, t.galley.size()),
        )),
        egui::Shape::Vec(v) => {
            for s in v {
                text_rects(s, out);
            }
        }
        _ => {}
    }
}

/// One frame of the window with the box of every word and every rectangle.
fn window_frame_rects(
    app: &mut App,
    ctx: &egui::Context,
    size: egui::Vec2,
) -> (Vec<(String, egui::Rect)>, Vec<egui::Rect>) {
    style(ctx);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut frame = eframe::Frame::_new_kittest();
    let out = ctx.run_ui(raw, |ui| eframe::App::ui(app, ui, &mut frame));
    let mut texts = Vec::new();
    let mut rects = Vec::new();
    for c in &out.shapes {
        text_rects(&c.shape, &mut texts);
        collect_rect_bounds(&c.shape, &mut rects);
    }
    out.drop_without_applying_deltas();
    (texts, rects)
}

// Each screen's tests live in their own file (M27.6).
mod albums;
mod busy;
mod calendar;
mod dialogs;
mod dupes;
mod faces;
mod folders;
mod grid;
mod help;
mod icons;
mod inspector;
mod integrity;
mod layout;
mod library;
mod reports;
mod settings;
mod shell;
mod theme;
mod trash;
mod update;
mod viewer;
