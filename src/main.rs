//! Keyloom: a visual keyboard remapping application for Linux.
//!
//! The interface is drawn with GPUI and GPUI Kit (`shell`), and is a
//! feature of the build, `gpui`, which is on by default. Everything
//! else names no toolkit, and building without the feature
//! (`cargo check --no-default-features`) is how that is kept true.

// Without the interface much of the logic has no caller.
#![cfg_attr(not(feature = "gpui"), allow(dead_code, unused_imports))]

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
#[cfg(feature = "gpui")]
mod shell;
mod stream;
mod systemd;
#[cfg(test)]
mod testing;
mod xremap;
mod zoom;

#[cfg(feature = "gpui")]
fn main() -> std::process::ExitCode {
    shell::run()
}

#[cfg(not(feature = "gpui"))]
fn main() -> std::process::ExitCode {
    eprintln!("keyloom: this build has no interface (it was built without `gpui`)");
    std::process::ExitCode::FAILURE
}
