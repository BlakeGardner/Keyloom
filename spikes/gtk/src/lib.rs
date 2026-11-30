//! A spike of one Keyloom screen on GTK 4, libadwaita, and Relm4: the
//! keyboard deck, drawn from Keyloom's own key model, and an editor
//! that remaps a key.
//!
//! The key model is not copied: the modules below are Keyloom's source
//! files, compiled into this crate unchanged, which is itself part of
//! what the spike checks (they have no toolkit in them).

#[allow(dead_code)]
#[path = "../../../src/keyboard.rs"]
pub mod keyboard;
#[allow(dead_code)]
#[path = "../../../src/known.rs"]
pub mod known;
#[allow(dead_code)]
#[path = "../../../src/model.rs"]
pub mod model;
/// What the borrowed modules' own unit tests lean on.
#[cfg(test)]
#[path = "../../../src/testing.rs"]
mod testing;

pub mod ui;

pub mod editor;
pub mod screen;
pub mod style;
