//! The shortcuts view: the profile's shortcut groups, in sections per
//! application scope, and the dialog that records a shortcut.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover as Popup;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, Div, ElementId, Entity, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use gpui_kit::assets::IconName;

use super::Shell;
use super::header::open_change;
use super::icons::icon;
use super::widgets::{
    Dialog, Pill, body, choice, disabled_if, eyebrow, flat_danger, footer, heading, menu, muted,
    palette, pill, plain, row, sends, sends_to, separator, suggested, text, title, toggle,
};
use crate::app::{EditRule, Message, Popover, Side};
use crate::model::{Chord, MODS, ModifierSide, modifier_short, parse_modifier};

/// What the field naming a shortcut asks for.
pub const NOTE_HINT: &str = "Name this shortcut";

/// A chord as pills: its modifiers, then its key.
fn chord_pills(chord: &Chord, cx: &App) -> Div {
    let mut pills = h_flex().gap(px(4.0));
    if chord.is_empty() {
        return pills.child(pill("—", Pill::Empty, cx));
    }
    for modifier in &chord.mods {
        pills = if modifier == "Any" {
            pills.child(pill("Any modifier", Pill::Any, cx))
        } else {
            pills.child(pill(modifier_short(modifier), Pill::Modifier, cx))
        };
    }
    if !chord.key.is_empty() {
        pills = pills.child(pill(chord.key.clone(), Pill::Key, cx));
    }
    pills
}

/// What a rule does, drawn the way the page draws one: Ctrl C turned
/// into Ctrl Shift C, as a terminal would want it.
fn example_rule(cx: &App) -> gpui_kit::Div {
    h_flex()
        .items_center()
        .gap(px(6.0))
        .child(pill("Ctrl", Pill::Modifier, cx))
        .child(pill("C", Pill::Key, cx))
        .child(
            text("→", 16.0)
                .text_color(palette(cx).accent_text)
                .px(px(6.0)),
        )
        .child(pill("Ctrl", Pill::Modifier, cx))
        .child(pill("Shift", Pill::Modifier, cx))
        .child(pill("C", Pill::Key, cx))
}

fn new_group_button(id: &'static str, cx: &mut Context<Shell>) -> Button {
    suggested(id, "New group")
        .icon(icon(IconName::Plus))
        .on_click(sends(cx, Message::AddGroup))
}

/// The page: the heading, then the groups or what stands in for them.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let groups = app.groups();
    let mut page = v_flex()
        .w_full()
        .gap(px(12.0))
        .px(px(30.0))
        .pt(px(24.0))
        .pb(px(28.0));

    let mut titles = v_flex().flex_1().gap(px(5.0)).child(title("Shortcuts"));
    if !groups.is_empty() {
        titles = titles.child(muted(
            "Rules match top to bottom — the first group that matches wins, and a group \
             limited to an application comes before the rest.",
            cx,
        ));
    }
    page = page.child(
        h_flex()
            .items_start()
            .gap(px(12.0))
            .child(titles)
            // With no groups, the one way to start is the empty page's.
            .when(!groups.is_empty(), |heading| {
                heading.child(new_group_button("new-group", cx))
            }),
    );

    if groups.is_empty() {
        page = page.child(
            v_flex()
                .w_full()
                .items_center()
                .gap(px(12.0))
                .mt(px(64.0))
                .mb(px(56.0))
                .child(example_rule(cx).mb(px(8.0)))
                .child(heading("No shortcut rules in this profile"))
                .child(
                    muted(
                        "Shortcut rules turn one combination into another, optionally only \
                         inside a chosen application.",
                        cx,
                    )
                    .max_w(px(420.0))
                    .text_center(),
                )
                .child(new_group_button("new-group-empty", cx)),
        );
    }

    for (label, members) in app.group_sections() {
        if let Some(label) = label {
            page = page.child(eyebrow(label, cx).mt(px(6.0)));
        }
        for index in members {
            page = page.child(group_card(shell, index, cx));
        }
    }

    div()
        .id("shortcuts-page")
        .flex_1()
        .min_h_0()
        .overflow_y_scrollbar()
        .child(page)
}

