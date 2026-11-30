//! Popover panels, the confirmation toast, and modal dialogs.

use cosmic::iced::core::text::Wrapping;
use cosmic::iced::widget::{rich_text, span};
use cosmic::iced::{Alignment, Border, Color, Font, Length, Padding};
use cosmic::widget::{self, container, icon, mouse_area};
use cosmic::{Element, theme as ctheme};

use crate::app::setup_view::*;
use crate::app::{App, Message, Picker, PickerTarget, Removal, Setup, SetupPage, Toast, View};
use crate::apps;
use crate::keyboard;
use crate::setup::{ActionError, Facts, INPUT_GROUP, Step};
use crate::ui::theme::{
    ButtonStyle, accent, accent_button, border, fg, ghost_button, menu_row, muted, oklch, quiet,
    scrim, tint, white,
};
use crate::ui::{eyebrow, mono, popover_panel, txt, txt_semibold};
use crate::zoom;

/// A row inside a popover: name, optional subtitle, active check mark.
fn popup_row<'a>(
    name: String,
    sub: Option<Element<'a, Message>>,
    active: bool,
    message: Message,
) -> Element<'a, Message> {
    let mut labels = widget::column::with_capacity(2)
        .spacing(2)
        .push(txt_semibold(
            name,
            12.5,
            if active {
                oklch(0.97, 0.01, 152.0)
            } else {
                oklch(0.88, 0.01, 152.0)
            },
        ));
    if let Some(sub) = sub {
        labels = labels.push(sub);
    }

    let mut row = widget::row::with_capacity(3)
        .align_y(Alignment::Center)
        .push(labels)
        .push(crate::ui::hspace());
    if active {
        row = row.push(txt("✓", 11.0, accent()));
    }

    widget::button::custom(row)
        .class(menu_row(active))
        .padding([8, 10])
        .width(Length::Fill)
        .on_press(message)
        .into()
}

/// Shared compact destructive action for profile and remap rows.
fn remove_button(message: Message) -> Element<'static, Message> {
    widget::button::custom(txt("✕", 11.0, oklch(0.85, 0.06, 16.0)))
        .class(ghost_button())
        .padding([8, 8])
        .on_press(message)
        .into()
}

/// Stable widget id for the profile rename input so it can be
/// focused when rename mode is entered.
pub fn rename_input_id() -> widget::Id {
    widget::Id::new("profile-rename-input")
}

/// The profile picker popover: the user's profiles and the
/// rename / duplicate / new actions.
pub fn profiles_popup(app: &App) -> Element<'_, Message> {
    let mut column = widget::column::with_capacity(app.profiles.len() + 4).spacing(2);

    column = column.push(container(eyebrow("Your profiles")).padding(Padding {
        top: 4.0,
        right: 10.0,
        bottom: 2.0,
        left: 10.0,
    }));

    for profile in &app.profiles {
        let active = app.profile == profile.id;
        // While renaming, the active profile's row becomes an input.
        if active && let Some(name) = &app.rename {
            column = column.push(
                container(
                    widget::text_input("Profile name", name)
                        .id(rename_input_id())
                        .on_input(Message::RenameInput)
                        .on_submit(|_| Message::RenameCommit),
                )
                .padding([2, 4]),
            );
            continue;
        }
        let sub = app.profile_summary(&profile.id);
        let row = popup_row(
            profile.name.clone(),
            Some(txt(sub, 10.5, muted()).into()),
            active,
            Message::SelectProfile(profile.id.clone()),
        );
        // Inactive profiles can be deleted; the active one is
        // protected, so at least one profile always remains.
        if active || app.view == View::Tester {
            column = column.push(row);
        } else {
            column = column.push(
                widget::row::with_capacity(2)
                    .spacing(2)
                    .align_y(Alignment::Center)
                    .push(row)
                    .push(remove_button(Message::DeleteProfile(profile.id.clone()))),
            );
        }
    }

    if app.view != View::Tester {
        column =
            column.push(container(crate::ui::keyboard_view::rule(white(0.09))).padding([6, 4]));
        let action = |label: &'static str, message: Message| {
            widget::button::custom(
                txt(label, 11.5, oklch(0.9, 0.01, 152.0))
                    .align_x(Alignment::Center)
                    .width(Length::Fill),
            )
            .class(ghost_button())
            .padding([6, 8])
            .width(Length::Fill)
            .on_press(message)
        };
        column = column.push(
            widget::row::with_capacity(3)
                .spacing(6)
                .push(action(
                    if app.rename.is_some() {
                        "Cancel"
                    } else {
                        "Rename"
                    },
                    Message::RenameToggle,
                ))
                .push(action("Duplicate", Message::NewProfile { duplicate: true }))
                .push(
                    widget::button::custom(
                        txt_semibold("New", 11.5, tint(0.93, 0.02))
                            .align_x(Alignment::Center)
                            .width(Length::Fill),
                    )
                    .class(accent_button())
                    .padding([6, 8])
                    .width(Length::Fill)
                    .on_press(Message::NewProfile { duplicate: false }),
                ),
        );
    }

    popover_panel(column).width(Length::Fixed(258.0)).into()
}

/// The `Applies to` device picker popover.
pub fn devices_popup(app: &App) -> Element<'_, Message> {
    let entries = app.device_entries();
    let mut column = widget::column::with_capacity(entries.len()).spacing(2);
    for (id, name, sub) in entries {
        let active = app.device == id;
        column = column.push(popup_row(
            name,
            Some(mono(sub, 10.0, muted()).into()),
            active,
            Message::SelectDevice(id),
        ));
    }
    popover_panel(column).width(Length::Fixed(290.0)).into()
}

/// The `Size` picker popover: form factors (annotated with the detected
/// size) plus the ANSI/ISO assembly toggle.
pub fn size_popup(app: &App) -> Element<'_, Message> {
    let detected = app.detected_form();
    let detected_iso = app.detected_iso();
    let detected_note = if app.device == "all" {
        "Detected from connected keyboards"
    } else {
        "Detected from this keyboard"
    };
    let mut column = widget::column::with_capacity(keyboard::FORM_FACTORS.len() + 3).spacing(2);

    for (index, form) in keyboard::FORM_FACTORS.iter().enumerate() {
        let sub =
            (detected == Some(index)).then(|| txt(detected_note, 10.5, tint(0.75, 0.09)).into());
        column = column.push(popup_row(
            form.name.to_owned(),
            sub,
            app.form == index,
            Message::SetForm(index),
        ));
    }

    column = column.push(container(crate::ui::keyboard_view::rule(white(0.09))).padding([6, 4]));
    for (iso, name, sub) in [
        (false, "ANSI", "US-style: bar Enter, wide left Shift"),
        (true, "ISO", "European: tall Enter, 102nd key, AltGr"),
    ] {
        let mut details = widget::column::with_capacity(2)
            .spacing(2)
            .push(txt(sub, 10.5, muted()));
        if detected_iso == Some(iso) {
            details = details.push(txt(detected_note, 10.5, tint(0.75, 0.09)));
        }
        column = column.push(popup_row(
            name.to_owned(),
            Some(details.into()),
            app.iso == iso,
            Message::SetVariant(iso),
        ));
    }

    popover_panel(column).width(Length::Fixed(290.0)).into()
}

