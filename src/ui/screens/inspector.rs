//! The inspector (M27.6): the right panel and the file card — the preview, the shooting
//! parameters, the albums and the recognized text. The tag blocks live in `card_tags.rs`.
//!
//! The card is one for the whole interface: the right panel, the narrow window and the
//! inspector of the full screen call it (M22.7).

use crate::db::{self, FileRow};
use crate::i18n::t;
use crate::ui::app::{date_source, file_name, App, View, LOCATION_HINT};
use crate::ui::buttons::*;
use crate::ui::frame::*;
use crate::ui::icon::*;
use crate::ui::image::*;
use crate::ui::shell::chips::shorten;
use crate::ui::text::*;
use crate::ui::theme::*;
use crate::ui::widgets::*;
use std::path::Path;

impl App {
    /// The right panel: details and actions for the selected file, in the composition of
    /// `photocat_12` (M22.16): a 44 px header band closed by a line and the card below it.
    pub(crate) fn details_panel(&mut self, ui: &mut egui::Ui) {
        panel_edge(ui, true);
        let lang = self.settings.lang;
        let th = theme(ui);
        // The mock-up's header: the card tone, a 1 px line under it, the info glyph and the
        // title of 12 px. The close target is the mock-up's "×"; the worded way back is
        // "Details" in the top bar (docs/UI.md § Layout).
        let w = ui.available_width();
        let (band, _) = ui.allocate_exact_size(egui::vec2(w, PANEL_HEAD_H), egui::Sense::hover());
        ui.painter().rect_filled(band, 0.0, th.card);
        ui.painter().hline(
            band.x_range(),
            band.bottom() - 0.5,
            egui::Stroke::new(1.0, th.border),
        );
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(band.shrink2(egui::vec2(PANEL_PAD, 0.0))),
            |ui| {
                ui.horizontal_centered(|ui| {
                    icon_mark(ui, Icon::Info, 14.0);
                    ui.label(
                        egui::RichText::new(t(lang, "File details"))
                            .size(12.0)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Close,
                            22.0,
                            t(lang, "free up room for the grid and calendar"),
                        )
                        .clicked()
                        {
                            self.details_open = false;
                        }
                    });
                });
            },
        );
        egui::ScrollArea::vertical()
            .id_salt("details-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| self.file_card(ui, self.selected));
    }

    /// The file card: a preview, metadata, tags and text. One for the whole interface:
    /// the right panel, the narrow window and the inspector of the full screen call it (M22.7).
    /// The mock-up keeps 12 px of air around it, so no block touches the panel's lines (M22.16).
    pub(crate) fn file_card(&mut self, ui: &mut egui::Ui, shown: Option<i64>) {
        egui::Frame::NONE
            .inner_margin(egui::Margin::same(PANEL_PAD as i8))
            .show(ui, |ui| self.file_card_content(ui, shown));
    }

    fn file_card_content(&mut self, ui: &mut egui::Ui, shown: Option<i64>) {
        let lang = self.settings.lang;
        let Some(id) = shown else {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(t(
                    lang,
                    "Select a photo in the grid — its date, camera, tags and text will appear here.",
                ))
                .size(12.0)
                .color(dim(ui)),
            );
            return;
        };
        let Some(f) = self.items.iter().find(|r| r.id == id).cloned() else {
            return;
        };

        // The text of a photo is read from the DB once per file, not on every frame.
        if !self.ocr_text.contains_key(&id)
            && !self.ocr_snippets.contains_key(&id)
            && let Ok(conn) = db::open(&self.db_path)
            && let Ok(text) = db::load_ocr(&conn, id)
        {
            self.ocr_text.insert(id, text.unwrap_or_default());
        }

        self.card_identity(ui, &f, id);
        self.card_albums(ui, id);
        self.card_ai_tags(ui, id);
        self.card_own_tags(ui, id);
        self.card_text(ui, &f, id);
    }

    /// The top of the card: the preview well, the name and the size, the actions, the shooting
    /// parameters and the checksum.
    fn card_identity(&mut self, ui: &mut egui::Ui, f: &FileRow, id: i64) {
        let lang = self.settings.lang;
        self.card_preview(ui, f);
        ui.add_space(8.0);
        let w = ui.available_width();
        // The mock-up's identity row: the name in the numeric family on the left, the size on the
        // right; the path is its caption below.
        // The name is cut to the room the size leaves, otherwise a long name widens the card
        // (and with it the whole right panel) past its 280 px and the grid jumps (M22.25).
        let name = file_name(&f.path);
        let size_text = db::human_in(lang, f.size);
        let size_w = mono_width(ui, &size_text, 11.0);
        let name_cap = ((w - size_w - 8.0) / 7.0).max(6.0) as usize;
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    num(ui, shorten(&name, name_cap), 12.0)
                        .strong()
                        .color(accent(ui)),
                ),
            )
            .on_hover_text(&name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(num(ui, &size_text, 11.0).color(dim(ui)));
            });
        });
        ui.add(egui::Label::new(num(ui, &f.path, 11.0).color(dim(ui))).wrap());
        if self.picked.len() > 1 {
            let bytes: i64 = self
                .items
                .iter()
                .filter(|r| self.picked.contains(&r.id))
                .map(|r| r.size)
                .sum();
            ui.label(
                egui::RichText::new(format!(
                    "{} {} · {}",
                    t(lang, "selected"),
                    self.picked.len(),
                    db::human_in(lang, bytes)
                ))
                .size(11.0)
                .color(accent(ui)),
            );
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            // The mock-up puts the actions of the card right under the preview as compact
            // buttons of 28 px; here they carry words and take the 20 px row, so both fit the
            // 255 px of the card in either language (M22.16).
            if ui
                .add(WordButton::small(Icon::FitScreen, t(lang, "Open full screen")))
                .on_hover_text(t(lang, "double-clicking a tile does the same"))
                .clicked()
            {
                self.open_viewer(id);
            }
            let b = WordButton::danger(Icon::Delete, t(lang, "To trash")).compact();
            if ui
                .add(b)
                .on_hover_text(t(
                    lang,
                    "move from the usual views to the app trash; the file on disk is unchanged",
                ))
                .clicked()
            {
                match db::mark_trashed(&self.db_path, id) {
                    Ok(()) => {
                        self.selected = None;
                        self.reload();
                        self.status =
                            t(lang, "file moved to the app trash; untouched on disk").into();
                    }
                    Err(e) => {
                        self.status = format!("{}: {e}", t(lang, "file not moved to the trash"))
                    }
                }
            }
        });
        ui.add_space(6.0);

        // The mock-up's shooting-parameters card: the camera, the date and the resolution in two
        // columns, the coordinates and the checksum. The exposure badges of the mock-up are not
        // built: the index keeps the camera name only (plan/M22-ui-spec.md §5).
        let date = format!(
            "{} ({})",
            f.taken_at
                .as_deref()
                .map(|d| d.replace('T', " ").chars().take(16).collect::<String>())
                .unwrap_or_else(|| "—".into()),
            date_source(&f.taken_src, lang)
        );
        let resolution = format!("{}\u{d7}{}", f.width, f.height);
        card_block(ui, |ui| {
            caps_label(ui, t(lang, "Shooting params"));
            ui.add_space(2.0);
            if let Some(c) = &f.camera {
                ui.horizontal(|ui| {
                    icon_mark(ui, Icon::Photo, 14.0);
                    ui.label(egui::RichText::new(c).size(12.0));
                });
            }
            ui.add_space(2.0);
            ui.horizontal_top(|ui| {
                let col = ((ui.available_width() - 8.0) / 2.0).max(60.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(col, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        caps_label(ui, t(lang, "Date and time"));
                        ui.add(egui::Label::new(num(ui, &date, 11.0)).wrap());
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(col, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        caps_label(ui, t(lang, "Resolution"));
                        let mut value = resolution.clone();
                        if f.kind == "video"
                            && let Some(d) = f.duration_s
                        {
                            value.push_str(&format!(" · ▶ {}", db::duration(d)));
                        }
                        ui.add(egui::Label::new(num(ui, value, 11.0)).wrap());
                    },
                );
            });
            if let (Some(a), Some(b)) = (f.lat, f.lon) {
                ui.add_space(2.0);
                caps_label(ui, t(lang, "Location"));
                // The mock-up puts the pin before the coordinates (M22.16); the place name of
                // the mock-up needs a geocoder, which the offline rule forbids (M25.9, ADR 0049).
                let coords = format!("{a:.5}, {b:.5}");
                let mut copied = false;
                ui.horizontal(|ui| {
                    icon_mark(ui, Icon::Location, 14.0);
                    ui.add(egui::Label::new(num(ui, coords.clone(), 11.0)).wrap())
                        .on_hover_text(t(lang, LOCATION_HINT));
                    if icon_button(
                        ui,
                        Icon::ContentCopy,
                        20.0,
                        t(lang, "copy the coordinates"),
                    )
                    .clicked()
                    {
                        copied = true;
                    }
                });
                if copied {
                    ui.ctx().copy_text(coords);
                    self.status = t(lang, "coordinates copied").into();
                }
            }
            ui.add_space(4.0);
            hairline(ui);
            ui.add_space(2.0);
            let sum = format!("SHA256 {}…", &f.sha256[..16.min(f.sha256.len())]);
            ui.label(num(ui, sum, 10.0).color(dim(ui)));
        });
    }

    /// The mock-up's preview card (M22.16): a 4:3 well of the canvas tone, the snapshot fitted
    /// whole, never cropped (the owner's rule of M22.2), and the badge of the format.
    fn card_preview(&mut self, ui: &mut egui::Ui, f: &FileRow) {
        let lang = self.settings.lang;
        let th = theme(ui);
        let w = ui.available_width();
        // The mock-up's preview card: a 4:3 well of the canvas tone, an 8 px radius and a 1 px line.
        // The snapshot is fitted whole, never cropped (the owner's rule of M22.2).
        let h = (w * 0.75).min(210.0).round();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        ui.painter().rect_filled(rect, RADIUS_CARD, th.canvas);
        let well = rect.shrink(1.0);
        let ctx = ui.ctx().clone();
        let mut cells = Cells {
            textures: &mut self.textures,
            missing: &mut self.missing,
            thumbs_dir: &self.thumbs_dir,
            selected: self.selected,
            picked: &self.picked,
            clicked: None,
            open_clicked: None,
            show_keep: false,
            keep_clicked: None,
            trash_mode: false,
            restore_clicked: None,
            tile: self.tile_size,
            lang,
            budget: 4,
            bg: th.canvas,
            cell_style: db::CellStyle::Tiles,
            time_only: false,
        };
        if paint_thumb(ui, &ctx, &mut cells, f, well) {
            round_preview(ui, well, RADIUS_CARD, th.canvas, true);
        } else {
            let txt = match f.kind.as_str() {
                "video" => t(lang, "▶ video").to_string(),
                _ => t(lang, "no preview").to_string(),
            };
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                txt,
                egui::FontId::proportional(12.0),
                dim(ui),
            );
        }
        ui.painter().rect_stroke(
            rect,
            RADIUS_CARD,
            egui::Stroke::new(1.0, th.border),
            egui::StrokeKind::Inside,
        );
        // The badge of the mock-up in the corner of the preview: the duration of a video, the
        // format of a still ("JPG", "HEIC") — the mock-up's "CR2 RAW · 14-bit" without the
        // RAW metadata the index does not read (M22.16).
        let badge = if f.kind == "video" {
            Some(match f.duration_s {
                Some(d) => format!("▶ {}", db::duration(d)),
                None => t(lang, "▶ video").to_string(),
            })
        } else {
            Path::new(&f.path)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_uppercase())
        };
        if let Some(txt) = badge {
            let galley = ui
                .painter()
                .layout_no_wrap(txt, egui::FontId::monospace(10.0), egui::Color32::from_gray(235));
            let badge = egui::Rect::from_min_size(
                egui::pos2(
                    rect.left() + 6.0,
                    rect.bottom() - 6.0 - galley.size().y - 4.0,
                ),
                egui::vec2(galley.size().x + 10.0, galley.size().y + 4.0),
            );
            ui.painter()
                .rect_filled(badge, RADIUS_CTRL, egui::Color32::from_black_alpha(150));
            ui.painter().galley(
                egui::pos2(badge.left() + 5.0, badge.center().y - galley.size().y / 2.0),
                galley,
                egui::Color32::from_gray(235),
            );
        }
    }

    /// The albums of the file: chips in the card, the "×" removes only the album row and the
    /// word opens the album (M19, M22.17, M22.20). Nothing changes on disk.
    fn card_albums(&mut self, ui: &mut egui::Ui, id: i64) {
        let lang = self.settings.lang;
        // The albums of the file (M19): chips in the inspector, the "×" removes only the album
        // row. Nothing changes on disk. Since M22.20 the section is always here, with the mock-up's
        // dashed "+ Add": the one way to put a photo into an album without leaving the grid.
        if self.file_albums_for != Some(id) {
            self.file_albums_for = Some(id);
            self.file_albums = db::open(&self.db_path)
                .and_then(|c| db::album_refs_of_file(&c, id))
                .unwrap_or_default();
        }
        {
            let list = self.file_albums.clone();
            ui.add_space(8.0);
            caps_row(ui, t(lang, "Albums"), &list.len().to_string(), false);
            ui.add_space(2.0);
            let mut remove_from: Option<i64> = None;
            let mut open_album: Option<i64> = None;
            let mut add_to_album = false;
            ui.horizontal_wrapped(|ui| {
                for (album_id, path) in &list {
                    let body = t(lang, "open the album in the Albums view");
                    let remove = t(
                        lang,
                        "remove the photo from this album; the file on disk is unchanged",
                    );
                    match card_chip(ui, &shorten(path, 30), Some(Icon::Folder), false, body, remove)
                    {
                        ChipClick::Body => open_album = Some(*album_id),
                        ChipClick::Remove => remove_from = Some(*album_id),
                        ChipClick::None => {}
                    }
                }
                if dashed_add_chip(ui, t(lang, "+ Add"))
                    .on_hover_text(t(
                        lang,
                        "put this photo into an album; the file on disk is unchanged",
                    ))
                    .clicked()
                {
                    add_to_album = true;
                }
            });
            if add_to_album {
                self.album_pick_open(vec![id]);
            }
            if let Some(album_id) = open_album {
                // A click on the word goes to the album; only the "×" changes a row (M22.17).
                self.view = View::Albums;
                self.album_open(album_id);
            }
            if let Some(album_id) = remove_from {
                match db::open(&self.db_path)
                    .and_then(|c| db::remove_from_album(&c, album_id, &[id]))
                {
                    Ok(n) => {
                        self.file_albums_for = None;
                        self.refresh_albums();
                        self.status =
                            format!("{}: {n}", t(lang, "photo removed from the album"));
                    }
                    Err(e) => {
                        self.status = format!("{}: {e}", t(lang, "cannot remove from the album"))
                    }
                }
            }
        }
    }

    /// The recognized text of a photo and the button that recognizes it (M23.6).
    fn card_text(&mut self, ui: &mut egui::Ui, f: &FileRow, id: i64) {
        let lang = self.settings.lang;
        if f.kind == "image" {
            ui.add_space(8.0);
            let engine = if self.tesseract.is_some() { "tesseract" } else { "" };
            caps_row(ui, t(lang, "Text on the photo"), engine, false);
            let label = if self.ocr_text.get(&id).is_some_and(|t| !t.trim().is_empty()) {
                t(lang, "Recognize again")
            } else {
                t(lang, "Recognize text")
            };
            let text_allowed = self.settings.pass_allows(&f.path, db::Pass::Text);
            if ui
                .add_enabled(
                    self.tesseract.is_some() && self.ocr_rx.is_none() && text_allowed,
                    WordButton::new(
                        if self.ocr_text.get(&id).is_some_and(|t| !t.trim().is_empty()) {
                            Icon::Refresh
                        } else {
                            Icon::TextFields
                        },
                        label,
                    ),
                )
                .on_hover_text(if text_allowed {
                    t(lang, "this photo only; the original is unchanged")
                } else {
                    t(
                        lang,
                        "this folder has the text pass off — switch the box on in the folder list",
                    )
                })
                .clicked()
            {
                self.start_ocr(Some(id));
            }
            if self.tesseract.is_none() {
                ui.label(
                    egui::RichText::new(t(lang, "button disabled: tesseract does not start"))
                        .size(11.0)
                        .color(dim(ui)),
                );
            }
            let shown = self
                .ocr_snippets
                .get(&id)
                .cloned()
                .or_else(|| self.ocr_text.get(&id).cloned())
                .filter(|t| !t.trim().is_empty());
            if let Some(text) = shown {
                ui.add_space(4.0);
                block(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("card-text")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            ui.label(highlight_job(ui, &text));
                        });
                });
                if ui
                    .add(WordButton::new(Icon::TextFields, t(lang, "Show the full text")))
                    .on_hover_text(t(lang, "full screen: the frame and all recognized text"))
                    .clicked()
                {
                    self.open_viewer(id);
                    if let Some(v) = &mut self.viewer {
                        v.show_text = true;
                    }
                }
            }
        }
    }
}

/// A text fragment with the matches: FTS5 marks them with « », the UI paints them with the accent.
fn highlight_job(ui: &egui::Ui, text: &str) -> egui::text::LayoutJob {
    let normal = theme(ui).text;
    let accent_color = accent(ui);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = ui.available_width().max(120.0);
    let mut matched = false;
    let mut segment = String::new();
    fn flush(
        segment: &mut String,
        matched: bool,
        normal: egui::Color32,
        accent: egui::Color32,
        job: &mut egui::text::LayoutJob,
    ) {
        if segment.is_empty() {
            return;
        }
        job.append(
            segment,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(12.0),
                color: if matched { accent } else { normal },
                ..Default::default()
            },
        );
        segment.clear();
    }
    for ch in text.chars() {
        match ch {
            '«' | '»' => {
                flush(&mut segment, matched, normal, accent_color, &mut job);
                matched = ch == '«';
            }
            _ => segment.push(ch),
        }
    }
    flush(&mut segment, matched, normal, accent_color, &mut job);
    job
}
