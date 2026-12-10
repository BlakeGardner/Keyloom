//! What sits between the header and the deck: which keyboard remaps
//! apply to and how the deck is drawn, the layers and applications of
//! the profile, and, while one of those is shown, the bar that names it
//! and says what to do.

use gpui_kit::base::TestTextExt;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover as Popup;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};

use gpui_kit::assets::IconName;

use super::Shell;
use super::header::open_change;
use super::icons::icon;
use super::widgets::{
    Tone, add_chip, chip, choice, control, eyebrow, flat, flat_danger, heading, keycap, lit, menu,
    muted, palette, sends, sends_to, separator,
};
use crate::app::{Message, Popover, View};
use crate::keyboard;

/// A picker's button: what it chooses, in quieter text, then the
/// choice made.
fn picker(id: &'static str, what: &str, chosen: &str, cx: &App) -> Button {
    let colors = cx.theme().colors;
    control(id, cx)
        .dropdown_caret(true)
        .accessibility_label(chosen.to_owned())
        .child(
            h_flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_color(colors.muted_foreground)
                        .child(what.to_owned())
                        .test_text(what.to_owned()),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(chosen.to_owned())
                        .test_text(chosen.to_owned()),
                ),
        )
}

/// The toolbar: the pickers at the left, the layers and applications at
/// the right, and the bar under them while a layer or an application
/// is shown.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let this = cx.entity();
    let colors = cx.theme().colors;
    let what = if app.view == View::Tester {
        "Listen to"
    } else {
        "Applies to"
    };
    let devices = Popup::new("devices-popover")
        .trigger(picker("device", what, &app.device_label(&app.device), cx))
        .open(app.popover == Some(Popover::Devices))
        .on_open_change(open_change(&this, Popover::Devices))
        .content({
            let this = this.clone();
            move |_, _, cx| devices(&this, cx)
        });
    let sizes = Popup::new("size-popover")
        .trigger(picker("size", "Size", &app.size_label(), cx))
        .open(app.popover == Some(Popover::Size))
        .on_open_change(open_change(&this, Popover::Size))
        .content({
            let this = this.clone();
            move |_, _, cx| sizes(&this, cx)
        });

    // Layers and applications are edited on the deck, so the tester
    // has no use for them.
    let editing = app.view == View::Keyboard;
    let layer = app.active_layer().filter(|_| editing);
    let scope = app
        .active_app_scope()
        .filter(|_| editing && layer.is_none());
    let has_bar = layer.is_some() || scope.is_some();

    v_flex()
        .w_full()
        .flex_shrink_0()
        .child(
            h_flex()
                .w_full()
                .items_start()
                .gap(px(10.0))
                .px(px(DECK_INSET))
                .py(px(12.0))
                .child(h_flex().gap(px(10.0)).child(devices).child(sizes))
                .when(editing, |row| row.child(scopes(shell, cx))),
        )
        .child(div().w_full().h(px(1.0)).bg(colors.border))
        .when(has_bar, |toolbar| {
            toolbar.child(div().px(px(DECK_INSET)).pt(px(14.0)).child(bar(shell, cx)))
        })
}

/// The horizontal inset of the toolbar, matching the deck's padding.
const DECK_INSET: f32 = 24.0;

