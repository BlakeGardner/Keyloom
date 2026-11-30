//! The key editor: a dialog over the deck for picking what the
//! selected key should do. It is `ui::editor` in libadwaita's terms: a
//! search field, the actions by category, and, under "Advanced
//! options", what the key does when held or with modifiers.
//!
//! The dialog is open while the application has a key selected. Its
//! widgets are built when it opens and then brought in line with the
//! state after every message ([`Editor::refresh`]); pressing one only
//! sends a message, and never changes what is shown by itself.

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk;

use super::{Input, Shell, Typing, set_class};
use crate::app::{App, Message, Mode};
use crate::model::{self, ACTION_GROUPS, MODS, auto_group, key_name, short};

/// What the search field offers to look for.
const SEARCH_HINT: &str = "Search Escape, volume, letters…";

/// A press that sends `message` and nothing else.
fn sends<F>(sender: &ComponentSender<Shell>, message: F) -> impl Fn() + use<F>
where
    F: Fn() -> Message + 'static,
{
    let sender = sender.clone();
    move || sender.input(Input::App(message()))
}

/// A line of quieter text.
fn note(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label"])
        .xalign(0.0)
        .wrap(true)
        .build()
}

/// A miniature keycap naming a key inline, drawn as the deck draws it.
fn chip(text: &str, state: &str) -> gtk::Label {
    let chip = gtk::Label::builder()
        .label(text)
        .css_classes(["chip"])
        .build();
    if !state.is_empty() {
        chip.add_css_class(state);
    }
    chip
}

/// A row of four toggles, one per modifier, under a small heading.
fn modifier_row(
    heading: &str,
    sender: &ComponentSender<Shell>,
    message: fn(usize) -> Message,
) -> (gtk::Box, [gtk::ToggleButton; 4]) {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let heading = note(heading);
    heading.add_css_class("caption");
    heading.set_width_chars(5);
    row.append(&heading);
    let toggles = MODS.map(|name| {
        gtk::ToggleButton::builder()
            .label(name)
            .css_classes(["modifier"])
            .build()
    });
    for (index, toggle) in toggles.iter().enumerate() {
        let press = sends(sender, move || message(index));
        toggle.connect_clicked(move |_| press());
        row.append(toggle);
    }
    (row, toggles)
}

