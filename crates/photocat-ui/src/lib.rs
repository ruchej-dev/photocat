//! The interface layer (ADR 0055): the palette, the drawn icons, the widgets, the frame metrics
//! and the screens themselves.
//!
//! The layer is the only one that knows `egui` (AGENTS.md §3): everything below it returns data and
//! reports, and never a `Rect`.

pub mod actions;
pub mod app;
pub mod buttons;
pub mod content;
pub mod frame;
pub mod icon;
pub mod image;
pub mod model;
mod model_help;
pub mod screens;
pub mod shell;
mod shots;
pub mod text;
pub mod theme;
#[cfg(test)]
mod tests;
pub mod widgets;
pub mod window;
