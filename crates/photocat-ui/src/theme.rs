//! The palette, the radii and the scroll profile of the interface (M22, ADR 0044).
//!
//! The tokens here are the only source of colour and rhythm in the screens: a screen asks
//! `theme(ui)` for a tone, it never writes an RGB of its own.

use photocat_data::db;

/// The interface palette (M22, ADR 0044). Two themes from the "functional precision" mock-up:
/// dark (the main one) and light. The tokens are the only source of colour in the screens;
/// own `from_gray`/`from_rgb` remain only for text over a dimmed frame, where the background
/// is set by the photo, not by the theme.
#[derive(Clone, Copy)]
pub(crate) struct Theme {
    /// Tier 0: the window background and the grid canvas.
    pub(crate) canvas: egui::Color32,
    /// Tier 1: the panels, the top and bottom bars.
    pub(crate) panel: egui::Color32,
    /// Tier 2: the cards, the popup menus.
    pub(crate) card: egui::Color32,
    /// Tier 3: the input fields, the disabled buttons.
    pub(crate) field: egui::Color32,
    /// The 1 px line between panels and rows.
    pub(crate) border: egui::Color32,
    pub(crate) border_strong: egui::Color32,
    pub(crate) text: egui::Color32,
    pub(crate) text_med: egui::Color32,
    pub(crate) text_dim: egui::Color32,
    pub(crate) accent: egui::Color32,
    pub(crate) accent_hover: egui::Color32,
    pub(crate) on_accent: egui::Color32,
    pub(crate) accent_soft: egui::Color32,
    pub(crate) danger: egui::Color32,
    pub(crate) dark: bool,
}

/// The dark palette of the mock-up: cold graphites, amber is the only signal.
pub(crate) const DARK: Theme = Theme {
    canvas: egui::Color32::from_rgb(0x0c, 0x0e, 0x12),
    panel: egui::Color32::from_rgb(0x1a, 0x1c, 0x20),
    card: egui::Color32::from_rgb(0x1e, 0x20, 0x24),
    field: egui::Color32::from_rgb(0x28, 0x2a, 0x2e),
    border: egui::Color32::from_rgb(0x2b, 0x2e, 0x35),
    border_strong: egui::Color32::from_rgb(0x37, 0x3c, 0x4a),
    text: egui::Color32::from_rgb(0xe2, 0xe2, 0xe8),
    text_med: egui::Color32::from_rgb(0xa7, 0xaa, 0xb3),
    text_dim: egui::Color32::from_rgb(0x7b, 0x80, 0x8c),
    accent: egui::Color32::from_rgb(0xf5, 0x9e, 0x0b),
    accent_hover: egui::Color32::from_rgb(0xd9, 0x77, 0x06),
    on_accent: egui::Color32::from_rgb(0x11, 0x13, 0x17),
    accent_soft: egui::Color32::from_rgba_premultiplied(0x3a, 0x25, 0x02, 38),
    // M22.11: the mock-up's red `#ef4444` reads 4.34:1 on the card tone, below the 4.5 the danger
    // word needs at 13 px; the same hue a step brighter keeps the signal and passes on every ground.
    danger: egui::Color32::from_rgb(0xf4, 0x5c, 0x5c),
    dark: true,
};

