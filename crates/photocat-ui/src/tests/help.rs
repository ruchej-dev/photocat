//! The help card and the tour of the key functions (M41): the words in both languages, the way in
//! from the top bar and the promise that the tour gives the view back when it ends.

use super::*;
use crate::app::TourAnchor;

/// The help card speaks the language of the window (M41).
#[test]
fn english_and_russian_speak_the_help_card() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-help.db"));
    app.settings.lang = i18n::Lang::En;
    app.open_help();
    let ctx = egui::Context::default();
    // A modal knows its size on the second frame.
    let _ = window_frame(&mut app, &ctx);
    let en = window_frame(&mut app, &ctx);
    for want in [
        "Help",
        "Help topics",
        "Getting started",
        "Take the tour",
        "Connect a folder with the “+” of the working catalog",
    ] {
        assert!(
            en.iter().any(|t| t.contains(want)),
            "missing “{want}” in the help card: {en:?}"
        );
    }
    // The card is a dialog, not a screen: it fits the smallest window with its margins, and a
    // long section scrolls its own body.
    assert_dialog_fits(&mut app, egui::vec2(700.0, 600.0), "help", App::help_modal);
    app.settings.lang = i18n::Lang::Ru;
    let _ = window_frame(&mut app, &ctx);
    let ru = window_frame(&mut app, &ctx);
    for want in ["Справка", "Разделы справки", "Начало работы", "Пройти тур"] {
        assert!(
            ru.iter().any(|t| t.contains(want)),
            "missing “{want}” in the Russian help card: {ru:?}"
        );
    }
    app.help_open = false;
}

/// The "Help" target of the top bar opens the card, and the card's primary button starts the tour.
#[test]
fn help_in_the_top_bar_opens_the_card_and_the_tour() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-help-open.db"));
    app.settings.lang = i18n::Lang::En;
    let ctx = egui::Context::default();
    let targets = targets_at(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let help = targets
        .iter()
        .find(|(text, _)| text == "Help")
        .map(|(_, rect)| *rect)
        .expect("the top bar has no Help target");
    click_at(&mut app, &ctx, help.center());
    assert!(app.help_open, "the Help target opens nothing");
    // The card's own primary action starts the tour and closes the card.
    let _ = window_frame(&mut app, &ctx);
    let targets = targets_at(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let tour = targets
        .iter()
        .find(|(text, _)| text == "Take the tour")
        .map(|(_, rect)| *rect)
        .expect("the help card has no tour target");
    click_at(&mut app, &ctx, tour.center());
    assert!(app.tour.is_some(), "the tour button starts nothing");
    assert!(!app.help_open, "the help card stays over the tour");
    app.end_tour();
}

/// The tour starts at the first step, points at the controls of the frame, moves with "Next" and
/// gives back the view it was opened from (M41).
#[test]
fn the_tour_walks_the_steps_and_gives_the_view_back() {
    let mut app = App::new(std::path::PathBuf::from("/tmp/photocat-test-tour.db"));
    app.settings.lang = i18n::Lang::En;
    app.view = View::Dupes;
    app.start_tour();
    assert!(app.tour.is_some(), "the tour did not start");
    assert_eq!(app.view, View::Grid, "the first step does not show the grid");
    let ctx = egui::Context::default();
    let _ = window_frame(&mut app, &ctx);
    let texts = window_frame(&mut app, &ctx);
    for want in [
        "Welcome to photocat",
        "Step 1 of 11",
        "Next",
        "Skip the tour",
    ] {
        assert!(
            texts.iter().any(|t| t.contains(want)),
            "missing “{want}” in the tour: {texts:?}"
        );
    }
    assert!(
        app.tour_rects
            .iter()
            .any(|(anchor, _)| *anchor == TourAnchor::Brand),
        "the tour did not record the target of the first step"
    );
    let targets = targets_at(&mut app, &ctx, egui::vec2(1240.0, 840.0));
    let next = targets
        .iter()
        .find(|(text, _)| text == "Next")
        .map(|(_, rect)| *rect)
        .expect("the tour has no Next target");
    click_at(&mut app, &ctx, next.center());
    assert_eq!(
        app.tour.map(|tour| tour.step),
        Some(1),
        "Next does not move the tour"
    );
    // Every remaining step, then the view of the start comes back.
    for _ in 0..TourStep::ALL.len() {
        if app.tour.is_none() {
            break;
        }
        app.tour_next();
    }
    assert!(app.tour.is_none(), "the tour never ends");
    assert_eq!(app.view, View::Dupes, "the tour lost the view it started from");
}