/// The `⋯` overflow menu popover: how large the deck is drawn, then
/// the actions.
pub fn menu_popup(app: &App) -> Element<'_, Message> {
    let mut column = widget::column::with_capacity(5).spacing(2);
    // The shortcuts page has no deck to zoom.
    if app.view != View::Shortcuts {
        let fit = app.fit_percent();
        column = column.push(stepper_row(
            "Keyboard zoom",
            "Ctrl+scroll on the keys, or Ctrl and + − 0",
            app.zoom.label(),
            [zoom::Step::Out, zoom::Step::Reset, zoom::Step::In]
                .map(|step| app.zoom.can_step(step, fit).then_some(Message::Zoom(step))),
        ));
        column =
            column.push(container(crate::ui::keyboard_view::rule(white(0.09))).padding([6, 4]));
    }

    column = column.push(popup_row(
        "Set up remapping".to_owned(),
        None,
        false,
        Message::MenuShowSetup,
    ));
    column = column.push(popup_row(
        "About Keyloom".to_owned(),
        None,
        false,
        Message::MenuAbout,
    ));
    column = column.push(troubleshooting(app));
    popover_panel(column).width(Length::Fixed(272.0)).into()
}

/// The menu's troubleshooting tools, behind a quiet disclosure row at
/// its foot so everyday use never meets them: the remapping log, the
/// window list, resetting all mappings, and undoing first-run setup.
fn troubleshooting(app: &App) -> Element<'_, Message> {
    let open = app.menu_troubleshooting;
    let disclosure = widget::button::custom(
        widget::row::with_capacity(3)
            .align_y(Alignment::Center)
            .push(txt("Troubleshooting", 12.5, muted()))
            .push(crate::ui::hspace())
            .push(txt(if open { "▾" } else { "▸" }, 11.0, muted())),
    )
    .class(menu_row(false))
    .padding([8, 10])
    .width(Length::Fill)
    .on_press(Message::MenuTroubleshooting);
    if !open {
        return disclosure.into();
    }

    app.troubleshooting_tools()
        .into_iter()
        .fold(
            widget::column::with_capacity(5).spacing(2).push(disclosure),
            |column, (name, message)| {
                column.push(
                    container(popup_row(name.to_owned(), None, false, message))
                        .padding([0, 0, 0, 12]),
                )
            },
        )
        .into()
}

