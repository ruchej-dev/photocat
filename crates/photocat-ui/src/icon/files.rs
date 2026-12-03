//! The icons of a file, of the full screen and of the settings.


use super::brush::Brush;


impl Brush<'_> {
    pub(super) fn icon_fit_screen(&self) {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.line(self.pt(sx * 0.9, sy * 0.4), self.pt(sx * 0.9, sy * 0.9));
            self.line(self.pt(sx * 0.4, sy * 0.9), self.pt(sx * 0.9, sy * 0.9));
        }
    }

    /// The four corner brackets of the system full screen (M38.2); `Fit` draws the same brackets
    /// shorter, so the two words always stand next to their icons.
    pub(super) fn icon_fullscreen(&self) {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.line(self.pt(sx * 0.95, sy * 0.35), self.pt(sx * 0.95, sy * 0.95));
            self.line(self.pt(sx * 0.35, sy * 0.95), self.pt(sx * 0.95, sy * 0.95));
        }
    }
}


impl Brush<'_> {
    pub(super) fn icon_one_to_one(&self) {
        self.boxed(-0.9, -0.8, 0.9, 0.8);
        self.line(self.pt(0.0, -0.8), self.pt(0.0, 0.8));
    }
}


impl Brush<'_> {
    pub(super) fn icon_location(&self) {
        // The mock-up's `location_on`: a round head over a point.
        self.ring(0.0, -0.22, 0.52);
        self.line(self.pt(-0.37, 0.15), self.pt(0.0, 0.92));
        self.line(self.pt(0.37, 0.15), self.pt(0.0, 0.92));
    }
}


impl Brush<'_> {
    pub(super) fn icon_open_in_new(&self) {
        self.seg(vec![
            self.pt(-0.9, -0.3),
            self.pt(-0.9, 0.9),
            self.pt(0.3, 0.9),
            self.pt(0.3, 0.4),
        ]);
        self.line(self.pt(-0.15, 0.15), self.pt(0.75, -0.75));
        self.seg(vec![self.pt(0.25, -0.9), self.pt(0.9, -0.9), self.pt(0.9, -0.25)]);
    }
}


impl Brush<'_> {
    pub(super) fn icon_info(&self) {
        self.ring(0.0, 0.0, 0.92);
        self.disc(0.0, -0.42, 0.15);
        self.line(self.pt(0.0, -0.05), self.pt(0.0, 0.55));
    }
}


impl Brush<'_> {
    /// The help mark of the top bar (M41): a ring and a question mark inside it, so it reads as
    /// “help” and not as the “information” glyph that opens the About card.
    pub(super) fn icon_help(&self) {
        self.ring(0.0, 0.0, 0.92);
        self.arc(0.0, -0.24, 0.30, -2.65, 0.55);
        let end = self.pt(0.30 * 0.55_f32.cos(), -0.24 + 0.30 * 0.55_f32.sin());
        self.line(end, self.pt(0.0, 0.18));
        self.disc(0.0, 0.55, 0.12);
    }
}


impl Brush<'_> {
    pub(super) fn icon_warning(&self) {
        self.frame(vec![self.pt(0.0, -0.9), self.pt(0.92, 0.78), self.pt(-0.92, 0.78)]);
        self.line(self.pt(0.0, -0.32), self.pt(0.0, 0.28));
        self.line(self.pt(0.0, 0.5), self.pt(0.0, 0.62));
    }
}


impl Brush<'_> {
}


impl Brush<'_> {
    pub(super) fn icon_text_fields(&self) {
        self.line(self.pt(-0.7, -0.8), self.pt(0.7, -0.8));
        self.line(self.pt(0.0, -0.8), self.pt(0.0, 0.85));
        self.line(self.pt(-0.35, 0.85), self.pt(0.35, 0.85));
    }
}


impl Brush<'_> {
    pub(super) fn icon_preview(&self) {
        let eye = |up: f32| {
            let pts: Vec<egui::Pos2> = (0..=20)
                .map(|i| {
                    let u = i as f32 / 20.0;
                    let x = -0.95 + 1.9 * u;
                    // A quadratic curve through the tips: 0 at the ends, `up` in the middle.
                    let y = up * 4.0 * u * (1.0 - u);
                    self.pt(x, y)
                })
                .collect();
            self.seg(pts)
        };
        eye(-0.75);
        eye(0.75);
        self.disc(0.0, 0.0, 0.24);
    }
}


