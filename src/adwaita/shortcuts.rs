//! The shortcuts view: the profile's shortcut groups, in sections per
//! application scope, and the dialog that records a shortcut. It is
//! `ui::shortcuts` in libadwaita's terms.

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk;

use super::{Input, Shell, Typing, choice, clear, popover, sends, set_class, sync_popover};
use crate::app::{App, EditRule, Message, Popover, Side, View};
use crate::model::{AppScope, Chord, Group, MODS, ModifierSide, modifier_short, parse_modifier};

/// What the field naming a shortcut asks for.
pub const NOTE_HINT: &str = "Name this shortcut";

/// A line of quieter text that wraps.
fn note(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label"])
        .xalign(0.0)
        .wrap(true)
        .build()
}

/// A small heading over what follows it.
fn eyebrow(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label", "caption-heading"])
        .xalign(0.0)
        .build()
}

/// One part of a chord: a modifier, a key, or what stands in for one.
fn pill(text: &str, kind: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["pill", kind])
        .build()
}

/// A chord as pills: its modifiers, then its key.
fn chord_pills(chord: &Chord) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    if chord.is_empty() {
        row.append(&pill("—", "empty"));
        return row;
    }
    for modifier in &chord.mods {
        if modifier == "Any" {
            row.append(&pill("Any modifier", "any"));
        } else {
            row.append(&pill(&modifier_short(modifier), "mod"));
        }
    }
    if !chord.key.is_empty() {
        row.append(&pill(&chord.key, "key"));
    }
    row
}

fn new_group_button(sender: &ComponentSender<Shell>) -> gtk::Button {
    let button = gtk::Button::builder()
        .label("+ New group")
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .build();
    sends(&button, sender, Message::AddGroup);
    button
}

/// What the page was last built for.
#[derive(PartialEq, Eq)]
struct Listed {
    groups: Vec<Group>,
    scopes: Vec<AppScope>,
    editing: Option<EditRule>,
}

pub struct Shortcuts {
    root: gtk::ScrolledWindow,
    page: gtk::Box,
    listed: Option<Listed>,
    /// Each group's scope chooser, by the group's place.
    choosers: Vec<gtk::Popover>,
}

