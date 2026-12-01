//! The cells of the grid (M27.6): a file tile and a face tile.
//!
//! Both are cards of the same palette; the layouts that place them live in `grid.rs`.

use photocat_data::db::{self, FileRow};
use photocat_core::i18n::{self, t};
use crate::app::{file_name, pick_kind};
use crate::buttons::{WordButton, keep_button};
use crate::frame::{Cells, CELL_CAPTION_H};
use crate::icon::{restore_icon, tile_icon_target, Icon};
use crate::image::{fit_rect, load_texture, paint_thumb, paint_thumb_filling, ThumbFit};
use crate::screens::grid::caption_date;
use crate::theme::{accent, dim, theme, RADIUS_CARD, RADIUS_CTRL};
use crate::widgets::round_preview;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// The file name of a tile caption on one line: the band is 22 px, so a long name is cut with an
/// ellipsis instead of wrapping its first line over the preview (found while checking M22.3).
pub(crate) fn caption_name(
    ui: &egui::Ui,
    name: &str,
    font: egui::FontId,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob {
        wrap: egui::text::TextWrapping {
            max_width,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        },
        ..Default::default()
    };
    job.append(
        name,
        0.0,
        egui::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    ui.painter().layout_job(job)
}

/// A file tile: the card = the frame (w×h) + a 22 px caption strip (mock-up: thumbnail
/// card). The frame owns the whole w×h rect; how the snapshot sits in it is up to `fit`.
/// `fit` says how the preview sits in the frame: the grid tile fills it edge to edge, the
/// proportion rows fit it whole (their tile already has the photo's proportion).
pub(crate) fn draw_cell(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cs: &mut Cells,
    f: &FileRow,
    w: f32,
    h: f32,
    fit: ThumbFit,
) {
    let th = theme(ui);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(w, h + CELL_CAPTION_H),
        egui::Sense::click(),
    );
    let img_rect = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.right(), rect.top() + h),
    );
    let cap_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left(), img_rect.bottom()),
        rect.right_bottom(),
    );
    // A click on the round restore target must not select the tile as well.
    let mut restore = false;
    if ui.is_rect_visible(rect) {
        // A card radius of 8 px: the top corners on the preview, the bottom ones on the caption strip.
        let top = egui::CornerRadius {
            nw: RADIUS_CARD as u8,
            ne: RADIUS_CARD as u8,
            sw: 0,
            se: 0,
        };
        let bottom = egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: RADIUS_CARD as u8,
            se: RADIUS_CARD as u8,
        };
        // The card body and the well of the preview: the mock-up's tile is a card tone with the
        // lighter `surface-container-highest` well under the snapshot, so a preview that has not
        // loaded yet and the frame around a video's cover still read as a tile (M22.15).
        ui.painter().rect_filled(rect, RADIUS_CARD, th.card);
        ui.painter().rect_filled(img_rect, top, th.field);
        ui.painter().rect_filled(cap_rect, bottom, th.panel);
        let drawn = match fit {
            ThumbFit::Whole => paint_thumb(ui, ctx, cs, f, img_rect),
            ThumbFit::Filling => paint_thumb_filling(ui, ctx, cs, f, img_rect),
        };
        if drawn {
            round_preview(ui, img_rect, RADIUS_CARD, cs.bg, false);
        }
        // The caption: the file name on the left, the date on the right in monospaced digits (M22).
        // The name is cut at the edge of the date rather than running onto the neighbouring tile.
        let name = file_name(&f.path);
        let date = caption_date(f, cs.time_only, cs.lang);
        let chosen = cs.picked.contains(&f.id) || cs.selected == Some(f.id);
        let name_col = if chosen { th.accent } else { th.text_med };
        let font = egui::FontId::monospace(10.0);
        let date_galley = ui.painter().layout_no_wrap(date.clone(), font.clone(), th.text_dim);
        let cap_pad = 4.0;
        // A narrow tile (100 px) with a long date may leave no room for the name: then the name is
        // not drawn at all rather than overlapping the date.
        let name_max = (cap_rect.width() - date_galley.size().x - 3.0 * cap_pad).max(0.0);
        if name_max > 4.0 {
            let name_galley = caption_name(ui, &name, font, name_col, name_max);
            let name_right =
                (cap_rect.right() - date_galley.size().x - 2.0 * cap_pad).max(cap_rect.left());
            let clip = cap_rect.intersect(egui::Rect::from_min_max(
                cap_rect.min,
                egui::pos2(name_right, cap_rect.bottom()),
            ));
            if clip.is_positive() {
                let painter = ui.painter().with_clip_rect(clip);
                painter.galley(
                    egui::pos2(
                        cap_rect.left() + cap_pad,
                        cap_rect.center().y - name_galley.size().y / 2.0,
                    ),
                    name_galley,
                    name_col,
                );
            }
        }
        let cap_painter = ui.painter().with_clip_rect(cap_rect);
        cap_painter.galley(
            egui::pos2(
                cap_rect.right() - date_galley.size().x - cap_pad,
                cap_rect.center().y - date_galley.size().y / 2.0,
            ),
            date_galley,
            th.text_dim,
        );
        // A 1 px border of the card: on a selected one it is covered by the accent outline below.
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CARD as u8),
            egui::Stroke::new(1.0, th.border),
            egui::StrokeKind::Inside,
        );
        // A hover response: a thin outline and the cursor — the tile reads as a target (M16).
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().rect_stroke(
                rect,
                egui::CornerRadius::same(RADIUS_CARD as u8),
                egui::Stroke::new(1.0, th.border_strong),
                egui::StrokeKind::Inside,
            );
        }
        if !drawn {
            let lang = cs.lang;
            let txt = match f.kind.as_str() {
                "video" => match f.duration_s {
                    Some(d) => format!("{} · {}", t(lang, "▶ video"), db::duration(d)),
                    None => t(lang, "▶ video").to_string(),
                },
                _ => t(lang, "no preview").to_string(),
            };
            ui.painter().text(
                img_rect.center(),
                egui::Align2::CENTER_CENTER,
                txt,
                egui::FontId::proportional(12.0),
                dim(ui),
            );
        }
        // A video is visible by its cover frame, but the caption with the duration does not let it pass for a photo.
        if drawn && f.kind == "video" {
            let strip = egui::Rect::from_min_max(
                egui::pos2(img_rect.left(), img_rect.bottom() - 16.0),
                img_rect.right_bottom(),
            );
            ui.painter()
                .rect_filled(strip, 0.0, egui::Color32::from_black_alpha(130));
            let txt = match f.duration_s {
                Some(d) => format!("▶ {}", db::duration(d)),
                None => t(cs.lang, "▶ video").to_string(),
            };
            ui.painter().text(
                egui::pos2(img_rect.left() + 4.0, img_rect.bottom() - 8.0),
                egui::Align2::LEFT_CENTER,
                txt,
                egui::FontId::proportional(11.0),
                egui::Color32::from_gray(235),
            );
        }
        // The decision on a duplicate is visible on the tile in any view, not only on hover.
        match f.decision.as_deref() {
            Some("drop") => {
                ui.painter().rect_filled(
                    img_rect,
                    egui::CornerRadius::same(RADIUS_CARD as u8),
                    egui::Color32::from_black_alpha(150),
                );
                ui.painter().text(
                    img_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    t(cs.lang, "spare"),
                    egui::FontId::proportional(16.0),
                    egui::Color32::from_gray(210),
                );
            }
            Some("keep") => {
                ui.painter().rect_stroke(
                    img_rect,
                    egui::CornerRadius::same(RADIUS_CARD as u8),
                    egui::Stroke::new(2.0, accent(ui)),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    egui::pos2(img_rect.left() + 4.0, img_rect.top() + 4.0),
                    egui::Align2::LEFT_TOP,
                    t(cs.lang, "keep"),
                    egui::FontId::proportional(12.0),
                    accent(ui),
                );
            }
            _ => {}
        }
        if cs.show_keep && keep_button(ui, cs.lang, img_rect.right() - 4.0, img_rect.top() + 14.0) {
            cs.keep_clicked = Some(f.id);
        }
        if cs.trash_mode {
            ui.painter().rect_filled(
                img_rect,
                egui::CornerRadius::same(RADIUS_CARD as u8),
                egui::Color32::from_black_alpha(90),
            );
            ui.painter().text(
                egui::pos2(img_rect.left() + 4.0, img_rect.top() + 4.0),
                egui::Align2::LEFT_TOP,
                t(cs.lang, "in trash"),
                egui::FontId::proportional(12.0),
                egui::Color32::from_gray(235),
            );
            // A narrow row tile keeps the target inside the frame.
            let btn = egui::Rect::from_center_size(
                egui::pos2(
                    (img_rect.right() - 18.0).max(img_rect.left() + 18.0),
                    (img_rect.bottom() - 18.0).max(img_rect.top() + 18.0),
                ),
                egui::vec2(24.0, 24.0),
            );
            if restore_icon(ui, f, btn, cs.lang).clicked() {
                cs.restore_clicked = Some(f.id);
                restore = true;
            }
        }
    }
    if cs.picked.contains(&f.id) {
        // A selected tile is visible without hovering: an outline and a square flag, not colour alone.
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CARD as u8),
            egui::Stroke::new(2.0, accent(ui)),
            egui::StrokeKind::Inside,
        );
        let badge = egui::Rect::from_min_size(
            egui::pos2(img_rect.right() - 20.0, img_rect.top() + 6.0),
            egui::vec2(14.0, 14.0),
        );
        ui.painter()
            .rect_filled(badge, egui::CornerRadius::same(RADIUS_CTRL as u8), accent(ui));
        ui.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            "✓",
            egui::FontId::proportional(11.0),
            theme(ui).on_accent,
        );
    } else if cs.selected == Some(f.id) {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CARD as u8),
            egui::Stroke::new(2.0, accent(ui)),
            egui::StrokeKind::Inside,
        );
    }
    if resp.clicked() && !restore {
        let mods = ui.input(|i| i.modifiers);
        cs.clicked = Some((f.id, pick_kind(&mods)));
    }
    if resp.double_clicked() && !restore {
        cs.open_clicked = Some(f.id);
    }
    // The large preview and the path on hover are a setting, off by default (M38.2): it covered
    // the neighbours exactly when the pointer crossed the grid.
    let resp = if cs.hover_preview && resp.hovered() {
        if let Some(t) = cs.textures.get(&f.id).cloned() {
            resp.on_hover_ui_at_pointer(|ui| {
                // The tooltip does not stretch the frame either: 400 px on the long side, the original proportions.
                let big = egui::load::SizedTexture::new(t.id(), t.size_vec2());
                ui.add(egui::Image::new(big).max_size(egui::vec2(400.0, 400.0)));
                ui.label(&f.path);
            })
        } else {
            resp
        }
    } else {
        resp
    };
    // The right click on a tile (M38.2): the three things a file gets without opening it.
    file_menu(&resp, cs, f);
}