/// A menu row for a level to step through: its name, then `−`, the
/// level itself (pressing it goes back to the default), and `+`, with
/// a hint on its own line beneath. A step with nothing to do, at
/// either end, is offered greyed.
fn stepper_row<'a>(
    name: &str,
    hint: &str,
    level: String,
    [out, reset, further]: [Option<Message>; 3],
) -> Element<'a, Message> {
    let step = |label: &str, message: Option<Message>| {
        let mut button = widget::button::custom(
            txt_semibold(label.to_owned(), 13.0, oklch(0.9, 0.01, 152.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .class(ghost_button())
        .padding(0)
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0));
        if let Some(message) = message {
            button = button.on_press(message);
        }
        button
    };
    let mut current = widget::button::custom(
        txt_semibold(level, 11.5, oklch(0.92, 0.01, 152.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .class(
        ButtonStyle {
            hover_bg: Some(white(0.08).into()),
            text: oklch(0.92, 0.01, 152.0),
            radius: 6.0,
            ..ButtonStyle::default()
        }
        .class(),
    )
    .padding(0)
    .width(Length::Fixed(48.0))
    .height(Length::Fixed(28.0));
    if let Some(message) = reset {
        current = current.on_press(message);
    }

    container(
        widget::column::with_capacity(2)
            .spacing(4)
            .push(
                widget::row::with_capacity(5)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .push(txt_semibold(
                        name.to_owned(),
                        12.5,
                        oklch(0.88, 0.01, 152.0),
                    ))
                    .push(crate::ui::hspace())
                    .push(step("−", out))
                    .push(current)
                    .push(step("+", further)),
            )
            .push(txt(hint.to_owned(), 10.5, muted())),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .into()
}

/// The confirmation toast at the bottom of the shell.
pub fn toast<'a>(app: &'a App, toast: &'a Toast) -> Element<'a, Message> {
    let check = container(
        txt_semibold("✓", 9.0, tint(0.2, 0.03))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(16.0))
    .height(Length::Fixed(16.0))
    .class(ctheme::Container::custom(|_| container::Style {
        background: Some(accent().into()),
        border: Border {
            radius: 8.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }));

    let mut content = widget::row::with_capacity(5)
        .spacing(12)
        .align_y(Alignment::Center)
        .push(check)
        .push(txt_semibold(
            toast.text.clone(),
            12.5,
            oklch(0.95, 0.01, 152.0),
        ))
        .push(txt(toast.sub.clone(), 11.5, muted()))
        .push(crate::ui::hspace());
    if toast.offers_log {
        content = content.push(
            widget::button::custom(txt_semibold("Show log", 11.5, oklch(0.92, 0.01, 152.0)))
                .class(ghost_button())
                .padding([4, 10])
                .on_press(Message::OpenLog),
        );
    }
    if app.undo.is_some() && app.view != View::Tester {
        content = content.push(
            widget::button::custom(txt_semibold("Undo", 11.5, oklch(0.92, 0.01, 152.0)))
                .class(ghost_button())
                .padding([4, 10])
                .on_press(Message::Undo),
        );
    }

    let bar = container(content)
        .width(Length::Fill)
        .padding(Padding {
            top: 11.0,
            right: 14.0,
            bottom: 11.0,
            left: 16.0,
        })
        .class(ctheme::Container::custom(|_| container::Style {
            background: Some(oklch(0.3, 0.01, 152.0).into()),
            border: Border {
                color: white(0.13),
                width: 1.0,
                radius: 11.0.into(),
            },
            ..container::Style::default()
        }));

    container(bar)
        .width(Length::Fill)
        .padding(Padding {
            top: 16.0,
            right: 30.0,
            bottom: 16.0,
            left: 30.0,
        })
        .into()
}

/// A dimmed backdrop with a centered dialog card. Pressing the backdrop
/// sends `on_backdrop`; with `None` the scrim still swallows the press
/// so it cannot reach the page beneath, but the dialog stays open.
fn modal<'a, Renderer: cosmic::iced::core::Renderer + 'a>(
    card: cosmic::iced::Element<'a, Message, cosmic::Theme, Renderer>,
    on_backdrop: Option<Message>,
) -> cosmic::iced::Element<'a, Message, cosmic::Theme, Renderer> {
    let backdrop = mouse_area(
        container(widget::Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(ctheme::Container::custom(|_| container::Style {
                background: Some(scrim().into()),
                ..container::Style::default()
            })),
    );
    let backdrop = match on_backdrop {
        Some(message) => backdrop.on_press(message),
        None => backdrop,
    };

    // Capture presses on the card's text and padding before they reach the scrim.
    // Keep the full-window centering container transparent to backdrop clicks.
    let centered = container(cosmic::iced::widget::opaque(card))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(16);

    cosmic::iced::widget::stack([backdrop.into(), centered.into()])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Chrome shared by the modal dialogs (`.setup-dialog`).
fn dialog_card<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fixed(540.0))
        .padding(CARD_PADDING)
        .class(ctheme::Container::custom(|_| container::Style {
            background: Some(oklch(0.185, 0.007, 152.0).into()),
            border: Border {
                color: border(),
                width: 1.0,
                radius: 14.0.into(),
            },
            ..container::Style::default()
        }))
        .into()
}

/// The remaps dialog: every mapping in the active profile, in its own
/// window instead of crowding the main UI.
pub fn remaps_dialog(app: &App) -> Element<'_, Message> {
    let maps = app.maps();

    let header = widget::row::with_capacity(3)
        .align_y(Alignment::Center)
        .push(txt_semibold("Remaps", 24.0, fg()))
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt("Close", 14.0, oklch(0.95, 0.01, 152.0)))
                .class(quiet(false))
                .padding([10, 15])
                .on_press(Message::CloseRemaps),
        );

    let description = txt(app.remaps_description(), 14.0, muted());

    // Keys no deck draws (media, brightness, Mission Control) are
    // reached by pressing them.
    let choose = widget::row::with_capacity(2)
        .spacing(12)
        .align_y(Alignment::Center)
        .push(
            widget::button::custom(txt(
                "Remap a key that isn't shown…",
                13.0,
                oklch(0.95, 0.01, 152.0),
            ))
            .class(quiet(false))
            .padding([8, 12])
            .on_press(Message::ChooseKey),
        )
        .push(txt(
            "Press it on your keyboard: media, brightness, and Apple function keys aren't drawn above.",
            12.0,
            muted(),
        ));

    let mut rows = widget::column::with_capacity(maps.len().max(1)).spacing(8);
    if maps.is_empty() {
        rows = rows.push(txt(
            "No mappings in this profile. Click a key on the keyboard to add one.",
            14.0,
            muted(),
        ));
    }
    for remap in app.remap_rows() {
        let crate::app::RemapRow {
            index,
            key,
            becomes: full_to,
            scope,
        } = remap;

        rows = rows.push(
            widget::row::with_capacity(2)
                .spacing(8)
                .align_y(Alignment::Center)
                .push(
                    widget::button::custom(
                        widget::column::with_capacity(2)
                            .spacing(8)
                            .push(
                                widget::row::with_capacity(3)
                                    .spacing(12)
                                    .align_y(Alignment::Center)
                                    .push(mono(key, 13.0, fg()))
                                    .push(txt("→", 13.0, muted()))
                                    .push(txt_semibold(full_to, 14.0, fg())),
                            )
                            .push(txt(scope, 12.0, muted())),
                    )
                    .class(quiet(false))
                    .padding([12, 14])
                    .width(Length::Fill)
                    .on_press(Message::EditMapping(index)),
                )
                .push(remove_button(Message::RemoveMapping(index))),
        );
    }

    let card = container(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(header)
            .push(description)
            .push(
                // Reserve a scrollbar gutter so it cannot cover the remove buttons
                // or intercept their hover and click events.
                container(widget::scrollable(rows).spacing(8))
                    .max_height(360.0)
                    .padding(4),
            )
            .push(choose),
    )
    .width(Length::Fixed(640.0))
    .padding(24)
    .class(ctheme::Container::custom(|_| container::Style {
        background: Some(crate::ui::theme::surface().into()),
        border: Border {
            color: border(),
            width: 1.0,
            radius: 14.0.into(),
        },
        ..container::Style::default()
    }))
    .into();

    modal(card, Some(Message::CloseRemaps))
}

/// The "Press the key you want to use" recording dialog.
pub fn capture_dialog(app: &App) -> Element<'_, Message> {
    let subject = app
        .selected
        .map_or_else(|| "this key".to_owned(), |code| app.key_name(code));
    let description = format!(
        "Choose the output for {subject}{}",
        match app.mode {
            crate::app::Mode::Hold => " when held.",
            crate::app::Mode::Combo => " with the modifiers you selected.",
            crate::app::Mode::Tap => ".",
        }
    );

    let listening = container(
        mono("Listening for your next key…", 14.0, fg())
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([22, 16])
    .class(ctheme::Container::custom(|_| container::Style {
        border: Border {
            color: border(),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }));

    let card = dialog_card(
        widget::column::with_capacity(6)
            .spacing(16)
            .push(eyebrow("Recording a key"))
            .push(txt_semibold("Press the key you want to use", 24.0, fg()))
            .push(txt(description, 15.0, muted()))
            .push(listening)
            .push(txt(
                "The key will be applied immediately. Escape cancels. To choose Escape or Tab, use the action list.",
                13.0,
                muted(),
            ))
            .push(
                widget::button::custom(
                    txt("Cancel recording", 14.0, oklch(0.95, 0.01, 152.0))
                        .align_x(Alignment::Center)
                        .width(Length::Fill),
                )
                .class(quiet(false))
                .padding([10, 15])
                .width(Length::Fill)
                .on_press(Message::SetCapture(false)),
            )
            .into(),
    );

    modal(card, Some(Message::SetCapture(false)))
}

/// The "Press the key you want to remap" dialog, for keys no deck
/// draws.
pub fn choose_key_dialog() -> Element<'static, Message> {
    let listening = container(
        mono("Listening for your next key…", 14.0, fg())
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([22, 16])
    .class(ctheme::Container::custom(|_| container::Style {
        border: Border {
            color: border(),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }));

    let card = dialog_card(
        widget::column::with_capacity(6)
            .spacing(16)
            .push(eyebrow("Choosing a key"))
            .push(txt_semibold("Press the key you want to remap", 24.0, fg()))
            .push(txt(
                "Any key works, including the ones the keyboard above doesn't draw: media and brightness keys, and Mission Control or Launchpad on Apple keyboards. The editor opens for it.",
                15.0,
                muted(),
            ))
            .push(listening)
            .push(txt(
                "Modifier keys are ignored while listening. Escape cancels.",
                13.0,
                muted(),
            ))
            .push(
                widget::button::custom(
                    txt("Cancel", 14.0, oklch(0.95, 0.01, 152.0))
                        .align_x(Alignment::Center)
                        .width(Length::Fill),
                )
                .class(quiet(false))
                .padding([10, 15])
                .width(Length::Fill)
                .on_press(Message::CancelChooseKey),
            )
            .into(),
    );

    modal(card, Some(Message::CancelChooseKey))
}

/// Confirm removal while keeping the remaps list open underneath.
pub fn remove_mapping_dialog(app: &App) -> Element<'_, Message> {
    let (name, body) = app.remove_mapping_prompt();
    let buttons = widget::row::with_capacity(3)
        .spacing(10)
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::RemoveMappingCancel),
        )
        .push(
            widget::button::custom(txt_semibold("Remove remap", 12.5, oklch(0.85, 0.06, 16.0)))
                .class(quiet(false))
                .padding([9, 18])
                .on_press(Message::RemoveMappingConfirm),
        );
    let card = dialog_card(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(eyebrow("Remove remap"))
            .push(txt_semibold(
                format!("Remove remap for {name}?"),
                24.0,
                fg(),
            ))
            .push(txt(body, 15.0, muted()))
            .push(buttons)
            .into(),
    );
    modal(card, Some(Message::RemoveMappingCancel))
}

/// The delete-layer confirmation dialog.
pub fn delete_layer_dialog(app: &App) -> Element<'_, Message> {
    let (name, body) = app.delete_layer_prompt();

    let buttons = widget::row::with_capacity(3)
        .spacing(10)
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::DeleteLayerCancel),
        )
        .push(
            widget::button::custom(txt_semibold("Delete layer", 12.5, oklch(0.85, 0.06, 16.0)))
                .class(quiet(false))
                .padding([9, 18])
                .on_press(Message::DeleteLayerConfirm),
        );

    let card = dialog_card(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(eyebrow("Delete layer"))
            .push(txt_semibold(format!("Delete {name}?"), 24.0, fg()))
            .push(txt(body, 15.0, muted()))
            .push(buttons)
            .into(),
    );

    modal(card, Some(Message::DeleteLayerCancel))
}

