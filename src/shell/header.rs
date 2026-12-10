//! The header, in the title bar: the profile picker, the Keyboard /
//! Tester / Shortcuts switcher, the remapping status, and the main
//! menu.

use gpui_kit::base::TestTextExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover as Popup;
use gpui_kit::component::tab::TabBar;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Context, Div, Entity, FontWeight, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use gpui_kit::assets::IconName;

use super::Shell;
use super::icons::icon;
use super::widgets::{
    HEADER_BAR_HEIGHT, body, caption, choice, control, eyebrow, icon_button, menu, menu_item,
    palette, sends, sends_to, separator,
};
use crate::app::{Message, Popover, Tone, View};
use crate::zoom::Step;

/// The views in the order the switcher shows them.
const VIEWS: [(View, &str); 3] = [
    (View::Keyboard, "Keyboard"),
    (View::Tester, "Tester"),
    (View::Shortcuts, "Shortcuts"),
];

/// What a popover tells the shell when GPUI opens or closes it: the
/// application says which popover is open, as it says everything else,
/// and the two are kept in step both ways.
pub fn open_change(
    shell: &Entity<Shell>,
    which: Popover,
) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let shell = shell.clone();
    move |open, window, cx| {
        shell.update(cx, |this, cx| {
            let is_open = this.app.popover == Some(which);
            if *open && !is_open {
                this.deliver(Message::TogglePopover(which), window, cx);
            } else if !*open && is_open {
                this.deliver(Message::CloseOverlays, window, cx);
            }
        });
    }
}

/// The header in the title bar, with the window's own controls after it.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let this = cx.entity();
    let selected = VIEWS
        .iter()
        .position(|(view, _)| *view == app.view)
        .unwrap_or(0);

    let profiles = Popup::new("profiles-popover")
        .trigger(
            control("profile", cx)
                .label(app.profile_name().to_owned())
                .dropdown_caret(true)
                .tooltip(
                    "Each profile is its own set of remaps and shortcuts. Click to switch or \
                     manage profiles.",
                ),
        )
        .open(app.popover == Some(Popover::Profiles))
        .on_open_change(open_change(&this, Popover::Profiles))
        .content({
            let this = this.clone();
            move |_, _, cx| profiles(&this, cx)
        });

    let views = TabBar::new("views")
        .segmented()
        .small()
        .selected_index(selected)
        .children(VIEWS.map(|(_, label)| label))
        .on_click(cx.listener(|this, index: &usize, window, cx| {
            if let Some((view, _)) = VIEWS.get(*index) {
                this.deliver(Message::SetView(*view), window, cx);
            }
        }));

    let main_menu = Popup::new("menu-popover")
        .trigger(icon_button("menu", IconName::Menu, "Main Menu", cx))
        .open(app.popover == Some(Popover::Menu))
        .on_open_change(open_change(&this, Popover::Menu))
        .content({
            let this = this.clone();
            move |_, _, cx| main_menu(&this, cx)
        });

    TitleBar::new().h(HEADER_BAR_HEIGHT).child(
        h_flex()
            .w_full()
            .h_full()
            .items_center()
            .justify_between()
            .pl(px(4.0))
            .pr(px(8.0))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .child("Keyloom")
                            .test_text("Keyloom"),
                    )
                    .child(div().w(px(1.0)).h(px(18.0)).bg(cx.theme().colors.border))
                    .child(profiles),
            )
            .child(views)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(status(shell, cx))
                    .child(main_menu),
            ),
    )
}

/// The remapping status. Changes apply on their own, so there is no
/// Apply control: the status itself pauses and starts remapping. With
/// nothing a press would do, it only informs.
fn status(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let app = &shell.app;
    let (tone, label) = app.remapping_status();
    let colors = cx.theme().colors;
    let dot = match tone {
        Tone::Running => palette(cx).accent,
        Tone::Holding => colors.warning,
        Tone::Failed => colors.danger,
        Tone::Idle => colors.muted_foreground,
    };
    let press = app.remapping_press();
    let dot = div()
        .size(px(8.0))
        .rounded_full()
        .bg(dot)
        .when(tone == Tone::Idle, |dot| dot.opacity(0.5));
    let palette = palette(cx);
    let mut button = Button::new("status")
        .outline()
        .small()
        .h(px(30.0))
        .px(px(12.0))
        .rounded_full()
        .bg(palette.surface_raised)
        .child(h_flex().items_center().gap(px(7.0)).child(dot).child(label))
        .accessibility_label(label);
    match press {
        Some((message, hint)) => {
            button = button.tooltip(hint).on_click(sends(cx, message));
        }
        None => button = button.disabled(true),
    }
    button
}

