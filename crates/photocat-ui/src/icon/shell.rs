//! The icons of the shell: what a bar, a panel or a tile of the window draws.


use super::brush::Brush;
use super::Icon;


impl Brush<'_> {
    pub(super) fn icon_search(&self) {
        self.ring(-0.15, -0.15, 0.62);
        self.line(self.pt(0.32, 0.32), self.pt(0.95, 0.95));
    }
}


impl Brush<'_> {
    pub(super) fn icon_zoom_in(&self, icon: Icon) {
        self.ring(-0.1, -0.1, 0.6);
        self.line(self.pt(0.36, 0.36), self.pt(0.95, 0.95));
        self.line(self.pt(-0.42, -0.1), self.pt(0.22, -0.1));
        if matches!(icon, Icon::ZoomIn) {
            self.line(self.pt(-0.1, -0.42), self.pt(-0.1, 0.22));
        }
    }
}


impl Brush<'_> {
    pub(super) fn icon_close(&self) {
        self.line(self.pt(-0.7, -0.7), self.pt(0.7, 0.7));
        self.line(self.pt(-0.7, 0.7), self.pt(0.7, -0.7));
    }
}


impl Brush<'_> {
    pub(super) fn icon_add(&self) {
        self.line(self.pt(0.0, -0.85), self.pt(0.0, 0.85));
        self.line(self.pt(-0.85, 0.0), self.pt(0.85, 0.0));
    }
}


impl Brush<'_> {
    pub(super) fn icon_remove(&self) {
        self.line(self.pt(-0.85, 0.0), self.pt(0.85, 0.0));
    }
}


impl Brush<'_> {
    pub(super) fn icon_check(&self) {
self.seg(vec![self.pt(-0.85, 0.05), self.pt(-0.25, 0.65), self.pt(0.9, -0.7)])
    }
}


// The mock-up's `sort`: three rails, the shortest at the bottom.

impl Brush<'_> {
    pub(super) fn icon_sort(&self) {
        self.line(self.pt(-0.9, -0.55), self.pt(0.9, -0.55));
        self.line(self.pt(-0.9, 0.0), self.pt(0.45, 0.0));
        self.line(self.pt(-0.9, 0.55), self.pt(0.0, 0.55));
    }
}


impl Brush<'_> {
    pub(super) fn icon_check_circle(&self) {
        self.ring(0.0, 0.0, 0.92);
        self.seg(vec![self.pt(-0.45, 0.02), self.pt(-0.12, 0.38), self.pt(0.5, -0.38)]);
    }
}


// The tick of a face tile before it is picked (M22.26).

impl Brush<'_> {
    pub(super) fn icon_pick(&self) {
self.ring(0.0, 0.0, 0.9)
    }
}


// "Not him": a head and shoulders with a slash across them (M22.26).

impl Brush<'_> {
    pub(super) fn icon_not_him(&self) {
        self.ring(0.0, -0.32, 0.38);
        self.arc(
            0.0,
            0.88,
            0.62,
            std::f32::consts::PI,
            2.0 * std::f32::consts::PI,
        );
        self.line(self.pt(-0.82, -0.82), self.pt(0.82, 0.82));
    }
}


// The mock-up's `tune` (the icon of the settings dialog there): three rails with a knob
// each. A 14 px gear reads as a sun, a rail reads at once.

impl Brush<'_> {
    pub(super) fn icon_settings(&self) {
        for (y, x) in [(-0.6, -0.3), (0.0, 0.25), (0.6, -0.1)] {
            self.line(self.pt(-0.95, y), self.pt(x - 0.26, y));
            self.line(self.pt(x + 0.26, y), self.pt(0.95, y));
            self.disc(x, y, 0.22);
        }
    }
}


impl Brush<'_> {
    pub(super) fn icon_dock_to_right(&self) {
        self.boxed(-0.95, -0.8, 0.95, 0.8);
        self.block(0.3, -0.8, 0.95, 0.8);
    }
}


impl Brush<'_> {
    pub(super) fn icon_folder(&self) {
self.folder(false, false)
    }
}


impl Brush<'_> {
    pub(super) fn icon_folder_special(&self) {
self.folder(false, true)
    }
}


impl Brush<'_> {
    pub(super) fn icon_create_new_folder(&self) {
self.folder(true, false)
    }
}