/// The delete-application-scope confirmation dialog.
pub fn delete_app_dialog(app: &App) -> Element<'_, Message> {
    let (name, body) = app.delete_app_prompt();

    let buttons = widget::row::with_capacity(3)
        .spacing(10)
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::DeleteAppScopeCancel),
        )
        .push(
            widget::button::custom(txt_semibold(
                "Remove application",
                12.5,
                oklch(0.85, 0.06, 16.0),
            ))
            .class(quiet(false))
            .padding([9, 18])
            .on_press(Message::DeleteAppScopeConfirm),
        );

    let card = dialog_card(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(eyebrow("Remove application"))
            .push(txt_semibold(format!("Remove {name}?"), 24.0, fg()))
            .push(txt(body, 15.0, muted()))
            .push(buttons)
            .into(),
    );

    modal(card, Some(Message::DeleteAppScopeCancel))
}

/// The scope chooser of one shortcut group: every application, each
/// application scope of the profile, or a new one.
pub fn group_scope_popup(app: &App, index: usize) -> Element<'_, Message> {
    let current = app
        .groups()
        .get(index)
        .map_or("", |group| group.scope.as_str());
    let mut column = widget::column::with_capacity(app.app_scopes().len() + 3).spacing(2);
    column = column.push(popup_row(
        "All applications".to_owned(),
        None,
        current.is_empty(),
        Message::SetGroupScope {
            group: index,
            scope: String::new(),
        },
    ));
    for scope in app.app_scopes() {
        column = column.push(popup_row(
            scope.name.clone(),
            Some(txt(scope.members(), 10.5, muted()).into()),
            current == scope.id,
            Message::SetGroupScope {
                group: index,
                scope: scope.id.clone(),
            },
        ));
    }
    column = column.push(container(crate::ui::keyboard_view::rule(white(0.09))).padding([6, 4]));
    column = column.push(popup_row(
        "New application…".to_owned(),
        None,
        false,
        Message::GroupAppScope(index),
    ));
    popover_panel(column).width(Length::Fixed(258.0)).into()
}

/// The side chooser of one modifier in the edited shortcut's input
/// chord: either key of the pair, or one side alone.
pub fn modifier_side_popup(app: &App, index: usize) -> Element<'_, Message> {
    use crate::model::{MODS, ModifierSide, parse_modifier};
    let current = app
        .edit_rule
        .and_then(|edit| app.groups().get(edit.group).zip(edit.rule))
        .and_then(|(group, rule)| group.rules.get(rule))
        .and_then(|rule| rule.from.mods.get(index))
        .and_then(|name| parse_modifier(name));
    let Some((family, side)) = current else {
        return popover_panel(txt("No modifier here.", 12.0, muted()))
            .width(Length::Fixed(220.0))
            .into();
    };
    let key = MODS[family];
    let mut column = widget::column::with_capacity(3).spacing(2);
    for (choice, name, sub) in [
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
        column = column.push(popup_row(
            name,
            Some(txt(sub, 10.5, muted()).into()),
            side == choice,
            Message::SetModifierSide {
                index,
                side: choice,
            },
        ));
    }
    popover_panel(column).width(Length::Fixed(258.0)).into()
}

/// The application picker: the applications open right now, named
/// exactly as remapping sees them, then the installed ones, and a way
/// to type a name for anything else.
#[allow(clippy::too_many_lines)]
pub fn picker_dialog<'a>(app: &'a App, picker: &'a Picker) -> Element<'a, Message> {
    let (title, confirm) = match &picker.target {
        PickerTarget::Scope(_) => ("Change applications", "Save"),
        PickerTarget::NewScope | PickerTarget::Group(_) => ("Add an application", "Add"),
    };
    let editing = match &picker.target {
        PickerTarget::Scope(id) => Some(id.as_str()),
        PickerTarget::NewScope | PickerTarget::Group(_) => None,
    };
    let query = picker.query.trim().to_lowercase();

    let header = widget::row::with_capacity(3)
        .align_y(Alignment::Center)
        .push(txt_semibold(title, 24.0, fg()))
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt("Close", 14.0, oklch(0.95, 0.01, 152.0)))
                .class(quiet(false))
                .padding([10, 15])
                .on_press(Message::PickerCancel),
        );

    let section = |label: &str, note: &str| -> Element<'a, Message> {
        let mut row = widget::row::with_capacity(2)
            .spacing(10)
            .align_y(Alignment::Center)
            .push(eyebrow(label));
        if !note.is_empty() {
            row = row.push(txt(note.to_owned(), 11.0, muted()));
        }
        container(row)
            .padding(Padding {
                top: 8.0,
                right: 10.0,
                bottom: 2.0,
                left: 10.0,
            })
            .into()
    };

    let mut list = widget::column::with_capacity(12).spacing(2);
    match &picker.catalog {
        None => {
            list = list
                .push(container(txt("Looking for applications…", 13.0, muted())).padding([12, 10]));
        }
        Some(catalog) => {
            let matches = |known: &&apps::KnownApp| {
                query.is_empty()
                    || known.app.name.to_lowercase().contains(&query)
                    || known.app.id.to_lowercase().contains(&query)
            };
            let open: Vec<&apps::KnownApp> = catalog
                .apps
                .iter()
                .filter(|known| known.open)
                .filter(matches)
                .collect();
            let installed: Vec<&apps::KnownApp> = catalog
                .apps
                .iter()
                .filter(|known| !known.open)
                .filter(matches)
                .collect();
            if !open.is_empty() {
                list = list.push(section("Open now", "named exactly as remapping sees them"));
                for known in open {
                    list = list.push(app_row(app, picker, known, editing));
                }
            } else if let Some(error) = &catalog.windows_error {
                list = list.push(
                    container(
                        txt(
                            format!("Keyloom could not ask which applications are open: {error}"),
                            12.0,
                            muted(),
                        )
                        .width(Length::Fill),
                    )
                    .padding([6, 10]),
                );
            }
            if !installed.is_empty() {
                list = list.push(section("Installed", ""));
                for known in installed {
                    list = list.push(app_row(app, picker, known, editing));
                }
            }
            if catalog.apps.is_empty()
                || (!query.is_empty() && list_is_empty(&catalog.apps, &query))
            {
                list = list.push(
                    container(txt("No application matches.", 13.0, muted())).padding([12, 10]),
                );
            }
        }
    }

    // Anything not listed: open it and it shows under "Open now", or
    // name it by the id its windows report.
    let custom = widget::row::with_capacity(2)
        .spacing(8)
        .align_y(Alignment::Center)
        .push(
            widget::text_input(
                "Not listed? Type the id its windows report…",
                &picker.custom,
            )
            .on_input(Message::PickerCustom)
            .on_submit(|_| Message::PickerAddCustom),
        )
        .push(
            widget::button::custom(txt_semibold("Add", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::PickerAddCustom),
        );

    let chosen: Vec<&str> = picker.chosen.iter().map(|app| app.name.as_str()).collect();
    let chosen_line = if chosen.is_empty() {
        txt("Choose one or more applications.", 12.5, muted())
    } else {
        txt(format!("Chosen: {}", chosen.join(", ")), 12.5, fg())
    };
    let mut done = widget::button::custom(txt_semibold(confirm, 12.5, tint(0.96, 0.02)))
        .class(accent_button())
        .padding([9, 18]);
    if !picker.chosen.is_empty() {
        done = done.on_press(Message::PickerConfirm);
    }
    let footer = widget::row::with_capacity(4)
        .spacing(10)
        .align_y(Alignment::Center)
        .push(chosen_line.width(Length::Fill))
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::PickerCancel),
        )
        .push(done);

    // Kept short enough to fit the default window together with its
    // footer.
    let card = container(
        widget::column::with_capacity(5)
            .spacing(12)
            .push(header)
            .push(
                widget::text_input("Search applications…", &picker.query)
                    .on_input(Message::PickerQuery),
            )
            .push(
                container(widget::scrollable(list).spacing(8))
                    .max_height(230.0)
                    .padding(4),
            )
            .push(custom)
            .push(footer),
    )
    .width(Length::Fixed(600.0))
    .padding(24)
    .class(ctheme::Container::custom(|_| container::Style {
        background: Some(crate::ui::theme::surface().into()),
        border: Border {
            color: border(),
            width: 1.0,
            radius: 14.0.into(),
        },
        ..container::Style::default()
    }))
    .into();

    modal(card, Some(Message::PickerCancel))
}

