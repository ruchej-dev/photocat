//! The icons of the views and the list actions.


use super::brush::Brush;
use super::Icon;


impl Brush<'_> {
    pub(super) fn icon_delete(&self) {
        self.line(self.pt(-0.85, -0.55), self.pt(0.85, -0.55));
        self.line(self.pt(-0.3, -0.55), self.pt(-0.3, -0.85));
        self.line(self.pt(0.3, -0.55), self.pt(0.3, -0.85));
        self.frame(vec![
            self.pt(-0.65, -0.55),
            self.pt(-0.5, 0.9),
            self.pt(0.5, 0.9),
            self.pt(0.65, -0.55),
        ]);
        self.line(self.pt(-0.2, -0.25), self.pt(-0.2, 0.6));
        self.line(self.pt(0.2, -0.25), self.pt(0.2, 0.6));
    }
}


impl Brush<'_> {
    pub(super) fn icon_apps(&self) {
        self.block(-0.85, -0.85, -0.15, -0.15);
        self.block(0.15, -0.85, 0.85, -0.15);
        self.block(-0.85, 0.15, -0.15, 0.85);
        self.block(0.15, 0.15, 0.85, 0.85);
    }
}


impl Brush<'_> {
    pub(super) fn icon_grid_view(&self) {
        self.boxed(-0.85, -0.85, -0.15, -0.15);
        self.boxed(0.15, -0.85, 0.85, -0.15);
        self.boxed(-0.85, 0.15, -0.15, 0.85);
        self.boxed(0.15, 0.15, 0.85, 0.85);
    }
}


impl Brush<'_> {
    pub(super) fn icon_view_agenda(&self) {
        self.block(-0.9, -0.9, 0.9, -0.38);
        self.block(-0.9, -0.26, 0.9, 0.26);
        self.block(-0.9, 0.38, 0.9, 0.9);
    }
}


impl Brush<'_> {
    pub(super) fn icon_view_list(&self) {
        for y in [-0.6, 0.0, 0.6] {
            self.disc(-0.75, y, 0.15);
            self.line(self.pt(-0.4, y), self.pt(0.9, y));
        }
    }
}


impl Brush<'_> {
    pub(super) fn icon_edit(&self) {
        self.fill(vec![
            self.pt(-0.9, 0.45),
            self.pt(0.45, -0.9),
            self.pt(0.9, -0.45),
            self.pt(-0.45, 0.9),
        ]);
        self.fill(vec![self.pt(-0.9, 0.45), self.pt(-0.45, 0.9), self.pt(-0.95, 0.95)]);
        self.line(self.pt(-0.55, 0.7), self.pt(0.75, -0.6));
    }
}


impl Brush<'_> {
    pub(super) fn icon_move_to(&self) {
        self.line(self.pt(-0.9, 0.0), self.pt(0.45, 0.0));
        self.head(self.pt(0.9, 0.0), egui::vec2(1.0, 0.0));
        self.line(self.pt(0.85, -0.8), self.pt(0.85, 0.8));
    }
}


impl Brush<'_> {
    pub(super) fn icon_content_copy(&self) {
        self.boxed(-0.9, -0.9, 0.35, 0.35);
        self.boxed(-0.35, -0.35, 0.9, 0.9);
    }
}


impl Brush<'_> {
    pub(super) fn icon_download(&self) {
        self.line(self.pt(0.0, -0.9), self.pt(0.0, 0.3));
        self.head(self.pt(0.0, 0.7), egui::vec2(0.0, 1.0));
        self.seg(vec![
            self.pt(-0.9, 0.25),
            self.pt(-0.9, 0.9),
            self.pt(0.9, 0.9),
            self.pt(0.9, 0.25),
        ]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_upload(&self) {
        self.line(self.pt(0.0, 0.85), self.pt(0.0, -0.3));
        self.head(self.pt(0.0, -0.75), egui::vec2(0.0, -1.0));
        self.seg(vec![
            self.pt(-0.9, 0.25),
            self.pt(-0.9, 0.9),
            self.pt(0.9, 0.9),
            self.pt(0.9, 0.25),
        ]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_stop(&self) {
self.block(-0.72, -0.72, 0.72, 0.72)
    }
}


impl Brush<'_> {
    pub(super) fn icon_arrow_up(&self, icon: Icon) {
        let dir = if matches!(icon, Icon::ArrowUp) { -1.0 } else { 1.0 };
        self.line(self.pt(0.0, -dir * 0.85), self.pt(0.0, dir * 0.85));
        self.head(self.pt(0.0, dir * 0.95), egui::vec2(0.0, dir));
    }
}


impl Brush<'_> {
    pub(super) fn icon_arrow_back(&self) {
        self.line(self.pt(0.85, 0.0), self.pt(-0.5, 0.0));
        self.head(self.pt(-0.9, 0.0), egui::vec2(-1.0, 0.0));
    }
}


impl Brush<'_> {
    pub(super) fn icon_chevron_left(&self) {
self.seg(vec![self.pt(0.4, -0.8), self.pt(-0.5, 0.0), self.pt(0.4, 0.8)])
    }
}


impl Brush<'_> {
    pub(super) fn icon_chevron_right(&self) {
self.seg(vec![self.pt(-0.4, -0.8), self.pt(0.5, 0.0), self.pt(-0.4, 0.8)])
    }
}