/// The light palette of the mock-up: cold slate with no warm cast in the ground, so the canvas
/// does not tint a photograph. The amber is the design system's own `amber-focus` `#b45309`: the
/// drawn screen's `#d97706` reads 2.9:1 on the panel and 3.2:1 on white, below AA for the words it
/// colours (a picked chip, the active row, a confident tag); `#b45309` is 4.51:1 on the selection
/// fill and 5.02:1 on the card at the same hue (M22.11).
pub(crate) const LIGHT: Theme = Theme {
    canvas: egui::Color32::from_rgb(0xf8, 0xfa, 0xfc),
    panel: egui::Color32::from_rgb(0xf1, 0xf5, 0xf9),
    card: egui::Color32::from_rgb(0xff, 0xff, 0xff),
    field: egui::Color32::from_rgb(0xe2, 0xe8, 0xf0),
    border: egui::Color32::from_rgb(0xe2, 0xe8, 0xf0),
    border_strong: egui::Color32::from_rgb(0xcb, 0xd5, 0xe1),
    text: egui::Color32::from_rgb(0x0f, 0x17, 0x2a),
    text_med: egui::Color32::from_rgb(0x47, 0x55, 0x69),
    text_dim: egui::Color32::from_rgb(0x64, 0x74, 0x8b),
    accent: egui::Color32::from_rgb(0xb4, 0x53, 0x09),
    accent_hover: egui::Color32::from_rgb(0x92, 0x40, 0x0e),
    on_accent: egui::Color32::from_rgb(0xff, 0xff, 0xff),
    accent_soft: egui::Color32::from_rgb(0xfe, 0xf3, 0xc7),
    // The light `DESIGN.md` error `#ba1a1a`: `#dc2626` reads 4.41:1 on the panel.
    danger: egui::Color32::from_rgb(0xba, 0x1a, 0x1a),
    dark: false,
};

/// The palette of the current frame. `settings.theme` chooses the theme, egui applies it.
pub(crate) fn theme(ui: &egui::Ui) -> Theme {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}

/// The accent: exactly "selected", "confident tag", "keep", a progress step.
pub(crate) fn accent(ui: &egui::Ui) -> egui::Color32 {
    ui.visuals().selection.stroke.color
}

/// Secondary text and service captions.
pub(crate) fn dim(ui: &egui::Ui) -> egui::Color32 {
    ui.visuals().widgets.noninteractive.fg_stroke.color
}


/// The background of a selected item: the accent with transparency, not a solid fill.
pub(crate) fn selected_fill(ui: &egui::Ui) -> egui::Color32 {
    theme(ui).accent_soft
}


/// The mock-up radii (Tailwind in the drawn screens): `rounded` = 4 — buttons, chips,
/// badges; `rounded-md` = 6 — navigation items, menus; `rounded-lg` = 8 — tile cards,
/// search fields, dialogs. The prose of `DESIGN.md` about 0 px loses to the drawn screens —
/// the same way as in the palette (ADR 0044).
pub(crate) const RADIUS_CTRL: f32 = 4.0;
pub(crate) const RADIUS_ITEM: f32 = 6.0;
pub(crate) const RADIUS_CARD: f32 = 8.0;


// Scrolling (M22.2b). Below is the only place its profile is set: the wheel, the touchpad
// and the coast after the fingers lift. No `ScrollArea` sets values of its own.
/// One wheel notch — a third of the default window height (840 px): 280 px.
pub(crate) const WHEEL_NOTCH_PTS: f32 = 280.0;
/// The touchpad coast: the time constant of the speed decay, s (the distance = v·τ).
pub(crate) const COAST_DECAY_S: f32 = 0.35;
/// A short coast does not start: an accidental touch must not move the grid.
pub(crate) const COAST_STOP_PTS: f32 = 6.0;
/// The pause without touchpad events after which the gesture counts as over, s.
pub(crate) const GESTURE_END_S: f64 = 0.08;
/// Smoothing of the gesture speed estimate: the time constant, s.
pub(crate) const VEL_SMOOTH_S: f32 = 0.05;


/// The GitHub theme of egui is not used: the palette is entirely ours (M22).
/// `dark` is switched only through `ThemeMode` in the settings, not from here.
pub(crate) fn style(ctx: &egui::Context) {
    apply_theme(ctx, db::ThemeMode::Dark);
}

