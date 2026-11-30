//! Runs the spike's one screen as an application.

use keyloom_gtk_spike::screen::Screen;
use relm4::RelmApp;

fn main() {
    RelmApp::new("io.github.blakegardner.Keyloom.GtkSpike").run::<Screen>(());
}