/// Whether no application matches the picker's search.
fn list_is_empty(apps: &[apps::KnownApp], query: &str) -> bool {
    !apps.iter().any(|known| {
        known.app.name.to_lowercase().contains(query) || known.app.id.to_lowercase().contains(query)
    })
}

/// One application in the picker: icon, name, where it stands, and a
/// check mark once chosen.
fn app_row<'a>(
    app: &'a App,
    picker: &Picker,
    known: &'a apps::KnownApp,
    editing: Option<&str>,
) -> Element<'a, Message> {
    let chosen = picker.has(&known.app.id);
    let elsewhere = app
        .scope_of_app(&known.app.id)
        .filter(|scope| Some(scope.id.as_str()) != editing)
        .map(|scope| scope.name.clone());
    let icon: Element<'a, Message> = match &known.icon {
        Some(apps::Icon::Name(name)) => icon::from_name(name.as_str()).size(20).icon().into(),
        Some(apps::Icon::Path(path)) => icon::icon(icon::from_path(path.clone())).size(20).into(),
        None => widget::Space::new().width(20.0).height(20.0).into(),
    };
    let sub = elsewhere.as_ref().map_or_else(
        || {
            known
                .title
                .clone()
                .filter(|_| known.open && known.app.name != known.app.id)
                .unwrap_or_else(|| known.app.id.clone())
        },
        |scope| format!("already in {scope}"),
    );
    let labels = widget::column::with_capacity(2)
        .spacing(2)
        .push(txt_semibold(
            known.app.name.clone(),
            12.5,
            if elsewhere.is_some() {
                muted()
            } else {
                oklch(0.92, 0.01, 152.0)
            },
        ))
        .push(txt(sub, 10.5, muted()));
    let mut row = widget::row::with_capacity(4)
        .spacing(10)
        .align_y(Alignment::Center)
        .push(icon)
        .push(labels)
        .push(crate::ui::hspace());
    if chosen {
        row = row.push(txt("✓", 11.0, accent()));
    }
    widget::button::custom(row)
        .class(menu_row(chosen))
        .padding([8, 10])
        .width(Length::Fill)
        .on_press(Message::PickerToggle(known.app.clone()))
        .into()
}

/// Confirm clearing all mappings and layers in the active profile.
pub fn reset_mappings_dialog(app: &App) -> Element<'_, Message> {
    let buttons = widget::row::with_capacity(3)
        .spacing(10)
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::ResetMappingsCancel),
        )
        .push(
            widget::button::custom(txt_semibold(
                "Reset all mappings",
                12.5,
                oklch(0.85, 0.06, 16.0),
            ))
            .class(quiet(false))
            .padding([9, 18])
            .on_press(Message::ResetMappingsConfirm),
        );
    let card = dialog_card(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(eyebrow("Reset mappings"))
            .push(txt_semibold("Reset all mappings?", 24.0, fg()))
            .push(txt(app.reset_mappings_body(), 15.0, muted()))
            .push(buttons)
            .into(),
    );
    modal(card, Some(Message::ResetMappingsCancel))
}

/// The warning before a change replaces a generated xremap file that
/// was changed outside Keyloom: edited by hand, or not written by
/// Keyloom at all. Dismissing it leaves the file alone and takes the
/// change back.
pub fn replace_edits_dialog() -> Element<'static, Message> {
    let buttons = widget::row::with_capacity(4)
        .spacing(10)
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::ConfigEditsKeep),
        )
        .push(
            widget::button::custom(txt_semibold("Replace", 12.5, oklch(0.85, 0.06, 16.0)))
                .class(quiet(false))
                .padding([9, 18])
                .on_press(Message::ConfigEditsReplace { keep_copy: false }),
        )
        .push(primary(
            "Keep a copy and replace",
            Some(Message::ConfigEditsReplace { keep_copy: true }),
        ));
    let card = dialog_card(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(eyebrow("Remap file"))
            .push(txt_semibold("Replace keyloom.yml?", 24.0, fg()))
            .push(txt(crate::app::REPLACE_EDITS_BODY, 15.0, muted()))
            .push(buttons)
            .into(),
    );
    modal(card, Some(Message::ConfigEditsKeep))
}

/// The delete-profile confirmation dialog.
pub fn delete_profile_dialog(app: &App) -> Element<'_, Message> {
    let (name, body) = app.delete_profile_prompt();

    let buttons = widget::row::with_capacity(3)
        .spacing(10)
        .push(crate::ui::hspace())
        .push(
            widget::button::custom(txt_semibold("Cancel", 12.5, oklch(0.85, 0.01, 152.0)))
                .class(ghost_button())
                .padding([9, 16])
                .on_press(Message::DeleteCancel),
        )
        .push(
            widget::button::custom(txt_semibold(
                "Delete profile",
                12.5,
                oklch(0.85, 0.06, 16.0),
            ))
            .class(quiet(false))
            .padding([9, 18])
            .on_press(Message::DeleteConfirm),
        );

    let card = dialog_card(
        widget::column::with_capacity(4)
            .spacing(16)
            .push(eyebrow("Delete profile"))
            .push(txt_semibold(format!("Delete {name}?"), 24.0, fg()))
            .push(txt(body, 15.0, muted()))
            .push(buttons)
            .into(),
    );

    modal(card, Some(Message::DeleteCancel))
}

