//! What sits between the header and the deck: which keyboard remaps
//! apply to and how the deck is drawn, the layers and applications of
//! the profile, and, while one of those is shown, the bar that names it
//! and says what to do. It is `ui::keyboard_view`'s toolbar and bars
//! in libadwaita's terms.

use relm4::ComponentSender;
use relm4::gtk::{self, prelude::*};

use super::{Input, Shell, Typing, choice, clear, popover, sends, set_class, sync_popover};
use crate::app::{App, Message, NameField, Popover, View};
use crate::keyboard;

/// A picker's button: what it chooses, in quieter text, then the
/// choice made.
fn picker(what: &gtk::Label, chosen: &gtk::Label, menu: &gtk::Popover) -> gtk::MenuButton {
    what.add_css_class("dim-label");
    chosen.add_css_class("heading");
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.append(what);
    content.append(chosen);
    gtk::MenuButton::builder()
        .child(&content)
        .popover(menu)
        .always_show_arrow(true)
        .build()
}

/// A line of quieter text that wraps.
fn note(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label"])
        .xalign(0.0)
        .wrap(true)
        .build()
}

/// A word or two of quieter text, kept on one line.
fn word(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label"])
        .build()
}

/// How many chips go on a line before the next line starts.
const CHIPS_PER_LINE: usize = 6;

/// Lay chips out in lines, each ending at the right, a few to a line.
/// (Plain boxes, not a flow box: GTK 4.14 gives a flow box aligned to
/// one side the width of a single child, and squashes the rest.)
fn lay_out(lines: &gtk::Box, chips: &[gtk::Widget]) {
    clear(lines);
    for line in chips.chunks(CHIPS_PER_LINE) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_halign(gtk::Align::End);
        for chip in line {
            row.append(chip);
        }
        lines.append(&row);
    }
}

/// A small heading over what follows it.
fn eyebrow(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label", "caption-heading"])
        .build()
}

/// Where the lines of chips go.
fn chips() -> gtk::Box {
    let lines = gtk::Box::new(gtk::Orientation::Vertical, 8);
    lines.set_halign(gtk::Align::End);
    lines
}

/// A field for renaming, wired to the application's messages.
fn rename_field(
    hint: &str,
    text: &str,
    sender: &ComponentSender<Shell>,
    typed: fn(String) -> Message,
    commit: Message,
) -> (gtk::Entry, Typing) {
    let entry = gtk::Entry::builder()
        .text(text)
        .placeholder_text(hint)
        .width_request(220)
        .build();
    let typing = Typing::default();
    let sent = typing.clone();
    let input = sender.clone();
    entry.connect_changed(move |entry| {
        let text = String::from(entry.text());
        sent.sent(&text);
        input.input(Input::App(typed(text)));
    });
    let submitted = sender.clone();
    entry.connect_activate(move |_| submitted.input(Input::App(commit.clone())));
    (entry, typing)
}

/// What the chips and the bar were last built for. They are built
/// again only when it changes, so a name being typed keeps its field.
#[derive(PartialEq, Eq, Default)]
struct Built {
    devices: Vec<(String, String, String)>,
    device: String,
    form: usize,
    iso: bool,
    detected: (Option<usize>, Option<bool>),
    /// Each layer's id, name, and what holds it.
    layers: Vec<(String, String, String)>,
    layer: Option<String>,
    /// Each application scope's id, name, and how much it holds.
    scopes: Vec<(String, String, usize)>,
    scope: Option<String>,
    /// The bar: what it says, and whether it is renaming or waiting
    /// for a key.
    bar: Option<(String, String)>,
    renaming: bool,
    choosing_key: bool,
}

pub struct Toolbar {
    root: gtk::Box,
    device_what: gtk::Label,
    device_name: gtk::Label,
    devices: gtk::Popover,
    device_rows: gtk::Box,
    size_name: gtk::Label,
    sizes: gtk::Popover,
    size_rows: gtk::Box,
    /// The layers and applications of the profile: the keyboard view's
    /// alone.
    scopes: gtk::Box,
    layers_toggle: gtk::ToggleButton,
    apps_toggle: gtk::ToggleButton,
    layers_note: gtk::Label,
    layer_chips: gtk::Box,
    apps_note: gtk::Label,
    app_chips: gtk::Box,
    /// The bar naming the layer or application shown.
    bar: gtk::Box,
    rename: Option<(NameField, gtk::Entry, Typing)>,
    built: Built,
}