pub struct Editor {
    dialog: adw::Dialog,
    title: adw::WindowTitle,
    /// "Now:" and what the key does, as text and keycaps.
    summary: gtk::Box,
    normal_here: gtk::Box,
    normal_button: gtk::Button,
    normal_why: gtk::Label,
    search: gtk::SearchEntry,
    typing: Typing,
    record: gtk::Button,
    tabs: Vec<(&'static str, gtk::ToggleButton)>,
    grid: gtk::FlowBox,
    /// The actions the grid holds, and the search and category they
    /// were listed for.
    cells: Vec<(&'static str, gtk::Button)>,
    listed: Option<(String, &'static str)>,
    empty: gtk::Label,
    hint: gtk::Label,
    advanced_toggle: gtk::Button,
    advanced: gtk::Box,
    modes: [(Mode, gtk::ToggleButton); 3],
    combo: gtk::Box,
    from_mods: [gtk::ToggleButton; 4],
    to_mods: [gtk::ToggleButton; 4],
    combo_from: gtk::Label,
    combo_warning: gtk::Label,
    /// The shortcuts already on this key, each with its remove button.
    combos: gtk::Box,
    swap: gtk::ToggleButton,
    restore: gtk::Button,
}

impl Editor {
    /// Build the dialog and show it over `parent`.
    #[allow(clippy::too_many_lines)]
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 14);
        column.set_margin_top(6);
        column.set_margin_bottom(18);
        column.set_margin_start(18);
        column.set_margin_end(18);

        let summary = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        column.append(&summary);

        // In a scope, the key can stay itself: an exception to the remap
        // it would inherit, made without choosing an action.
        let normal_here = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let normal_button = gtk::Button::new();
        let press = sends(sender, || Message::NormalKeyHere);
        normal_button.connect_clicked(move |_| press());
        let normal_why = note("");
        normal_here.append(&normal_button);
        normal_here.append(&normal_why);
        column.append(&normal_here);

        // Search plus key recording, side by side.
        let finding = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let search = gtk::SearchEntry::builder()
            .placeholder_text(SEARCH_HINT)
            .hexpand(true)
            // Every letter narrows the list at once.
            .search_delay(0)
            .build();
        search.update_property(&[gtk::accessible::Property::Label("Find a key or action")]);
        let typed = sender.clone();
        let typing = Typing::default();
        let sent = typing.clone();
        search.connect_search_changed(move |search| {
            let text = String::from(search.text());
            sent.sent(&text);
            typed.input(Input::App(Message::Query(text)));
        });
        let record = gtk::Button::new();
        finding.append(&search);
        finding.append(&record);
        column.append(&finding);

        // The categories, then the actions of the one chosen.
        let categories = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(12)
            .column_spacing(4)
            .row_spacing(2)
            .build();
        let tabs: Vec<_> = ACTION_GROUPS
            .iter()
            .map(|(name, _)| {
                let tab = gtk::ToggleButton::builder()
                    .label(*name)
                    .css_classes(["flat", "category"])
                    .build();
                let name: &'static str = name;
                let press = sends(sender, move || Message::SetCategory(name));
                tab.connect_clicked(move |_| press());
                categories.insert(&tab, -1);
                (name, tab)
            })
            .collect();
        column.append(&categories);
        column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        let grid = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .homogeneous(true)
            .max_children_per_line(6)
            .column_spacing(10)
            .row_spacing(10)
            .valign(gtk::Align::Start)
            .build();
        column.append(&grid);
        let empty = note("No matching actions. Try a key name such as Escape, or record a key.");
        column.append(&empty);

        let hint = note("");
        column.append(&hint);

        // Advanced options: what the key does held, or with modifiers.
        let advanced_toggle = gtk::Button::builder()
            .css_classes(["flat"])
            .halign(gtk::Align::Start)
            .build();
        let press = sends(sender, || Message::ToggleAdvanced);
        advanced_toggle.connect_clicked(move |_| press());
        column.append(&advanced_toggle);

        let advanced = gtk::Box::new(gtk::Orientation::Vertical, 12);
        advanced.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        advanced.append(&note(
            "Add a different action when you hold this key, or use it with Ctrl, Shift, Alt or Super.",
        ));
        let mode_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let modes = [
            ("Normal press", Mode::Tap),
            ("When held", Mode::Hold),
            ("With other keys", Mode::Combo),
        ]
        .map(|(label, mode)| {
            let toggle = gtk::ToggleButton::with_label(label);
            let press = sends(sender, move || Message::SetMode(mode));
            toggle.connect_clicked(move |_| press());
            mode_row.append(&toggle);
            (mode, toggle)
        });
        advanced.append(&mode_row);

        let combo = gtk::Box::new(gtk::Orientation::Vertical, 10);
        combo.add_css_class("card");
        combo.add_css_class("combo");
        let (from_row, from_mods) = modifier_row("WITH", sender, Message::ToggleFromMod);
        let (to_row, to_mods) = modifier_row("SEND", sender, Message::ToggleToMod);
        let combo_from = gtk::Label::builder().xalign(0.0).build();
        let combo_warning = note("Select at least one modifier for the input side.");
        combo_warning.add_css_class("warning");
        combo.append(&from_row);
        combo.append(&combo_from);
        combo.append(&to_row);
        combo.append(&combo_warning);
        advanced.append(&combo);

        let combos = gtk::Box::new(gtk::Orientation::Vertical, 8);
        advanced.append(&combos);

        let swap = gtk::ToggleButton::builder()
            .halign(gtk::Align::Start)
            .build();
        let press = sends(sender, || Message::ToggleSwap);
        swap.connect_clicked(move |_| press());
        advanced.append(&swap);
        column.append(&advanced);

        // The footer: put the key back, or be done.
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        footer.set_margin_top(10);
        footer.set_margin_bottom(10);
        footer.set_margin_start(18);
        footer.set_margin_end(18);
        let restore = gtk::Button::builder().css_classes(["flat"]).build();
        let press = sends(sender, || Message::ClearKey);
        restore.connect_clicked(move |_| press());
        let done = gtk::Button::builder()
            .label("Done")
            .css_classes(["suggested-action"])
            .hexpand(true)
            .halign(gtk::Align::End)
            .width_request(104)
            .build();
        let press = sends(sender, || Message::ClosePanel);
        done.connect_clicked(move |_| press());
        footer.append(&restore);
        footer.append(&done);

        let title = adw::WindowTitle::new("", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&column)
            .build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&scroller));
        view.add_bottom_bar(&footer);