/// The profile picker's rows: the profiles, then renaming,
/// duplicating, and making one. The tester only switches profiles.
fn profiles(shell: &Entity<Shell>, cx: &mut App) -> Div {
    let this = shell.read(cx);
    let app = &this.app;
    let managing = app.view != View::Tester;
    let renaming = app.rename.is_some();
    let rename_field = this.fields.profile.state.clone();
    let rows: Vec<_> = app
        .profiles
        .iter()
        .map(|profile| {
            (
                profile.id.clone(),
                profile.name.clone(),
                app.profile_summary(&profile.id),
                profile.id == app.profile,
            )
        })
        .collect();

    menu(268.0)
        .child(
            eyebrow("Your profiles", cx)
                .px(px(10.0))
                .pt(px(6.0))
                .pb(px(2.0)),
        )
        .children(
            rows.into_iter()
                .enumerate()
                .map(|(index, (id, name, summary, active))| {
                    // While renaming, the active profile's row becomes a field.
                    if active && renaming {
                        return h_flex()
                            .px(px(4.0))
                            .py(px(2.0))
                            .child(Input::new(&rename_field).small().w_full())
                            .into_any_element();
                    }
                    let row = choice(("profile-row", index), name.clone(), &[summary], active, cx)
                        .on_click(sends_to(shell, Message::SelectProfile(id.clone())));
                    // Inactive profiles can be deleted; the active one is
                    // protected, so at least one profile always remains.
                    h_flex()
                        .items_center()
                        .gap(px(2.0))
                        .child(row)
                        .when(!active && managing, |row| {
                            row.child(
                                Button::new(("delete-profile", index))
                                    .ghost()
                                    .small()
                                    .label("🗑")
                                    .accessibility_label(format!("Delete {name}"))
                                    .tooltip(format!("Delete {name}"))
                                    .on_click(sends_to(shell, Message::DeleteProfile(id))),
                            )
                        })
                        .into_any_element()
                }),
        )
        .when(managing, |rows| {
            rows.child(separator().my(px(4.0))).child(
                h_flex()
                    .gap(px(6.0))
                    .px(px(4.0))
                    .pb(px(2.0))
                    .child(
                        Button::new("rename-profile")
                            .outline()
                            .small()
                            .flex_1()
                            .label(if renaming { "Cancel" } else { "Rename" })
                            .on_click(sends_to(shell, Message::RenameToggle)),
                    )
                    .child(
                        Button::new("duplicate-profile")
                            .outline()
                            .small()
                            .flex_1()
                            .label("Duplicate")
                            .on_click(sends_to(shell, Message::NewProfile { duplicate: true })),
                    )
                    .child(
                        Button::new("new-profile")
                            .primary()
                            .small()
                            .flex_1()
                            .label("New")
                            .on_click(sends_to(shell, Message::NewProfile { duplicate: false })),
                    ),
            )
        })
}