impl Shortcuts {
    pub fn new() -> Self {
        let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
        page.set_margin_top(24);
        page.set_margin_bottom(28);
        page.set_margin_start(30);
        page.set_margin_end(30);
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&page)
            .build();
        Self {
            root,
            page,
            listed: None,
            choosers: Vec::new(),
        }
    }

    pub fn widget(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    /// Bring the page in line with `app`.
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        if app.view != View::Shortcuts {
            return;
        }
        let wanted = Listed {
            groups: app.groups().to_vec(),
            scopes: app.app_scopes().to_vec(),
            editing: app.edit_rule,
        };
        if self.listed.as_ref() != Some(&wanted) {
            self.build(app, sender);
            self.listed = Some(wanted);
        }
        for (index, chooser) in self.choosers.iter().enumerate() {
            sync_popover(chooser, app.popover == Some(Popover::GroupScope(index)));
        }
    }

    /// Build the page anew: the heading, then the groups or what
    /// stands in for them.
    fn build(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        clear(&self.page);
        let groups = app.groups();
        self.choosers = groups.iter().map(|_| gtk::Popover::new()).collect();

        let titles = gtk::Box::new(gtk::Orientation::Vertical, 5);
        titles.set_hexpand(true);
        let title = gtk::Label::builder()
            .label("Shortcuts")
            .css_classes(["title-2"])
            .xalign(0.0)
            .build();
        titles.append(&title);
        if !groups.is_empty() {
            titles.append(&note(
                "Rules match top to bottom — the first group that matches wins, and a group limited to an application comes before the rest.",
            ));
        }
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        heading.append(&titles);
        heading.append(&new_group_button(sender));
        self.page.append(&heading);

        if groups.is_empty() {
            let empty = gtk::Box::new(gtk::Orientation::Vertical, 12);
            empty.set_halign(gtk::Align::Center);
            empty.set_margin_top(64);
            empty.set_margin_bottom(56);
            let none = gtk::Label::builder()
                .label("No shortcut rules in this profile")
                .css_classes(["title-4"])
                .build();
            let about = note(
                "Shortcut rules turn one combination into another, optionally only inside a chosen application.",
            );
            about.set_justify(gtk::Justification::Center);
            about.set_max_width_chars(50);
            let add = new_group_button(sender);
            add.set_halign(gtk::Align::Center);
            empty.append(&none);
            empty.append(&about);
            empty.append(&add);
            self.page.append(&empty);
        }

        for (label, members) in app.group_sections() {
            if let Some(label) = label {
                let label = eyebrow(&label);
                label.set_margin_top(6);
                self.page.append(&label);
            }
            for index in members {
                let card = self.group_card(app, index, sender);
                self.page.append(&card);
            }
        }
    }

    /// One group: its heading with the application it is limited to,
    /// its shortcuts two to a line, and the way to add one.
    fn group_card(&mut self, app: &App, index: usize, sender: &ComponentSender<Shell>) -> gtk::Box {
        let group = &app.groups()[index];
        let heading = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let name = gtk::Label::builder()
            .label(group.name.as_str())
            .css_classes(["heading"])
            .build();
        heading.append(&name);

        // The scope chip opens the chooser: every application, one of
        // the profile's application scopes, or a new one.
        let (chooser, rows) = popover(Popover::GroupScope(index), sender);
        rows.set_width_request(258);
        let scope = |name: &str, detail: &[&str], id: &str| {
            let row = choice(name, detail, group.scope == id);
            let message = Message::SetGroupScope {
                group: index,
                scope: id.to_owned(),
            };
            sends(&row, sender, message);
            rows.append(&row);
        };
        scope("All applications", &[], "");
        for known in app.app_scopes() {
            scope(&known.name, &[&known.members()], &known.id);
        }
        rows.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let new = choice("New application…", &[], false);
        sends(&new, sender, Message::GroupAppScope(index));
        rows.append(&new);
        let scoped = app.app_scopes().iter().any(|scope| scope.id == group.scope);
        let chip = gtk::MenuButton::builder()
            .label(app.app_scope_name(&group.scope))
            .popover(&chooser)
            .always_show_arrow(true)
            .tooltip_text(format!("Where {} applies", group.name))
            .css_classes(["scope-menu"])
            .build();
        set_class(&chip, "scoped", scoped);
        heading.append(&chip);
        self.choosers[index] = chooser;

        if group.any_mod {
            heading.append(&pill("Any modifier", "any"));
        }
        let count = note(&format!(
            "{} rule{}",
            group.rules.len(),
            if group.rules.len() == 1 { "" } else { "s" }
        ));
        count.set_hexpand(true);
        count.set_xalign(1.0);
        heading.append(&count);
        let enabled = gtk::ToggleButton::builder()
            .label(if group.enabled { "Enabled" } else { "Paused" })
            .active(group.enabled)
            .build();
        sends(&enabled, sender, Message::ToggleGroup(index));
        heading.append(&enabled);

        // The shortcuts, two to a line.
        let mut cells: Vec<gtk::Button> = group
            .rules
            .iter()
            .enumerate()
            .map(|(rule_index, rule)| {
                let content = gtk::Box::new(gtk::Orientation::Horizontal, 9);
                content.append(&chord_pills(&rule.from));
                content.append(&gtk::Label::new(Some("→")));
                content.append(&chord_pills(&rule.to));
                if !rule.note.is_empty() {
                    let named = note(&rule.note);
                    named.set_hexpand(true);
                    named.set_xalign(1.0);
                    content.append(&named);
                }
                let cell = gtk::Button::builder()
                    .child(&content)
                    .css_classes(["rule"])
                    .build();
                let edit = EditRule {
                    group: index,
                    rule: Some(rule_index),
                };
                set_class(&cell, "editing", app.edit_rule == Some(edit));
                set_class(&cell, "paused", !group.enabled);
                let message = Message::EditRule {
                    group: index,
                    rule: Some(rule_index),
                };
                sends(&cell, sender, message);
                cell
            })
            .collect();
        let add = gtk::Button::builder()
            .label("+ Add shortcut")
            .css_classes(["rule", "add"])
            .build();
        let message = Message::EditRule {
            group: index,
            rule: None,
        };
        sends(&add, sender, message);
        cells.push(add);

        let grid = gtk::Grid::builder()
            .column_spacing(8)
            .row_spacing(8)
            .column_homogeneous(true)
            .build();
        for (place, cell) in cells.iter().enumerate() {
            // A handful of shortcuts to a group: the casts are exact.
            grid.attach(cell, (place % 2) as i32, (place / 2) as i32, 1, 1);
        }

        let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
        card.add_css_class("card");
        card.add_css_class("group");
        card.append(&heading);
        card.append(&grid);
        card
    }
}

