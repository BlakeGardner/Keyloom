//! The key editor: a dialog over the deck for picking what the
//! selected key should do: a search field, the actions by category,
//! and, under "Advanced options", what the key does when held or with
//! modifiers.
//!
//! The dialog is open while the application has a key selected, and
//! is drawn afresh from the state on every frame; pressing a control
//! only sends a message.

use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme, Selectable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

use gpui_kit::assets::IconName;

use super::Shell;
use super::icons::icon;
use super::widgets::{
    Dialog, Tone, body, control, disabled_if, flat, flat_danger, footer, keycap, lit, muted, plain,
    sends, separator, suggested, toggle,
};
use crate::app::{Message, Mode};
use crate::model::{self, ACTION_GROUPS, MODS, auto_group, key_name, short};

/// What the search field offers to look for.
pub const SEARCH_HINT: &str = "Search Escape, volume, letters…";

/// A row of four toggles, one per modifier, under a small heading.
fn modifier_row(
    id: &'static str,
    label: &'static str,
    held: [bool; 4],
    message: fn(usize) -> Message,
    cx: &mut Context<Shell>,
) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(px(6.0))
        .child(
            super::widgets::eyebrow(label, cx)
                .w(px(44.0))
                .flex_shrink_0(),
        )
        .children(
            MODS.iter()
                .zip(held)
                .enumerate()
                .map(|(index, (name, on))| {
                    toggle((id, index), *name, on, cx).on_click(sends(cx, message(index)))
                }),
        )
}

