//! The header bar: the profile picker, the Keyboard / Tester /
//! Shortcuts switcher, the remapping status, and the main menu. It is
//! `ui::header` and its two popups in libadwaita's terms.

use relm4::ComponentSender;
use relm4::adw;
use relm4::gtk::{self, prelude::*};

use super::{Input, Shell, Typing, menu_item, popover, sends, set_class, sync_popover};
use crate::app::{App, Message, NameField, Popover, Tone, View};
use crate::zoom::Step;

/// What the profile picker's rows were last built for.
#[derive(PartialEq, Eq)]
struct Listed {
    /// Each profile's id, name, and summary.
    profiles: Vec<(String, String, String)>,
    active: String,
    renaming: bool,
    /// The tester only switches profiles.
    managing: bool,
}

pub struct Header {
    bar: adw::HeaderBar,
    profile_name: gtk::Label,
    profiles: gtk::Popover,
    profile_rows: gtk::Box,
    listed: Option<Listed>,
    /// The field the active profile's row becomes while it is renamed.
    rename: Option<(gtk::Entry, Typing)>,
    tabs: [(View, gtk::ToggleButton); 3],
    status: gtk::Button,
    status_dot: gtk::Label,
    status_label: gtk::Label,
    menu: gtk::Popover,
    zoom: gtk::Box,
    zoom_steps: [(Step, gtk::Button); 3],
    trouble: gtk::Button,
    tools: gtk::Box,
    /// Whether the tools were listed, and how many, to list them again
    /// only when that changes.
    tools_listed: Option<usize>,
}

impl Header {
    #[allow(clippy::too_many_lines)]
    pub fn new(sender: &ComponentSender<Shell>) -> Self {
        // The profile picker.
        let (profiles, profile_rows) = popover(Popover::Profiles, sender);
        profile_rows.set_width_request(258);
        let profile_name = gtk::Label::new(None);
        let profile_button = gtk::MenuButton::builder()
            .child(&profile_name)
            .popover(&profiles)
            .always_show_arrow(true)
            .tooltip_text(
                "Each profile is its own set of remaps and shortcuts. \
                 Click to switch or manage profiles.",
            )
            .build();

        // Keyboard, Tester, Shortcuts.
        let switcher = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        switcher.add_css_class("linked");
        let tabs = [
            ("Keyboard", View::Keyboard),
            ("Tester", View::Tester),
            ("Shortcuts", View::Shortcuts),
        ]
        .map(|(label, view)| {
            let tab = gtk::ToggleButton::builder()
                .label(label)
                .width_request(92)
                .build();
            sends(&tab, sender, Message::SetView(view));
            switcher.append(&tab);
            (view, tab)
        });

        // The remapping status. Changes apply on their own, so there
        // is no Apply control: the status itself pauses and starts
        // remapping.
        let status_dot = gtk::Label::builder()
            .label("●")
            .css_classes(["status-dot"])
            .build();
        let status_label = gtk::Label::new(None);
        let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        status_row.append(&status_dot);
        status_row.append(&status_label);
        let status = gtk::Button::builder().child(&status_row).build();
        let pressed = sender.clone();
        status.connect_clicked(move |_| pressed.input(Input::StatusPressed));

        // The main menu: how large the deck is drawn, then the actions.
        let (menu, items) = popover(Popover::Menu, sender);
        items.set_width_request(272);
        let zoom = gtk::Box::new(gtk::Orientation::Vertical, 4);
        zoom.add_css_class("zoom-row");
        let stepper = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let zoom_name = gtk::Label::builder()
            .label("Keyboard zoom")
            .xalign(0.0)
            .hexpand(true)
            .build();
        stepper.append(&zoom_name);
        let zoom_steps = [
            (Step::Out, "−", "Zoom out"),
            (Step::Reset, "", "Fit to the window"),
            (Step::In, "+", "Zoom in"),
        ]
        .map(|(step, label, tooltip)| {
            let button = gtk::Button::builder()
                .label(label)
                .tooltip_text(tooltip)
                .css_classes(["flat"])
                .build();
            sends(&button, sender, Message::Zoom(step));
            stepper.append(&button);
            (step, button)
        });
        let zoom_hint = gtk::Label::builder()
            .label("Ctrl+scroll on the keys, or Ctrl and + − 0")
            .css_classes(["dim-label", "caption"])
            .xalign(0.0)
            .build();
        zoom.append(&stepper);
        zoom.append(&zoom_hint);
        zoom.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        items.append(&zoom);

        let setup = menu_item("Set up remapping");
        sends(&setup, sender, Message::MenuShowSetup);
        items.append(&setup);
        let about = menu_item("About Keyloom");
        sends(&about, sender, Message::MenuAbout);
        items.append(&about);
        // The troubleshooting tools sit behind a quiet row at the
        // menu's foot, so everyday use never meets them.
        let trouble = menu_item("Troubleshooting");
        trouble.add_css_class("dim-label");
        sends(&trouble, sender, Message::MenuTroubleshooting);
        items.append(&trouble);
        let tools = gtk::Box::new(gtk::Orientation::Vertical, 2);
        tools.set_margin_start(12);
        items.append(&tools);

        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("Main Menu")
            .popover(&menu)
            .build();

        let bar = adw::HeaderBar::builder().title_widget(&switcher).build();
        bar.pack_start(&profile_button);
        bar.pack_end(&menu_button);
        bar.pack_end(&status);

        Self {
            bar,
            profile_name,
            profiles,
            profile_rows,
            listed: None,
            rename: None,
            tabs,
            status,
            status_dot,
            status_label,
            menu,
            zoom,
            zoom_steps,
            trouble,
            tools,
            tools_listed: None,
        }
    }

