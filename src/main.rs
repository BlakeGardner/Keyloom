//! Keyloom: a visual keyboard remapping application for Linux.
//!
//! The interface is a feature of the build. `cosmic`, the default,
//! draws it with libcosmic (`app::shell`, `ui`); `gtk` draws it with
//! GTK 4 and libadwaita (`adwaita`), is still being built, and wins
//! when both are on. Everything else names no toolkit, and building
//! with neither (`cargo check --no-default-features`) is how that is
//! kept true.

// Without the libcosmic interface much of the logic has no caller yet.
#![cfg_attr(not(feature = "cosmic"), allow(dead_code, unused_imports))]

#[cfg(feature = "gtk")]
mod adwaita;
mod app;
mod apps;
mod config;
#[cfg(feature = "cosmic")]
mod cosmic_store;
// The store the GTK interface keeps its settings in.
#[cfg(any(feature = "gtk", test))]
mod file_store;
#[cfg(feature = "cosmic")]
mod icons;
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
#[cfg(feature = "cosmic")]
mod ui;
mod xremap;
mod zoom;

#[cfg(feature = "gtk")]
fn main() -> std::process::ExitCode {
    adwaita::run()
}

#[cfg(all(feature = "cosmic", not(feature = "gtk")))]
fn main() -> cosmic::iced::Result {
    app::run()
}

#[cfg(not(any(feature = "cosmic", feature = "gtk")))]
fn main() -> std::process::ExitCode {
    eprintln!(
        "keyloom: this build has no interface (it was built with neither `cosmic` nor `gtk`)"
    );
    std::process::ExitCode::FAILURE
}