/// The editor, open for the selected key.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let app = &shell.app;
    let selected = app.selected?;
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

    let title = match (layer, app.active_app_scope()) {
        (Some(layer), _) => format!(
            "While holding {} make {legend} act as…",
            app.legend(&layer.trigger)
        ),
        (None, Some(scope)) => format!("In {} make {legend} act as…", scope.name),
        (None, None) => format!("Make {legend} act as…"),
    };

    // What the key produces now, as keycaps like the deck's.
    let mut summary = h_flex()
        .items_center()
        .flex_wrap()
        .gap(px(8.0))
        .child(muted("Now:", cx));
    if let Some(layer) = layer {
        summary = match job {
            Some(job) => summary.child(keycap(short(&job.action).to_owned(), Tone::Mapped, cx)),
            None => summary
                .child(keycap(legend.clone(), Tone::Plain, cx))
                .child(muted("normal", cx)),
        };
        summary = summary.child(muted(format!("· in {}", layer.name), cx));
    } else {
        let tone = if inherited {
            Tone::Inherited
        } else {
            Tone::Mapped
        };
        let active = mapping.filter(|mapping| !mapping.normal);
        summary = match active.and_then(|mapping| mapping.tap.as_deref()) {
            Some(tap) => summary.child(keycap(short(tap).to_owned(), tone, cx)),
            None => summary
                .child(keycap(legend.clone(), Tone::Plain, cx))
                .child(muted(
                    if normal_here {
                        "normal here"
                    } else {
                        "default"
                    },
                    cx,
                )),
        };
        if let Some(hold) = active.and_then(|mapping| mapping.hold.as_deref()) {
            summary = summary.child(muted("· When held:", cx)).child(keycap(
                short(hold).to_owned(),
                tone,
                cx,
            ));
        } else if !normal_here && let Some(held) = app.layer_held_by(selected) {
            summary = summary.child(muted(format!("· When held: the {} layer", held.name), cx));
        }
        // Where the behavior comes from, when the deck shows a scope.
        if let Some(effective) = &effective
            && !effective.own
        {
            let from = app.inherited_from(effective.mapping);
            summary = summary.child(muted(format!("· from {from}"), cx));
        } else if effective.is_some() && app.in_specific_scope() {
            summary = summary.child(muted(format!("· {}", app.here_label()), cx));
        }
    }

    // In a scope, the key can stay itself: an exception to the remap
    // it would inherit, made without choosing an action.
    let own_normal = normal_here && !inherited;
    let offer_normal = layer.is_none() && app.in_specific_scope() && !own_normal;
    let normal_row = offer_normal.then(|| {
        let here = app.here_label();
        let name = app.key_name(selected);
        let elsewhere = mapping
            .filter(|mapping| !mapping.normal)
            .and_then(|mapping| mapping.tap.as_deref());
        let why = match elsewhere {
            Some(tap) => format!(
                "Keeps {name} as it is {here}, even though it is {} elsewhere.",
                short(tap)
            ),
            None => format!("Keeps {name} as it is {here}."),
        };
        h_flex()
            .items_center()
            .gap(px(12.0))
            .child(
                plain("normal-here", format!("Normal key {here}"), cx)
                    .on_click(sends(cx, Message::NormalKeyHere)),
            )
            .child(muted(why, cx).flex_1())
    });

    // Search plus key recording, side by side.
    let capture = app.capture;
    let muted_fg = cx.theme().colors.muted_foreground;
    let mono = cx.theme().mono_font_family.clone();
    let finding = h_flex()
        .items_center()
        .gap(px(12.0))
        .child(
            Input::new(&shell.fields.query.state)
                .id("search-field")
                .prefix(div().text_color(muted_fg).child(icon(IconName::Search)))
                .flex_1(),
        )
        .child(
            lit(
                control("record-key", cx)
                    .icon(icon(IconName::Keyboard))
                    .label(if capture {
                        "Cancel recording · Esc"
                    } else {
                        "Record a key"
                    }),
                capture,
                cx,
            )
            .on_click(sends(cx, Message::SetCapture(!capture))),
        );

    // The category shown, unless a search runs across them all.
    let query = app.query.trim().to_lowercase();
    let group = app.category.unwrap_or_else(|| auto_group(selected));
    let categories =
        h_flex()
            .flex_wrap()
            .gap(px(4.0))
            .children(ACTION_GROUPS.iter().enumerate().map(|(index, (name, _))| {
                let name: &'static str = name;
                flat(("category", index), name)
                    .selected(query.is_empty() && name == group)
                    .on_click(sends(cx, Message::SetCategory(name)))
            }));

    // Which action is the key's, in the mode being edited.
    let from_mods: Vec<&str> = MODS
        .iter()
        .zip(app.from_mods)
        .filter_map(|(name, on)| on.then_some(*name))
        .collect();
    let combos = app.combos_for(&key_name(selected));
    let is_active = |action: &str| {
        if layer.is_some() {
            job.map(|job| job.action.as_str()) == Some(action)
        } else {
            match app.mode {
                Mode::Combo => combos.iter().any(|(_, _, rule)| {
                    rule.to.key == action
                        && rule
                            .from
                            .mods
                            .iter()
                            .map(String::as_str)
                            .eq(from_mods.iter().copied())
                }),
                Mode::Hold => mapping.and_then(|m| m.hold.as_deref()) == Some(action),
                Mode::Tap => mapping.and_then(|m| m.tap.as_deref()) == Some(action),
            }
        }
    };
    let cells: Vec<AnyElement> = ACTION_GROUPS
        .iter()
        .filter(|(name, _)| !query.is_empty() || *name == group)
        .flat_map(|(name, actions)| actions.iter().map(move |action| (*action, *name)))
        .filter(|(action, _)| query.is_empty() || action.to_lowercase().contains(&query))
        .enumerate()
        .map(|(index, (action, group))| {
            let label = if group == "Punctuation" {
                format!("{}  {action}", short(action))
            } else {
                action.to_owned()
            };
            toggle(("action", index), label, is_active(action), cx)
                .w(px(112.0))
                .h(px(36.0))
                .font_family(mono.clone())
                .on_click(sends(cx, Message::PickAction(action.to_owned())))
                .into_any_element()
        })
        .collect();
    let grid = if cells.is_empty() {
        muted(
            "No matching actions. Try a key name such as Escape, or record a key.",
            cx,
        )
        .into_any_element()
    } else {
        h_flex()
            .flex_wrap()
            .gap(px(10.0))
            .children(cells)
            .into_any_element()
    };

    let hint = if capture {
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
    let hint = muted(
        format!("{hint} · {applies}. Changes save and apply automatically."),
        cx,
    );

    // A layer job is a plain action: nothing to hold, combine, or
    // swap.
    let advanced_toggle = layer.is_none().then(|| {
        flat(
            "advanced",
            if app.advanced {
                "Hide advanced options"
            } else {
                "Advanced options"
            },
        )
        .on_click(sends(cx, Message::ToggleAdvanced))
    });
    let advanced = if layer.is_none() && app.advanced {
        Some(advanced_section(shell, cx).into_any_element())
    } else {
        None
    };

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
    let foot = footer(
        [
            disabled_if(flat_danger("restore-key", restore, cx), !enabled)
                .on_click(sends(cx, Message::ClearKey))
                .into_any_element(),
        ],
        [suggested("done", "Done")
            .w(px(104.0))
            .on_click(sends(cx, Message::ClosePanel))
            .into_any_element()],
    );

    Some(
        Dialog::new("editor", title)
            .size(760.0, 640.0)
            .progress(app.sheet_progress())
            .closing(!app.sheet_open())
            .body(summary)
            .body(div().children(normal_row))
            .body(finding)
            .body(categories)
            .body(separator())
            .body(grid)
            .body(hint)
            .body(div().children(advanced_toggle))
            .body(div().children(advanced))
            .footer(foot)
            .render(cx)
            .into_any_element(),
    )
}