/// The context menu of a file tile or row (M38.2): the path, the name and the way to the file in
/// the system file manager. Copying is immediate; the file manager is started without waiting, and
/// a program that cannot start becomes one line in the status bar on the next frame.
pub(crate) fn file_menu(resp: &egui::Response, cs: &mut Cells, f: &FileRow) {
    let lang = cs.lang;
    let notice = &mut cs.notice;
    resp.context_menu(|ui| {
        if ui
            .add(WordButton::new(Icon::ContentCopy, t(lang, "Copy the path")))
            .clicked()
        {
            ui.ctx().copy_text(f.path.clone());
            *notice = Some((false, t(lang, "path copied to the clipboard").to_string()));
            ui.close();
        }
        if ui
            .add(WordButton::new(Icon::Description, t(lang, "Copy the name")))
            .clicked()
        {
            ui.ctx().copy_text(file_name(&f.path));
            *notice = Some((false, t(lang, "name copied to the clipboard").to_string()));
            ui.close();
        }
        if ui
            .add(WordButton::new(Icon::Folder, t(lang, "Open in the file manager")))
            .clicked()
        {
            match photocat_core::open::in_file_manager(std::path::Path::new(&f.path)) {
                Ok(()) => {
                    *notice = Some((false, t(lang, "shown in the file manager").to_string()));
                }
                Err(e) => {
                    *notice = Some((
                        true,
                        format!("{}: {e:#}", t(lang, "cannot open the file manager")),
                    ));
                }
            }
            ui.close();
        }
    });
}

