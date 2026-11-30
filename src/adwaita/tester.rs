//! The tester's panels above the deck: the last key heard, the
//! modifiers held, and what the key becomes, with a notice when
//! remapping is holding the keyboard. It is `ui::tester` in
//! libadwaita's terms; the words are the application's
//! ([`App::tester_readout`]).

use relm4::adw::{self, prelude::*};
use relm4::gtk;

use super::set_class;
use crate::app::{App, View};

/// A small heading over what follows it.
fn eyebrow(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label", "caption-heading"])
        .xalign(0.0)
        .build()
}

/// A panel: a card with room inside.
fn panel(content: &impl IsA<gtk::Widget>) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.add_css_class("card");
    panel.add_css_class("tester-panel");
    panel.append(content);
    panel
}

pub struct Tester {
    root: gtk::Box,
    notice: adw::Banner,
    cap: gtk::Label,
    title: gtk::Label,
    code: gtk::Label,
    device: gtk::Label,
    modifiers: [gtk::Label; 4],
    output: gtk::Label,
    output_note: gtk::Label,
}

impl Tester {
    pub fn new() -> Self {
        let notice = adw::Banner::new("");

        // The last key: a big cap, then its name, code, and keyboard.
        let cap = gtk::Label::builder()
            .css_classes(["tester-cap"])
            .width_request(64)
            .height_request(64)
            .valign(gtk::Align::Center)
            .build();
        let title = gtk::Label::builder()
            .css_classes(["title-4"])
            .xalign(0.0)
            .build();
        let code = gtk::Label::builder()
            .css_classes(["dim-label", "caption", "monospace"])
            .xalign(0.0)
            .build();
        let device = gtk::Label::builder()
            .css_classes(["dim-label", "caption"])
            .xalign(0.0)
            .build();
        let words = gtk::Box::new(gtk::Orientation::Vertical, 5);
        words.set_valign(gtk::Align::Center);
        words.append(&title);
        words.append(&code);
        words.append(&device);
        let key = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        key.append(&cap);
        key.append(&words);
        let key = panel(&key);
        key.set_hexpand(true);

        // Which modifiers are held.
        let modifiers =
            [(); 4].map(|()| gtk::Label::builder().css_classes(["modifier-chip"]).build());
        let chips = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        for chip in &modifiers {
            chips.append(chip);
        }
        let held = gtk::Box::new(gtk::Orientation::Vertical, 9);
        held.append(&eyebrow("Modifiers"));
        held.append(&chips);
        let held = panel(&held);

        // What the last key becomes under the profile in use.
        let output = gtk::Label::builder()
            .css_classes(["title-3", "tester-output"])
            .xalign(0.0)
            .build();
        let output_note = gtk::Label::builder()
            .css_classes(["dim-label", "caption"])
            .xalign(0.0)
            .build();
        let becomes = gtk::Box::new(gtk::Orientation::Vertical, 8);
        becomes.append(&eyebrow("Becomes"));
        becomes.append(&output);
        becomes.append(&output_note);
        let becomes = panel(&becomes);
        becomes.set_width_request(210);

        let panels = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        panels.set_margin_top(14);
        panels.set_margin_start(24);
        panels.set_margin_end(24);
        panels.append(&key);
        panels.append(&held);
        panels.append(&becomes);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&notice);
        root.append(&panels);
        Self {
            root,
            notice,
            cap,
            title,
            code,
            device,
            modifiers,
            output,
            output_note,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Bring the panels in line with `app`.
    pub fn refresh(&self, app: &App) {
        self.root.set_visible(app.view == View::Tester);
        if app.view != View::Tester {
            return;
        }
        let readout = app.tester_readout();
        // Nothing is shown once remapping is off: no keyboard is held,
        // and the header's status already says so.
        self.notice.set_revealed(readout.notice.is_some());
        if let Some((title, detail)) = &readout.notice {
            self.notice.set_title(&format!("{title}: {detail}"));
        }
        self.cap.set_label(&readout.cap);
        set_class(&self.cap, "heard", readout.heard);
        self.title.set_label(&readout.title);
        self.code.set_label(&readout.code);
        self.device.set_label(&readout.device);
        for (chip, (name, held)) in self.modifiers.iter().zip(readout.modifiers) {
            chip.set_label(name);
            set_class(chip, "held", held);
        }
        self.output.set_label(&readout.output);
        set_class(&self.output, "remapped", readout.remapped);
        self.output_note.set_label(&readout.output_note);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use relm4::gtk::{self, prelude::*};

    use super::super::testing::Driver;
    use crate::app::Message;
    use crate::monitor;

    /// A key going down on a keyboard, as the watcher would report it.
    fn pressed(code: evdev::KeyCode) -> Message {
        Message::Monitor(monitor::Event::Key {
            device: PathBuf::from("/dev/input/test"),
            event: monitor::KeyEvent::Pressed(code.0),
        })
    }

    #[gtk::test]
    fn the_tester_waits_for_a_key() {
        let driver = Driver::start();

        driver.press("Tester");

        driver.expect_shown(&[
            "—",
            "Press any key",
            "Listening to All keyboards",
            "The tester works before you make a single mapping.",
            "Modifiers",
            "Becomes",
            "output appears here",
        ]);
    }

    #[gtk::test]
    fn the_tester_says_what_a_key_is_and_becomes() {
        let driver = Driver::start();
        driver.press("Tester");

        driver.deliver(pressed(evdev::KeyCode::KEY_CAPSLOCK));

        driver.expect_shown(&["Caps Lock", "CapsLock", "no mapping — passes through"]);
        assert!(!driver.shows("Press any key"));
        let lit = driver
            .caps()
            .iter()
            .filter(|cap| cap.has_css_class("pressed"))
            .count();
        assert_eq!(lit, 1, "the key lights up on the deck");
    }

    #[gtk::test]
    fn the_tester_shows_a_remap() {
        let driver = Driver::start();
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        driver.wait_for(|driver| driver.app().selected.is_none());
        driver.press("Tester");

        driver.deliver(pressed(evdev::KeyCode::KEY_CAPSLOCK));

        driver.expect_shown(&["Escape", "remapped in Default"]);
    }

    /// The panels are the tester's alone.
    #[gtk::test]
    fn the_keyboard_view_has_no_tester_panels() {
        let driver = Driver::start();

        assert!(!driver.shows("Becomes"));
        assert!(!driver.shows("Modifiers"));
    }

    /// Not a check: a picture of the tester for a person to judge.
    #[gtk::test]
    fn screenshot_the_tester() {
        let driver = Driver::start();
        driver.press("Tester");
        driver.deliver(pressed(evdev::KeyCode::KEY_LEFTSHIFT));
        driver.deliver(pressed(evdev::KeyCode::KEY_A));
        driver.capture("tester");
    }
}
