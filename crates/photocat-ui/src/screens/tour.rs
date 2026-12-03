//! The tour of the key functions (M41): eleven short steps, each pointing at a control the frame
//! has just drawn. The tour changes the view behind the card so the function is visible, and gives
//! the view back when it ends.
//!
//! The rects come from the drawing itself (`App::note_tour`), never from a guess about the layout:
//! a narrow window, a translated word or a pass row moves a control, and the spotlight follows.

use photocat_core::i18n::{self, t};
use crate::app::{App, Tour, TourAnchor, TourStep};
use crate::buttons::{word_button, WordButton};
use crate::icon::Icon;
use crate::theme::{dim, theme, RADIUS_CARD, RADIUS_ITEM};
use crate::widgets::hairline;

impl App {
    /// The "Take the tour" press: the card closes, the first view opens and the overlay starts.
    pub(crate) fn start_tour(&mut self) {
        if self.tour.is_some() {
            return;
        }
        self.help_open = false;
        self.tour = Some(Tour {
            step: 0,
            return_view: self.view,
        });
        self.view = TourStep::ALL[0].view();
    }

    pub(crate) fn end_tour(&mut self) {
        let Some(tour) = self.tour.take() else {
            return;
        };
        self.view = tour.return_view;
        self.status = t(self.settings.lang, "The tour is over — Help opens it again.").into();
    }

    pub(crate) fn tour_next(&mut self) {
        let Some(tour) = &mut self.tour else {
            return;
        };
        if tour.step + 1 >= TourStep::ALL.len() {
            self.end_tour();
            return;
        }
        tour.step += 1;
        self.view = TourStep::ALL[tour.step].view();
    }

    pub(crate) fn tour_back(&mut self) {
        let Some(tour) = &mut self.tour else {
            return;
        };
        if tour.step == 0 {
            return;
        }
        tour.step -= 1;
        self.view = TourStep::ALL[tour.step].view();
    }

    /// The rect a widget recorded while this frame was drawn: the tour never points at a place the
    /// control is not in.
    pub(crate) fn note_tour(&mut self, anchor: TourAnchor, rect: egui::Rect) {
        if rect.width() > 0.5 && rect.height() > 0.5 {
            self.tour_rects.push((anchor, rect));
        }
    }

    fn tour_rect(&self, anchor: TourAnchor) -> Option<egui::Rect> {
        self.tour_rects
            .iter()
            .rev()
            .find(|(a, _)| *a == anchor)
            .map(|(_, rect)| *rect)
    }

    /// The overlay: a scrim with the target control left bright, the card next to it and the four
    /// ways out — Next, Back, Skip and Esc.
    pub(crate) fn tour_overlay(&mut self, ctx: &egui::Context) {
        let Some(tour) = self.tour else {
            return;
        };
        let step = TourStep::ALL[tour.step.min(TourStep::ALL.len() - 1)];
        if self.view != step.view() {
            self.view = step.view();
        }
        let lang = self.settings.lang;
        let screen = ctx.content_rect();
        let anchor = self
            .tour_rect(step.anchor())
            .map(|rect| rect.intersect(screen))
            .filter(|rect| rect.width() > 1.0 && rect.height() > 1.0);
        // A rough height is enough to choose the side; the card itself is laid out by egui.
        let width = 390.0f32.min(screen.width() - 48.0);
        let card = place_card(screen, anchor, egui::vec2(width, 300.0));
        let mut next = false;
        let mut back = false;
        let mut skip = false;
        egui::Area::new(egui::Id::unique("photocat-tour"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                // The layer under the card takes the click: the grid behind the tour does not
                // react while the tour explains it.
                let _scrim = ui.allocate_rect(screen, egui::Sense::click());
                paint_scrim(ui, screen, anchor);
                ui.scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                    let th = theme(ui);
                    egui::Frame::new()
                        .fill(th.card)
                        .stroke(egui::Stroke::new(1.0, th.accent))
                        .corner_radius(egui::CornerRadius::same(RADIUS_CARD as u8))
                        .inner_margin(egui::Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_max_width(card.width() - 32.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(step.title(lang)).size(14.0).strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if word_button(
                                            ui,
                                            Icon::Close,
                                            t(lang, "Skip the tour"),
                                        )
                                        .clicked()
                                        {
                                            skip = true;
                                        }
                                    },
                                );
                            });
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(step.body(lang)).size(12.0),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);
                            hairline(ui);
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(i18n::fill(
                                        lang,
                                        "Step {} of {}",
                                        &[
                                            (tour.step + 1).to_string(),
                                            TourStep::ALL.len().to_string(),
                                        ],
                                    ))
                                    .size(11.0)
                                    .color(dim(ui)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let last = tour.step + 1 == TourStep::ALL.len();
                                        let (icon, word) = if last {
                                            (Icon::Check, t(lang, "Finish"))
                                        } else {
                                            (Icon::ChevronRight, t(lang, "Next"))
                                        };
                                        if ui.add(WordButton::primary(icon, word)).clicked() {
                                            next = true;
                                        }
                                        if tour.step > 0
                                            && word_button(ui, Icon::ArrowBack, t(lang, "Back"))
                                                .clicked()
                                        {
                                            back = true;
                                        }
                                    },
                                );
                            });
                        });
                });
            });
        let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let left = ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft));
        let right = ctx.input(|i| i.key_pressed(egui::Key::ArrowRight));
        if skip || esc {
            self.end_tour();
        } else if next || right {
            self.tour_next();
        } else if back || left {
            self.tour_back();
        }
    }
}