/// What a shortcut's two chords are drawn from.
#[derive(PartialEq, Eq)]
struct Drawn {
    /// What is pressed and what is sent, once recorded at all.
    chords: Option<(Chord, Chord)>,
    /// The side listening.
    recording: Option<Side>,
    /// The modifiers held right now.
    held: [bool; 4],
}

/// The dialog that edits one shortcut: what is pressed, what is sent
/// instead, its name, and how its group treats other modifiers.
pub struct RuleEditor {
    dialog: adw::Dialog,
    title: adw::WindowTitle,
    name: gtk::Entry,
    naming: Typing,
    sides: [(Side, gtk::Button, gtk::Box); 2],
    /// The side choosers of the input chord's modifiers, by position.
    choosers: Vec<gtk::Popover>,
    /// What the two chords were last drawn for. They are drawn again
    /// only when it changes, so an open chooser is not pulled away.
    drawn: Option<Drawn>,
    hint: gtk::Label,
    any_mod: gtk::ToggleButton,
    done: gtk::Button,
}

impl RuleEditor {
    /// Build the dialog and show it over `parent`.
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 14);
        column.set_margin_top(6);
        column.set_margin_bottom(18);
        column.set_margin_start(18);
        column.set_margin_end(18);

        // A name for the shortcut, shown beside it in the group.
        let name = gtk::Entry::builder().placeholder_text(NOTE_HINT).build();
        let naming = Typing::default();
        let sent = naming.clone();
        let typed = sender.clone();
        name.connect_changed(move |name| {
            let text = String::from(name.text());
            sent.sent(&text);
            typed.input(Input::App(Message::RuleNote(text)));
        });
        column.append(&name);

        // When I press → send instead.
        let chords = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        let sides =
            [("When I press", Side::From), ("Send instead", Side::To)].map(|(label, side)| {
                let record = gtk::Button::new();
                let pressed = sender.clone();
                record.connect_clicked(move |_| pressed.input(Input::ToggleRecording(side)));
                let label = eyebrow(label);
                label.set_hexpand(true);
                let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                top.append(&label);
                top.append(&record);
                let chord = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                chord.add_css_class("chord");
                let section = gtk::Box::new(gtk::Orientation::Vertical, 7);
                section.set_hexpand(true);
                section.append(&top);
                section.append(&chord);
                chords.append(&section);
                if side == Side::From {
                    let arrow = gtk::Label::builder()
                        .label("→")
                        .css_classes(["title-3"])
                        .valign(gtk::Align::End)
                        .margin_bottom(8)
                        .build();
                    chords.append(&arrow);
                }
                (side, record, chord)
            });
        column.append(&chords);
        let hint = note("");
        column.append(&hint);

        column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        column.append(&eyebrow("Group behaviour"));
        let any_mod = gtk::ToggleButton::builder()
            .label("Ignore modifiers · any held")
            .halign(gtk::Align::Start)
            .build();
        sends(&any_mod, sender, Message::ToggleAnyMod);
        column.append(&any_mod);
        column.append(&note(
            "Matches the shortcut even while Shift, Ctrl, Alt or Super is held.",
        ));

        let delete = gtk::Button::builder()
            .label("Delete shortcut")
            .css_classes(["flat", "error"])
            .build();
        sends(&delete, sender, Message::DeleteRule);
        let done = gtk::Button::builder()
            .label("Done")
            .css_classes(["suggested-action"])
            .hexpand(true)
            .halign(gtk::Align::End)
            .width_request(104)
            .build();
        sends(&done, sender, Message::CloseEdit);
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        footer.set_margin_top(10);
        footer.set_margin_bottom(10);
        footer.set_margin_start(18);
        footer.set_margin_end(18);
        footer.append(&delete);
        footer.append(&done);

        let title = adw::WindowTitle::new("", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&column));
        view.add_bottom_bar(&footer);
        let dialog = adw::Dialog::builder()
            .content_width(640)
            .child(&view)
            // Closing is the application's to decide: Escape ends a
            // recording before it closes the editor.
            .can_close(false)
            .build();
        let escape = sender.clone();
        dialog.connect_close_attempt(move |_| escape.input(Input::Escape));
        dialog.present(Some(parent));

        Self {
            dialog,
            title,
            name,
            naming,
            sides,
            choosers: Vec::new(),
            drawn: None,
            hint,
            any_mod,
            done,
        }
    }

    /// Take the dialog away.
    pub fn close(&self) {
        self.dialog.force_close();
    }

    /// Bring the dialog in line with `app`, which has a shortcut being
    /// edited.
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        let Some(edit) = app.edit_rule else {
            return;
        };
        let Some(group) = app.groups().get(edit.group) else {
            return;
        };
        let rule = edit.rule.and_then(|index| group.rules.get(index));
        self.title.set_title(&group.name);
        self.title.set_subtitle(&app.app_scope_name(&group.scope));

        // A shortcut has a name once it has been recorded at all.
        self.name.set_visible(rule.is_some());
        let held = rule.map_or("", |rule| rule.note.as_str());
        if !self.naming.echoed(held) && self.name.text() != held {
            self.name.set_text(held);
        }

        let wanted = Drawn {
            chords: rule.map(|rule| (rule.from.clone(), rule.to.clone())),
            recording: app.recording,
            held: app.held_mods(),
        };
        if self.drawn.as_ref() != Some(&wanted) {
            self.draw_chords(app, rule, sender);
            self.drawn = Some(wanted);
        }
        let open = match app.popover {
            Some(Popover::ModifierSide(index)) => Some(index),
            _ => None,
        };
        for (index, chooser) in self.choosers.iter().enumerate() {
            sync_popover(chooser, open == Some(index));
        }

        self.hint.set_label(app.rule_hint());
        self.any_mod.set_active(group.any_mod);
        self.done
            .set_sensitive(rule.is_some_and(crate::model::Rule::is_complete));
    }

    /// Draw both chords, and the Record button over each.
    fn draw_chords(
        &mut self,
        app: &App,
        rule: Option<&crate::model::Rule>,
        sender: &ComponentSender<Shell>,
    ) {
        self.choosers.clear();
        for (side, record, chord) in &self.sides {
            let recording = app.recording == Some(*side);
            record.set_label(if recording { "Listening…" } else { "Record" });
            set_class(record, "suggested-action", recording);
            set_class(chord, "recording", recording);
            clear(chord);
            let recorded = rule.map(|rule| match side {
                Side::From => &rule.from,
                Side::To => &rule.to,
            });
            if recording {
                // While listening, the modifiers held right now show up
                // as they are pressed; the key that completes the chord
                // is still to come.
                for (name, on) in MODS.iter().zip(app.held_mods()) {
                    if on {
                        chord.append(&pill(name, "mod"));
                    }
                }
                chord.append(&pill("…", "empty"));
            } else if *side == Side::From
                && let Some(recorded) = recorded.filter(|chord| !chord.is_empty())
            {
                // The input chord's modifiers open the side chooser.
                for (index, modifier) in recorded.mods.iter().enumerate() {
                    if modifier == "Any" {
                        chord.append(&pill("Any modifier", "any"));
                        continue;
                    }
                    let (chooser, rows) = popover(Popover::ModifierSide(index), sender);
                    rows.set_width_request(258);
                    modifier_sides(&rows, modifier, index, sender);
                    let button = gtk::MenuButton::builder()
                        .label(modifier_short(modifier))
                        .popover(&chooser)
                        .tooltip_text("Match either key of the pair, or one side")
                        .css_classes(["modifier-menu"])
                        .valign(gtk::Align::Center)
                        .build();
                    chord.append(&button);
                    self.choosers.push(chooser);
                }
                if !recorded.key.is_empty() {
                    chord.append(&pill(&recorded.key, "key"));
                }
            } else {
                chord.append(&chord_pills(recorded.unwrap_or(&Chord::default())));
            }
        }
    }
}