/// Application identity, license, and credits, using the first-run dialog chrome.
pub fn about_dialog() -> Element<'static, Message> {
    use cosmic::iced::widget::svg;

    let logo = svg(svg::Handle::from_memory(
        include_bytes!("../../data/io.github.blakegardner.Keyloom.svg").as_slice(),
    ))
    .width(Length::Fixed(144.0))
    .height(Length::Fixed(144.0));

    let card = dialog_card(
        widget::column::with_capacity(8)
            .spacing(16)
            .align_x(Alignment::Center)
            .push(logo)
            .push(txt_semibold("About Keyloom", 26.0, fg()))
            .push(txt(
                concat!("Version ", env!("CARGO_PKG_VERSION")),
                13.0,
                muted(),
            ))
            .push(
                txt(
                    "Your keyboard, the way you want it. Keyloom is a visual keyboard customization app for Linux. Click a key, choose what it should do, and it takes effect right away.",
                    14.0,
                    muted(),
                )
                .align_x(Alignment::Center)
                .width(Length::Fill),
            )
            .push(
                // Centered through the container, not the text: rich text
                // places its link spans as if it were left-aligned.
                container(
                    rich_text([
                        span("Built on "),
                        span("xremap")
                            .link("https://github.com/xremap/xremap")
                            .color(accent())
                            .underline(true),
                        span("."),
                    ])
                    .on_link_click(Message::OpenUrl)
                    .size(12)
                    .class(ctheme::Text::Color(muted())),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .push(
                container(
                    rich_text([
                        span("Downloads, source, and issue reports live on the "),
                        span("Keyloom project page")
                            .link(env!("CARGO_PKG_REPOSITORY"))
                            .color(accent())
                            .underline(true),
                        span("."),
                    ])
                    .on_link_click(Message::OpenUrl)
                    .size(12)
                    .class(ctheme::Text::Color(muted())),
                )
                .width(Length::Fill)
                .align_x(Alignment::Center),
            )
            .push(
                txt(
                    concat!(
                        "GNU General Public License version 3 only (",
                        env!("CARGO_PKG_LICENSE"),
                        ").\nProvided without warranty.",
                    ),
                    12.0,
                    muted(),
                )
                .align_x(Alignment::Center)
                .width(Length::Fill),
            )
            .push(
                widget::button::custom(txt_semibold("Close", 12.5, tint(0.96, 0.02)))
                    .class(accent_button())
                    .padding([9, 24])
                    .on_press(Message::CloseAbout),
            )
            .into(),
    );

    modal(card, Some(Message::CloseAbout))
}

/// Green: the setup step is in order.
fn color_ok() -> Color {
    accent()
}

/// Amber: the step has something to do, or waits for a new login.
fn color_attention() -> Color {
    oklch(0.78, 0.13, 85.0)
}

/// Red: the step cannot be fixed from here.
fn color_blocked() -> Color {
    oklch(0.62, 0.19, 25.0)
}

/// The color of a step's dot.
fn tone_color(tone: StepTone) -> Color {
    match tone {
        StepTone::Unknown => muted(),
        StepTone::Ok => color_ok(),
        StepTone::Attention => color_attention(),
        StepTone::Blocked => color_blocked(),
    }
}

/// Room a setup page keeps below its content: the progress dots, the
/// buttons, and the space around them.
const SETUP_FOOTER: f32 = 84.0;

/// Padding inside the dialog cards.
const CARD_PADDING: f32 = 28.0;

/// The row of progress dots under a setup page. A step setup passes
/// over, having nothing to ask, shows as done.
fn progress_dots(current: usize, facts: Option<&Facts>) -> Element<'static, Message> {
    let mut dots = widget::row::with_capacity(SETUP_PAGES)
        .spacing(10)
        .align_y(Alignment::Center);
    for index in 0..SETUP_PAGES {
        let active = index == current;
        let done = page_done(index, facts);
        let color = if active {
            accent()
        } else if done {
            accent().scale_alpha(0.45)
        } else {
            white(0.16)
        };
        dots = dots.push(
            container(widget::Space::new())
                .width(Length::Fixed(if active { 18.0 } else { 6.0 }))
                .height(Length::Fixed(6.0))
                .class(ctheme::Container::custom(move |_| container::Style {
                    background: Some(color.into()),
                    border: Border {
                        radius: 3.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })),
        );
    }
    container(dots)
        .width(Length::Fill)
        .align_x(Alignment::Center)
        .into()
}

/// A colored dot beside a state label.
fn status_line(color: Color, text: String) -> Element<'static, Message> {
    let dot = container(widget::Space::new().width(8.0).height(8.0)).class(
        ctheme::Container::custom(move |_| container::Style {
            background: Some(color.into()),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }),
    );
    widget::row::with_capacity(2)
        .spacing(8)
        .align_y(Alignment::Center)
        .push(dot)
        .push(txt_semibold(text, 12.5, fg()))
        .into()
}

/// Prose in the muted body color, with its link when it has one.
fn prose(body: Body, size: f32) -> Option<Element<'static, Message>> {
    match body {
        Body::None => None,
        Body::Plain(text) => Some(txt(text, size, muted()).width(Length::Fill).into()),
        Body::Linked {
            before,
            link,
            url,
            after,
        } => Some(
            rich_text([
                span(before),
                span(link).link(url).color(accent()).underline(true),
                span(after),
            ])
            .on_link_click(Message::OpenUrl)
            .size(size)
            .width(Length::Fill)
            .class(ctheme::Text::Color(muted()))
            .into(),
        ),
    }
}

/// Commands, files, and paths, set apart from the prose and selectable.
fn detail_block(text: String) -> Element<'static, Message> {
    container(
        widget::selectable_text(text)
            .font(Font::MONOSPACE)
            .size(11.5)
            .class(ctheme::Text::Color(fg()))
            .width(Length::Fill)
            .wrapping(Wrapping::WordOrGlyph),
    )
    .width(Length::Fill)
    .padding([10, 12])
    .class(ctheme::Container::custom(|_| container::Style {
        background: Some(white(0.04).into()),
        border: Border {
            color: border(),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }))
    .into()
}

/// A translucent button; `None` leaves it disabled.
fn ghost(label: &str, message: Option<Message>) -> Element<'static, Message> {
    widget::button::custom(txt_semibold(
        label.to_owned(),
        12.5,
        oklch(0.85, 0.01, 152.0),
    ))
    .class(ghost_button())
    .padding([9, 16])
    .on_press_maybe(message)
    .into()
}

/// The accented call to action; `None` leaves it disabled.
fn primary(label: &str, message: Option<Message>) -> Element<'static, Message> {
    widget::button::custom(txt_semibold(label.to_owned(), 12.5, tint(0.96, 0.02)))
        .class(accent_button())
        .padding([9, 18])
        .on_press_maybe(message)
        .into()
}

/// A setup page: its content, which scrolls when the window is too
/// short for it, above the progress dots and the buttons, which stay in
/// view. `height` is what the dialog may take up.
fn setup_frame<'a>(
    content: impl Into<Element<'a, Message>>,
    page: SetupPage,
    facts: Option<&Facts>,
    buttons: impl Into<Element<'a, Message>>,
    height: f32,
) -> Element<'a, Message> {
    let room = (height - 2.0 * CARD_PADDING - SETUP_FOOTER).max(120.0);
    widget::column::with_capacity(3)
        .spacing(16)
        .push(container(widget::scrollable(content).spacing(8)).max_height(room))
        .push(progress_dots(page_index(page), facts))
        .push(buttons)
        .into()
}

/// The first-run setup wizard: a welcome page, one page per system
/// step, and a summary. Each step page's one accented button does what
/// the step needs and moves on; steps already in order are passed
/// over. Clicking outside does nothing: a stray click must not skip
/// setup, which would keep it from opening on its own again. "Set up
/// later", Finish, and Escape are the ways out.
pub fn setup_dialog<'a>(setup: &'a Setup) -> Element<'a, Message> {
    // Pages learn the height they may use, so a tall one (details in a
    // short window) scrolls instead of pushing its buttons out of view.
    let page = widget::responsive(move |space| -> Element<'a, Message> {
        let content = match setup.page {
            SetupPage::Welcome => welcome_page(setup, space.height),
            SetupPage::Step(step) => step_page(setup, step, space.height),
            SetupPage::Finish => finish_page(setup, space.height),
        };
        container(dialog_card(content)).center(Length::Fill).into()
    });
    modal(page.into(), None)
}