/// One group: its heading with the application it is limited to, its
/// shortcuts two to a line, and the way to add one.
fn group_card(shell: &Shell, index: usize, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let group = &app.groups()[index];
    let this = cx.entity();
    let colors = cx.theme().colors;
    let palette = palette(cx);

    // The scope chip opens the chooser: every application, one of the
    // profile's application scopes, or a new one.
    let scoped = app.app_scopes().iter().any(|scope| scope.id == group.scope);
    let chooser = Popup::new(("group-scope-popover", index))
        .trigger(
            Button::new(("group-scope", index))
                .outline()
                .small()
                .dropdown_caret(true)
                .child(body(app.app_scope_name(&group.scope)))
                .when(scoped, |button| button.text_color(palette.accent))
                .accessibility_label(format!("Where {} applies", group.name))
                .tooltip(format!("Where {} applies", group.name)),
        )
        .open(app.popover == Some(Popover::GroupScope(index)))
        .on_open_change(open_change(&this, Popover::GroupScope(index)))
        .content({
            let this = this.clone();
            move |_, _, cx| scope_menu(&this, index, cx)
        });

    let count = format!(
        "{} rule{}",
        group.rules.len(),
        if group.rules.len() == 1 { "" } else { "s" }
    );
    let heading_row = h_flex()
        .items_center()
        .gap(px(10.0))
        .child(heading(group.name.clone()))
        .child(chooser)
        .when(group.any_mod, |row| {
            row.child(pill("Any modifier", Pill::Any, cx))
        })
        .child(muted(count, cx).flex_1().text_right())
        .child(
            toggle(
                ("group-enabled", index),
                if group.enabled { "Enabled" } else { "Paused" },
                group.enabled,
                cx,
            )
            .on_click(sends(cx, Message::ToggleGroup(index))),
        );

    // The shortcuts, two to a line.
    let editing = app.edit_rule;
    let enabled = group.enabled;
    let mut cells: Vec<AnyElement> = group
        .rules
        .iter()
        .enumerate()
        .map(|(rule_index, rule)| {
            let edit = EditRule {
                group: index,
                rule: Some(rule_index),
            };
            let is_editing = editing == Some(edit);
            row(
                ElementId::Name(format!("rule-{index}-{rule_index}").into()),
                cx,
            )
            .w(px(0.0))
            .flex_1()
            .min_w(px(260.0))
            .border_1()
            .border_color(if is_editing {
                palette.accent
            } else {
                colors.border
            })
            .bg(colors.secondary)
            .opacity(if enabled { 1.0 } else { 0.6 })
            .child(chord_pills(&rule.from, cx))
            .child(body("→"))
            .child(chord_pills(&rule.to, cx))
            .when(!rule.note.is_empty(), |cell| {
                cell.child(
                    muted(rule.note.clone(), cx)
                        .flex_1()
                        .text_right()
                        .truncate(),
                )
            })
            .on_click(sends(
                cx,
                Message::EditRule {
                    group: index,
                    rule: Some(rule_index),
                },
            ))
            .into_any_element()
        })
        .collect();
    cells.push(
        row(("add-rule", index), cx)
            .w(px(0.0))
            .flex_1()
            .min_w(px(260.0))
            .justify_center()
            .border_1()
            .border_dashed()
            .border_color(colors.border)
            .text_color(colors.muted_foreground)
            .child(icon(IconName::Plus))
            .child(body("Add shortcut"))
            .on_click(sends(
                cx,
                Message::EditRule {
                    group: index,
                    rule: None,
                },
            ))
            .into_any_element(),
    );

    super::widgets::card(cx)
        .gap(px(12.0))
        .child(heading_row)
        .child(h_flex().flex_wrap().gap(px(8.0)).children(cells))
}

