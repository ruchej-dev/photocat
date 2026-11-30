//! The icons of the player bar.


use super::brush::Brush;
use super::Icon;


impl Brush<'_> {
    pub(super) fn icon_play(&self) {
        self.fill(vec![self.pt(-0.7, -1.0), self.pt(-0.7, 1.0), self.pt(1.0, 0.0)]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_pause(&self) {
        self.block(-0.64, -1.0, -0.2, 1.0);
        self.block(0.2, -1.0, 0.64, 1.0);
    }
}


impl Brush<'_> {
    pub(super) fn icon_prev(&self, icon: Icon) {
        let dir = if matches!(icon, Icon::Next) { 1.0 } else { -1.0 };
        self.fill(vec![
            self.pt(-dir * 0.9, -1.0),
            self.pt(-dir * 0.9, 1.0),
            self.pt(dir * 0.4, 0.0),
        ]);
        self.block(
            if dir > 0.0 { 0.62 } else { -0.98 },
            -1.0,
            if dir > 0.0 { 0.98 } else { -0.62 },
            1.0,
        );
    }
}


impl Brush<'_> {
    pub(super) fn icon_volume(&self) {
        self.fill(vec![
            self.pt(-1.0, -0.35),
            self.pt(-0.5, -0.35),
            self.pt(-0.05, -1.0),
            self.pt(-0.05, 1.0),
            self.pt(-0.5, 0.35),
            self.pt(-1.0, 0.35),
        ]);
        self.seg(vec![self.pt(0.2, -0.5), self.pt(0.6, 0.0), self.pt(0.2, 0.5)]);
    }
}