/// A face tile: the same metric as a file (150×150 + a caption), but the frame is an aligned
/// face rather than a file preview. So it has its own texture loading, not `draw_cell`.
pub(crate) struct FaceCells {
    pub(crate) textures: HashMap<i64, egui::TextureHandle>,
    pub(crate) missing: HashSet<i64>,
    pub(crate) dir: PathBuf,
    pub(crate) selected_file: Option<i64>,
    pub(crate) split_clicked: Option<i64>,
    /// The quarantine's tick: a proposed face the owner confirmed this frame (M26.17).
    pub(crate) confirmed: Option<i64>,
    /// The quarantine's crossed head: the owner turned this proposal down (M26.17).
    pub(crate) rejected: Option<i64>,
    pub(crate) open_clicked: Option<i64>,
    pub(crate) viewer_clicked: Option<i64>,
    /// The selected faces: a name can be given to several at once.
    pub(crate) picked: HashSet<i64>,
    pub(crate) tile: f32,
}

/// What a face tile is for (M26.17): inside a group the two round targets pick and split, in the
/// quarantine they confirm and turn down. The tile itself — the crop, the date, the score and the
/// card — is the same one, so a face looks the same everywhere.
#[derive(Clone, Copy)]
pub(crate) enum FaceTile<'a> {
    Group { can_split: bool },
    Quarantine { target: &'a str, similarity: f32 },
}