fn welcome_page(setup: &Setup, height: f32) -> Element<'_, Message> {
    let content = widget::column::with_capacity(3)
        .spacing(16)
        .push(eyebrow("First-run setup"))
        .push(txt_semibold(
            "Your keyboard, the way you want it",
            24.0,
            fg(),
        ))
        .push(
            txt(
                "Keyloom will help you get remapping working on this system. It takes a few \
                 quick steps, and nothing changes until you say so.",
                14.0,
                muted(),
            )
            .width(Length::Fill),
        );
    let buttons = widget::row::with_capacity(3)
        .spacing(10)
        .push(ghost("Set up later", Some(Message::SetupLater)))
        .push(crate::ui::hspace())
        .push(primary("Start setup", Some(Message::SetupContinue)));
    setup_frame(
        content,
        SetupPage::Welcome,
        setup.facts.as_ref(),
        buttons,
        height,
    )
}

fn step_page(setup: &Setup, step: Step, height: f32) -> Element<'_, Message> {
    let (view, next, error) = step_status(setup, step);

    let mut content = widget::column::with_capacity(7)
        .spacing(16)
        .push(eyebrow(&format!(
            "First-run setup · Step {} of {}",
            step.index() + 1,
            Step::ALL.len()
        )))
        .push(txt_semibold(view.title, 24.0, fg()));
    // What the step changes, and how to do it by hand, stay behind a
    // toggle beside the status: most people never need them.
    let mut status = widget::row::with_capacity(3)
        .spacing(10)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .push(status_line(tone_color(view.tone), view.status));
    if !view.details.is_empty() {
        status = status.push(crate::ui::hspace()).push(ghost(
            if setup.details {
                "Hide details"
            } else {
                "Show details"
            },
            Some(Message::SetupToggleDetails),
        ));
    }
    content = content.push(status);
    if let Some(body) = prose(view.body, 14.0) {
        content = content.push(body);
    }
    // A failure stays above the details it opens, where it is seen.
    if let Some(error) = error {
        content = content.push(
            txt(
                format!("Couldn't finish this step: {error}"),
                13.0,
                color_blocked(),
            )
            .width(Length::Fill),
        );
    }
    if setup.details && !view.details.is_empty() {
        content = content.push(details_panel(
            setup,
            step,
            next,
            view.details,
            view.keep.is_none(),
        ));
    }

    let back = step.previous().map_or(SetupPage::Welcome, SetupPage::Step);
    let mut buttons = widget::row::with_capacity(5)
        .spacing(10)
        .align_y(Alignment::Center)
        .push(ghost("Set up later", Some(Message::SetupLater)))
        .push(crate::ui::hspace())
        .push(ghost("Back", Some(Message::SetupPage(back))));
    if let Some(keep) = view.keep {
        buttons = buttons.push(ghost(
            keep,
            (!setup.is_working(step)).then_some(Message::SetupContinue),
        ));
    }
    let (label, message) = main_action(setup, step, next);
    buttons = buttons.push(primary(label, message));
    setup_frame(
        content,
        SetupPage::Step(step),
        setup.facts.as_ref(),
        buttons,
        height,
    )
}

/// What "Show details" reveals: what the step changes, how to do it by
/// hand, a way to look again afterwards, and a way past the step for
/// those who would rather not have Keyloom do it.
fn details_panel(
    setup: &Setup,
    step: Step,
    next: Next,
    details: Details,
    can_skip: bool,
) -> Element<'static, Message> {
    let mut panel = widget::column::with_capacity(4)
        .spacing(12)
        .push(crate::ui::keyboard_view::rule(white(0.08)));
    let actions_for = detail_actions(setup, step, next, &details, can_skip);
    if let Some(about) = prose(details.about, 13.0) {
        panel = panel.push(about);
    }
    if let Some(text) = details.text {
        panel = panel.push(detail_block(text));
    }

    let mut actions = widget::row::with_capacity(5)
        .spacing(10)
        .align_y(Alignment::Center);
    for action in actions_for {
        if action.apart {
            actions = actions.push(crate::ui::hspace());
        }
        actions = actions.push(ghost(action.label, action.message));
    }
    panel.push(actions).into()
}

/// Room the removal dialog's buttons take beneath its content.
const REMOVAL_FOOTER: f32 = 52.0;

/// One thing the removal dialog will take out: what it is, in the
/// words setup used for it, and what removing it means.
fn removal_item(name: &str, about: &str) -> Element<'static, Message> {
    widget::column::with_capacity(2)
        .spacing(3)
        .push(status_line(color_attention(), name.to_owned()))
        .push(container(txt(about.to_owned(), 12.5, muted()).width(Length::Fill)).padding([0, 16]))
        .into()
}

/// The choice about the `input` group: a check box with what it means
/// beneath, since leaving the group can affect more than Keyloom.
fn leave_group_row(removal: &Removal) -> Element<'static, Message> {
    let on = removal.leave_group;
    let check = container(txt(if on { "✓" } else { "" }, 11.0, accent()))
        .center(Length::Fixed(18.0))
        .class(ctheme::Container::custom(move |_| container::Style {
            background: Some(white(if on { 0.08 } else { 0.03 }).into()),
            border: Border {
                color: if on { accent() } else { border() },
                width: 1.0,
                radius: 5.0.into(),
            },
            ..container::Style::default()
        }));
    let labels = widget::column::with_capacity(2)
        .spacing(3)
        .push(txt_semibold(
            format!("Also leave the {INPUT_GROUP} group"),
            12.5,
            fg(),
        ))
        .push(
            txt(
                "Other programs that read keyboards may rely on it. Takes effect after a restart.",
                12.0,
                muted(),
            )
            .width(Length::Fill),
        );
    widget::button::custom(
        widget::row::with_capacity(2)
            .spacing(12)
            .align_y(Alignment::Center)
            .push(check)
            .push(labels),
    )
    .class(menu_row(on))
    .padding([8, 10])
    .width(Length::Fill)
    .on_press_maybe((!removal.busy).then_some(Message::RemovalToggleGroup))
    .into()
}

/// Undo first-run setup: what Keyloom installed and will take out, the
/// choice about the `input` group, and, behind "Show details", the
/// same as commands. Nothing changes until the accented button is
/// pressed. Cancel, Escape, and a click outside close it, except while
/// a removal is running.
pub fn removal_dialog<'a>(removal: &'a Removal) -> Element<'a, Message> {
    let page = widget::responsive(move |space| -> Element<'a, Message> {
        let room = (space.height - 2.0 * CARD_PADDING - REMOVAL_FOOTER).max(120.0);
        let card = dialog_card(
            widget::column::with_capacity(2)
                .spacing(16)
                .push(
                    container(widget::scrollable(removal_content(removal)).spacing(8))
                        .max_height(room),
                )
                .push(removal_buttons(removal))
                .into(),
        );
        container(card).center(Length::Fill).into()
    });
    modal(page.into(), Some(Message::RemovalClose))
}

fn removal_content(removal: &Removal) -> Element<'static, Message> {
    let (title, intro) = removal_intro(removal);
    let mut content = widget::column::with_capacity(10)
        .spacing(16)
        .push(eyebrow("Undo setup"))
        .push(txt_semibold(title, 24.0, fg()))
        .push(txt(intro, 14.0, muted()).width(Length::Fill));
    let Some(plan) = &removal.plan else {
        return content.into();
    };

    for (name, about) in removal_items(plan) {
        content = content.push(removal_item(name, about));
    }
    if plan.group_member.is_some() {
        content = content.push(leave_group_row(removal));
    }
    // Without pkexec nothing will ask; the failure below says so.
    if plan.needs_admin(removal.leave_group) && removal.error != Some(ActionError::NoPolkit) {
        content = content.push(
            txt(
                "You'll be asked for an administrator password.",
                12.5,
                muted(),
            )
            .width(Length::Fill),
        );
    }
    // A failure stays above the details it opens, where it is seen.
    if let Some(error) = &removal.error {
        content = content.push(
            txt(
                format!("Couldn't finish removing: {error}"),
                13.0,
                color_blocked(),
            )
            .width(Length::Fill),
        );
    }
    if removal.details && plan.has_work(removal.leave_group) {
        let commands = removal_commands(plan, removal.leave_group);
        content = content
            .push(crate::ui::keyboard_view::rule(white(0.08)))
            .push(
                txt(
                    "Keyloom deletes only files it recognises as its own, and checks each \
                     again as it deletes it. These commands do the same by hand:",
                    13.0,
                    muted(),
                )
                .width(Length::Fill),
            )
            .push(detail_block(commands));
    }
    content.into()
}