        let dialog = adw::Dialog::builder()
            .content_width(760)
            .content_height(640)
            .child(&view)
            // Closing is the application's to decide: Escape dismisses
            // only its topmost surface, which may be a recording.
            .can_close(false)
            .build();
        let escape = sender.clone();
        dialog.connect_close_attempt(move |_| escape.input(Input::Escape));
        let recording = sender.clone();
        record.connect_clicked(move |_| recording.input(Input::ToggleCapture));
        dialog.present(Some(parent));

        Self {
            dialog,
            title,
            summary,
            normal_here,
            normal_button,
            normal_why,
            search,
            typing,
            record,
            tabs,
            grid,
            cells: Vec::new(),
            listed: None,
            empty,
            hint,
            advanced_toggle,
            advanced,
            modes,
            combo,
            from_mods,
            to_mods,
            combo_from,
            combo_warning,
            combos,
            swap,
            restore,
        }
    }

    /// Take the dialog away.
    pub fn close(&self) {
        self.dialog.force_close();
    }

    /// Bring the dialog in line with `app`, which has a key selected.
    #[allow(clippy::too_many_lines)]
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        let Some(selected) = app.selected else {
            return;
        };
        // The mapping applying in the shown scope: the key's own, or one
        // inherited from a more general scope.
        let effective = app.effective_mapping(selected);
        let mapping = effective.as_ref().map(|effective| effective.mapping);
        let inherited = effective.as_ref().is_some_and(|effective| !effective.own);
        let normal_here = mapping.is_some_and(|mapping| mapping.normal);
        // While a layer is shown, the editor sets the key's job in it.
        let layer = app.active_layer();
        let job = layer.and_then(|layer| layer.key(selected));
        let legend = app.legend(selected);

        self.title
            .set_title(&match (layer, app.active_app_scope()) {
                (Some(layer), _) => format!(
                    "While holding {} make {legend} act as…",
                    app.legend(&layer.trigger)
                ),
                (None, Some(scope)) => format!("In {} make {legend} act as…", scope.name),
                (None, None) => format!("Make {legend} act as…"),
            });

        // What the key produces now, as keycaps like the deck's.
        while let Some(child) = self.summary.first_child() {
            self.summary.remove(&child);
        }
        let summary = &self.summary;
        summary.append(&note("Now:"));
        if let Some(layer) = layer {
            match job {
                Some(job) => summary.append(&chip(short(&job.action), "mapped")),
                None => {
                    summary.append(&chip(&legend, ""));
                    summary.append(&note("normal"));
                }
            }
            summary.append(&note(&format!("· in {}", layer.name)));
        } else {
            let state = if inherited { "inherited" } else { "mapped" };
            let active = mapping.filter(|mapping| !mapping.normal);
            match active.and_then(|mapping| mapping.tap.as_deref()) {
                Some(tap) => summary.append(&chip(short(tap), state)),
                None => {
                    summary.append(&chip(&legend, ""));
                    summary.append(&note(if normal_here {
                        "normal here"
                    } else {
                        "default"
                    }));
                }
            }
            if let Some(hold) = active.and_then(|mapping| mapping.hold.as_deref()) {
                summary.append(&note("· When held:"));
                summary.append(&chip(short(hold), state));
            } else if !normal_here && let Some(held) = app.layer_held_by(selected) {
                summary.append(&note(&format!("· When held: the {} layer", held.name)));
            }
            // Where the behavior comes from, when the deck shows a scope.
            if let Some(effective) = &effective
                && !effective.own
            {
                let from = app.inherited_from(effective.mapping);
                summary.append(&note(&format!("· from {from}")));
            } else if effective.is_some() && app.in_specific_scope() {
                summary.append(&note(&format!("· {}", app.here_label())));
            }
        }

        let own_normal = normal_here && !inherited;
        let offer_normal = layer.is_none() && app.in_specific_scope() && !own_normal;
        self.normal_here.set_visible(offer_normal);
        if offer_normal {
            let here = app.here_label();
            let name = app.key_name(selected);
            self.normal_button.set_label(&format!("Normal key {here}"));
            let elsewhere = mapping
                .filter(|mapping| !mapping.normal)
                .and_then(|mapping| mapping.tap.as_deref());
            self.normal_why.set_label(&match elsewhere {
                Some(tap) => format!(
                    "Keeps {name} as it is {here}, even though it is {} elsewhere.",
                    short(tap)
                ),
                None => format!("Keeps {name} as it is {here}."),
            });
        }

        // Only a search changed some other way than by typing it (a
        // category chosen clears it) is put into the field.
        if !self.typing.echoed(&app.query) && self.search.text() != app.query {
            self.search.set_text(&app.query);
        }
        self.record.set_label(if app.capture {
            "Cancel recording · Esc"
        } else {
            "Record a key"
        });

        // The category shown, unless a search runs across them all.
        let query = app.query.trim().to_lowercase();
        let group = app.category.unwrap_or_else(|| auto_group(selected));
        for (name, tab) in &self.tabs {
            tab.set_active(query.is_empty() && *name == group);
        }
        let wanted = (query.clone(), group);
        if self.listed.as_ref() != Some(&wanted) {
            self.list(&query, group, sender);
            self.listed = Some(wanted);
        }
        self.grid.set_visible(!self.cells.is_empty());
        self.empty.set_visible(self.cells.is_empty());

        // Which action is the key's, in the mode being edited.
        let from_mods: Vec<&str> = MODS
            .iter()
            .zip(app.from_mods)
            .filter_map(|(name, on)| on.then_some(*name))
            .collect();
        let combos = app.combos_for(&key_name(selected));
        for (action, cell) in &self.cells {
            let active = if layer.is_some() {
                job.map(|job| job.action.as_str()) == Some(*action)
            } else {
                match app.mode {
                    Mode::Combo => combos.iter().any(|(_, _, rule)| {
                        rule.to.key == *action
                            && rule
                                .from
                                .mods
                                .iter()
                                .map(String::as_str)
                                .eq(from_mods.iter().copied())
                    }),
                    Mode::Hold => mapping.and_then(|m| m.hold.as_deref()) == Some(*action),
                    Mode::Tap => mapping.and_then(|m| m.tap.as_deref()) == Some(*action),
                }
            };
            set_class(cell, "active", active);
        }

        let hint = if app.capture {
            "Recording output — press a key, or Escape to cancel".to_owned()
        } else if let Some(layer) = layer {
            format!(
                "Choose what {} does while {} is held",
                app.key_name(selected),
                app.key_name(&layer.trigger)
            )
        } else {
            match app.mode {
                Mode::Combo => "Also listed under Shortcuts",
                Mode::Hold => "Runs when the key is held",
                Mode::Tap => "Choose an action for a normal press",
            }
            .to_owned()
        };
        let mut applies = format!("Applies to {}", app.device_label(&app.device));
        if let Some(scope) = app.active_app_scope() {
            applies.push_str(&format!(" in {}", scope.name));
        }
        self.hint.set_label(&format!(
            "{hint} · {applies}. Changes save and apply automatically."
        ));

        // A layer job is a plain action: nothing to hold, combine, or
        // swap.
        self.advanced_toggle.set_visible(layer.is_none());
        self.advanced_toggle.set_label(if app.advanced {
            "Hide advanced options"
        } else {
            "Advanced options"
        });
        self.advanced.set_visible(layer.is_none() && app.advanced);
        for (mode, toggle) in &self.modes {
            toggle.set_active(app.mode == *mode);
        }
        self.combo.set_visible(app.mode == Mode::Combo);
        for (toggle, on) in self.from_mods.iter().zip(app.from_mods) {
            toggle.set_active(on);
        }
        for (toggle, on) in self.to_mods.iter().zip(app.to_mods) {
            toggle.set_active(on);
        }
        self.combo_from.set_label(&if from_mods.is_empty() {
            "pick a modifier →".to_owned()
        } else {
            format!("{} + {} →", from_mods.join(" + "), app.key_name(selected))
        });
        self.combo_warning.set_visible(from_mods.is_empty());

        while let Some(child) = self.combos.first_child() {
            self.combos.remove(&child);
        }
        if !combos.is_empty() {
            self.combos.append(&note(&format!(
                "{} combination{} on this key",
                combos.len(),
                if combos.len() == 1 { "" } else { "s" }
            )));
        }
        for (group, rule_index, rule) in combos {
            let from = format!("{}+{}", rule.from.mods.join("+"), rule.from.key);
            let to = if rule.to.mods.is_empty() {
                rule.to.key.clone()
            } else {
                format!("{}+{}", rule.to.mods.join("+"), rule.to.key)
            };
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            row.append(&gtk::Label::new(Some(&format!("{from} → {to}"))));
            let remove = gtk::Button::with_label("Remove shortcut");
            let press = sends(sender, move || Message::RemoveCombo {
                group,
                rule: rule_index,
            });
            remove.connect_clicked(move |_| press());
            row.append(&remove);
            self.combos.append(&row);
        }

        // Two-way swap.
        let own = app.mapping(selected);
        let tap = own.and_then(|mapping| mapping.tap.as_deref());
        let swap = tap.map_or_else(
            || "set a tap action first".to_owned(),
            |tap| format!("{} → {}", short(tap), app.key_name(selected)),
        );
        self.swap.set_label(&format!("Two-way swap · {swap}"));
        self.swap.set_sensitive(tap.is_some());
        self.swap
            .set_active(own.is_some_and(|mapping| mapping.swap));

        // In a scope, restoring means giving up the key's own mapping
        // there, so it is offered only while the key has one.
        let has_own = app.own_mapping(selected).is_some();
        let (restore, enabled) = if app.layer.is_some() {
            ("Back to normal in this layer", true)
        } else if app.app_scope.is_some() {
            ("Same as all applications", has_own)
        } else if !model::every_device(&app.device) {
            ("Same as all keyboards", has_own)
        } else {
            ("Restore original key", true)
        };
        self.restore.set_label(restore);
        self.restore.set_sensitive(enabled);
    }

    /// Fill the grid with the actions of `group`, or, while searching,
    /// with those of every group that match `query`.
    fn list(&mut self, query: &str, group: &'static str, sender: &ComponentSender<Shell>) {
        self.grid.remove_all();
        let actions = ACTION_GROUPS
            .iter()
            .filter(|(name, _)| !query.is_empty() || *name == group)
            .flat_map(|(name, actions)| actions.iter().map(move |action| (*action, *name)))
            .filter(|(action, _)| query.is_empty() || action.to_lowercase().contains(query));
        self.cells = actions
            .map(|(action, group)| {
                let label = if group == "Punctuation" {
                    format!("{}  {action}", short(action))
                } else {
                    action.to_owned()
                };
                let cell = gtk::Button::builder()
                    .label(label)
                    .css_classes(["action"])
                    .build();
                let press = sends(sender, move || Message::PickAction(action.to_owned()));
                cell.connect_clicked(move |_| press());
                self.grid.insert(&cell, -1);
                (action, cell)
            })
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;

    /// The window with Caps Lock's editor open.
    fn editing_caps_lock() -> Driver {
        let driver = Driver::start();
        driver.press("Caps");
        driver
    }

    #[gtk::test]
    fn pressing_a_cap_opens_its_editor() {
        let driver = editing_caps_lock();

        driver.expect_shown(&[
            "Make Caps act as…",
            "Now:",
            "default",
            "Record a key",
            "Escape",
            "Choose an action for a normal press · Applies to All keyboards. \
             Changes save and apply automatically.",
            "Advanced options",
            "Restore original key",
            "Done",
        ]);
        assert!(!driver.shows("Esc"), "the editor covers the deck");
    }

    #[gtk::test]
    fn choosing_an_action_remaps_the_key() {
        let driver = editing_caps_lock();

        driver.press("Escape");

        let tap = driver
            .app()
            .mapping("CapsLock")
            .and_then(|mapping| mapping.tap.clone());
        assert_eq!(tap.as_deref(), Some("Escape"));
        // "Now:" names what the key sends, as the deck would draw it.
        driver.expect_shown(&["Now:", "Esc"]);
        assert!(!driver.shows("default"));
    }

    #[gtk::test]
    fn searching_lists_matching_actions_from_every_category() {
        let driver = editing_caps_lock();

        driver.search("volume");

        assert_eq!(driver.app().query, "volume");
        driver.expect_shown(&["Volume Up", "Volume Down"]);
        assert!(!driver.shows("Escape"));

        driver.search("no such key");
        assert_eq!(driver.app().query, "no such key");
        driver.expect_shown(&[
            "No matching actions. Try a key name such as Escape, or record a key.",
        ]);
    }

    #[gtk::test]
    fn a_category_lists_its_actions() {
        let driver = editing_caps_lock();

        driver.press("Media");

        driver.expect_shown(&["Play/Pause", "Mute"]);
        assert!(!driver.shows("Escape"));
    }

    /// Choosing a category ends a search, and the field shows that.
    #[gtk::test]
    fn choosing_a_category_clears_the_search() {
        let driver = editing_caps_lock();
        driver.search("volume");

        driver.press("Media");

        assert_eq!(driver.app().query, "");
        assert_eq!(driver.searched(), "");
        driver.expect_shown(&["Play/Pause"]);
    }

    #[gtk::test]
    fn advanced_options_set_what_a_held_key_does() {
        let driver = editing_caps_lock();
        assert!(!driver.shows("When held"));

        driver.press("Advanced options");
        driver.expect_shown(&["Hide advanced options", "When held", "With other keys"]);
        driver.press("When held");
        assert_eq!(driver.app().mode, Mode::Hold);
        driver.expect_shown(&["Runs when the key is held · Applies to All keyboards. \
             Changes save and apply automatically."]);
        driver.press("Left Control");

        let hold = driver
            .app()
            .mapping("CapsLock")
            .and_then(|mapping| mapping.hold.clone());
        assert_eq!(hold.as_deref(), Some("Left Control"));
        driver.expect_shown(&["· When held:"]);
    }

    #[gtk::test]
    fn a_shortcut_needs_a_modifier_on_the_input_side() {
        let driver = editing_caps_lock();
        driver.press("Advanced options");

        driver.press("With other keys");

        assert_eq!(driver.app().mode, Mode::Combo);
        driver.expect_shown(&[
            "WITH",
            "SEND",
            "Also listed under Shortcuts · Applies to All \
             keyboards. Changes save and apply automatically.",
        ]);
    }

    #[gtk::test]
    fn restoring_puts_the_key_back() {
        let driver = editing_caps_lock();
        driver.press("Escape");
        assert!(driver.app().mapping("CapsLock").is_some());

        driver.press("Restore original key");

        assert!(driver.app().mapping("CapsLock").is_none());
    }

    #[gtk::test]
    fn done_and_escape_close_the_editor() {
        let driver = editing_caps_lock();
        driver.press("Done");
        assert!(!driver.shows("Record a key"), "the dialog goes at once");
        driver.expect_shown(&["Esc"]);
        // The application takes its moment over closing, and is told
        // when that is over.
        driver.wait_for(|driver| driver.app().selected.is_none());

        driver.press("Caps");
        driver.expect_shown(&["Record a key"]);
        driver.escape();
        assert!(!driver.shows("Record a key"));
        driver.wait_for(|driver| driver.app().selected.is_none());
    }

    /// Escape calls off a recording before it closes the editor.
    #[gtk::test]
    fn escape_ends_a_recording_first() {
        let driver = editing_caps_lock();

        driver.press("Record a key");
        assert!(driver.app().capture);
        driver.expect_shown(&["Cancel recording · Esc"]);
        driver.escape();

        assert!(!driver.app().capture);
        assert_eq!(driver.app().selected, Some("CapsLock"), "still editing");
        driver.expect_shown(&["Record a key"]);
    }

    /// Not a check: pictures of the editor for a person to judge.
    #[gtk::test]
    fn screenshot_the_editor() {
        let driver = editing_caps_lock();
        driver.press("Escape");
        driver.capture("editor");
        driver.press("Advanced options");
        driver.press("With other keys");
        driver.capture("editor-advanced");
    }
}