pub(crate) fn draw_face_cell(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cs: &mut FaceCells,
    f: &db::FaceView,
    lang: i18n::Lang,
    mode: FaceTile<'_>,
) {
    let w = cs.tile.clamp(100.0, 260.0);
    let th = theme(ui);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, w + 26.0), egui::Sense::click());
    let img_rect = egui::Rect::from_min_size(rect.min, egui::vec2(w, w));
    let mut button_clicked = false;
    let mut pointer_on_button = false;
    if ui.is_rect_visible(rect) {
        // A face tile is a card of the same palette as a file tile: the card tone, an 8 px radius
        // and a mono 10 caption (M22.9). The metrics stay 150×150 + 26 (docs/UI.md § Metrics).
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(RADIUS_CARD as u8), th.card);
        if !cs.textures.contains_key(&f.id) && !cs.missing.contains(&f.id) {
            match f
                .thumb
                .as_ref()
                .and_then(|rel| load_texture(ctx, &cs.dir.join(rel), &format!("face{}", f.id)))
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
            ui.painter().image(
                t.id(),
                fit_rect(img_rect, t.size_vec2()),
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            round_preview(ui, img_rect, RADIUS_CARD, th.card, false);
        } else {
            ui.painter().text(
                img_rect.center(),
                egui::Align2::CENTER_CENTER,
                t(lang, "no frame"),
                egui::FontId::proportional(12.0),
                dim(ui),
            );
        }
        let date = f
            .taken_at
            .as_deref()
            .map(|d| d.chars().take(10).collect::<String>())
            .unwrap_or_else(|| t(lang, "no date").to_string());
        // The caption of a face tile: the date in mono 10 on the left, the detection score in
        // mono 10 `text_dim` on the right — the same caption band as a file tile.
        ui.painter().text(
            egui::pos2(rect.left() + 3.0, img_rect.bottom() + 3.0),
            egui::Align2::LEFT_TOP,
            date,
            egui::FontId::monospace(10.0),
            th.text_med,
        );
        ui.painter().text(
            egui::pos2(rect.right() - 3.0, img_rect.bottom() + 3.0),
            egui::Align2::RIGHT_TOP,
            format!("{:.2}", f.score),
            egui::FontId::monospace(10.0),
            th.text_dim,
        );
        // The two round targets carry the meaning of the moderation on the tile: the left one
        // accepts (the pick of a group, the confirmation of a proposal), the right one turns a
        // stranger away (the split of a group, the crossed head of the quarantine, M26.17).
        let confirm_target = egui::Rect::from_min_size(
            egui::pos2(img_rect.left() + 6.0, img_rect.top() + 6.0),
            egui::vec2(24.0, 24.0),
        );
        match mode {
            FaceTile::Group { can_split } => {
                if can_split {
                    let btn = egui::Rect::from_min_size(
                        egui::pos2(img_rect.right() - 30.0, img_rect.top() + 6.0),
                        egui::vec2(24.0, 24.0),
                    );
                    let r = tile_icon_target(
                        ui,
                        egui::Id::unique(("face-split", f.id)),
                        btn,
                        Icon::NotHim,
                        false,
                        t(lang, "split this face into a new group; this screen stays here"),
                    );
                    pointer_on_button |= r.hovered();
                    if r.clicked() {
                        cs.split_clicked = Some(f.id);
                        button_clicked = true;
                    }
                }
                // A batch naming: mark several faces and give them one name. An empty circle
                // before the pick, the tick in the accent after it (M22.26).
                let is_picked = cs.picked.contains(&f.id);
                let r = tile_icon_target(
                    ui,
                    egui::Id::unique(("face-pick", f.id)),
                    confirm_target,
                    if is_picked {
                        Icon::CheckCircle
                    } else {
                        Icon::Pick
                    },
                    is_picked,
                    t(lang, "mark this face for a shared name"),
                );
                pointer_on_button |= r.hovered();
                if r.clicked() {
                    if is_picked {
                        cs.picked.remove(&f.id);
                    } else {
                        cs.picked.insert(f.id);
                    }
                    button_clicked = true;
                }
                if is_picked {
                    ui.painter().rect_stroke(
                        img_rect,
                        egui::CornerRadius::same(RADIUS_CARD as u8),
                        egui::Stroke::new(2.0, accent(ui)),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            FaceTile::Quarantine { target, similarity } => {
                let r = tile_icon_target(
                    ui,
                    egui::Id::unique(("face-confirm", f.id)),
                    confirm_target,
                    Icon::CheckCircle,
                    false,
                    t(lang, "confirm: this face joins the person it resembles"),
                );
                pointer_on_button |= r.hovered();
                if r.clicked() {
                    cs.confirmed = Some(f.id);
                    button_clicked = true;
                }
                let btn = egui::Rect::from_min_size(
                    egui::pos2(img_rect.right() - 30.0, img_rect.top() + 6.0),
                    egui::vec2(24.0, 24.0),
                );
                let r = tile_icon_target(
                    ui,
                    egui::Id::unique(("face-reject", f.id)),
                    btn,
                    Icon::NotHim,
                    false,
                    t(lang, "turn down: not this person; the face stays where it is"),
                );
                pointer_on_button |= r.hovered();
                if r.clicked() {
                    cs.rejected = Some(f.id);
                    button_clicked = true;
                }
                // The proposal names the person and the closeness in mono 10 on a scrim at the
                // foot of the frame: the same badge a non-confirmed mark wore in M26.11.
                let galley = ui.painter().layout_no_wrap(
                    format!("{target} {similarity:.2}"),
                    egui::FontId::monospace(10.0),
                    egui::Color32::WHITE,
                );
                let pad = egui::vec2(4.0, 2.0);
                let badge = egui::Rect::from_min_size(
                    egui::pos2(
                        img_rect.left() + 6.0,
                        img_rect.bottom() - 6.0 - galley.size().y - pad.y * 2.0,
                    ),
                    galley.size() + pad * 2.0,
                );
                ui.painter().rect_filled(
                    badge,
                    egui::CornerRadius::same(4),
                    egui::Color32::from_black_alpha(160),
                );
                ui.painter()
                    .galley(badge.min + pad, galley, egui::Color32::WHITE);
            }
        }
    }
    if cs.selected_file == Some(f.file_id) {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CARD as u8),
            egui::Stroke::new(2.0, accent(ui)),
            egui::StrokeKind::Inside,
        );
    }
    if resp.clicked() && !button_clicked && !pointer_on_button {
        cs.open_clicked = Some(f.file_id);
    }
    if resp.double_clicked() {
        cs.viewer_clicked = Some(f.file_id);
    }
    if resp.hovered()
        && let Some(t) = cs.textures.get(&f.id).cloned()
    {
        resp.on_hover_ui_at_pointer(|ui| {
            let big = egui::load::SizedTexture::new(t.id(), t.size_vec2());
            ui.add(egui::Image::new(big).max_size(egui::vec2(300.0, 300.0)));
            ui.label(&f.path);
            if let FaceTile::Quarantine { target, similarity } = mode {
                ui.label(i18n::fill(
                    lang,
                    "looks like {} at {} — confirm it or turn it down; nothing has changed yet",
                    &[target.to_string(), format!("{similarity:.2}")],
                ));
            }
        });
    }
}

