//! Keyloom: a visual keyboard remapping application for Linux.
//!
//! The interface is drawn with GTK 4 and libadwaita (`adwaita`), and
//! is a feature of the build, `gtk`, which is on by default.
//! Everything else names no toolkit, and building without the feature
//! (`cargo check --no-default-features`) is how that is kept true.

// Without the interface much of the logic has no caller.
#![cfg_attr(not(feature = "gtk"), allow(dead_code, unused_imports))]

#[cfg(feature = "gtk")]
mod adwaita;
mod app;
mod apps;
mod config;
mod file_store;
mod install;
mod journal;
mod keyboard;
mod known;
mod model;
mod monitor;
mod removal;
mod service;
mod session;
mod setup;
mod stream;
mod systemd;
#[cfg(test)]
mod testing;
mod xremap;
mod zoom;

#[cfg(feature = "gtk")]
fn main() -> std::process::ExitCode {
    adwaita::run()
}

#[cfg(not(feature = "gtk"))]
fn main() -> std::process::ExitCode {
    eprintln!("keyloom: this build has no interface (it was built without `gtk`)");
    std::process::ExitCode::FAILURE
}