impl Toolbar {
    pub fn new(sender: &ComponentSender<Shell>) -> Self {
        let (devices, device_rows) = popover(Popover::Devices, sender);
        device_rows.set_width_request(290);
        let device_what = gtk::Label::new(None);
        let device_name = gtk::Label::new(None);
        let device = picker(&device_what, &device_name, &devices);

        // The size and layout picker, defaulted by detection.
        let (sizes, size_rows) = popover(Popover::Size, sender);
        size_rows.set_width_request(290);
        let size_name = gtk::Label::new(None);
        let size = picker(&gtk::Label::new(Some("Size")), &size_name, &sizes);

        let layers_toggle = gtk::ToggleButton::builder()
            .label("Layers")
            .css_classes(["flat"])
            .build();
        sends(&layers_toggle, sender, Message::ToggleLayers);
        let apps_toggle = gtk::ToggleButton::builder()
            .label("Applications")
            .css_classes(["flat"])
            .build();
        sends(&apps_toggle, sender, Message::ToggleApps);
        let toggles = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        toggles.set_halign(gtk::Align::End);
        toggles.append(&layers_toggle);
        toggles.append(&apps_toggle);

        let layers_note = note(
            "Hold one key to give the others a second job. Keys without one keep working normally.",
        );
        let layer_chips = chips();
        let apps_note = note(
            "Keys can act differently while one application is in front. Other applications keep the normal keys.",
        );
        let app_chips = chips();
        let scopes = gtk::Box::new(gtk::Orientation::Vertical, 8);
        scopes.set_hexpand(true);
        scopes.append(&toggles);
        for (text, row) in [(&layers_note, &layer_chips), (&apps_note, &app_chips)] {
            text.set_halign(gtk::Align::End);
            scopes.append(text);
            scopes.append(row);
        }

        let pickers = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        pickers.set_valign(gtk::Align::Start);
        pickers.append(&device);
        pickers.append(&size);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.set_margin_top(12);
        row.set_margin_bottom(12);
        row.set_margin_start(24);
        row.set_margin_end(24);
        row.append(&pickers);
        row.append(&scopes);

        let bar = gtk::Box::new(gtk::Orientation::Vertical, 8);
        bar.add_css_class("card");
        bar.add_css_class("scope-bar");
        bar.set_margin_top(14);
        bar.set_margin_start(24);
        bar.set_margin_end(24);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&row);
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&bar);

        Self {
            root,
            device_what,
            device_name,
            devices,
            device_rows,
            size_name,
            sizes,
            size_rows,
            scopes,
            layers_toggle,
            apps_toggle,
            layers_note,
            layer_chips,
            apps_note,
            app_chips,
            bar,
            rename: None,
            built: Built::default(),
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    /// Put the cursor in the field renaming `field`, with what it
    /// holds selected, ready to be typed over.
    pub fn edit(&self, field: NameField) {
        if let Some((renaming, entry, _)) = &self.rename
            && *renaming == field
        {
            entry.grab_focus();
            entry.select_region(0, -1);
        }
    }

    /// Bring the toolbar in line with `app`.
    #[allow(clippy::too_many_lines)]
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        // The shortcuts page has no deck to scope or size.
        self.root.set_visible(app.view != View::Shortcuts);
        self.device_what.set_label(if app.view == View::Tester {
            "Listen to"
        } else {
            "Applies to"
        });
        self.device_name.set_label(&app.device_label(&app.device));
        self.size_name.set_label(&app.size_label());

        // Layers and applications are edited on the deck, so the
        // tester has no use for them.
        let editing = app.view == View::Keyboard;
        self.scopes.set_visible(editing);
        self.layers_toggle.set_active(app.layers_open);
        self.apps_toggle.set_active(app.apps_open);
        self.layers_note.set_visible(app.layers_open);
        self.layer_chips.set_visible(app.layers_open);
        self.apps_note.set_visible(app.apps_open);
        self.app_chips.set_visible(app.apps_open);

        let layer = app.active_layer().filter(|_| editing);
        let scope = app
            .active_app_scope()
            .filter(|_| editing && layer.is_none());
        let wanted = Built {
            devices: app.device_entries(),
            device: app.device.clone(),
            form: app.form,
            iso: app.iso,
            detected: (app.detected_form(), app.detected_iso()),
            layers: app
                .layers()
                .iter()
                .map(|layer| (layer.id.clone(), layer.name.clone(), app.layer_hold(layer)))
                .collect(),
            layer: app.layer.clone(),
            scopes: app
                .app_scopes()
                .iter()
                .map(|scope| {
                    (
                        scope.id.clone(),
                        scope.name.clone(),
                        app.scope_count(&scope.id),
                    )
                })
                .collect(),
            scope: app.app_scope.clone(),
            bar: match (layer, scope) {
                (Some(layer), _) => Some((
                    format!("{}\n{}", layer.name, app.legend(&layer.trigger)),
                    app.layer_hint(layer),
                )),
                (None, Some(scope)) => Some((
                    format!("{}\n{}", scope.name, scope.members_short()),
                    app.app_scope_hint(scope),
                )),
                (None, None) => None,
            },
            renaming: app.rename_layer.is_some() || app.rename_app.is_some(),
            choosing_key: app.choosing_layer_key,
        };
        if self.built != wanted {
            self.built = wanted;
            self.build(app, sender);
        }

        // A name changed some other way than by typing it goes into
        // its field.
        if let Some((field, entry, typing)) = &self.rename {
            let held = match field {
                NameField::Layer => app.rename_layer.as_deref(),
                NameField::App => app.rename_app.as_deref(),
                NameField::Profile => None,
            };
            if let Some(held) = held
                && !typing.echoed(held)
                && entry.text() != held
            {
                entry.set_text(held);
            }
        }

        sync_popover(&self.devices, app.popover == Some(Popover::Devices));
        sync_popover(&self.sizes, app.popover == Some(Popover::Size));
    }

    /// Build the pickers' rows, the chips, and the bar anew.
    #[allow(clippy::too_many_lines)]
    fn build(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        clear(&self.device_rows);
        for (id, name, detail) in &self.built.devices {
            let row = choice(name, &[detail], *id == self.built.device);
            sends(&row, sender, Message::SelectDevice(id.clone()));
            self.device_rows.append(&row);
        }

        // The form factors, annotated with the detected size, then the
        // ANSI or ISO assembly.
        clear(&self.size_rows);
        let (detected_form, detected_iso) = self.built.detected;
        let detected = if self.built.device == "all" {
            "Detected from connected keyboards"
        } else {
            "Detected from this keyboard"
        };
        for (index, form) in keyboard::FORM_FACTORS.iter().enumerate() {
            let detail: &[&str] = if detected_form == Some(index) {
                &[detected]
            } else {
                &[]
            };
            let row = choice(form.name, detail, index == self.built.form);
            sends(&row, sender, Message::SetForm(index));
            self.size_rows.append(&row);
        }
        self.size_rows
            .append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        for (iso, name, about) in [
            (false, "ANSI", "US-style: bar Enter, wide left Shift"),
            (true, "ISO", "European: tall Enter, 102nd key, AltGr"),
        ] {
            let detail: &[&str] = if detected_iso == Some(iso) {
                &[about, detected]
            } else {
                &[about]
            };
            let row = choice(name, detail, iso == self.built.iso);
            sends(&row, sender, Message::SetVariant(iso));
            self.size_rows.append(&row);
        }

        // The normal keys, each layer of the profile, and the way to
        // add one.
        let mut layer_chips: Vec<gtk::Widget> = Vec::new();
        let chip = |name: &str, detail: &str, active: bool, message: Message| {
            let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            content.append(&gtk::Label::new(Some(name)));
            if !detail.is_empty() {
                content.append(&word(detail));
            }
            let chip = gtk::ToggleButton::builder()
                .child(&content)
                .active(active)
                .css_classes(["scope-chip"])
                .build();
            sends(&chip, sender, message);
            chip
        };
        let normal = self.built.layer.is_none();
        layer_chips.push(chip("Normal keys", "", normal, Message::SetLayer(None)).upcast());
        for (id, name, hold) in &self.built.layers {
            let active = self.built.layer.as_ref() == Some(id);
            let message = Message::SetLayer(Some(id.clone()));
            layer_chips.push(chip(name, hold, active, message).upcast());
        }
        let add = gtk::Button::builder()
            .label("+ New layer")
            .css_classes(["suggested-action", "scope-chip"])
            .build();
        sends(&add, sender, Message::AddLayer);
        layer_chips.push(add.upcast());
        lay_out(&self.layer_chips, &layer_chips);

        // Every application, each application scope with how much it
        // holds, and the way to add one.
        let mut app_chips: Vec<gtk::Widget> = Vec::new();
        let every = self.built.scope.is_none();
        app_chips.push(chip("All applications", "", every, Message::SetAppScope(None)).upcast());
        for (id, name, count) in &self.built.scopes {
            let active = self.built.scope.as_ref() == Some(id);
            let message = Message::SetAppScope(Some(id.clone()));
            app_chips.push(chip(name, &format!("· {count}"), active, message).upcast());
        }
        let add = gtk::Button::builder()
            .label("+ Add application")
            .css_classes(["suggested-action", "scope-chip"])
            .build();
        sends(&add, sender, Message::AddAppScope);
        app_chips.push(add.upcast());
        lay_out(&self.app_chips, &app_chips);

        self.build_bar(app, sender);
    }

    /// The bar above the deck while a layer or an application scope is
    /// shown: its name, what it is tied to, and what to do next.
    fn build_bar(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        clear(&self.bar);
        self.rename = None;
        self.bar.set_visible(self.built.bar.is_some());
        let Some((_, hint)) = &self.built.bar else {
            return;
        };
        let action = |label: &str, message: Message| {
            let button = gtk::Button::builder()
                .label(label)
                .css_classes(["flat"])
                .build();
            sends(&button, sender, message);
            button
        };
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let spacer = || gtk::Box::builder().hexpand(true).build();

        if let Some(layer) = app.active_layer() {
            if app.choosing_layer_key {
                heading.append(&eyebrow("Layer key"));
                let ask = gtk::Box::new(gtk::Orientation::Vertical, 3);
                let question = gtk::Label::builder()
                    .label(format!("Which key should hold {}?", layer.name))
                    .css_classes(["heading"])
                    .xalign(0.0)
                    .build();
                ask.append(&question);
                ask.append(&note(
                    "Click it on the keyboard below, or press it on your keyboard. Escape cancels.",
                ));
                heading.append(&ask);
                heading.append(&spacer());
                heading.append(&action("Cancel", Message::CancelLayerKey));
                self.bar.append(&heading);
                return;
            }
            heading.append(&eyebrow("Layer"));
            if let Some(text) = &app.rename_layer {
                let (entry, typing) = rename_field(
                    "Layer name",
                    text,
                    sender,
                    Message::RenameLayerInput,
                    Message::RenameLayerCommit,
                );
                heading.append(&entry);
                self.rename = Some((NameField::Layer, entry, typing));
            } else {
                let name = gtk::Label::builder()
                    .label(layer.name.as_str())
                    .css_classes(["title-4"])
                    .build();
                heading.append(&name);
            }
            heading.append(&word("while"));
            let held = gtk::Label::builder()
                .label(app.legend(&layer.trigger))
                .css_classes(["chip", "held"])
                .build();
            heading.append(&held);
            heading.append(&word("is held"));
            heading.append(&action("Change key", Message::ChooseLayerKey));
            heading.append(&spacer());
            let rename = if app.rename_layer.is_some() {
                "Cancel"
            } else {
                "Rename"
            };
            heading.append(&action(rename, Message::RenameLayerToggle));
            let delete = action("Delete layer", Message::DeleteLayer);
            delete.add_css_class("error");
            heading.append(&delete);
        } else if let Some(scope) = app.active_app_scope() {
            heading.append(&eyebrow("Application"));
            if let Some(text) = &app.rename_app {
                let (entry, typing) = rename_field(
                    "Application name",
                    text,
                    sender,
                    Message::RenameAppInput,
                    Message::RenameAppCommit,
                );
                heading.append(&entry);
                self.rename = Some((NameField::App, entry, typing));
            } else {
                let name = gtk::Label::builder()
                    .label(scope.name.as_str())
                    .css_classes(["title-4"])
                    .build();
                heading.append(&name);
            }
            let members = scope.members_short();
            if !members.is_empty() && members != scope.name {
                let members = gtk::Label::builder()
                    .label(members)
                    .css_classes(["chip"])
                    .build();
                heading.append(&members);
            }
            heading.append(&action("Change apps", Message::ChangeApps));
            heading.append(&spacer());
            let rename = if app.rename_app.is_some() {
                "Cancel"
            } else {
                "Rename"
            };
            heading.append(&action(rename, Message::RenameAppToggle));
            let remove = action("Remove application", Message::DeleteAppScope);
            remove.add_css_class("error");
            heading.append(&remove);
        }
        self.bar.append(&heading);
        self.bar.append(&note(hint));
        set_class(&self.bar, "choosing", app.choosing_layer_key);
    }
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;

    /// The window with a layer just added, waiting for its key.
    fn adding_a_layer() -> Driver {
        let driver = Driver::start();
        driver.press("Layers");
        driver.press("+ New layer");
        driver
    }

    /// The window showing a layer held by Caps Lock.
    fn a_layer_on_caps_lock() -> Driver {
        let driver = adding_a_layer();
        driver.press("Caps");
        driver
    }

    #[gtk::test]
    fn the_toolbar_says_what_remaps_apply_to_and_how_the_deck_is_drawn() {
        let driver = Driver::start();

        let size = driver.app().size_label();
        driver.expect_shown(&["Applies to", "All keyboards", "Size", &size]);
        driver.expect_shown(&["Layers", "Applications"]);
        driver.expect_shown(&[
            "No mappings in this profile yet. Click a key above to choose its new action.",
        ]);
        assert!(!driver.shows("Normal keys"), "the layers stay folded away");
    }

    /// Layers and applications are edited on the deck, so the tester
    /// has no use for them.
    #[gtk::test]
    fn the_tester_listens_and_has_no_layers() {
        let driver = Driver::start();

        driver.press("Tester");

        driver.expect_shown(&["Listen to", "All keyboards", "Size"]);
        assert!(!driver.shows("Layers"));
        assert!(!driver.shows("Applications"));
    }

    #[gtk::test]
    fn the_device_picker_lists_the_keyboards() {
        let driver = Driver::start();

        driver.press("All keyboards");

        assert_eq!(driver.app().popover, Some(Popover::Devices));
        driver.expect_shown(&["No keyboards detected"]);
    }

    #[gtk::test]
    fn a_deck_prints_its_keys_second_legends() {
        let driver = Driver::start();
        assert!(!driver.shows("caps lock"));

        let size = driver.app().size_label();
        driver.press(&size);
        driver.press("Apple · Compact");

        driver.expect_shown(&["⇪", "caps lock"]);
        driver.capture("deck-second-legends");
        // A remapped key's second line says what it was, not its word.
        driver.press("⇪");
        driver.press("Escape");
        driver.press("Done");
        assert!(!driver.shows("caps lock"));
    }

    #[gtk::test]
    fn the_size_picker_changes_the_deck() {
        let driver = Driver::start();
        let full = driver.caps().len();

        let size = driver.app().size_label();
        driver.press(&size);
        assert_eq!(driver.app().popover, Some(Popover::Size));
        driver.expect_shown(&["80% · Tenkeyless", "60%", "ANSI", "ISO"]);
        driver.expect_shown(&["European: tall Enter, 102nd key, AltGr"]);
        driver.press("60%");

        assert_eq!(driver.app().form, keyboard::FORM_SIXTY);
        assert!(driver.caps().len() < full, "a smaller deck has fewer caps");
        driver.expect_shown(&["60% · ANSI"]);

        driver.open_popover(Popover::Size);
        driver.press("ISO");
        assert!(driver.app().iso);
        driver.expect_shown(&["60% · ISO"]);
    }

    #[gtk::test]
    fn a_new_layer_asks_for_the_key_that_holds_it() {
        let driver = adding_a_layer();
        assert_eq!(driver.app().layers().len(), 1);
        let name = driver.app().layers()[0].name.clone();

        driver.expect_shown(&[
            "Hold one key to give the others a second job. Keys without one keep working normally.",
            "Normal keys",
            "choose a key…",
            "Layer key",
            &format!("Which key should hold {name}?"),
        ]);
        driver.press("Caps");

        assert_eq!(driver.app().layers()[0].trigger, "CapsLock");
        assert!(!driver.app().choosing_layer_key);
        assert_eq!(
            driver.app().selected,
            None,
            "that press chose no key to edit"
        );
        driver.expect_shown(&["Layer", &name, "while", "is held", "Change key"]);
        driver.expect_shown(&["Rename", "Delete layer", "held"]);
        let held = driver
            .caps()
            .iter()
            .filter(|cap| cap.has_css_class("held"))
            .count();
        assert_eq!(held, 1, "the key held for the layer is the bright one");
    }

    #[gtk::test]
    fn a_layer_gives_keys_a_job() {
        let driver = a_layer_on_caps_lock();

        driver.press("H");
        driver.expect_shown(&["While holding Caps make H act as…"]);
        driver.press("Navigation");
        driver.press("Arrow Left");
        driver.press("Done");

        let layer = driver.app().layers()[0].clone();
        assert_eq!(
            layer.key("KeyH").map(|job| job.action.as_str()),
            Some("Arrow Left")
        );
        let jobs = driver
            .caps()
            .iter()
            .filter(|cap| cap.has_css_class("job"))
            .count();
        assert_eq!(jobs, 1);
        driver.expect_shown(&[&driver.app().layer_hint(&layer)]);
    }

    #[gtk::test]
    fn a_layer_is_renamed_in_its_bar() {
        let driver = a_layer_on_caps_lock();

        driver.press("Rename");
        driver.type_into("Layer name", "Arrows");
        driver.submit("Layer name");

        assert_eq!(driver.app().layers()[0].name, "Arrows");
        assert_eq!(driver.app().rename_layer, None);
        driver.expect_shown(&["Arrows", "Rename"]);
    }

    #[gtk::test]
    fn deleting_a_layer_is_asked_about_first() {
        let driver = a_layer_on_caps_lock();
        let name = driver.app().layers()[0].name.clone();

        driver.press("Delete layer");
        driver.expect_shown(&[&format!("Delete {name}?"), "Cancel", "Delete layer"]);
        driver.press("Cancel");
        assert_eq!(driver.app().layers().len(), 1);

        driver.press("Delete layer");
        driver.press("Delete layer");
        assert!(driver.app().layers().is_empty());
        assert!(!driver.shows("Change key"), "its bar went with it");
    }

    #[gtk::test]
    fn normal_keys_leaves_the_layer() {
        let driver = a_layer_on_caps_lock();

        driver.press("Normal keys");

        assert_eq!(driver.app().layer, None);
        assert!(!driver.shows("Change key"));
        // The key that holds the layer says so on the normal deck.
        driver.expect_shown(&["layer key"]);
    }

    /// Not a check: pictures of the toolbar for a person to judge.
    #[gtk::test]
    fn screenshot_the_toolbar() {
        {
            let driver = Driver::start();
            driver.press("Applications");
            driver.capture("toolbar-apps");
        }
        let driver = a_layer_on_caps_lock();
        driver.press("H");
        driver.press("Navigation");
        driver.press("Arrow Left");
        driver.press("Done");
        driver.wait_for(|driver| driver.app().selected.is_none());
        driver.capture("toolbar-layer");
    }
}