/// The scrim: everything except the target is darkened, so the control stands alone. Without an
/// anchor the whole window is dimmed and the card is the only thing to read.
fn paint_scrim(ui: &egui::Ui, screen: egui::Rect, anchor: Option<egui::Rect>) {
    let th = theme(ui);
    let scrim = egui::Color32::from_black_alpha(if th.dark { 185 } else { 135 });
    let p = ui.painter();
    let Some(a) = anchor else {
        p.rect_filled(screen, 0.0, scrim);
        return;
    };
    let parts = [
        egui::Rect::from_min_max(screen.min, egui::pos2(screen.right(), a.top())),
        egui::Rect::from_min_max(egui::pos2(screen.left(), a.bottom()), screen.max),
        egui::Rect::from_min_max(egui::pos2(screen.left(), a.top()), egui::pos2(a.left(), a.bottom())),
        egui::Rect::from_min_max(egui::pos2(a.right(), a.top()), egui::pos2(screen.right(), a.bottom())),
    ];
    for part in parts {
        let part = part.intersect(screen);
        if part.width() > 0.5 && part.height() > 0.5 {
            p.rect_filled(part, 0.0, scrim);
        }
    }
    p.rect_stroke(
        a.expand(3.0),
        egui::CornerRadius::same(RADIUS_ITEM as u8),
        egui::Stroke::new(2.0, th.accent),
        egui::StrokeKind::Outside,
    );
}

/// Where the card goes: right of the target, left of it, under it or over it, always inside the
/// window. The target itself stays uncovered.
fn place_card(screen: egui::Rect, anchor: Option<egui::Rect>, size: egui::Vec2) -> egui::Rect {
    const MARGIN: f32 = 16.0;
    const GAP: f32 = 16.0;
    let (x, y) = match anchor {
        Some(a) if a.right() + GAP + size.x <= screen.right() - MARGIN => (a.right() + GAP, a.top()),
        Some(a) if a.left() - GAP - size.x >= screen.left() + MARGIN => {
            (a.left() - GAP - size.x, a.top())
        }
        Some(a) if a.bottom() + GAP + size.y <= screen.bottom() - MARGIN => {
            (a.center().x - size.x * 0.5, a.bottom() + GAP)
        }
        Some(a) => (a.center().x - size.x * 0.5, a.top() - GAP - size.y),
        None => (screen.center().x - size.x * 0.5, screen.center().y - size.y * 0.5),
    };
    let x = x.clamp(screen.left() + MARGIN, screen.right() - MARGIN - size.x);
    let y = y.clamp(screen.top() + MARGIN, screen.bottom() - MARGIN - size.y);
    egui::Rect::from_min_size(egui::pos2(x, y), size)
}