/// Apply the palette and the rhythm (docs/UI.md § Layout). Zero radius, 1 px lines, no
/// shadows: depth is given by the tone step alone.
pub(crate) fn apply_theme(ctx: &egui::Context, mode: db::ThemeMode) {
    ctx.set_theme(match mode {
        db::ThemeMode::Dark => egui::ThemePreference::Dark,
        db::ThemeMode::Light => egui::ThemePreference::Light,
        db::ThemeMode::System => egui::ThemePreference::System,
    });
    let p = if ctx.theme() == egui::Theme::Light { LIGHT } else { DARK };
    let line = |c| egui::Stroke::new(1.0, c);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.spacing.interact_size = egui::vec2(32.0, 26.0);
        s.spacing.menu_margin = egui::Margin::same(6);
        s.spacing.indent = 16.0;
        s.spacing.slider_width = 120.0;
        s.visuals.dark_mode = p.dark;
        s.visuals.override_text_color = Some(p.text);
        s.visuals.weak_text_color = Some(p.text_med);
        s.visuals.panel_fill = p.panel;
        s.visuals.window_fill = p.card;
        // The input field of the light theme is white on a grey canvas; in the dark one it is the canvas.
        s.visuals.extreme_bg_color = if p.dark { p.canvas } else { p.card };
        s.visuals.error_fg_color = p.danger;
        s.visuals.warn_fg_color = p.accent_hover;
        s.visuals.faint_bg_color = p.card;
        s.visuals.code_bg_color = p.canvas;
        s.visuals.window_stroke = line(p.border_strong);
        s.visuals.hyperlink_color = p.accent;
        s.visuals.selection.bg_fill = p.accent_soft;
        s.visuals.selection.stroke = line(p.accent);
        let ctrl = egui::CornerRadius::same(RADIUS_CTRL as u8);
        s.visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_CARD as u8);
        s.visuals.menu_corner_radius = egui::CornerRadius::same(RADIUS_ITEM as u8);
        s.visuals.widgets.noninteractive.corner_radius = ctrl;
        s.visuals.widgets.inactive.corner_radius = ctrl;
        s.visuals.widgets.hovered.corner_radius = ctrl;
        s.visuals.widgets.active.corner_radius = ctrl;
        s.visuals.widgets.open.corner_radius = ctrl;
        s.visuals.widgets.noninteractive.bg_fill = p.panel;
        s.visuals.widgets.noninteractive.weak_bg_fill = p.panel;
        s.visuals.widgets.noninteractive.bg_stroke = line(p.border);
        s.visuals.widgets.noninteractive.fg_stroke = line(p.text_med);
        s.visuals.widgets.inactive.bg_fill = p.field;
        s.visuals.widgets.inactive.weak_bg_fill = p.card;
        s.visuals.widgets.inactive.bg_stroke = line(p.border_strong);
        s.visuals.widgets.inactive.fg_stroke = line(p.text);
        s.visuals.widgets.hovered.bg_fill = p.field;
        s.visuals.widgets.hovered.weak_bg_fill = p.field;
        s.visuals.widgets.hovered.bg_stroke = line(p.accent);
        s.visuals.widgets.hovered.fg_stroke = line(p.text);
        s.visuals.widgets.active.bg_fill = p.accent_soft;
        s.visuals.widgets.active.weak_bg_fill = p.accent_soft;
        s.visuals.widgets.active.bg_stroke = line(p.accent);
        s.visuals.widgets.active.fg_stroke = line(p.text);
        s.visuals.widgets.open.bg_fill = p.card;
        s.visuals.widgets.open.weak_bg_fill = p.card;
        s.visuals.widgets.open.bg_stroke = line(p.border_strong);
        s.visuals.widgets.open.fg_stroke = line(p.text);
        s.visuals.window_shadow = egui::Shadow::NONE;
        s.visuals.popup_shadow = egui::Shadow::NONE;
        // The font size scale of the mock-up: 10 — a service caps caption, 11 — mono numbers,
        // 12 — body, 13 — dense text, 14 — subheading, 18 — a view heading.
        use egui::{FontFamily::Proportional, FontId, TextStyle};
        s.text_styles.insert(TextStyle::Heading, FontId::new(18.0, Proportional));
        s.text_styles.insert(TextStyle::Body, FontId::new(13.0, Proportional));
        s.text_styles.insert(TextStyle::Button, FontId::new(13.0, Proportional));
        s.text_styles.insert(TextStyle::Small, FontId::new(11.0, Proportional));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::new(11.0, egui::FontFamily::Monospace));
        // Scrolling (M22.2b): a jump to an element (a month, a file, the focus) is fast and without a
        // jerk; the touchpad coast is one decay profile for every area.
        s.scroll_animation.points_per_second = 2400.0;
        s.scroll_animation.duration = egui::Rangef::new(0.10, 0.30);
        s.spacing.scroll.kinetic.decay_time = COAST_DECAY_S;
        s.spacing.scroll.kinetic.stop_distance = 0.5;
    });
    // A wheel notch: winit gives `Line`, egui multiplies it by this number.
    ctx.options_mut(|o| o.input_options.line_scroll_speed = WHEEL_NOTCH_PTS);
}