/// The scope chooser's rows: every application, each application scope,
/// and a new one.
fn scope_menu(shell: &Entity<Shell>, index: usize, cx: &mut App) -> Div {
    let this = shell.read(cx);
    let app = &this.app;
    let Some(group) = app.groups().get(index) else {
        return menu(258.0);
    };
    let current = group.scope.clone();
    let scopes: Vec<(String, String, String)> = app
        .app_scopes()
        .iter()
        .map(|scope| (scope.id.clone(), scope.name.clone(), scope.members()))
        .collect();
    let mut rows = menu(258.0).child(
        choice("scope-all", "All applications", &[], current.is_empty(), cx).on_click(sends_to(
            shell,
            Message::SetGroupScope {
                group: index,
                scope: String::new(),
            },
        )),
    );
    for (place, (id, name, members)) in scopes.into_iter().enumerate() {
        let active = current == id;
        rows = rows.child(
            choice(("scope-row", place), name, &[members], active, cx).on_click(sends_to(
                shell,
                Message::SetGroupScope {
                    group: index,
                    scope: id,
                },
            )),
        );
    }
    rows.child(separator().my(px(4.0))).child(
        choice("scope-new", "New application…", &[], false, cx)
            .on_click(sends_to(shell, Message::GroupAppScope(index))),
    )
}

/// The dialog that edits one shortcut: what is pressed, what is sent
/// instead, its name, and how its group treats other modifiers.
pub fn rule_editor(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let app = &shell.app;
    let edit = app.edit_rule?;
    let group = app.groups().get(edit.group)?;
    let rule = edit.rule.and_then(|index| group.rules.get(index));
    let this = cx.entity();

    // A shortcut has a name once it has been recorded at all.
    let name = rule.map(|_| {
        Input::new(&shell.fields.note.state)
            .id("note-field")
            .small()
            .w_full()
    });

    // When I press → send instead.
    let held = app.held_mods();
    let sides = [("When I press", Side::From), ("Send instead", Side::To)];
    let mut chords = h_flex().items_end().gap(px(14.0));
    for (index, (label, side)) in sides.into_iter().enumerate() {
        let recording = app.recording == Some(side);
        let record = if recording {
            suggested(("record", index), "Listening…")
        } else {
            plain(("record", index), "Record", cx)
        }
        .on_click(sends(
            cx,
            Message::SetRecording((!recording).then_some(side)),
        ));
        let recorded = rule.map(|rule| match side {
            Side::From => &rule.from,
            Side::To => &rule.to,
        });
        let mut chord = h_flex()
            .items_center()
            .flex_wrap()
            .gap(px(4.0))
            .min_h(px(32.0))
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(if recording {
                palette(cx).accent
            } else {
                cx.theme().colors.border
            });
        if recording {
            // While listening, the modifiers held right now show up as
            // they are pressed; the key that completes the chord is
            // still to come.
            for (name, on) in MODS.iter().zip(held) {
                if on {
                    chord = chord.child(pill(*name, Pill::Modifier, cx));
                }
            }
            chord = chord.child(pill("…", Pill::Empty, cx));
        } else if side == Side::From
            && let Some(recorded) = recorded.filter(|chord| !chord.is_empty())
        {
            // The input chord's modifiers open the side chooser.
            for (place, modifier) in recorded.mods.iter().enumerate() {
                if modifier == "Any" {
                    chord = chord.child(pill("Any modifier", Pill::Any, cx));
                    continue;
                }
                let chooser = Popup::new(("modifier-side-popover", place))
                    .trigger(
                        Button::new(("modifier-side", place))
                            .outline()
                            .small()
                            .compact()
                            .label(modifier_short(modifier))
                            .accessibility_label("Match either key of the pair, or one side")
                            .tooltip("Match either key of the pair, or one side"),
                    )
                    .open(app.popover == Some(Popover::ModifierSide(place)))
                    .on_open_change(open_change(&this, Popover::ModifierSide(place)))
                    .content({
                        let this = this.clone();
                        move |_, _, cx| modifier_sides(&this, place, cx)
                    });
                chord = chord.child(chooser);
            }
            if !recorded.key.is_empty() {
                chord = chord.child(pill(recorded.key.clone(), Pill::Key, cx));
            }
        } else {
            chord = chord.child(chord_pills(recorded.unwrap_or(&Chord::default()), cx));
        }
        let section = v_flex()
            .flex_1()
            .gap(px(7.0))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(eyebrow(label, cx).flex_1())
                    .child(record),
            )
            .child(chord);
        chords = chords.child(section);
        if side == Side::From {
            chords = chords.child(text("→", 18.0).pb(px(8.0)));
        }
    }

    let done = disabled_if(
        suggested("done", "Done").w(px(104.0)),
        !rule.is_some_and(crate::model::Rule::is_complete),
    )
    .on_click(sends(cx, Message::CloseEdit));
    let foot = footer(
        [flat_danger("delete-rule", "Delete shortcut", cx)
            .on_click(sends(cx, Message::DeleteRule))
            .into_any_element()],
        [done.into_any_element()],
    );

    Some(
        Dialog::new("rule-editor", group.name.clone())
            .subtitle(app.app_scope_name(&group.scope))
            .width(640.0)
            .progress(app.sheet_progress())
            .closing(!app.sheet_open())
            .body(div().children(name))
            .body(chords)
            .body(muted(app.rule_hint(), cx))
            .body(separator())
            .body(eyebrow("Group behaviour", cx))
            .body(
                h_flex().child(
                    toggle("any-mod", "Ignore modifiers · any held", group.any_mod, cx)
                        .on_click(sends(cx, Message::ToggleAnyMod)),
                ),
            )
            .body(muted(
                "Matches the shortcut even while Shift, Ctrl, Alt or Super is held.",
                cx,
            ))
            .footer(foot)
            .render(cx)
            .into_any_element(),
    )
}