impl Brush<'_> {
    pub(super) fn icon_compare_arrows(&self) {
        self.line(self.pt(-0.9, -0.38), self.pt(0.55, -0.38));
        self.head(self.pt(0.92, -0.38), egui::vec2(1.0, 0.0));
        self.line(self.pt(0.9, 0.38), self.pt(-0.55, 0.38));
        self.head(self.pt(-0.92, 0.38), egui::vec2(-1.0, 0.0));
    }
}


impl Brush<'_> {
    pub(super) fn icon_description(&self) {
        self.frame(vec![
            self.pt(-0.7, -0.95),
            self.pt(0.35, -0.95),
            self.pt(0.7, -0.55),
            self.pt(0.7, 0.95),
            self.pt(-0.7, 0.95),
        ]);
        self.line(self.pt(0.35, -0.95), self.pt(0.35, -0.55));
        self.line(self.pt(0.35, -0.55), self.pt(0.7, -0.55));
        self.line(self.pt(-0.4, -0.1), self.pt(0.4, -0.1));
        self.line(self.pt(-0.4, 0.3), self.pt(0.4, 0.3));
        self.line(self.pt(-0.4, 0.7), self.pt(0.1, 0.7));
    }
}


impl Brush<'_> {
    pub(super) fn icon_psychology(&self) {
        self.ring(0.0, -0.2, 0.62);
        self.line(self.pt(-0.5, 0.15), self.pt(-0.22, 0.45));
        self.line(self.pt(0.5, 0.15), self.pt(0.22, 0.45));
        self.line(self.pt(-0.25, 0.55), self.pt(0.25, 0.55));
        self.line(self.pt(-0.2, 0.8), self.pt(0.2, 0.8));
    }
}


impl Brush<'_> {
    pub(super) fn icon_label(&self) {
        self.frame(vec![
            self.pt(-0.9, -0.7),
            self.pt(0.1, -0.7),
            self.pt(0.9, 0.0),
            self.pt(0.1, 0.7),
            self.pt(-0.9, 0.7),
        ]);
        self.disc(-0.45, 0.0, 0.16);
    }
}


impl Brush<'_> {
    pub(super) fn icon_inventory(&self) {
        self.boxed(-0.9, -0.75, 0.9, 0.9);
        self.line(self.pt(-0.9, -0.3), self.pt(0.9, -0.3));
        self.line(self.pt(-0.25, -0.75), self.pt(-0.25, -0.3));
        self.line(self.pt(0.25, -0.75), self.pt(0.25, -0.3));
    }
}


impl Brush<'_> {
    pub(super) fn icon_terminal(&self) {
        self.boxed(-0.95, -0.8, 0.95, 0.8);
        self.seg(vec![self.pt(-0.55, -0.35), self.pt(-0.2, 0.0), self.pt(-0.55, 0.35)]);
        self.line(self.pt(0.05, 0.35), self.pt(0.55, 0.35));
    }
}


impl Brush<'_> {
    pub(super) fn icon_auto_awesome(&self) {
        self.fill(vec![self.pt(0.0, -0.95), self.pt(0.26, 0.0), self.pt(0.0, 0.95), self.pt(-0.26, 0.0)]);
        self.fill(vec![self.pt(-0.95, 0.0), self.pt(0.0, 0.26), self.pt(0.95, 0.0), self.pt(0.0, -0.26)]);
        self.disc(0.7, -0.7, 0.16);
    }
}


impl Brush<'_> {
    pub(super) fn icon_cleaning(&self) {
        self.line(self.pt(0.9, -0.9), self.pt(0.15, -0.15));
        self.fill(vec![
            self.pt(-0.05, 0.05),
            self.pt(0.3, 0.4),
            self.pt(-0.4, 0.95),
            self.pt(-0.85, 0.5),
        ]);
    }
}