/// The side chooser of one modifier in the input chord: either key of
/// the pair, or one side alone.
fn modifier_sides(rows: &gtk::Box, modifier: &str, index: usize, sender: &ComponentSender<Shell>) {
    let Some((family, side)) = parse_modifier(modifier) else {
        rows.append(&note("No modifier here."));
        return;
    };
    let key = MODS[family];
    for (choose, name, about) in [
        (
            ModifierSide::Either,
            format!("Either {key} key"),
            "matches the left and the right one",
        ),
        (
            ModifierSide::Left,
            format!("Left {key} only"),
            "the right one leaves this shortcut alone",
        ),
        (
            ModifierSide::Right,
            format!("Right {key} only"),
            "the left one leaves this shortcut alone",
        ),
    ] {
        let row = choice(&name, &[about], side == choose);
        let message = Message::SetModifierSide {
            index,
            side: choose,
        };
        sends(&row, sender, message);
        rows.append(&row);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;
    use crate::monitor;

    fn key(code: evdev::KeyCode, event: fn(u16) -> monitor::KeyEvent) -> Message {
        Message::Monitor(monitor::Event::Key {
            device: PathBuf::from("/dev/input/test"),
            event: event(code.0),
        })
    }

    fn down(code: evdev::KeyCode) -> Message {
        key(code, monitor::KeyEvent::Pressed)
    }

    fn up(code: evdev::KeyCode) -> Message {
        key(code, monitor::KeyEvent::Released)
    }

    /// The shortcuts page with one group.
    fn a_group() -> Driver {
        let driver = Driver::start();
        driver.press("Shortcuts");
        driver.press("+ New group");
        driver
    }

    /// A group with Super+C recorded as Ctrl+Shift+C, its editor open.
    fn a_recorded_shortcut() -> Driver {
        let driver = a_group();
        driver.press("+ Add shortcut");
        // The editor opens listening for what is pressed.
        driver.deliver(down(evdev::KeyCode::KEY_LEFTMETA));
        driver.deliver(down(evdev::KeyCode::KEY_C));
        driver.deliver(up(evdev::KeyCode::KEY_C));
        driver.deliver(up(evdev::KeyCode::KEY_LEFTMETA));
        if driver.app().recording != Some(Side::To) {
            driver.press_last("Record");
        }
        driver.deliver(down(evdev::KeyCode::KEY_LEFTCTRL));
        driver.deliver(down(evdev::KeyCode::KEY_LEFTSHIFT));
        driver.deliver(down(evdev::KeyCode::KEY_C));
        driver.deliver(up(evdev::KeyCode::KEY_C));
        driver.deliver(up(evdev::KeyCode::KEY_LEFTSHIFT));
        driver.deliver(up(evdev::KeyCode::KEY_LEFTCTRL));
        driver
    }

    #[gtk::test]
    fn a_profile_without_shortcuts_says_what_they_are() {
        let driver = Driver::start();

        driver.press("Shortcuts");

        driver.expect_shown(&[
            "Shortcuts",
            "No shortcut rules in this profile",
            "Shortcut rules turn one combination into another, optionally only inside a chosen application.",
            "+ New group",
        ]);
        assert!(!driver.shows("Applies to"), "there is no deck to scope");
    }

    #[gtk::test]
    fn a_new_group_is_listed_with_room_for_shortcuts() {
        let driver = a_group();

        assert_eq!(driver.app().groups().len(), 1);
        let name = driver.app().groups()[0].name.clone();
        driver.expect_shown(&[
            &name,
            "All applications",
            "0 rules",
            "Enabled",
            "+ Add shortcut",
        ]);
        assert!(!driver.shows("No shortcut rules in this profile"));

        driver.press("Enabled");
        assert!(!driver.app().groups()[0].enabled);
        driver.expect_shown(&["Paused"]);
    }

    #[gtk::test]
    fn a_shortcut_is_recorded_side_by_side() {
        let driver = a_group();

        driver.press("+ Add shortcut");
        driver.expect_shown(&[
            "When I press",
            "Send instead",
            "Group behaviour",
            "Delete shortcut",
            "Done",
        ]);
        assert!(!driver.can_press("Done"), "nothing is recorded yet");
        drop(driver);

        let driver = a_recorded_shortcut();
        let rule = driver.app().groups()[0].rules[0].clone();
        assert_eq!(rule.from.mods, ["Super"]);
        assert_eq!(rule.to.mods, ["Ctrl", "Shift"]);
        assert!(rule.is_complete());
        driver.expect_shown(&[driver.app().rule_hint()]);
        assert!(driver.can_press("Done"));
    }

    #[gtk::test]
    fn a_shortcut_is_named_and_listed_in_its_group() {
        let driver = a_recorded_shortcut();

        driver.type_into(NOTE_HINT, "Copy in the terminal");
        assert_eq!(
            driver.app().groups()[0].rules[0].note,
            "Copy in the terminal"
        );
        driver.press("Done");
        driver.wait_for(|driver| driver.app().edit_rule.is_none());

        driver.expect_shown(&["1 rule", "Copy in the terminal", "→"]);
        assert!(!driver.shows("When I press"), "the editor closed");
    }

    #[gtk::test]
    fn a_key_that_shortcuts_start_from_is_marked_on_the_deck() {
        let driver = a_recorded_shortcut();
        driver.press("Done");
        driver.wait_for(|driver| driver.app().edit_rule.is_none());

        driver.press("Keyboard");

        driver.expect_shown(&["⌘"]);
        assert_eq!(driver.marked("cap-badge"), 1, "only C starts a shortcut");
        driver.capture("deck-shortcut-badge");
    }

    #[gtk::test]
    fn a_group_can_ignore_other_modifiers() {
        let driver = a_recorded_shortcut();

        driver.press("Ignore modifiers · any held");

        assert!(driver.app().groups()[0].any_mod);
    }

    #[gtk::test]
    fn a_modifier_can_be_matched_on_one_side() {
        let driver = a_recorded_shortcut();
        if driver.app().recording.is_some() {
            driver.escape();
        }

        driver.press("Match either key of the pair, or one side");
        assert_eq!(driver.app().popover, Some(Popover::ModifierSide(0)));
        driver.expect_shown(&["Either Super key", "Left Super only", "Right Super only"]);
        driver.press("Right Super only");

        let from = driver.app().groups()[0].rules[0].from.clone();
        assert_eq!(
            parse_modifier(&from.mods[0]).map(|(_, side)| side),
            Some(ModifierSide::Right)
        );
    }

    #[gtk::test]
    fn deleting_a_shortcut_takes_it_out_of_its_group() {
        let driver = a_recorded_shortcut();

        driver.press("Delete shortcut");
        driver.wait_for(|driver| driver.app().edit_rule.is_none());

        assert!(driver.app().groups()[0].rules.is_empty());
        driver.expect_shown(&["0 rules"]);
    }

    #[gtk::test]
    fn a_group_can_be_limited_to_an_application() {
        let driver = a_group();
        let name = driver.app().groups()[0].name.clone();

        driver.press(&format!("Where {name} applies"));
        assert_eq!(driver.app().popover, Some(Popover::GroupScope(0)));
        driver.expect_shown(&["New application…"]);
        driver.press("New application…");

        assert!(
            driver.app().picker.is_some(),
            "the application picker opens"
        );
        driver.expect_shown(&["Add an application"]);
    }

    /// Not a check: pictures of the shortcuts for a person to judge.
    #[gtk::test]
    fn screenshot_the_shortcuts() {
        let driver = a_recorded_shortcut();
        driver.type_into(NOTE_HINT, "Copy in the terminal");
        driver.capture("shortcut-editor");
        driver.press("Done");
        driver.wait_for(|driver| driver.app().edit_rule.is_none());
        driver.capture("shortcuts");
    }
}
