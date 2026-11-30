//! The buttons of the interface (M22.8): one widget for every action.
//!
//! The geometry is the mock-up's — 26 px high, 10 px of padding, a 4 px radius — and the icon
//! always stands next to its word: an icon is never the only path to an action (docs/UI.md § Layout).

use photocat_core::i18n::{t, Lang};
use crate::icon::{paint_icon, Icon};
use crate::text::text_width;
use crate::theme::{theme, RADIUS_CTRL};

/// An icon without an action — a caption next to the slider (the volume).
/// The same mark in a given tone: the brand glyph of the top bar is the accent.
pub(crate) fn icon_mark_color(ui: &mut egui::Ui, icon: Icon, size: f32, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    paint_icon(ui.painter(), rect.center(), size * 0.30, icon, color);
}

pub(crate) fn icon_mark(ui: &mut egui::Ui, icon: Icon, size: f32) {
    icon_mark_color(ui, icon, size, ui.visuals().text_color());
}


/// The width of the "keep" target of a duplicate (M26.20): the word plus its padding, never below
/// the 70 px the tile and the row used to hard-code. The Russian word for "keep" is more than twice
/// as wide as the English one, and a fixed 70 px box wrapped it onto a second line inside a 20 px
/// button — the label "floated".
pub(crate) fn keep_width(ui: &egui::Ui, lang: Lang) -> f32 {
    (text_width(ui, t(lang, "keep"), 12.0) + 20.0).max(70.0)
}


/// The "keep" target itself: its box follows the word, and the word never wraps. `right` and
/// `center_y` are the edge and the middle it is pinned to, so a tile and a row place the same
/// button without knowing its size.
pub(crate) fn keep_button(ui: &mut egui::Ui, lang: Lang, right: f32, center_y: f32) -> bool {
    let w = keep_width(ui, lang);
    let rect = egui::Rect::from_min_size(
        egui::pos2(right - w, center_y - 10.0),
        egui::vec2(w, 20.0),
    );
    ui.place(
        rect,
        egui::Button::new(t(lang, "keep"))
            .small()
            .wrap_mode(egui::TextWrapMode::Extend),
    )
    .clicked()
}

/// A 28 px square that stays lit while the thing it toggles is on (the right panel): the
/// mock-up's active state, and the only icon-only target of the top bar (docs/UI.md § Layout).
pub(crate) fn toggle_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    on: bool,
    hint: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    #[cfg(test)]
    crate::app::note_target(hint, rect.intersect(ui.clip_rect()), resp.enabled());
    let resp = resp
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let th = theme(ui);
    let (fill, stroke, color) = if on {
        (th.accent_soft, egui::Stroke::new(1.0, th.accent), th.accent)
    } else if resp.hovered() {
        (th.field, egui::Stroke::new(1.0, th.border_strong), th.text)
    } else {
        (th.card, egui::Stroke::new(1.0, th.border), th.text_med)
    };
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(RADIUS_CTRL as u8),
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    paint_icon(ui.painter(), rect.center(), size * 0.30, icon, color);
    resp
}


/// Which accent a word button carries: the ordinary field tone, the one main action of the
/// screen (the accent fill), the OS-trash path (the danger tone) or a picked segment of a switch.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WordKind {
    Normal,
    Primary,
    Danger,
}


/// A button with an icon and a word: one widget for every action of the window (M22.8). The
/// button keeps the geometry of `egui::Button` (26 px high, 10 px padding, 4 px radius) and adds
/// a 14 px icon 6 px before the word; the word stays, an icon is never the only path
/// (docs/UI.md § Layout).
pub(crate) struct WordButton {
    pub(crate) icon: Icon,
    pub(crate) text: String,
    pub(crate) kind: WordKind,
    pub(crate) selected: bool,
    pub(crate) small: bool,
    /// The action is in flight (M29.3): the glyph becomes a spinning arc in the accent, the word
    /// turns `text_dim`, a click does nothing and the frame keeps asking for repaints.
    pub(crate) pending: bool,
}


impl WordButton {
    pub(crate) fn new(icon: Icon, text: impl Into<String>) -> Self {
        Self {
            icon,
            text: text.into(),
            kind: WordKind::Normal,
            selected: false,
            small: false,
            pending: false,
        }
    }

    /// The same button while its action runs off the frame (M29.3): a spinning arc instead of the
    /// glyph, no click, and a repaint every frame until the answer arrives.
    pub(crate) fn pending(mut self) -> Self {
        self.pending = true;
        self
    }

    /// The one main action of the screen: the accent fill, the text on the accent.
    pub(crate) fn primary(icon: Icon, text: impl Into<String>) -> Self {
        Self {
            kind: WordKind::Primary,
            ..Self::new(icon, text)
        }
    }

    /// A destructive path: the danger border, no fill (the OS trash only, AGENTS.md §1).
    pub(crate) fn danger(icon: Icon, text: impl Into<String>) -> Self {
        Self {
            kind: WordKind::Danger,
            ..Self::new(icon, text)
        }
    }

