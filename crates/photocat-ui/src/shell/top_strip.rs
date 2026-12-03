//! The top strip: the mark, the search well, the tools, the pass rows and the reminder (M22.19,
//! M25.8, M26.2, M26.4, M26.20).
use photocat_data::db;
use photocat_ml::embed;
use photocat_core::i18n::{self, t};
use crate::app::{App, IntegrityJob, PassKind, TourAnchor, View};
use crate::buttons::*;
use crate::frame::*;
use crate::icon::*;
use crate::shell::catalog::catalog_name;
use crate::text::*;
use crate::theme::*;
use crate::widgets::*;

/// The tooltip of the "Tiles" slider says what it scales in the current view: the width of
/// the tile frame, the row height or the list row.
pub(crate) fn tile_hint(style: db::CellStyle) -> &'static str {
    match style {
        db::CellStyle::Tiles => {
            "tile size (a tile: frame width, rows: row height), 100–260 px"
        }
        db::CellStyle::Rows => {
            "row height: the tile width follows the frame's proportion, 100–260 px"
        }
        db::CellStyle::List => {
            "list row size: height, thumbnail and caption size, 100–260 px"
        }
    }
}

impl App {
    /// The top bar of `photocat_1`: the mark on the left, one search field in the middle (the
    /// mode switch, the query, "Search", "×") and the tools on the right — the tile size, the
    /// details toggle and "Settings" (the state moved into the status bar, M25.8). The folder and "Index" live in
    /// the left panel: they are work with the archive, not a search (M22.19).
    /// The mark of the top bar: the logo drawn white (`assets/render.sh` renders the SVG with the
    /// "photocat-mark" variable set to `#ffffff`), so that `tint` decides the colour — the dark theme
    /// paints it `#f59e0b`, the light one `#b45309`, and a third theme would need no new file. The
    /// file is 48 px for a `BRAND_MARK` of 24: a HiDPI screen then gets real pixels. The texture is
    /// made once and kept in `App`.
    pub(crate) fn mark_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        if let Some(tex) = &self.mark_tex {
            return Some(tex.clone());
        }
        const PNG: &[u8] = include_bytes!("../../../../assets/photocat-mark-48.png");
        let img = image::load_from_memory_with_format(PNG, image::ImageFormat::Png)
            .ok()?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let mut rgba = img.into_raw();
        // A tint multiplies the texture, so the texture is white and the theme owns the colour. The
        // file is white already; the pixels are set here as well, so a coloured export cannot make
        // the mark of one theme wrong without a test noticing.
        for px in rgba.chunks_mut(4) {
            px[0] = 255;
            px[1] = 255;
            px[2] = 255;
        }
        let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let tex = ctx.load_texture("photocat-mark", color, egui::TextureOptions::LINEAR);
        self.mark_tex = Some(tex.clone());
        Some(tex)
    }

    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let th = theme(ui);
        // The one row is computed in logical points and never from `pixels_per_point` (M26.4):
        // `TOP_H` at every scale, whatever the panel holds. The pass rows and the reminder stand
        // under it, in the same strip.
        let full = ui.max_rect();
        let row = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), TOP_H));
        let gap = 8.0;

        // The three sectors are measured, not guessed: whatever the language, the search stays in
        // the middle and the tools keep to the right edge.
        let brand_w = BRAND_MARK + BRAND_GAP + text_width(ui, "photocat", 14.0);
        let settings_w = WordButton::new(Icon::Settings, t(lang, "Settings")).size(ui).0;
        let help_w = WordButton::new(Icon::Help, t(lang, "Help")).size(ui).0;
        let zoom_w = 8.0 + 14.0 + 6.0 + TILE_SLIDER_W + 8.0;
        // The details toggle has nothing to toggle on the "People" screen: its right panel always
        // holds the group list (M22.26).
        let details_toggle = self.view != View::Faces;
        let mut right_w = settings_w + help_w + zoom_w + 2.0 * gap;
        if details_toggle {
            right_w += 28.0 + gap;
        }

        // Left: the mark.
        let left = egui::Rect::from_min_max(
            row.min,
            egui::pos2(row.left() + brand_w + 4.0, row.bottom()),
        );
        self.note_tour(TourAnchor::Brand, left);
        // The mark is the logo, not a glyph (M26.20): one texture, painted in the accent of the
        // theme, so the light theme gets its own `#b45309` without a second file or a second drawing.
        let mark = self.mark_texture(ui.ctx());
        ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(tex) = &mark {
                    ui.add(
                        egui::Image::new(tex)
                            .tint(th.accent)
                            .fit_to_exact_size(egui::vec2(BRAND_MARK, BRAND_MARK)),
                    );
                }
                ui.add_space(BRAND_GAP);
                ui.label(egui::RichText::new("photocat").size(14.0).strong());
            });
        });

        // Right: the tools, from the right edge (Settings, details, state, tile size).
        let right = egui::Rect::from_min_max(
            egui::pos2(row.right() - right_w, row.top()),
            egui::pos2(row.right(), row.bottom()),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let settings = word_button(ui, Icon::Settings, t(lang, "Settings"));
                self.note_tour(TourAnchor::Settings, settings.rect);
                if settings.clicked() {
                    self.settings_open = true;
                }
                let help = word_button(ui, Icon::Help, t(lang, "Help"));
                if help.clicked() {
                    self.open_help();
                }
                if details_toggle {
                    let hint = if self.details_open {
                        t(lang, "Hide details")
                    } else {
                        t(lang, "Details")
                    };
                    let details =
                        toggle_icon_button(ui, Icon::DockToRight, 28.0, self.details_open, hint);
                    self.note_tour(TourAnchor::Details, details.rect);
                    if details.clicked() {
                        self.details_open = !self.details_open;
                    }
                }
                self.tile_pill(ui);
            });
        });

        // The middle: one search field, `max-w-xl`, centred between the mark and the tools.
        let x0 = row.left() + brand_w + 16.0;
        let x1 = row.right() - right_w - 16.0;
        if x1 - x0 > 180.0 {
            let avail = x1 - x0;
            let w = avail.min(SEARCH_MAX_W);
            let x = x0 + (avail - w) * 0.5;
            let rect = egui::Rect::from_min_max(
                egui::pos2(x, row.top() + (TOP_H - SEARCH_H) * 0.5),
                egui::pos2(x + w, row.top() + (TOP_H + SEARCH_H) * 0.5),
            );
            self.note_tour(TourAnchor::Search, rect);
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(w, SEARCH_H),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| self.search_field(ui, w),
                );
            });
        }
        // The one row is spent; whatever follows (a pass row, the reminder) goes under it, and the
        // strip ends with its 1 px line.
        ui.advance_cursor_after_rect(row);
        self.pass_rows(ui);
        let r = ui.min_rect();
        ui.painter().hline(
            egui::Rangef::new(full.left(), full.right()),
            r.bottom() - 0.5,
            egui::Stroke::new(1.0, th.border),
        );
    }

    /// The running passes with their progress, in the order of their progress rows (M25.8,
    /// M29.4): the status bar names them and `App::busy_reason` asks which one blocks an action.
    pub(crate) fn running_pass_list(&self) -> Vec<(PassKind, Option<&db::Progress>)> {
        let mut out = Vec::new();
        if self.rx.is_some() {
            out.push((PassKind::Index, self.progress.as_deref()));
        }
        if self.embed_rx.is_some() {
            out.push((PassKind::Clip, self.embed_progress.as_deref()));
        }
        if self.ocr_rx.is_some() {
            out.push((PassKind::Ocr, self.ocr_progress.as_deref()));
        }
        if self.face_rx.is_some() {
            out.push((PassKind::People, self.face_progress.as_deref()));
        }
        if self.trash_rx.is_some() {
            out.push((PassKind::Trash, self.trash_progress.as_deref()));
        }
        if self.export_rx.is_some() {
            out.push((PassKind::Export, self.export_progress.as_deref()));
        }
        if self.integrity_rx.is_some() {
            out.push((PassKind::Integrity, self.integrity_progress.as_deref()));
        }
        if self.compact_rx.is_some() {
            out.push((PassKind::Compact, self.compact_progress.as_deref()));
        }
        out
    }

    /// The background passes that are running, in the order of their progress rows (M25.8). The
    /// labels are the same strings `pass_rows` prints: "CLIP" and "OCR" are names, the rest are
    /// translated words.
    pub(crate) fn running_passes(&self, lang: i18n::Lang) -> Vec<&'static str> {
        self.running_pass_list()
            .into_iter()
            .map(|(pass, _)| pass.label(lang))
            .collect()
    }

    /// The word of the status bar (M25.8): the running pass, "N passes" for two or more, `None`
    /// when nothing runs — then the last status message stays as it is.
    pub(crate) fn state_word(&self, lang: i18n::Lang) -> Option<String> {
        let passes = self.running_passes(lang);
        match passes.len() {
            0 => None,
            1 => Some(passes[0].to_string()),
            n => Some(i18n::fill(lang, "{} passes", &[n.to_string()])),
        }
    }

    /// The search field of the top bar: the mock-up's one rounded well with the search glyph, the
    /// mode switch, the query, "Search" and "×", instead of a row of separate buttons.
    pub(crate) fn search_field(&mut self, ui: &mut egui::Ui, w: f32) {
        let lang = self.settings.lang;
        let th = theme(ui);
        let (mode_icon, mode_text) = if self.search_ocr {
            (Icon::TextFields, t(lang, "By text"))
        } else {
            (Icon::AutoAwesome, t(lang, "Semantic"))
        };
        let mode_w = WordButton::new(mode_icon, mode_text).compact().size(ui).0 + 12.0;
        let search_w = WordButton::primary(Icon::Search, t(lang, "Search"))
            .compact()
            .size(ui)
            .0;
        let inner = (w - 14.0).max(80.0);
        let field_w = (inner - 14.0 - 6.0 - mode_w - 6.0 - search_w - 6.0 - 20.0).max(40.0);
        let ready = if self.search_ocr {
            self.ocr_files > 0
        } else {
            embed::model_present(&self.settings)
        };
        let hint = if self.search_ocr {
            if self.ocr_files > 0 {
                t(lang, "receipt, invoice, 2024")
            } else {
                t(lang, "no recognized text yet — run it in Settings → Text on photos")
            }
        } else if ready {
            t(lang, "cake, sea, furniture, document")
        } else {
            t(lang, "model not downloaded")
        };
        let mut text_mode = self.search_ocr;
        let mut submit = false;
        let mut clear = false;
        let mut enter = false;
        egui::Frame::new()
            .fill(th.canvas)
            .stroke(egui::Stroke::new(1.0, th.border))
            .corner_radius(RADIUS_CARD)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                // 28 px in total: the well never stretches to the strip's height (M26.4).
                ui.set_max_height(SEARCH_H - 8.0);
                ui.set_width(inner);
                // The row is as tall as `interact_size.y`, which `horizontal` reads before the
                // closure runs — so it is set here, not inside (M26.4).
                ui.spacing_mut().interact_size.y = 20.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    icon_mark_color(ui, Icon::Search, 14.0, th.text_dim);
                    let mode = ui
                        .add(WordButton::new(mode_icon, mode_text).compact())
                        .on_hover_text(if text_mode {
                            t(lang, "search the recognized text")
                        } else {
                            t(lang, "search by the content of the photos")
                        });
                    egui::Popup::menu(&mode).show(|ui| {
                        if ui
                            .selectable_label(!text_mode, t(lang, "Semantic"))
                            .clicked()
                        {
                            text_mode = false;
                            ui.close();
                        }
                        if ui
                            .selectable_label(text_mode, t(lang, "By text"))
                            .clicked()
                        {
                            text_mode = true;
                            ui.close();
                        }
                    });
                    icon_mark_color(ui, Icon::ArrowDown, 10.0, th.text_dim);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.semantic_query)
                            .hint_text(hint)
                            .margin(egui::Margin::symmetric(4, 2))
                            .desired_width(field_w),
                    );
                    enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui
                        .add_enabled(
                            ready,
                            WordButton::primary(Icon::Search, t(lang, "Search")).compact(),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                    if icon_button(ui, Icon::Close, 20.0, t(lang, "Clear the search")).clicked() {
                        clear = true;
                    }
                });
            });
        if text_mode != self.search_ocr {
            self.search_ocr = text_mode;
            self.semantic_hits = None;
            self.ocr_snippets.clear();
            self.status = if text_mode {
                t(lang, "search by text recognized on photos").into()
            } else {
                t(lang, "semantic search over photo content").into()
            };
        }
        if clear {
            self.semantic_query.clear();
            self.semantic_hits = None;
            self.ocr_snippets.clear();
            self.status = t(lang, "search cleared").into();
        }
        if submit || (enter && ready) {
            self.start_search();
        }
    }

    /// The compact "Tiles" pill of the top bar: the glyph and the slider, no number (the value is
    /// in the hint), so the control costs about 120 px of the strip (M22.19).
    pub(crate) fn tile_pill(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        let th = theme(ui);
        let hint = t(lang, tile_hint(self.settings.cell_style));
        egui::Frame::new()
            .fill(th.card)
            .stroke(egui::Stroke::new(1.0, th.border))
            .corner_radius(egui::CornerRadius::same(RADIUS_CTRL as u8))
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                // The pill is 26 px: its content may not fill the row, or the frame would stretch
                // to the whole strip and let a pass row ratchet the top bar up (M26.4).
                ui.set_max_height(PILL_H - 10.0);
                // The pill sits in a right-to-left tool row; the glyph and the slider of the
                // mock-up read left to right, and a 26 px slider would make the pill taller.
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.spacing_mut().interact_size.y = 16.0;
                    ui.spacing_mut().slider_width = TILE_SLIDER_W;
                    icon_mark_color(ui, Icon::GridView, 14.0, th.text_dim);
                    let size = ui.add(
                        egui::Slider::new(&mut self.tile_size, 100.0..=260.0)
                            .step_by(10.0)
                            .show_value(false),
                    );
                    if size.drag_stopped() || size.lost_focus() {
                        self.settings.tile_size = self.tile_size;
                        self.save_settings();
                    }
                    size.on_hover_text(hint);
                });
            });
    }

    /// The passes of the archive are the only third row: it exists only while one is running.
    pub(crate) fn pass_rows(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        if let Some(p) = &self.progress {
            let running = self.rx.is_some();
            if progress_row(ui, t(lang, "Indexing"), p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.embed_progress {
            let running = self.embed_rx.is_some();
            if progress_row(ui, "CLIP", p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.ocr_progress {
            let running = self.ocr_rx.is_some();
            if progress_row(ui, "OCR", p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.face_progress {
            let running = self.face_rx.is_some();
            if progress_row(ui, t(lang, "People"), p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.trash_progress {
            let running = self.trash_rx.is_some();
            if progress_row(ui, t(lang, "Trash"), p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.export_progress {
            let running = self.export_rx.is_some();
            if progress_row(ui, t(lang, "Export"), p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.integrity_progress {
            let running = self.integrity_rx.is_some();
            if progress_row(ui, t(lang, "Integrity"), p, running) {
                p.cancel();
            }
        }
        if let Some(p) = &self.compact_progress {
            // `VACUUM` cannot be stopped once started (M26.8): the row has no "Stop" target and
            // says so in the confirmation.
            progress_row(ui, t(lang, "Compact"), p, false);
        }
        self.interrupted_banner(ui);
        self.verify_banner(ui);
    }

    /// The mark of an index run that died with the process (M29.6): one line, one button that runs
    /// the same pass over the same folder again, and a "×" that drops the note. No pass starts by
    /// itself, and the line is read from the DB — the archive is not touched to show it.
    pub(crate) fn interrupted_banner(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        // While this window indexes, its pass row is the news: the mark on disk is that same run.
        if self.rx.is_some() {
            return;
        }
        let Some(mark) = self.interrupted.clone() else {
            return;
        };
        let folder = catalog_name(&mark.root);
        let when = db::parse_stamp(&mark.started)
            .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string());
        let mut again = false;
        let mut dismiss = false;
        ui.add_space(2.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(i18n::fill(
                    lang,
                    "the last pass was interrupted after {}",
                    &[i18n::count(lang, mark.count as usize, "file")],
                ))
                .size(13.0)
                .strong()
                .color(accent(ui)),
            );
            let fact = match when {
                Some(when) => i18n::fill(lang, "{} · started {}", &[folder.clone(), when]),
                None => folder.clone(),
            };
            ui.label(egui::RichText::new(fact).size(11.0).color(dim(ui)));
            if ui
                .add(WordButton::new(Icon::Refresh, t(lang, "Index again")))
                .on_hover_text(t(lang, "the files the dead run wrote are in the index, the rest are not: this starts the same pass over the same folder"))
                .clicked()
            {
                again = true;
            }
            if icon_button(
                ui,
                Icon::Close,
                20.0,
                t(lang, "dismiss the note about the interrupted pass"),
            )
            .clicked()
            {
                dismiss = true;
            }
        });
        if again {
            self.index_roots(vec![mark.root.clone()]);
        }
        if dismiss {
            self.dismiss_run_mark();
        }
    }

    /// The "Time to check the archive" banner (M10). It starts nothing by itself: "Check" is a
    /// press, after which the ordinary background check against the manifest runs.
    pub(crate) fn verify_banner(&mut self, ui: &mut egui::Ui) {
        let lang = self.settings.lang;
        if self.verify_banner_hidden {
            return;
        }
        let db::VerifyDue::Due { days_over } = self.verify_due else {
            return;
        };
        let manifest = std::path::Path::new(&self.settings.verify_manifest)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.settings.verify_manifest.clone());
        let last = db::parse_stamp(&self.settings.verify_last_at)
            .map(|t| t.with_timezone(&chrono::Local))
            .map(|t| t.format("%Y-%m-%d").to_string());
        let mut open = false;
        let mut later = false;
        ui.add_space(2.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(t(lang, "Time to check the archive"))
                    .size(13.0)
                    .strong()
                    .color(accent(ui)),
            );
            let fact = match last {
                Some(date) if days_over > 0 => i18n::fill(
                    lang,
                    "manifest {} · the last pass {} · due {} days ago",
                    &[manifest.to_string(), date.to_string(), days_over.to_string()],
                ),
                Some(date) => i18n::fill(lang, "manifest {} · the last pass {} · the term is over", &[manifest.to_string(), date.to_string()]),
                None => i18n::fill(lang, "manifest {} · there has been no pass yet", std::slice::from_ref(&manifest)),
            };
            ui.label(egui::RichText::new(fact).size(11.0).color(dim(ui)));
            if ui
                .add(WordButton::new(Icon::Verified, t(lang, "Check now")))
                .on_hover_text(t(lang, "read the archive and compare it with the saved manifest"))
                .clicked()
            {
                open = true;
            }
            if ui
                .add(WordButton::new(Icon::Close, t(lang, "Remind me later")))
                .on_hover_text(t(lang, "hide the banner until the next launch"))
                .clicked()
            {
                later = true;
            }
        });
        if open {
            self.start_reminder_check();
        }
        if later {
            self.verify_banner_hidden = true;
            self.status = t(lang, "reminder postponed until the next launch").into();
        }
    }

    /// The "Check" button at the banner: the same background check against the manifest, only the
    /// fields are filled from the settings — the owner does not have to look for the "Integrity" screen.
    pub(crate) fn start_reminder_check(&mut self) {
        if !self.settings.verify_root.trim().is_empty() {
            self.integrity_a = self.settings.verify_root.clone();
        }
        self.integrity_manifest = self.settings.verify_manifest.clone();
        self.view = View::Integrity;
        self.integrity_start(IntegrityJob::Check);
    }

}