/// Advanced options: what the key does held, or with modifiers.
fn advanced_section(shell: &Shell, cx: &mut Context<Shell>) -> gpui_kit::Div {
    let app = &shell.app;
    let selected = app.selected.unwrap_or_default();
    let modes = [
        ("Normal press", Mode::Tap),
        ("When held", Mode::Hold),
        ("With other keys", Mode::Combo),
    ];
    let from_mods: Vec<&str> = MODS
        .iter()
        .zip(app.from_mods)
        .filter_map(|(name, on)| on.then_some(*name))
        .collect();
    let combo_from = if from_mods.is_empty() {
        "pick a modifier →".to_owned()
    } else {
        format!("{} + {} →", from_mods.join(" + "), app.key_name(selected))
    };
    let combos = app.combos_for(&key_name(selected));
    let combo = (app.mode == Mode::Combo).then(|| {
        let warning = from_mods.is_empty();
        super::widgets::card(cx)
            .gap(px(10.0))
            .child(modifier_row(
                "from-mod",
                "With",
                app.from_mods,
                Message::ToggleFromMod,
                cx,
            ))
            .child(body(combo_from))
            .child(modifier_row(
                "to-mod",
                "Send",
                app.to_mods,
                Message::ToggleToMod,
                cx,
            ))
            .when(warning, |card| {
                card.child(
                    muted("Select at least one modifier for the input side.", cx)
                        .text_color(cx.theme().colors.warning),
                )
            })
    });
    let combos_list = (!combos.is_empty()).then(|| {
        v_flex()
            .gap(px(8.0))
            .child(muted(
                format!(
                    "{} combination{} on this key",
                    combos.len(),
                    if combos.len() == 1 { "" } else { "s" }
                ),
                cx,
            ))
            .children(
                combos
                    .iter()
                    .enumerate()
                    .map(|(index, (group, rule_index, rule))| {
                        let from = format!("{}+{}", rule.from.mods.join("+"), rule.from.key);
                        let to = if rule.to.mods.is_empty() {
                            rule.to.key.clone()
                        } else {
                            format!("{}+{}", rule.to.mods.join("+"), rule.to.key)
                        };
                        h_flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(body(format!("{from} → {to}")))
                            .child(
                                plain(("remove-combo", index), "Remove shortcut", cx).on_click(
                                    sends(
                                        cx,
                                        Message::RemoveCombo {
                                            group: *group,
                                            rule: *rule_index,
                                        },
                                    ),
                                ),
                            )
                    }),
            )
    });

    // Two-way swap.
    let own = app.mapping(selected);
    let tap = own.and_then(|mapping| mapping.tap.as_deref());
    let swap = tap.map_or_else(
        || "set a tap action first".to_owned(),
        |tap| format!("{} → {}", short(tap), app.key_name(selected)),
    );
    let swapped = own.is_some_and(|mapping| mapping.swap);

    v_flex()
        .gap(px(12.0))
        .child(separator())
        .child(muted(
            "Add a different action when you hold this key, or use it with Ctrl, Shift, Alt or \
             Super.",
            cx,
        ))
        .child(h_flex().gap(px(8.0)).children(modes.iter().enumerate().map(
            |(index, (label, mode))| {
                toggle(("mode", index), *label, app.mode == *mode, cx)
                    .on_click(sends(cx, Message::SetMode(*mode)))
            },
        )))
        .children(combo)
        .children(combos_list)
        .child(
            h_flex().child(
                disabled_if(
                    toggle("swap", format!("Two-way swap · {swap}"), swapped, cx),
                    tap.is_none(),
                )
                .on_click(sends(cx, Message::ToggleSwap)),
            ),
        )
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::super::testing::Driver;
    use super::*;

    /// The window with Caps Lock's editor open.
    fn editing_caps_lock(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Caps");
        driver
    }

    /// What Caps Lock sends on a press and when held.
    fn caps_lock(driver: &Driver) -> (Option<String>, Option<String>) {
        driver.app(|app| {
            let mapping = app.mapping("CapsLock");
            (
                mapping.and_then(|mapping| mapping.tap.clone()),
                mapping.and_then(|mapping| mapping.hold.clone()),
            )
        })
    }

    #[gpui_kit::test]
    fn pressing_a_cap_opens_its_editor(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);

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

    #[gpui_kit::test]
    fn choosing_an_action_remaps_the_key(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);

        driver.press("Escape");

        assert_eq!(caps_lock(&driver).0.as_deref(), Some("Escape"));
        // "Now:" names what the key sends, as the deck would draw it.
        driver.expect_shown(&["Now:", "Esc"]);
        assert!(!driver.shows("default"));
    }

    #[gpui_kit::test]
    fn searching_lists_matching_actions_from_every_category(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);

        driver.search("volume");

        assert_eq!(driver.app(|app| app.query.clone()), "volume");
        driver.expect_shown(&["Volume Up", "Volume Down"]);
        assert!(!driver.shows("Escape"));

        driver.search("no such key");
        assert_eq!(driver.app(|app| app.query.clone()), "no such key");
        driver.expect_shown(&[
            "No matching actions. Try a key name such as Escape, or record a key.",
        ]);
    }

    #[gpui_kit::test]
    fn a_category_lists_its_actions(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);

        driver.press("Media");

        driver.expect_shown(&["Play/Pause", "Mute"]);
        assert!(!driver.shows("Escape"));
    }

    /// Choosing a category ends a search, and the field shows that.
    #[gpui_kit::test]
    fn choosing_a_category_clears_the_search(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);
        driver.search("volume");

        driver.press("Media");

        assert_eq!(driver.app(|app| app.query.clone()), "");
        assert_eq!(driver.searched(), "");
        driver.expect_shown(&["Play/Pause"]);
    }

    #[gpui_kit::test]
    fn advanced_options_set_what_a_held_key_does(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);
        assert!(!driver.shows("When held"));

        driver.press("Advanced options");
        driver.expect_shown(&["Hide advanced options", "When held", "With other keys"]);
        driver.press("When held");
        assert_eq!(driver.app(|app| app.mode), Mode::Hold);
        driver.expect_shown(&["Runs when the key is held · Applies to All keyboards. \
             Changes save and apply automatically."]);
        driver.press("Left Control");

        assert_eq!(caps_lock(&driver).1.as_deref(), Some("Left Control"));
        driver.expect_shown(&["· When held:"]);
    }

    #[gpui_kit::test]
    fn a_shortcut_needs_a_modifier_on_the_input_side(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);
        driver.press("Advanced options");

        driver.press("With other keys");

        assert_eq!(driver.app(|app| app.mode), Mode::Combo);
        driver.expect_shown(&[
            "With",
            "Send",
            "Also listed under Shortcuts · Applies to All \
             keyboards. Changes save and apply automatically.",
        ]);
    }

    #[gpui_kit::test]
    fn restoring_puts_the_key_back(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);
        driver.press("Escape");
        assert!(driver.app(|app| app.mapping("CapsLock").is_some()));

        driver.press("Restore original key");

        assert!(driver.app(|app| app.mapping("CapsLock").is_none()));
    }

    #[gpui_kit::test]
    fn done_and_escape_close_the_editor(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);
        driver.press("Done");
        // The application takes its moment over closing, and is told
        // when that is over.
        driver.wait_for(|driver| driver.app(|app| app.selected.is_none()));
        assert!(!driver.shows("Record a key"));
        driver.expect_shown(&["Esc"]);

        driver.press("Caps");
        driver.expect_shown(&["Record a key"]);
        driver.escape();
        driver.wait_for(|driver| driver.app(|app| app.selected.is_none()));
        assert!(!driver.shows("Record a key"));
    }

    /// Escape calls off a recording before it closes the editor.
    #[gpui_kit::test]
    fn escape_ends_a_recording_first(cx: &mut TestAppContext) {
        let mut driver = editing_caps_lock(cx);

        driver.press("Record a key");
        assert!(driver.app(|app| app.capture));
        driver.expect_shown(&["Cancel recording · Esc"]);
        driver.escape();

        assert!(!driver.app(|app| app.capture));
        assert_eq!(
            driver.app(|app| app.selected),
            Some("CapsLock"),
            "still editing"
        );
        driver.expect_shown(&["Record a key"]);
    }
}