    pub fn widget(&self) -> &adw::HeaderBar {
        &self.bar
    }

    /// Put the cursor in the field renaming `field`, with what it
    /// holds selected, ready to be typed over.
    pub fn edit(&self, field: NameField) {
        if field == NameField::Profile
            && let Some((entry, _)) = &self.rename
        {
            entry.grab_focus();
            entry.select_region(0, -1);
        }
    }

    /// Bring the header in line with `app`.
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        self.profile_name.set_label(app.profile_name());
        for (view, tab) in &self.tabs {
            tab.set_active(app.view == *view);
        }

        let (tone, label) = app.remapping_status();
        self.status_label.set_label(label);
        for (class, when) in [
            ("running", Tone::Running),
            ("holding", Tone::Holding),
            ("failed", Tone::Failed),
            ("idle", Tone::Idle),
        ] {
            set_class(&self.status_dot, class, tone == when);
        }
        // With nothing a press would do, the status only informs: it
        // keeps its look and takes no presses.
        let press = app.remapping_press();
        self.status.set_can_target(press.is_some());
        self.status.set_focusable(press.is_some());
        self.status
            .set_tooltip_text(press.as_ref().map(|(_, hint)| *hint));

        self.list_profiles(app, sender);
        if let Some((entry, typing)) = &self.rename
            && let Some(name) = &app.rename
            && !typing.echoed(name)
            && entry.text() != *name
        {
            entry.set_text(name);
        }

        // The shortcuts page has no deck to zoom.
        self.zoom.set_visible(app.view != View::Shortcuts);
        let fit = app.fit_percent();
        for (step, button) in &self.zoom_steps {
            button.set_sensitive(app.zoom.can_step(*step, fit));
            if *step == Step::Reset {
                button.set_label(&app.zoom.label());
            }
        }
        let tools = app.troubleshooting_tools();
        let wanted = app.menu_troubleshooting.then_some(tools.len());
        if self.tools_listed != wanted {
            self.tools_listed = wanted;
            while let Some(child) = self.tools.first_child() {
                self.tools.remove(&child);
            }
            if app.menu_troubleshooting {
                for (name, message) in tools {
                    let tool = menu_item(name);
                    sends(&tool, sender, message);
                    self.tools.append(&tool);
                }
            }
        }
        set_class(&self.trouble, "open", app.menu_troubleshooting);