/// The side chooser of one modifier in the input chord: either key of
/// the pair, or one side alone.
fn modifier_sides(shell: &Entity<Shell>, index: usize, cx: &mut App) -> Div {
    let this = shell.read(cx);
    let app = &this.app;
    let modifier = app
        .edit_rule
        .and_then(|edit| {
            let rule = app.groups().get(edit.group)?.rules.get(edit.rule?)?;
            rule.from.mods.get(index).cloned()
        })
        .unwrap_or_default();
    let Some((family, side)) = parse_modifier(&modifier) else {
        return menu(258.0).child(muted("No modifier here.", cx).px(px(10.0)).py(px(6.0)));
    };
    let key = MODS[family];
    let choices = [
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
    ];
    menu(258.0).children(
        choices
            .into_iter()
            .enumerate()
            .map(|(place, (choose, name, about))| {
                choice(
                    ("side-row", place),
                    name,
                    &[about.to_owned()],
                    side == choose,
                    cx,
                )
                .on_click(sends_to(
                    shell,
                    Message::SetModifierSide {
                        index,
                        side: choose,
                    },
                ))
            }),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui_kit::TestAppContext;

    use super::super::deck::Mark;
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
    fn a_group(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Shortcuts");
        driver.press("New group");
        driver
    }

    /// A group with Super+C recorded as Ctrl+Shift+C, its editor open.
    fn a_recorded_shortcut(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = a_group(cx);
        driver.press("Add shortcut");
        // The editor opens listening for what is pressed.
        driver.deliver(down(evdev::KeyCode::KEY_LEFTMETA));
        driver.deliver(down(evdev::KeyCode::KEY_C));
        driver.deliver(up(evdev::KeyCode::KEY_C));
        driver.deliver(up(evdev::KeyCode::KEY_LEFTMETA));
        if driver.app(|app| app.recording) != Some(Side::To) {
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

    #[gpui_kit::test]
    fn a_profile_without_shortcuts_says_what_they_are(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Shortcuts");

        driver.expect_shown(&[
            "Shortcuts",
            "No shortcut rules in this profile",
            "Shortcut rules turn one combination into another, optionally only inside a chosen application.",
            "New group",
        ]);
        assert!(!driver.shows("Applies to"), "there is no deck to scope");
    }

    #[gpui_kit::test]
    fn a_new_group_is_listed_with_room_for_shortcuts(cx: &mut TestAppContext) {
        let mut driver = a_group(cx);

        assert_eq!(driver.app(|app| app.groups().len()), 1);
        let name = driver.app(|app| app.groups()[0].name.clone());
        driver.expect_shown(&[
            &name,
            "All applications",
            "0 rules",
            "Enabled",
            "Add shortcut",
        ]);
        assert!(!driver.shows("No shortcut rules in this profile"));

        driver.press("Enabled");
        assert!(!driver.app(|app| app.groups()[0].enabled));
        driver.expect_shown(&["Paused"]);
    }

    #[gpui_kit::test]
    fn a_shortcut_is_recorded_side_by_side(cx: &mut TestAppContext) {
        let mut driver = a_group(cx);

        driver.press("Add shortcut");
        driver.expect_shown(&[
            "When I press",
            "Send instead",
            "Group behaviour",
            "Delete shortcut",
            "Done",
        ]);
        assert!(!driver.can_press("Done"), "nothing is recorded yet");
        drop(driver);

        let mut driver = a_recorded_shortcut(cx);
        let rule = driver.app(|app| app.groups()[0].rules[0].clone());
        assert_eq!(rule.from.mods, ["Super"]);
        assert_eq!(rule.to.mods, ["Ctrl", "Shift"]);
        assert!(rule.is_complete());
        let hint = driver.app(|app| app.rule_hint());
        driver.expect_shown(&[hint]);
        assert!(driver.can_press("Done"));
    }

    #[gpui_kit::test]
    fn a_shortcut_is_named_and_listed_in_its_group(cx: &mut TestAppContext) {
        let mut driver = a_recorded_shortcut(cx);

        driver.type_into(NOTE_HINT, "Copy in the terminal");
        assert_eq!(
            driver.app(|app| app.groups()[0].rules[0].note.clone()),
            "Copy in the terminal"
        );
        driver.press("Done");
        driver.wait_for(|driver| driver.app(|app| app.edit_rule.is_none()));

        driver.expect_shown(&["1 rule", "Copy in the terminal", "→"]);
        assert!(!driver.shows("When I press"), "the editor closed");
    }

    #[gpui_kit::test]
    fn a_key_that_shortcuts_start_from_is_marked_on_the_deck(cx: &mut TestAppContext) {
        let mut driver = a_recorded_shortcut(cx);
        driver.press("Done");
        driver.wait_for(|driver| driver.app(|app| app.edit_rule.is_none()));

        driver.press("Keyboard");

        driver.expect_shown(&["⌘"]);
        assert_eq!(driver.marked(Mark::Shortcut), 1, "only C starts a shortcut");
    }

    #[gpui_kit::test]
    fn a_group_can_ignore_other_modifiers(cx: &mut TestAppContext) {
        let mut driver = a_recorded_shortcut(cx);

        driver.press("Ignore modifiers · any held");

        assert!(driver.app(|app| app.groups()[0].any_mod));
    }

    #[gpui_kit::test]
    fn a_modifier_can_be_matched_on_one_side(cx: &mut TestAppContext) {
        let mut driver = a_recorded_shortcut(cx);
        if driver.app(|app| app.recording.is_some()) {
            driver.escape();
        }

        driver.press("Match either key of the pair, or one side");
        assert_eq!(
            driver.app(|app| app.popover),
            Some(Popover::ModifierSide(0))
        );
        driver.expect_shown(&["Either Super key", "Left Super only", "Right Super only"]);
        driver.press("Right Super only");

        let from = driver.app(|app| app.groups()[0].rules[0].from.clone());
        assert_eq!(
            parse_modifier(&from.mods[0]).map(|(_, side)| side),
            Some(ModifierSide::Right)
        );
    }

    #[gpui_kit::test]
    fn deleting_a_shortcut_takes_it_out_of_its_group(cx: &mut TestAppContext) {
        let mut driver = a_recorded_shortcut(cx);

        driver.press("Delete shortcut");
        driver.wait_for(|driver| driver.app(|app| app.edit_rule.is_none()));

        assert!(driver.app(|app| app.groups()[0].rules.is_empty()));
        driver.expect_shown(&["0 rules"]);
    }

    #[gpui_kit::test]
    fn a_group_can_be_limited_to_an_application(cx: &mut TestAppContext) {
        let mut driver = a_group(cx);
        let name = driver.app(|app| app.groups()[0].name.clone());

        driver.press(&format!("Where {name} applies"));
        assert_eq!(driver.app(|app| app.popover), Some(Popover::GroupScope(0)));
        driver.expect_shown(&["New application…"]);
        driver.press("New application…");

        assert!(
            driver.app(|app| app.picker.is_some()),
            "the application picker opens"
        );
        driver.expect_shown(&["Add an application"]);
    }
}