/// The main menu: how large the deck is drawn, then the actions, with
/// the troubleshooting tools behind a quiet row at its foot so everyday
/// use never meets them.
fn main_menu(shell: &Entity<Shell>, cx: &mut App) -> Div {
    let this = shell.read(cx);
    let app = &this.app;
    let fit = app.fit_percent();
    let zoom_label = app.zoom.label();
    let steps = [
        (Step::Out, Some(IconName::Minus), "Zoom out"),
        (Step::Reset, None, "Fit to the window"),
        (Step::In, Some(IconName::Plus), "Zoom in"),
    ];
    let can_step: Vec<bool> = steps
        .iter()
        .map(|(step, _, _)| app.zoom.can_step(*step, fit))
        .collect();
    let zooms = app.view != View::Shortcuts;
    let troubleshooting = app.menu_troubleshooting;
    let tools = app.troubleshooting_tools();
    let palette = palette(cx);
    let muted = palette.muted;

    menu(280.0)
        .when(zooms, |items| {
            items
                .child(
                    v_flex()
                        .gap(px(4.0))
                        .px(px(10.0))
                        .pt(px(6.0))
                        .pb(px(4.0))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(div().text_color(muted).child(icon(IconName::ZoomIn)))
                                .child(body("Keyboard zoom").flex_1())
                                .children(steps.iter().zip(can_step).enumerate().map(
                                    |(index, ((step, glyph, tooltip), enabled))| {
                                        let button = Button::new(("zoom", index))
                                            .ghost()
                                            .small()
                                            .accessibility_label(*tooltip)
                                            .tooltip(*tooltip)
                                            .disabled(!enabled)
                                            .on_click(sends_to(shell, Message::Zoom(*step)));
                                        match glyph {
                                            Some(glyph) => button.icon(icon(*glyph)),
                                            // The zoom itself, in a well: pressing it
                                            // fits the keyboard to the window again.
                                            None => button
                                                .outline()
                                                .min_w(px(52.0))
                                                .bg(palette.inset)
                                                .font_family(cx.theme().mono_font_family.clone())
                                                .child(body(zoom_label.clone())),
                                        }
                                    },
                                )),
                        )
                        .child(
                            caption("Ctrl+scroll on the keys, or Ctrl and + − 0", cx).pl(px(26.0)),
                        ),
                )
                .child(separator().my(px(4.0)))
        })
        .child(
            menu_item("menu-setup", Some(IconName::Wrench), "Set up remapping", cx)
                .on_click(sends_to(shell, Message::MenuShowSetup)),
        )
        .child(
            menu_item("menu-about", Some(IconName::Info), "About Keyloom", cx)
                .on_click(sends_to(shell, Message::MenuAbout)),
        )
        .child(separator().my(px(4.0)))
        .child(
            menu_item(
                "menu-troubleshooting",
                Some(IconName::LifeBuoy),
                "Troubleshooting",
                cx,
            )
            .text_color(if troubleshooting { palette.fg } else { muted })
            .child(div().text_color(muted).child(icon(if troubleshooting {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })))
            .on_click(sends_to(shell, Message::MenuTroubleshooting)),
        )
        .when(troubleshooting, |items| {
            items.child(
                v_flex()
                    .gap(px(2.0))
                    .pl(px(26.0))
                    .children(
                        tools
                            .into_iter()
                            .enumerate()
                            .map(|(index, (name, message))| {
                                menu_item(("tool", index), None, name, cx)
                                    .on_click(sends_to(shell, message))
                            }),
                    ),
            )
        })
        .child(div().h(px(2.0)))
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::super::testing::Driver;
    use super::*;
    use crate::service;

    fn service_is(status: service::Status) -> Message {
        Message::ServiceStatus(service::Snapshot::latest(status))
    }

    /// The name of a profile other than the one in use.
    fn another_profile(driver: &Driver) -> String {
        driver.app(|app| {
            let other = app
                .profiles
                .iter()
                .find(|profile| profile.id != app.profile);
            other.expect("the starter profiles").name.clone()
        })
    }

    #[gpui_kit::test]
    fn the_header_names_the_profile_the_views_and_the_status(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.expect_shown(&[
            "Default",
            "Keyboard",
            "Tester",
            "Shortcuts",
            "Checking remapping…",
        ]);
    }

    #[gpui_kit::test]
    fn the_views_are_switched_from_the_header(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Shortcuts");
        assert_eq!(driver.app(|app| app.view), View::Shortcuts);
        driver.expect_shown(&["No shortcut rules in this profile"]);
        assert!(!driver.shows("Esc"), "the shortcuts page has no deck");

        driver.press("Tester");
        assert_eq!(driver.app(|app| app.view), View::Tester);
        driver.expect_shown(&["Esc"]);
    }

    #[gpui_kit::test]
    fn the_status_pauses_and_resumes_remapping(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.deliver(service_is(service::Status::Active));
        driver.expect_shown(&["Remapping Enabled"]);

        driver.press("Remapping Enabled");

        assert_eq!(
            driver.app(|app| app.switching),
            Some(service::Remapping::Off)
        );
        driver.expect_shown(&["Pausing Remapping"]);
    }

    /// With no systemd to ask there is nothing a press would do, and
    /// the status is not one of the controls a press can reach.
    #[gpui_kit::test]
    fn a_status_with_nothing_to_do_takes_no_presses(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.deliver(service_is(service::Status::Unavailable));

        driver.expect_shown(&["Remapping Unavailable"]);

        assert!(driver.app(|app| app.remapping_press().is_none()));
        assert!(!driver.can_press("Remapping Unavailable"));
    }

    #[gpui_kit::test]
    fn the_profile_picker_switches_profiles(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        let other = another_profile(&driver);

        driver.press("Default");
        assert_eq!(driver.app(|app| app.popover), Some(Popover::Profiles));
        driver.expect_shown(&["Your profiles", "no mappings yet", &other]);
        driver.expect_shown(&["Rename", "Duplicate", "New"]);
        driver.press(&other);

        assert_eq!(driver.app(|app| app.profile_name().to_owned()), other);
        assert_eq!(
            driver.app(|app| app.popover),
            None,
            "choosing closes the picker"
        );
        assert!(!driver.shows("Your profiles"));
        driver.expect_shown(&[&other]);
    }

    #[gpui_kit::test]
    fn a_profile_is_renamed_in_its_row(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.press("Default");

        driver.press("Rename");
        driver.expect_shown(&["Cancel"]);
        driver.type_into("Profile name", "Work");
        driver.submit("Profile name");

        assert_eq!(driver.app(|app| app.profile_name().to_owned()), "Work");
        assert_eq!(driver.app(|app| app.rename.clone()), None);
        driver.expect_shown(&["Work", "Rename"]);
    }

    #[gpui_kit::test]
    fn profiles_are_made_and_duplicated(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        let before = driver.app(|app| app.profiles.len());
        driver.press("Default");

        driver.press("New");
        assert_eq!(driver.app(|app| app.profiles.len()), before + 1);

        driver.open_popover(Popover::Profiles);
        driver.press("Duplicate");
        assert_eq!(driver.app(|app| app.profiles.len()), before + 2);
    }

    #[gpui_kit::test]
    fn deleting_a_profile_is_asked_about_first(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        let other = another_profile(&driver);
        let before = driver.app(|app| app.profiles.len());
        driver.press("Default");

        driver.press(&format!("Delete {other}"));
        driver.expect_shown(&[&format!("Delete {other}?"), "Cancel", "Delete profile"]);
        driver.press("Cancel");
        assert_eq!(
            driver.app(|app| app.profiles.len()),
            before,
            "nothing was deleted"
        );
        assert!(driver.app(|app| app.confirm_delete.is_none()));

        driver.open_popover(Popover::Profiles);
        driver.press(&format!("Delete {other}"));
        driver.press("Delete profile");
        assert_eq!(driver.app(|app| app.profiles.len()), before - 1);
        assert!(driver.app(|app| app.confirm_delete.is_none()));
    }

    #[gpui_kit::test]
    fn the_menu_zooms_the_deck(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Main Menu");
        assert_eq!(driver.app(|app| app.popover), Some(Popover::Menu));
        driver.expect_shown(&["Keyboard zoom", "Fit", "Set up remapping", "About Keyloom"]);
        driver.press("Zoom in");

        let zoom = driver.app(|app| app.zoom.label());
        assert_ne!(zoom, "Fit");
        driver.expect_shown(&[&zoom]);
        assert_eq!(
            driver.app(|app| app.popover),
            Some(Popover::Menu),
            "the menu stays open"
        );

        driver.press("Fit to the window");
        driver.expect_shown(&["Fit"]);
    }

    #[gpui_kit::test]
    fn the_menu_keeps_its_troubleshooting_tools_out_of_sight(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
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

    #[gpui_kit::test]
    fn about_says_what_keyloom_is(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.press("Main Menu");

        driver.press("About Keyloom");

        assert!(driver.app(|app| app.about_open));
        driver.expect_shown(&["Keyloom", &format!("Version {}", env!("CARGO_PKG_VERSION"))]);

        // The footer's Close and the dialog's own close button are
        // separate controls: each closes the dialog.
        driver.press("Close");
        assert!(!driver.app(|app| app.about_open));
        driver.press("Main Menu");
        driver.press("About Keyloom");
        driver.press("Close dialog");
        assert!(!driver.app(|app| app.about_open));
    }
}
