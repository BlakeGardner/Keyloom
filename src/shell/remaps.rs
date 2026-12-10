//! The remaps list: every mapping in the profile in use, in a dialog
//! of its own instead of crowding the window.

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Sizable, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, px,
};

use super::Shell;
use super::widgets::{Dialog, body, caption, heading, mono, muted, plain, row, sends};
use crate::app::Message;

/// The list, open over the deck.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let app = &shell.app;
    if !app.remaps_open {
        return None;
    }
    let remaps = app.remap_rows();
    let rows: Vec<AnyElement> = if remaps.is_empty() {
        vec![
            muted(
                "No mappings in this profile. Click a key on the keyboard to add one.",
                cx,
            )
            .into_any_element(),
        ]
    } else {
        remaps
            .iter()
            .map(|remap| {
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        row(("remap-row", remap.index), cx)
                            .flex_1()
                            .child(
                                v_flex()
                                    .gap(px(3.0))
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(mono(remap.key.clone(), cx))
                                            .child(body("→"))
                                            .child(heading(remap.becomes.clone())),
                                    )
                                    .child(caption(remap.scope.clone(), cx)),
                            )
                            .on_click(sends(cx, Message::EditMapping(remap.index))),
                    )
                    .child(
                        Button::new(("remove-remap", remap.index))
                            .ghost()
                            .small()
                            .label("🗑")
                            .accessibility_label(format!("Remove the remap for {}", remap.key))
                            .tooltip(format!("Remove the remap for {}", remap.key))
                            .on_click(sends(cx, Message::RemoveMapping(remap.index))),
                    )
                    .into_any_element()
            })
            .collect()
    };

    // Keys no deck draws (media, brightness, Mission Control) are
    // reached by pressing them.
    let unlisted = h_flex()
        .items_center()
        .gap(px(12.0))
        .child(
            plain("choose-key", "Remap a key that isn't shown…", cx)
                .on_click(sends(cx, Message::ChooseKey)),
        )
        .child(
            caption(
                "Press it on your keyboard: media, brightness, and Apple function keys aren't \
                 drawn above.",
                cx,
            )
            .flex_1()
            .min_w_0(),
        );

    Some(
        Dialog::new("remaps", "Remaps")
            .size(620.0, 520.0)
            .body(muted(app.remaps_description(), cx))
            .body(v_flex().gap(px(4.0)).children(rows))
            .footer(unlisted)
            .render(cx)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::super::testing::Driver;

    /// The window with Caps Lock remapped to Escape and its editor
    /// closed again.
    fn one_remap(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        driver.wait_for(|driver| driver.app(|app| app.selected.is_none()));
        driver
    }

    #[gpui_kit::test]
    fn the_remaps_are_listed_from_under_the_deck(cx: &mut TestAppContext) {
        let mut driver = one_remap(cx);

        driver.press("View remaps · 1");

        assert!(driver.app(|app| app.remaps_open));
        let description = driver.app(|app| app.remaps_description());
        driver.expect_shown(&[
            "Remaps",
            &description,
            "Caps Lock",
            "→",
            "Escape",
            "Remap a key that isn't shown…",
        ]);
    }

    #[gpui_kit::test]
    fn a_listed_remap_opens_its_editor(cx: &mut TestAppContext) {
        let mut driver = one_remap(cx);
        driver.press("View remaps · 1");

        driver.press("Caps Lock");

        assert_eq!(driver.app(|app| app.selected), Some("CapsLock"));
        assert!(!driver.app(|app| app.remaps_open));
        driver.expect_shown(&["Make Caps act as…"]);
    }

    #[gpui_kit::test]
    fn removing_a_remap_is_asked_about_first(cx: &mut TestAppContext) {
        let mut driver = one_remap(cx);
        driver.press("View remaps · 1");

        driver.press("Remove the remap for Caps Lock");
        driver.expect_shown(&["Remove remap for Caps Lock?", "Cancel", "Remove remap"]);
        driver.press("Remove remap");

        assert!(driver.app(|app| app.maps().is_empty()));
        assert!(driver.app(|app| app.confirm_remove_mapping.is_none()));
    }

    #[gpui_kit::test]
    fn a_key_that_is_not_drawn_is_chosen_by_pressing_it(cx: &mut TestAppContext) {
        let mut driver = one_remap(cx);
        driver.press("View remaps · 1");

        driver.press("Remap a key that isn't shown…");

        assert!(driver.app(|app| app.choosing_key));
        driver.expect_shown(&["Press the key you want to remap", "Cancel"]);
        driver.press("Cancel");
        assert!(!driver.app(|app| app.choosing_key));
    }

    #[gpui_kit::test]
    fn escape_closes_the_list(cx: &mut TestAppContext) {
        let mut driver = one_remap(cx);
        driver.press("View remaps · 1");

        driver.escape();

        assert!(!driver.app(|app| app.remaps_open));
        assert!(!driver.shows("Remap a key that isn't shown…"));
    }

    #[gpui_kit::test]
    fn a_remap_can_be_undone_from_its_toast(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.press("Caps");
        driver.press("Escape");
        assert!(driver.app(|app| app.mapping("CapsLock").is_some()));

        driver.press_toast("Undo");

        assert!(driver.app(|app| app.mapping("CapsLock").is_none()));
    }

    #[gpui_kit::test]
    fn resetting_all_mappings_is_asked_about_first(cx: &mut TestAppContext) {
        let mut driver = one_remap(cx);
        driver.press("Main Menu");
        driver.press("Troubleshooting");

        driver.press("Reset all mappings");
        let body = driver.app(|app| app.reset_mappings_body());
        driver.expect_shown(&["Reset all mappings?", &body]);
        driver.press_last("Reset all mappings");

        assert!(driver.app(|app| app.maps().is_empty()));
    }
}