        sync_popover(&self.profiles, app.popover == Some(Popover::Profiles));
        sync_popover(&self.menu, app.popover == Some(Popover::Menu));
    }

    /// The profile picker's rows: the profiles, then renaming,
    /// duplicating, and making one. They are built again only when
    /// what they show changes, so a name being typed keeps its field.
    #[allow(clippy::too_many_lines)]
    fn list_profiles(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        let wanted = Listed {
            profiles: app
                .profiles
                .iter()
                .map(|profile| {
                    (
                        profile.id.clone(),
                        profile.name.clone(),
                        app.profile_summary(&profile.id),
                    )
                })
                .collect(),
            active: app.profile.clone(),
            renaming: app.rename.is_some(),
            managing: app.view != View::Tester,
        };
        if self.listed.as_ref() == Some(&wanted) {
            return;
        }

        let rows = &self.profile_rows;
        while let Some(child) = rows.first_child() {
            rows.remove(&child);
        }
        self.rename = None;
        let heading = gtk::Label::builder()
            .label("Your profiles")
            .css_classes(["dim-label", "caption-heading"])
            .xalign(0.0)
            .margin_start(10)
            .margin_top(4)
            .build();
        rows.append(&heading);

        for (id, name, summary) in &wanted.profiles {
            let active = *id == wanted.active;
            // While renaming, the active profile's row becomes a field.
            if active && let Some(renaming) = &app.rename {
                let entry = gtk::Entry::builder()
                    .text(renaming.as_str())
                    .placeholder_text("Profile name")
                    .build();
                let typing = Typing::default();
                let typed = sender.clone();
                let sent = typing.clone();
                entry.connect_changed(move |entry| {
                    let text = String::from(entry.text());
                    sent.sent(&text);
                    typed.input(Input::App(Message::RenameInput(text)));
                });
                let submitted = sender.clone();
                entry.connect_activate(move |_| {
                    submitted.input(Input::App(Message::RenameCommit));
                });
                rows.append(&entry);
                self.rename = Some((entry, typing));
                continue;
            }

            let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
            labels.set_hexpand(true);
            let title = gtk::Label::builder()
                .label(name.as_str())
                .css_classes(["heading"])
                .xalign(0.0)
                .build();
            let detail = gtk::Label::builder()
                .label(summary.as_str())
                .css_classes(["dim-label", "caption"])
                .xalign(0.0)
                .build();
            labels.append(&title);
            labels.append(&detail);
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            content.append(&labels);
            if active {
                content.append(&gtk::Image::from_icon_name("object-select-symbolic"));
            }
            let choose = gtk::Button::builder()
                .child(&content)
                .css_classes(["flat", "menu-item"])
                .hexpand(true)
                .build();
            sends(&choose, sender, Message::SelectProfile(id.clone()));

            let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
            row.append(&choose);
            // Inactive profiles can be deleted; the active one is
            // protected, so at least one profile always remains.
            if !active && wanted.managing {
                let delete = gtk::Button::builder()
                    .icon_name("user-trash-symbolic")
                    .tooltip_text(format!("Delete {name}"))
                    .css_classes(["flat"])
                    .valign(gtk::Align::Center)
                    .build();
                sends(&delete, sender, Message::DeleteProfile(id.clone()));
                row.append(&delete);
            }
            rows.append(&row);
        }

        if wanted.managing {
            rows.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            actions.set_homogeneous(true);
            actions.set_margin_top(4);
            let rename = gtk::Button::with_label(if wanted.renaming { "Cancel" } else { "Rename" });
            sends(&rename, sender, Message::RenameToggle);
            let duplicate = gtk::Button::with_label("Duplicate");
            sends(&duplicate, sender, Message::NewProfile { duplicate: true });
            let new = gtk::Button::builder()
                .label("New")
                .css_classes(["suggested-action"])
                .build();
            sends(&new, sender, Message::NewProfile { duplicate: false });
            actions.append(&rename);
            actions.append(&duplicate);
            actions.append(&new);
            rows.append(&actions);
        }
        self.listed = Some(wanted);
    }
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;
    use crate::service;

    fn service_is(status: service::Status) -> Message {
        Message::ServiceStatus(service::Snapshot::latest(status))
    }

    /// The name of a profile other than the one in use.
    fn another_profile(driver: &Driver) -> String {
        let app = driver.app();
        let other = app
            .profiles
            .iter()
            .find(|profile| profile.id != app.profile);
        other.expect("the starter profiles").name.clone()
    }

    #[gtk::test]
    fn the_header_names_the_profile_the_views_and_the_status() {
        let driver = Driver::start();

        driver.expect_shown(&[
            "Default",
            "Keyboard",
            "Tester",
            "Shortcuts",
            "Checking remapping…",
        ]);
    }

    #[gtk::test]
    fn the_views_are_switched_from_the_header() {
        let driver = Driver::start();

        driver.press("Shortcuts");
        assert_eq!(driver.app().view, View::Shortcuts);
        driver.expect_shown(&["No shortcut rules in this profile"]);
        assert!(!driver.shows("Esc"), "the shortcuts page has no deck");

        driver.press("Tester");
        assert_eq!(driver.app().view, View::Tester);
        driver.expect_shown(&["Esc"]);
    }

    #[gtk::test]
    fn the_status_pauses_and_resumes_remapping() {
        let driver = Driver::start();
        driver.deliver(service_is(service::Status::Active));
        driver.expect_shown(&["Remapping Enabled"]);

        driver.press("Remapping Enabled");

        assert_eq!(driver.app().switching, Some(service::Remapping::Off));
        driver.expect_shown(&["Pausing Remapping"]);
    }

    /// With no systemd to ask there is nothing a press would do, and
    /// the status is not one of the controls a press can reach.
    #[gtk::test]
    fn a_status_with_nothing_to_do_takes_no_presses() {
        let driver = Driver::start();
        driver.deliver(service_is(service::Status::Unavailable));

        driver.expect_shown(&["Remapping Unavailable"]);

        assert!(driver.app().remapping_press().is_none());
        assert!(!driver.can_press("Remapping Unavailable"));
    }

    #[gtk::test]
    fn the_profile_picker_switches_profiles() {
        let driver = Driver::start();
        let other = another_profile(&driver);

        driver.press("Default");
        assert_eq!(driver.app().popover, Some(Popover::Profiles));
        driver.expect_shown(&["Your profiles", "no mappings yet", &other]);
        driver.expect_shown(&["Rename", "Duplicate", "New"]);
        driver.press(&other);

        assert_eq!(driver.app().profile_name(), other);
        assert_eq!(driver.app().popover, None, "choosing closes the picker");
        assert!(!driver.shows("Your profiles"));
        driver.expect_shown(&[&other]);
    }

    #[gtk::test]
    fn a_profile_is_renamed_in_its_row() {
        let driver = Driver::start();
        driver.press("Default");

        driver.press("Rename");
        driver.expect_shown(&["Cancel"]);
        driver.type_into("Profile name", "Work");
        driver.submit("Profile name");

        assert_eq!(driver.app().profile_name(), "Work");
        assert_eq!(driver.app().rename, None);
        driver.expect_shown(&["Work", "Rename"]);
    }

    #[gtk::test]
    fn profiles_are_made_and_duplicated() {
        let driver = Driver::start();
        let before = driver.app().profiles.len();
        driver.press("Default");

        driver.press("New");
        assert_eq!(driver.app().profiles.len(), before + 1);

        driver.open_popover(Popover::Profiles);
        driver.press("Duplicate");
        assert_eq!(driver.app().profiles.len(), before + 2);
    }

    #[gtk::test]
    fn deleting_a_profile_is_asked_about_first() {
        let driver = Driver::start();
        let other = another_profile(&driver);
        let before = driver.app().profiles.len();
        driver.press("Default");

        driver.press(&format!("Delete {other}"));
        driver.expect_shown(&[&format!("Delete {other}?"), "Cancel", "Delete profile"]);
        driver.press("Cancel");
        assert_eq!(driver.app().profiles.len(), before, "nothing was deleted");
        assert_eq!(driver.app().confirm_delete, None);

        driver.open_popover(Popover::Profiles);
        driver.press(&format!("Delete {other}"));
        driver.press("Delete profile");
        assert_eq!(driver.app().profiles.len(), before - 1);
        assert_eq!(driver.app().confirm_delete, None);
    }

    #[gtk::test]
    fn the_menu_zooms_the_deck() {
        let driver = Driver::start();

        driver.press("Main Menu");
        assert_eq!(driver.app().popover, Some(Popover::Menu));
        driver.expect_shown(&["Keyboard zoom", "Fit", "Set up remapping", "About Keyloom"]);
        driver.press("Zoom in");

        let zoom = driver.app().zoom.label();
        assert_ne!(zoom, "Fit");
        driver.expect_shown(&[&zoom]);
        assert_eq!(
            driver.app().popover,
            Some(Popover::Menu),
            "the menu stays open"
        );

        driver.press("Fit to the window");
        driver.expect_shown(&["Fit"]);
    }

    #[gtk::test]
    fn the_menu_keeps_its_troubleshooting_tools_out_of_sight() {
        let driver = Driver::start();
        driver.press("Main Menu");
        assert!(!driver.shows("Window list"));

        driver.press("Troubleshooting");

        driver.expect_shown(&[
            "Remapping log",
            "Window list",
            "Reset all mappings",
            "Remove remapping setup",
        ]);
        // Without systemd there is no log to read.
        driver.deliver(service_is(service::Status::Unavailable));
        assert!(!driver.shows("Remapping log"));
    }

    #[gtk::test]
    fn about_says_what_keyloom_is() {
        let driver = Driver::start();
        driver.press("Main Menu");

        driver.press("About Keyloom");

        assert!(driver.app().about_open);
        driver.expect_shown(&["Keyloom", env!("CARGO_PKG_VERSION")]);
    }

    /// Not a check: pictures of the header for a person to judge.
    #[gtk::test]
    fn screenshot_the_header() {
        let driver = Driver::start();
        driver.deliver(service_is(service::Status::Active));
        driver.capture("header");
    }
}