    /// A segment of a switch or a filter: picked means the accent, the width follows the word
    /// and not the state, so the row never moves on a click.
    pub(crate) fn picked(icon: Icon, text: impl Into<String>, selected: bool) -> Self {
        Self {
            selected,
            ..Self::new(icon, text)
        }
    }

    /// A 20 px button of a dense row (the section list of the settings dialog).
    pub(crate) fn small(icon: Icon, text: impl Into<String>) -> Self {
        Self {
            small: true,
            ..Self::new(icon, text)
        }
    }

    /// The same button in the 20 px rhythm of a strip switch.
    pub(crate) fn compact(mut self) -> Self {
        self.small = true;
        self
    }

    pub(crate) fn size(&self, ui: &egui::Ui) -> (f32, f32, f32, f32) {
        let font = if self.small { 11.0 } else { 13.0 };
        let icon = if self.small { 12.0 } else { 14.0 };
        let pad = if self.small { 6.0 } else { 10.0 };
        let h = if self.small { 20.0 } else { 26.0 };
        let w = ui
            .painter()
            .layout_no_wrap(
                self.text.clone(),
                egui::FontId::proportional(font),
                egui::Color32::WHITE,
            )
            .size()
            .x;
        (pad + icon + 6.0 + w + pad, h, icon, font)
    }
}

/// A plain button with an icon: `word_button(ui, Icon::Add, "Add tag")`.
pub(crate) fn word_button(ui: &mut egui::Ui, icon: Icon, text: impl Into<String>) -> egui::Response {
    ui.add(WordButton::new(icon, text))
}

impl egui::Widget for WordButton {
    fn ui(self, ui: &mut egui::Ui) -> egui::Response {
        let (w, h, icon_size, font) = self.size(ui);
        // In flight there is nothing to press: a second save must not start (M29.3).
        let sense = if self.pending {
            egui::Sense::hover()
        } else {
            egui::Sense::click()
        };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
        #[cfg(test)]
        crate::app::note_target(&self.text, rect.intersect(ui.clip_rect()), resp.enabled());
        let th = theme(ui);
        let visuals = if self.selected {
            ui.style().interact_selectable(&resp, true)
        } else {
            *ui.style().interact(&resp)
        };
        // Every role reads its tones from the palette, never from a literal colour.
        let (fill, stroke, color) = match self.kind {
            WordKind::Primary => (
                if resp.hovered() {
                    th.accent_hover
                } else {
                    th.accent
                },
                egui::Stroke::NONE,
                th.on_accent,
            ),
            WordKind::Danger => (
                egui::Color32::TRANSPARENT,
                egui::Stroke::new(1.0, th.danger),
                th.danger,
            ),
            WordKind::Normal if self.selected => (
                ui.visuals().selection.bg_fill,
                egui::Stroke::NONE,
                ui.visuals().selection.stroke.color,
            ),
            WordKind::Normal => (visuals.weak_bg_fill, visuals.bg_stroke, visuals.fg_stroke.color),
        };
        let color = if ui.is_enabled() && !self.pending {
            color
        } else {
            th.text_dim
        };
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect(
                rect,
                egui::CornerRadius::same(RADIUS_CTRL as u8),
                fill,
                stroke,
                egui::StrokeKind::Inside,
            );
            let pad = if self.small { 6.0 } else { 10.0 };
            let icon_c = egui::pos2(rect.left() + pad + icon_size * 0.5, rect.center().y);
            if self.pending {
                // The arc turns with the clock of the frame: no timer of our own, and the frame
                // is asked for a new one right below.
                let angle = ui.input(|i| i.time) as f32 * 6.0;
                paint_spinner(p, icon_c, icon_size * 0.36, angle, th.accent);
            } else {
                paint_icon(p, icon_c, icon_size * 0.34, self.icon, color);
            }
            p.text(
                egui::pos2(icon_c.x + icon_size * 0.5 + 6.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                &self.text,
                egui::FontId::proportional(font),
                color,
            );
        }
        if resp.hovered() && ui.is_enabled() && !self.pending {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if self.pending {
            // The answer comes from a thread: nothing else would redraw the arc.
            ui.ctx().request_repaint();
        }
        resp
    }
}

/// The arc of a button that works (M29.3): a 300° ring of the accent with a round cap, turned by
/// `angle` radians. Drawn geometry like every other glyph — no spinner of the toolkit, no image.
pub(crate) fn paint_spinner(
    p: &egui::Painter,
    c: egui::Pos2,
    r: f32,
    angle: f32,
    color: egui::Color32,
) {
    const STEPS: usize = 18;
    let sweep = std::f32::consts::TAU * (300.0 / 360.0);
    let points: Vec<egui::Pos2> = (0..=STEPS)
        .map(|i| {
            let a = angle + sweep * (i as f32 / STEPS as f32);
            c + egui::vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(egui::Shape::line(
        points,
        egui::Stroke::new(2.0, color),
    ));
}