/// Scrolling with the wheel and the touchpad (M22.2b).
///
/// The wheel: one notch is `WHEEL_NOTCH_PTS` (egui converts `Line` into points itself, one
/// profile for the whole window). The touchpad: on Linux and Windows winit does not say what
/// scrolls (`MouseWheelSource::Unknown`), so egui gives neither inertia nor "rubber banding" —
/// the gesture arrives one to one and breaks off when the fingers lift. Here it is carried
/// through: the speed of the last events is kept, and after the pause the gesture continues
/// as a coast decaying with `COAST_DECAY_S` until the distance drops below `COAST_STOP_PTS`.
/// A new event (in either direction) cancels the coast — without a jump.
#[derive(Default)]
pub(crate) struct Scroll {
    /// The gesture speed, points/s.
    vel: egui::Vec2,
    /// The time of the last touchpad event, s (the egui clock).
    last_event: f64,
    /// Fingers on the touchpad: the gesture is going.
    touched: bool,
    /// The gesture is over, the coast is running: while `true`, the next frame is needed.
    pub(crate) coasting: bool,
}

impl Scroll {
    /// The frame events → the addition to the scroll of this frame. Returns `true` if the coast
    /// is still running and the next frame is needed (at rest no frames are requested).
    pub(crate) fn pump(&mut self, ctx: &egui::Context) -> bool {
        let mut gesture = egui::Vec2::ZERO;
        let mut wheel = false;
        // Ctrl/Cmd + scroll is a zoom (a scale gesture), not a touchpad gesture: no coast is
        // needed after it.
        let zoom_modifier = ctx.options(|o| o.input_options.zoom_modifier);
        let (time, dt) = ctx.input(|i| {
            let zooming = i.modifiers.matches_any(zoom_modifier);
            for e in &i.events {
                if let egui::Event::MouseWheel {
                    unit, delta, source, ..
                } = e
                {
                    // Exact (pixel) deltas without a source — a touchpad or a high-resolution wheel; line
                    // deltas — an ordinary wheel.
                    if !zooming
                        && *unit == egui::MouseWheelUnit::Point
                        && *source == egui::MouseWheelSource::Unknown
                    {
                        gesture += *delta;
                    } else {
                        wheel = true;
                    }
                }
            }
            (i.time, i.stable_dt.clamp(1.0 / 240.0, 0.1))
        });

        if gesture != egui::Vec2::ZERO {
            // Fingers on the touchpad: the frame goes one to one with the gesture, the coast is off.
            let a = 1.0 - (-dt / VEL_SMOOTH_S).exp();
            self.vel = self.vel * (1.0 - a) + gesture / dt * a;
            self.last_event = time;
            self.touched = true;
            self.coasting = false;
        } else if wheel {
            // The wheel steps on its own (egui smooths the notch); the touchpad coast is cancelled.
            self.touched = false;
            self.coasting = false;
            self.vel = egui::Vec2::ZERO;
        } else if self.touched && time - self.last_event > GESTURE_END_S {
            // The fingers lifted: the speed fades out over the pause and turns into a coast.
            self.touched = false;
            self.vel *= (-(time - self.last_event) as f32 / COAST_DECAY_S).exp();
            self.coasting = self.vel.length() * COAST_DECAY_S >= COAST_STOP_PTS;
            if !self.coasting {
                self.vel = egui::Vec2::ZERO;
            }
        }

        if !self.coasting {
            return false;
        }
        ctx.input_mut(|i| i.smooth_scroll_delta += self.vel * dt);
        self.vel *= (-dt / COAST_DECAY_S).exp();
        if self.vel.length() * COAST_DECAY_S < COAST_STOP_PTS {
            self.vel = egui::Vec2::ZERO;
            self.coasting = false;
        }
        self.coasting
    }
}