impl Brush<'_> {
    pub(super) fn icon_sync(&self) {
        self.arc(0.0, 0.0, 0.8, 0.15 * std::f32::consts::PI, 0.85 * std::f32::consts::PI);
        self.head_at(0.8, 0.85 * std::f32::consts::PI, 1.0);
        self.arc(0.0, 0.0, 0.8, 1.15 * std::f32::consts::PI, 1.85 * std::f32::consts::PI);
        self.head_at(0.8, 1.85 * std::f32::consts::PI, 1.0);
    }
}


impl Brush<'_> {
    pub(super) fn icon_refresh(&self) {
        self.arc(0.0, 0.0, 0.8, 0.2 * std::f32::consts::PI, 1.9 * std::f32::consts::PI);
        self.head_at(0.8, 1.9 * std::f32::consts::PI, 1.0);
    }
}


impl Brush<'_> {
    pub(super) fn icon_restore(&self) {
        self.arc(0.0, 0.0, 0.8, 0.1 * std::f32::consts::PI, 1.8 * std::f32::consts::PI);
        self.head_at(0.8, 0.1 * std::f32::consts::PI, -1.0);
    }
}


impl Brush<'_> {
    pub(super) fn icon_photo_library(&self) {
        self.boxed(-0.95, -0.85, 0.45, 0.35);
        self.boxed(-0.45, -0.35, 0.95, 0.85);
        self.disc(-0.15, -0.05, 0.13);
        self.seg(vec![self.pt(-0.35, 0.72), self.pt(0.05, 0.32), self.pt(0.4, 0.6), self.pt(0.85, 0.15)]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_photo(&self) {
        self.boxed(-0.95, -0.75, 0.95, 0.75);
        self.disc(-0.42, -0.28, 0.16);
        self.seg(vec![
            self.pt(-0.9, 0.55),
            self.pt(-0.25, -0.1),
            self.pt(0.15, 0.3),
            self.pt(0.45, 0.0),
            self.pt(0.9, 0.45),
        ]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_videocam(&self) {
        self.boxed(-0.95, -0.55, 0.3, 0.55);
        self.fill(vec![self.pt(0.35, -0.15), self.pt(0.95, -0.6), self.pt(0.95, 0.6), self.pt(0.35, 0.15)]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_collections_bookmark(&self) {
        self.block(-0.85, -0.8, -0.45, 0.85);
        self.block(-0.2, -0.8, 0.2, 0.85);
        self.block(0.45, -0.8, 0.85, 0.4);
    }
}


impl Brush<'_> {
    pub(super) fn icon_calendar_month(&self, icon: Icon) {
        self.boxed(-0.95, -0.75, 0.95, 0.9);
        self.block(-0.95, -0.75, 0.95, -0.4);
        if matches!(icon, Icon::CalendarToday) {
            self.disc(0.0, 0.25, 0.24);
        } else {
            for x in [-0.5, 0.0, 0.5] {
                self.disc(x, 0.1, 0.15);
                self.disc(x, 0.55, 0.15);
            }
        }
    }
}


impl Brush<'_> {
    pub(super) fn icon_face(&self) {
        self.ring(0.0, 0.0, 0.92);
        self.disc(-0.33, -0.25, 0.16);
        self.disc(0.33, -0.25, 0.16);
        self.arc(0.0, -0.05, 0.48, 0.6, std::f32::consts::PI - 0.6);
    }
}


impl Brush<'_> {
    pub(super) fn icon_burst_mode(&self) {
        self.boxed(-0.95, -0.95, 0.25, 0.25);
        self.boxed(-0.55, -0.55, 0.65, 0.65);
        self.boxed(-0.15, -0.15, 0.95, 0.95);
    }
}


impl Brush<'_> {
    pub(super) fn icon_verified(&self) {
        self.frame(vec![
            self.pt(0.0, -0.95),
            self.pt(0.85, -0.6),
            self.pt(0.75, 0.3),
            self.pt(0.0, 0.95),
            self.pt(-0.75, 0.3),
            self.pt(-0.85, -0.6),
        ]);
        self.seg(vec![self.pt(-0.4, 0.0), self.pt(-0.1, 0.32), self.pt(0.45, -0.35)]);
    }
}
