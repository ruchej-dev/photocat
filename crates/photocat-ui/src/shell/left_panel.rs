//! The left panel: the catalog block, the navigation, the filters, the years, the tags and the card
//! of a narrow window (M22.19, M25.6, M26.6, M26.7).
use photocat_data::db;
use photocat_ml::embed;
use photocat_core::i18n::t;
use crate::app::{App, KindFilter, TourAnchor, View, PATH_DATE_HINT};
use crate::buttons::*;
use crate::frame::*;
use crate::icon::*;
use crate::text::*;
use crate::theme::*;
use crate::widgets::*;

impl App {
    /// The left panel: the map of the application. The navigation and the filter are pinned, the view context scrolls.
    pub(crate) fn left_panel(&mut self, ui: &mut egui::Ui, show_card: bool, show_faces: bool) {
        // M26.6: a window shorter than the pinned part scrolls the whole panel. The pin exists so
        // that the threshold never leaves the chips it cuts, and it keeps its meaning only while
        // the pinned part fits: at 600 px it would be clipped instead.
        if ui.available_height() < LEFT_PIN_H {
            egui::ScrollArea::vertical()
                .id_salt("left-all")
                .auto_shrink([false, false])
                .show(ui, |ui| self.left_panel_body(ui, show_card, show_faces, true));
        } else {
            self.left_panel_body(ui, show_card, show_faces, false);
        }
        panel_edge(ui, false);
    }