/// The layers and applications of the profile: the toggles, and under
/// each open one its note and its chips.
fn scopes(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let layers: Vec<(String, String, String)> = app
        .layers()
        .iter()
        .map(|layer| (layer.id.clone(), layer.name.clone(), app.layer_hold(layer)))
        .collect();
    let scopes: Vec<(String, String, usize)> = app
        .app_scopes()
        .iter()
        .map(|scope| {
            (
                scope.id.clone(),
                scope.name.clone(),
                app.scope_count(&scope.id),
            )
        })
        .collect();
    let layer = app.layer.clone();
    let scope = app.app_scope.clone();
    let mut toggle =
        |id: &'static str, name: IconName, label: &'static str, on: bool, message: Message| {
            lit(control(id, cx).icon(icon(name)).label(label), on, cx).on_click(sends(cx, message))
        };

    v_flex()
        .flex_1()
        .min_w_0()
        .items_end()
        .gap(px(8.0))
        .child(
            h_flex()
                .gap(px(10.0))
                .child(toggle(
                    "layers",
                    IconName::Layers,
                    "Layers",
                    app.layers_open,
                    Message::ToggleLayers,
                ))
                .child(toggle(
                    "applications",
                    IconName::LayoutGrid,
                    "Applications",
                    app.apps_open,
                    Message::ToggleApps,
                )),
        )
        .when(app.layers_open, |column| {
            column
                .child(
                    muted(
                        "Hold one key to give the others a second job. Keys without one keep \
                         working normally.",
                        cx,
                    )
                    .text_right(),
                )
                .child(
                    chips()
                        .child(
                            chip("normal-keys", "Normal keys", "", layer.is_none(), cx)
                                .on_click(sends(cx, Message::SetLayer(None))),
                        )
                        .children(layers.into_iter().enumerate().map(
                            |(index, (id, name, hold))| {
                                let active = layer.as_ref() == Some(&id);
                                chip(("layer-chip", index), name, hold, active, cx)
                                    .on_click(sends(cx, Message::SetLayer(Some(id))))
                            },
                        ))
                        .child(
                            add_chip("add-layer", "New layer")
                                .on_click(sends(cx, Message::AddLayer)),
                        ),
                )
        })
        .when(app.apps_open, |column| {
            column
                .child(
                    muted(
                        "Keys can act differently while one application is in front. Other \
                         applications keep the normal keys.",
                        cx,
                    )
                    .text_right(),
                )
                .child(
                    chips()
                        .child(
                            chip("all-apps", "All applications", "", scope.is_none(), cx)
                                .on_click(sends(cx, Message::SetAppScope(None))),
                        )
                        .children(scopes.into_iter().enumerate().map(
                            |(index, (id, name, count))| {
                                let active = scope.as_ref() == Some(&id);
                                chip(("app-chip", index), name, format!("· {count}"), active, cx)
                                    .on_click(sends(cx, Message::SetAppScope(Some(id))))
                            },
                        ))
                        .child(
                            add_chip("add-app", "Add application")
                                .on_click(sends(cx, Message::AddAppScope)),
                        ),
                )
        })
}

/// Where chips go: lines ending at the right, wrapping as they need.
fn chips() -> Div {
    h_flex().flex_wrap().justify_end().gap(px(8.0))
}

/// The bar above the deck while a layer or an application scope is
/// shown: its name, what it is tied to, and what to do next.
fn bar(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let colors = cx.theme().colors;
    let palette = palette(cx);
    let card = v_flex()
        .w_full()
        .gap(px(8.0))
        .px(px(14.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(colors.border)
        .bg(colors.popover);

    if let Some(layer) = app.active_layer() {
        if app.choosing_layer_key {
            return card
                .border_color(palette.accent_wash(0.6))
                .child(
                    h_flex()
                        .items_start()
                        .gap(px(10.0))
                        .child(eyebrow("Layer key", cx).pt(px(3.0)))
                        .child(
                            v_flex()
                                .flex_1()
                                .gap(px(3.0))
                                .child(heading(format!("Which key should hold {}?", layer.name)))
                                .child(muted(
                                    "Click it on the keyboard below, or press it on your \
                                     keyboard. Escape cancels.",
                                    cx,
                                )),
                        )
                        .child(
                            flat("cancel-layer-key", "Cancel")
                                .on_click(sends(cx, Message::CancelLayerKey)),
                        ),
                )
                .into_any_element();
        }
        let renaming = app.rename_layer.is_some();
        let hint = app.layer_hint(layer);
        return card
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(eyebrow("Layer", cx))
                    .child(if renaming {
                        Input::new(&shell.fields.layer.state)
                            .small()
                            .w(px(220.0))
                            .into_any_element()
                    } else {
                        heading(layer.name.clone()).into_any_element()
                    })
                    .child(muted("while", cx))
                    .child(keycap(app.legend(&layer.trigger), Tone::Held, cx))
                    .child(muted("is held", cx))
                    .child(
                        flat("change-layer-key", "Change key")
                            .on_click(sends(cx, Message::ChooseLayerKey)),
                    )
                    .child(div().flex_1())
                    .child(
                        flat("rename-layer", if renaming { "Cancel" } else { "Rename" })
                            .on_click(sends(cx, Message::RenameLayerToggle)),
                    )
                    .child(
                        flat_danger("delete-layer", "Delete layer", cx)
                            .on_click(sends(cx, Message::DeleteLayer)),
                    ),
            )
            .child(muted(hint, cx))
            .into_any_element();
    }
    if let Some(scope) = app.active_app_scope() {
        let renaming = app.rename_app.is_some();
        let members = scope.members_short();
        let shows_members = !members.is_empty() && members != scope.name;
        let hint = app.app_scope_hint(scope);
        return card
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(eyebrow("Application", cx))
                    .child(if renaming {
                        Input::new(&shell.fields.app.state)
                            .small()
                            .w(px(220.0))
                            .into_any_element()
                    } else {
                        heading(scope.name.clone()).into_any_element()
                    })
                    .when(shows_members, |row| {
                        row.child(keycap(members, Tone::Plain, cx))
                    })
                    .child(
                        flat("change-apps", "Change apps").on_click(sends(cx, Message::ChangeApps)),
                    )
                    .child(div().flex_1())
                    .child(
                        flat("rename-app", if renaming { "Cancel" } else { "Rename" })
                            .on_click(sends(cx, Message::RenameAppToggle)),
                    )
                    .child(
                        flat_danger("delete-app", "Remove application", cx)
                            .on_click(sends(cx, Message::DeleteAppScope)),
                    ),
            )
            .child(muted(hint, cx))
            .into_any_element();
    }
    div().into_any_element()
}

