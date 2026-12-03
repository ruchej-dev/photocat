//! The frame of the window (M27.6, step 6d): the chrome a frame draws around its content — the top
//! strip and the status line, the left panel, the card or the group list on the right, the dialogs
//! above the content and the passes that may replace it.

use crate::app::{App, View};
use crate::frame::{DETAILS_MIN_W, LEFT_W, RIGHT_W, TOP_H};
use crate::theme::theme;

impl App {
    /// The chrome of the window: the top strip and the status line, the left panel, the card or the
    /// group list on the right, the dialogs that may open above the content and the phone-sized
    /// passes. "Integrity" is a form rather than a grid, so it draws here and ends the frame —
    /// `true` means the frame is over.
    pub(crate) fn draw_window_chrome(&mut self, ui: &mut egui::Ui) -> bool {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        // The strip is exactly `TOP_H` logical points: the panel reserves that size from the first
        // frame and drops the egui separator line, because the bar paints its own 1 px bottom line
        // (M26.4). A pass row or the reminder grows it under the one row.
        egui::Panel::top("top")
            .resizable(false)
            .default_size(TOP_H)
            .show_separator_line(false)
            .frame(
                egui::Frame::side_top_panel(ui.style())
                    .inner_margin(egui::Margin::symmetric(8, 0)),
            )
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status")
            .resizable(false)
            .show(ui, |ui| self.status_bar(ui));

        // The details live in the right panel while the grid keeps 4 columns; in a narrow window
        // the card moves to the left one, and the grid does not shrink.
        // There is no card on "Integrity": it checks folders, not files. The "People" screen keeps
        // its group list in the right panel instead of the card (M22.26), and only a narrow window
        // puts that list back into the left panel.
        let wide = ui.available_width() >= DETAILS_MIN_W;
        let faces_panel = self.view == View::Faces && wide;
        let show_faces = self.view == View::Faces && !faces_panel;
        let details = self.details_open
            && self.view != View::Integrity
            && self.view != View::Faces
            && wide;
        let show_card =
            self.details_open && self.view != View::Integrity && self.view != View::Faces && !wide;
        egui::Panel::left("left")
            .exact_size(LEFT_W)
            .resizable(false)
            .show(ui, |ui| self.left_panel(ui, show_card, show_faces));
        if faces_panel {
            egui::Panel::right("faces")
                .exact_size(RIGHT_W)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(theme(ui).panel))
                .show(ui, |ui| self.faces_panel(ui));
        } else if details {
            // The panel carries no margin of its own: the 1 px line stands on its edge and the
            // file card keeps the mock-up's 12 px of air (M22.16).
            egui::Panel::right("details")
                .exact_size(RIGHT_W)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(theme(ui).panel))
                .show(ui, |ui| self.details_panel(ui));
        }

        self.settings_modal(ctx);
        self.roots_modal(ctx);
        self.picker_modal(ctx);
        self.reports_modal(ctx);
        self.storage_modal(ctx);
        self.album_modal(ctx);
        self.album_pick_modal(ctx);
        self.export_modal(ctx);
        self.trash_modal(ctx);
        self.limited_modal(ctx);
        self.update_modal(ctx);
        self.about_modal(ctx);
        self.help_modal(ctx);
        self.poll_photo(ctx);
        self.poll_video(ctx);

        // "Integrity" is a form, not a grid: it needs neither the tiles nor their cache nor the order.
        // The screen is drawn before `self.items`/`self.textures` are borrowed and leaves the frame by itself.
        // A form is still a screen of the same window: the canvas tone and the 12/6 margin of the
        // content panel, so the title stands where the title of the grid stands (M22.9).
        if self.view == View::Integrity {
            self.integrity_screen(ui);
            return true;
        }
        false
    }
}