    /// The body of the left panel. `short` says the panel already scrolls as a whole, so the
    /// pinned part needs no scroll of its own (M26.6).
    pub(crate) fn left_panel_body(
        &mut self,
        ui: &mut egui::Ui,
        show_card: bool,
        show_faces: bool,
        short: bool,
    ) {
        let lang = self.settings.lang;
        // The catalog block of the mock-up (M26.7): the working catalog is one pill and its menu —
        // the field with the path and the "Index"/"Refresh" buttons left the panel. Work with the
        // archive is not a search, and the top bar stays a single 32 px row.
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            caps_label(ui, t(lang, "Working catalog"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(
                    ui,
                    Icon::Add,
                    20.0,
                    t(lang, "connect a catalog: the folder picker"),
                )
                .clicked()
                {
                    self.roots_focus = None;
                    self.picker_open = true;
                    self.refresh_picker();
                }
            });
        });
        let catalog_top = ui.cursor().top();
        ui.add_space(2.0);
        self.catalog_block(ui);
        ui.add_space(4.0);
        hairline(ui);
        self.note_tour(
            TourAnchor::Catalog,
            egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), egui::Rangef::new(catalog_top, ui.cursor().top())),
        );

        // The map of the application — two groups with numbers on the right (PhotoPrism: Library / Tools).
        // The number explains the price of an item before a click: 103 groups, 617 faces, 3 in the trash.
        let nav_top = ui.cursor().top();
        nav_section(ui, t(lang, "LIBRARY"));
        let was_albums = self.view == View::Albums;
        let grid = nav_item(
            ui,
            &mut self.view,
            View::Grid,
            Icon::PhotoLibrary,
            t(lang, "All files"),
            Some(self.items.len().to_string()),
        );
        self.note_tour(TourAnchor::NavGrid, grid.rect);
        let albums = nav_item(
            ui,
            &mut self.view,
            View::Albums,
            Icon::CollectionsBookmark,
            t(lang, "Albums"),
            Some(self.albums.len().to_string()),
        );
        self.note_tour(TourAnchor::NavAlbums, albums.rect);
        let calendar = nav_item(
            ui,
            &mut self.view,
            View::Calendar,
            Icon::CalendarMonth,
            t(lang, "Calendar"),
            None,
        );
        self.note_tour(TourAnchor::NavCalendar, calendar.rect);
        let people = nav_item(
            ui,
            &mut self.view,
            View::Faces,
            Icon::Face,
            t(lang, "People"),
            Some(self.face_clusters.len().to_string()),
        );
        self.note_tour(TourAnchor::NavPeople, people.rect);
        nav_section(ui, t(lang, "TOOLS"));
        let dupes = nav_item(
            ui,
            &mut self.view,
            View::Dupes,
            Icon::BurstMode,
            t(lang, "Duplicates & series"),
            Some(self.groups.len().to_string()),
        );
        self.note_tour(TourAnchor::NavDupes, dupes.rect);
        let integrity = nav_item(
            ui,
            &mut self.view,
            View::Integrity,
            Icon::Verified,
            t(lang, "Integrity"),
            None,
        );
        self.note_tour(TourAnchor::NavIntegrity, integrity.rect);
        let trash = nav_item(
            ui,
            &mut self.view,
            View::Trash,
            Icon::Delete,
            t(lang, "Trash"),
            Some(self.trash_items.len().to_string()),
        );
        self.note_tour(TourAnchor::NavTrash, trash.rect);
        self.note_tour(
            TourAnchor::Nav,
            egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), egui::Rangef::new(nav_top, ui.cursor().top())),
        );
        // "Album order" lives only inside an open album: outside it the sort returns to the date,
        // so that the "All files" grid does not stand still silently.
        if self.view != View::Albums && self.settings.grid_sort == db::GridSort::Album {
            self.settings.grid_sort = db::GridSort::DateDesc;
            self.save_settings();
        }
        if !was_albums
            && self.view == View::Albums
            && let Some(id) = self.album_selected
        {
            self.album_open(id);
        }

        let filter_top = ui.cursor().top();
        ui.add_space(8.0);
        hairline(ui);
        nav_section(ui, t(lang, "FILTER"));
        ui.label(
            egui::RichText::new(t(lang, "Search by path or date"))
                .size(11.0)
                .color(dim(ui)),
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(t(lang, "2024-05, vacation"))
                .desired_width(f32::INFINITY),
        )
        .on_hover_text(t(lang, PATH_DATE_HINT));
        ui.add_space(4.0);
        // The format is one choice instead of a checkbox: everything, photos or video (PhotoPrism: Images/Video).
        ui.horizontal(|ui| {
            for (kind, icon) in [
                (KindFilter::All, Icon::Apps),
                (KindFilter::Images, Icon::Photo),
                (KindFilter::Videos, Icon::Videocam),
            ] {
                if ui
                    .add(
                        WordButton::picked(icon, kind.label(lang), self.kind_filter == kind)
                            .compact(),
                    )
                    .clicked()
                {
                    self.kind_filter = kind;
                }
            }
        });
        ui.add_space(4.0);
        // The two "missing" filters (M25.4): the numbers of the summary become filters. They take
        // the 20 px chip of a tag, narrow the grid together with the rest and with each other, and
        // are dead at zero — a filter that promises nothing does not invite a click.
        let no_date = self.items.iter().filter(|r| r.taken_at.is_none()).count();
        let no_preview = self
            .items
            .iter()
            .filter(|r| self.has_no_preview(r))
            .count();
        let preview_hint = t(
            lang,
            "the preview could not be built or is no longer in the cache: HEIC/AVIF (the decoder cannot read them), a broken file, a video without a cover (no ffmpeg or an ffmpeg error), or previews cleared in Settings → Storage. Index the folder again: the pass rebuilds the previews, and “Index” runs ffmpeg to create the covers of the videos",
        );
        let mut date_click = false;
        let mut preview_click = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            let date_text = format!("{} · {no_date}", t(lang, "No date"));
            if toggle_chip(
                ui,
                &date_text,
                self.only_no_date,
                no_date > 0,
                t(lang, "only the files without a date"),
            ) {
                date_click = true;
            }
            let preview_text = format!("{} · {no_preview}", t(lang, "No preview"));
            if toggle_chip(
                ui,
                &preview_text,
                self.only_no_preview,
                no_preview > 0,
                preview_hint,
            ) {
                preview_click = true;
            }
        });
        if date_click {
            self.only_no_date = !self.only_no_date;
        }
        if preview_click {
            self.only_no_preview = !self.only_no_preview;
        }
        self.note_tour(
            TourAnchor::Filter,
            egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), egui::Rangef::new(filter_top, ui.cursor().top())),
        );
        // The threshold is pinned (M25.6): it cuts the cloud that scrolls below it, so it must not
        // scroll away from the chips it explains. The counts are computed once for the slider's
        // note and for the chips below (M25.10's measurement caught the double cost).
        let tag_counts = self.tag_counts();
        self.threshold_block(ui, &tag_counts);

        if short {
            self.left_panel_scrolled(ui, show_card, show_faces, &tag_counts);
        } else {
            egui::ScrollArea::vertical()
                .id_salt("left-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.left_panel_scrolled(ui, show_card, show_faces, &tag_counts)
                });
        }
    }

    /// The scrolling part of the left panel: the tag cloud opens it, the years, the controls of the
    /// screen, the model block and — in a narrow window — the file card (M25.6, M26.6).
    pub(crate) fn left_panel_scrolled(
        &mut self,
        ui: &mut egui::Ui,
        show_card: bool,
        show_faces: bool,
        tag_counts: &[usize],
    ) {
        let lang = self.settings.lang;
        // The tag cloud opens the scrolling part (M25.6): the threshold above it is pinned,
        // and the chips it cuts stand right under it. It is the filter of the grid only,
        // but the model block follows on every screen, so the cloud keeps its place.
        if embed::model_present(&self.settings) {
            ui.add_space(2.0);
            self.tags_heading(ui);
            self.tag_chips(ui, tag_counts);
            ui.add_space(4.0);
            hairline(ui);
        }
        // The years follow the cloud (M25.6 undoes the M22.3 order on purpose): a click
        // narrows the date filter to one year. They are drawn on the grid and the calendar
        // only — other screens have a context of their own (groups, faces, the trash).
        let years = self.year_counts();
        if matches!(self.view, View::Grid | View::Calendar) && !years.is_empty() {
            nav_section(ui, t(lang, "YEARS"));
            self.years_block(ui, &years);
            hairline(ui);
        }
        // The People screen keeps its settings on its page (M26.14), and the duplicates screen
        // followed it (M26.18): the panel draws no settings of these screens. A narrow window
        // keeps the list of face groups here, the wide one draws it in the right panel (M22.26).
        if self.view == View::Faces && show_faces {
            self.face_groups_block(ui);
        }
        self.model_block(ui);
        if show_card {
            ui.add_space(8.0);
            hairline(ui);
            self.file_card(ui, self.selected);
        }
    }

}