/// The device picker's rows: every keyboard, and all of them.
fn devices(shell: &Entity<Shell>, cx: &mut App) -> Div {
    let this = shell.read(cx);
    let app = &this.app;
    let entries = app.device_entries();
    let current = app.device.clone();
    menu(300.0).children(
        entries
            .into_iter()
            .enumerate()
            .map(|(index, (id, name, detail))| {
                choice(("device-row", index), name, &[detail], id == current, cx)
                    .on_click(sends_to(shell, Message::SelectDevice(id)))
            }),
    )
}

/// The size picker's rows: the form factors, annotated with the
/// detected size, then the ANSI or ISO assembly.
fn sizes(shell: &Entity<Shell>, cx: &mut App) -> Div {
    let this = shell.read(cx);
    let app = &this.app;
    let (detected_form, detected_iso) = (app.detected_form(), app.detected_iso());
    let detected = if app.device == "all" {
        "Detected from connected keyboards"
    } else {
        "Detected from this keyboard"
    };
    let (form, iso) = (app.form, app.iso);
    menu(300.0)
        .children(
            keyboard::FORM_FACTORS
                .iter()
                .enumerate()
                .map(|(index, factor)| {
                    let detail: Vec<String> = if detected_form == Some(index) {
                        vec![detected.to_owned()]
                    } else {
                        Vec::new()
                    };
                    choice(("form-row", index), factor.name, &detail, index == form, cx)
                        .on_click(sends_to(shell, Message::SetForm(index)))
                }),
        )
        .child(separator().my(px(4.0)))
        .children(
            [
                (false, "ANSI", "US-style: bar Enter, wide left Shift"),
                (true, "ISO", "European: tall Enter, 102nd key, AltGr"),
            ]
            .into_iter()
            .map(|(variant, name, about)| {
                let mut detail = vec![about.to_owned()];
                if detected_iso == Some(variant) {
                    detail.push(detected.to_owned());
                }
                choice(
                    ("variant-row", usize::from(variant)),
                    name,
                    &detail,
                    variant == iso,
                    cx,
                )
                .on_click(sends_to(shell, Message::SetVariant(variant)))
            }),
        )
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::super::deck::Mark;
    use super::super::testing::Driver;
    use super::*;

    /// The window with a layer just added, waiting for its key.
    fn adding_a_layer(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Layers");
        driver.press("New layer");
        driver
    }

    /// The window showing a layer held by Caps Lock.
    fn a_layer_on_caps_lock(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = adding_a_layer(cx);
        driver.press("Caps");
        driver
    }

    #[gpui_kit::test]
    fn the_toolbar_says_what_remaps_apply_to_and_how_the_deck_is_drawn(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        let size = driver.app(|app| app.size_label());
        driver.expect_shown(&["Applies to", "All keyboards", "Size", &size]);
        driver.expect_shown(&["Layers", "Applications"]);
        driver.expect_shown(&[
            "No mappings in this profile yet. Click a key above to choose its new action.",
        ]);
        assert!(!driver.shows("Normal keys"), "the layers stay folded away");
    }

    /// Layers and applications are edited on the deck, so the tester
    /// has no use for them.
    #[gpui_kit::test]
    fn the_tester_listens_and_has_no_layers(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Tester");

        driver.expect_shown(&["Listen to", "All keyboards", "Size"]);
        assert!(!driver.shows("Layers"));
        assert!(!driver.shows("Applications"));
    }

    #[gpui_kit::test]
    fn the_device_picker_lists_the_keyboards(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("All keyboards");

        assert_eq!(driver.app(|app| app.popover), Some(Popover::Devices));
        driver.expect_shown(&["No keyboards detected"]);
    }

    #[gpui_kit::test]
    fn a_deck_prints_its_keys_second_legends(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        assert!(!driver.shows("caps lock"));

        let size = driver.app(|app| app.size_label());
        driver.press(&size);
        driver.press("Apple · Compact");

        driver.expect_shown(&["⇪", "caps lock"]);
        // A remapped key's second line says what it was, not its word.
        driver.press("⇪");
        driver.press("Escape");
        driver.press("Done");
        assert!(!driver.shows("caps lock"));
    }

    #[gpui_kit::test]
    fn the_size_picker_changes_the_deck(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        let full = driver.caps().len();

        let size = driver.app(|app| app.size_label());
        driver.press(&size);
        assert_eq!(driver.app(|app| app.popover), Some(Popover::Size));
        driver.expect_shown(&["80% · Tenkeyless", "60%", "ANSI", "ISO"]);
        driver.expect_shown(&["European: tall Enter, 102nd key, AltGr"]);
        driver.press("60%");

        assert_eq!(driver.app(|app| app.form), keyboard::FORM_SIXTY);
        assert!(driver.caps().len() < full, "a smaller deck has fewer caps");
        driver.expect_shown(&["60% · ANSI"]);

        driver.open_popover(Popover::Size);
        driver.press("ISO");
        assert!(driver.app(|app| app.iso));
        driver.expect_shown(&["60% · ISO"]);
    }

    #[gpui_kit::test]
    fn a_new_layer_asks_for_the_key_that_holds_it(cx: &mut TestAppContext) {
        let mut driver = adding_a_layer(cx);
        assert_eq!(driver.app(|app| app.layers().len()), 1);
        let name = driver.app(|app| app.layers()[0].name.clone());

        driver.expect_shown(&[
            "Hold one key to give the others a second job. Keys without one keep working normally.",
            "Normal keys",
            "choose a key…",
            "Layer key",
            &format!("Which key should hold {name}?"),
        ]);
        driver.press("Caps");

        assert_eq!(
            driver.app(|app| app.layers()[0].trigger.clone()),
            "CapsLock"
        );
        assert!(!driver.app(|app| app.choosing_layer_key));
        assert_eq!(
            driver.app(|app| app.selected),
            None,
            "that press chose no key to edit"
        );
        driver.expect_shown(&["Layer", &name, "while", "is held", "Change key"]);
        driver.expect_shown(&["Rename", "Delete layer", "held"]);
        assert_eq!(
            driver.marked(Mark::Held),
            1,
            "the key held for the layer is the bright one"
        );
    }

    #[gpui_kit::test]
    fn a_layer_gives_keys_a_job(cx: &mut TestAppContext) {
        let mut driver = a_layer_on_caps_lock(cx);

        driver.press("H");
        driver.expect_shown(&["While holding Caps make H act as…"]);
        driver.press("Navigation");
        driver.press("Arrow Left");
        driver.press("Done");

        let layer = driver.app(|app| app.layers()[0].clone());
        assert_eq!(
            layer.key("KeyH").map(|job| job.action.as_str()),
            Some("Arrow Left")
        );
        assert_eq!(driver.marked(Mark::Job), 1);
        let hint = driver.app(|app| app.layer_hint(&layer));
        driver.expect_shown(&[&hint]);
    }

    #[gpui_kit::test]
    fn a_layer_is_renamed_in_its_bar(cx: &mut TestAppContext) {
        let mut driver = a_layer_on_caps_lock(cx);

        driver.press("Rename");
        driver.type_into("Layer name", "Arrows");
        driver.submit("Layer name");

        assert_eq!(driver.app(|app| app.layers()[0].name.clone()), "Arrows");
        assert_eq!(driver.app(|app| app.rename_layer.clone()), None);
        driver.expect_shown(&["Arrows", "Rename"]);
    }

    #[gpui_kit::test]
    fn deleting_a_layer_is_asked_about_first(cx: &mut TestAppContext) {
        let mut driver = a_layer_on_caps_lock(cx);
        let name = driver.app(|app| app.layers()[0].name.clone());

        driver.press("Delete layer");
        driver.expect_shown(&[&format!("Delete {name}?"), "Cancel", "Delete layer"]);
        driver.press("Cancel");
        assert_eq!(driver.app(|app| app.layers().len()), 1);

        driver.press("Delete layer");
        driver.press("Delete layer");
        assert!(driver.app(|app| app.layers().is_empty()));
        assert!(!driver.shows("Change key"), "its bar went with it");
    }

    #[gpui_kit::test]
    fn normal_keys_leaves_the_layer(cx: &mut TestAppContext) {
        let mut driver = a_layer_on_caps_lock(cx);

        driver.press("Normal keys");

        assert_eq!(driver.app(|app| app.layer.clone()), None);
        assert!(!driver.shows("Change key"));
        // The key that holds the layer says so on the normal deck.
        driver.expect_shown(&["layer key"]);
    }
}