fn removal_buttons(removal: &Removal) -> Element<'static, Message> {
    let plan = removal.plan.as_ref();
    let has_work = plan.is_some_and(|plan| plan.has_work(removal.leave_group));
    let mut buttons = widget::row::with_capacity(5)
        .spacing(10)
        .align_y(Alignment::Center);
    if has_work {
        buttons = buttons.push(ghost(
            if removal.details {
                "Hide details"
            } else {
                "Show details"
            },
            Some(Message::RemovalToggleDetails),
        ));
    }
    // Copying stays with the buttons, in view however far the commands
    // have scrolled.
    if let Some(plan) = plan.filter(|_| has_work && removal.details) {
        buttons = buttons.push(ghost(
            if removal.copied { "Copied" } else { "Copy" },
            Some(Message::RemovalCopy(removal_commands(
                plan,
                removal.leave_group,
            ))),
        ));
    }
    buttons = buttons.push(crate::ui::hspace());
    // With nothing of Keyloom's to remove and no choice to make, the
    // only way on is out.
    let offers = removal_offers(removal);
    buttons = buttons.push(ghost(
        if offers { "Cancel" } else { "Close" },
        (!removal.busy).then_some(Message::RemovalClose),
    ));
    if !offers {
        return buttons.into();
    }
    let label = removal_label(removal);
    buttons
        .push(
            widget::button::custom(txt_semibold(label, 12.5, oklch(0.85, 0.06, 16.0)))
                .class(quiet(false))
                .padding([9, 18])
                .on_press_maybe(removal.can_remove().then_some(Message::RemovalConfirm)),
        )
        .into()
}

fn finish_page(setup: &Setup, height: f32) -> Element<'_, Message> {
    let facts = setup.facts.as_ref();
    let resume = facts.and_then(resume_step);
    let (title, body) = finish_words(facts);

    // Each step's row leads back to its page.
    let mut summary = widget::column::with_capacity(Step::ALL.len()).spacing(2);
    for step in Step::ALL {
        let view = facts.map_or_else(|| checking(step), |facts| step_view(facts, step));
        summary = summary.push(
            widget::button::custom(
                widget::row::with_capacity(4)
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .push(status_line(
                        tone_color(view.tone),
                        step_name(step).to_owned(),
                    ))
                    .push(crate::ui::hspace())
                    .push(txt(view.status, 12.0, muted()))
                    .push(txt("›", 14.0, muted())),
            )
            .class(menu_row(false))
            .padding([7, 10])
            .width(Length::Fill)
            .on_press(Message::SetupPage(SetupPage::Step(step))),
        );
    }

    let mut content = widget::column::with_capacity(5)
        .spacing(16)
        .push(eyebrow("First-run setup"))
        .push(txt_semibold(title, 24.0, fg()))
        .push(txt(body, 14.0, muted()).width(Length::Fill))
        .push(summary);
    // Once remapping works, a word on what application-specific remaps
    // need beyond it, which the steps themselves pass over.
    if let Some(note) = facts
        .filter(|facts| facts.is_configured())
        .and_then(|facts| prose(matching_note(facts), 13.0))
    {
        content = content.push(note);
    }

    let buttons = widget::row::with_capacity(4)
        .spacing(10)
        .push(ghost(
            "Back",
            Some(Message::SetupPage(SetupPage::Step(Step::Service))),
        ))
        .push(crate::ui::hspace());
    // While something is left that the user can do, carrying on is the
    // way forward, and closing is the quiet alternative.
    let buttons = match resume {
        Some(step) => buttons
            .push(ghost("Set up later", Some(Message::SetupLater)))
            .push(primary(
                "Continue setup",
                Some(Message::SetupPage(SetupPage::Step(step))),
            )),
        None => buttons.push(primary("Finish", Some(Message::SetupFinish))),
    };
    setup_frame(content, SetupPage::Finish, facts, buttons, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::core::{
        Event, Layout, Point, Rectangle, Shell, Size, clipboard, layout, mouse, widget::Tree,
    };

    /// Lay out `modal` in an 800×600 window and press the left mouse
    /// button at `point`, returning whether the press was captured and
    /// the messages it published.
    fn press_at(
        modal: &mut cosmic::iced::Element<'_, Message, cosmic::Theme, ()>,
        point: Point,
    ) -> (bool, Vec<Message>) {
        let mut tree = Tree::new(modal.as_widget());
        let viewport = Rectangle::with_size(Size::new(800.0, 600.0));
        let node = modal.as_widget_mut().layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, viewport.size()),
        );
        let event = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        modal.as_widget_mut().update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(point),
            &(),
            &mut clipboard::Null,
            &mut shell,
            &viewport,
        );
        let captured = shell.is_event_captured();
        (captured, messages)
    }

    #[test]
    fn modal_captures_card_clicks_but_keeps_controls_and_backdrop_active() {
        // Use the headless renderer to exercise the actual stack's event routing.
        let control =
            mouse_area(widget::Space::new().width(80).height(40)).on_press(Message::CloseAbout);
        let card: cosmic::iced::Element<'_, Message, cosmic::Theme, ()> =
            container(control).width(200).height(120).padding(20).into();
        let mut modal = modal(card, Some(Message::CloseRemaps));

        // The centered card spans (300, 240)..(500, 360), with a control
        // at (320, 260)..(400, 300). Both padding and unused content stay open.
        for (point, expected) in [
            (Point::new(310.0, 250.0), None),
            (Point::new(450.0, 330.0), None),
            (Point::new(330.0, 270.0), Some(Message::CloseAbout)),
            (Point::new(100.0, 100.0), Some(Message::CloseRemaps)),
        ] {
            let (captured, messages) = press_at(&mut modal, point);
            assert!(captured);
            match expected {
                None => assert!(
                    messages.is_empty(),
                    "card click at {point:?} dismissed dialog"
                ),
                Some(Message::CloseAbout) => {
                    assert!(matches!(messages.as_slice(), [Message::CloseAbout]));
                }
                Some(Message::CloseRemaps) => {
                    assert!(matches!(messages.as_slice(), [Message::CloseRemaps]));
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn inert_backdrop_swallows_clicks_without_dismissing() {
        // Setup passes no backdrop message: a stray click outside the card
        // must neither close the dialog nor fall through to the page.
        let card: cosmic::iced::Element<'_, Message, cosmic::Theme, ()> =
            container(widget::Space::new())
                .width(200)
                .height(120)
                .into();
        let mut modal = modal(card, None);

        let (captured, messages) = press_at(&mut modal, Point::new(100.0, 100.0));
        assert!(captured, "backdrop click fell through to the page");
        assert!(messages.is_empty(), "backdrop click dismissed the dialog");
    }
}
