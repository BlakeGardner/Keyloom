//! The tester's panels above the deck: the last key heard, the
//! modifiers held, and what the key becomes, with a notice when
//! remapping is holding the keyboard. The words are the application's
//! ([`crate::app::App::tester_readout`]).

use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, px};

use super::Shell;
use super::widgets::{Tone, caption, card, eyebrow, heading, keycap, mono, palette, text};

/// The panels, for the tester view.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let readout = shell.app.tester_readout();
    let colors = cx.theme().colors;
    let palette = palette(cx);

    // Nothing is shown once remapping is off: no keyboard is held, and
    // the header's status already says so.
    let notice = readout.notice.as_ref().map(|(title, detail)| {
        h_flex()
            .w_full()
            .px(px(14.0))
            .py(px(8.0))
            .bg(palette.remapped)
            .border_b_1()
            .border_color(palette.accent_wash(0.45))
            .justify_center()
            .child(heading(format!("{title}: {detail}")))
    });

    // The last key: a big cap, then its name, code, and keyboard.
    let cap = text(readout.cap.clone(), 22.0)
        .size(px(64.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.0))
        .border_1()
        .font_family(cx.theme().mono_font_family.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .when(readout.heard, |cap| {
            cap.bg(palette.remapped_hover)
                .border_color(palette.accent)
                .text_color(palette.accent_text)
                .shadow(palette.raised(2.0, palette.remapped_edge, false))
        })
        .when(!readout.heard, |cap| {
            cap.bg(palette.surface_raised)
                .border_color(palette.border)
                .text_color(colors.muted_foreground)
                .shadow(palette.raised(4.0, palette.edge, false))
        });
    let key = card(cx).flex_1().child(
        h_flex().items_center().gap(px(18.0)).child(cap).child(
            v_flex()
                .gap(px(5.0))
                .child(heading(readout.title.clone()))
                .child(mono(readout.code.clone(), cx).text_color(colors.muted_foreground))
                .child(caption(readout.device.clone(), cx)),
        ),
    );

    // Which modifiers are held.
    let held = card(cx).gap(px(9.0)).child(eyebrow("Modifiers", cx)).child(
        h_flex().gap(px(6.0)).children(
            readout.modifiers.iter().map(|(name, held)| {
                keycap(*name, if *held { Tone::Held } else { Tone::Plain }, cx)
            }),
        ),
    );

    // What the last key becomes under the profile in use.
    let becomes = card(cx)
        .w(px(210.0))
        .child(eyebrow("Becomes", cx))
        .child(
            text(readout.output.clone(), 18.0)
                .font_weight(FontWeight::SEMIBOLD)
                .when(readout.remapped, |output| {
                    output.text_color(palette.accent_text)
                }),
        )
        .child(caption(readout.output_note.clone(), cx));

    v_flex().w_full().flex_shrink_0().children(notice).child(
        h_flex()
            .w_full()
            .items_stretch()
            .gap(px(14.0))
            .px(px(super::DECK_PADDING))
            .pt(px(14.0))
            .child(key)
            .child(held)
            .child(becomes),
    )
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use gpui_kit::TestAppContext;

    use super::super::deck::Mark;
    use super::super::testing::Driver;
    use crate::app::Message;
    use crate::monitor;

    /// A key going down on a keyboard, as the watcher would report it.
    fn pressed(code: evdev::KeyCode) -> Message {
        Message::Monitor(monitor::Event::Key {
            device: PathBuf::from("/dev/input/test"),
            event: monitor::KeyEvent::Pressed(code.0),
        })
    }

    #[gpui_kit::test]
    fn the_tester_waits_for_a_key(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Tester");

        driver.expect_shown(&[
            "—",
            "Press any key",
            "Listening to All keyboards",
            "The tester works before you make a single mapping.",
            "Modifiers",
            "Becomes",
            "output appears here",
        ]);
    }

    #[gpui_kit::test]
    fn the_tester_says_what_a_key_is_and_becomes(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.press("Tester");

        driver.deliver(pressed(evdev::KeyCode::KEY_CAPSLOCK));

        driver.expect_shown(&["Caps Lock", "CapsLock", "no mapping — passes through"]);
        assert!(!driver.shows("Press any key"));
        assert_eq!(
            driver.marked(Mark::Pressed),
            1,
            "the key lights up on the deck"
        );
    }

    #[gpui_kit::test]
    fn the_tester_shows_a_remap(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        driver.wait_for(|driver| driver.app(|app| app.selected.is_none()));
        driver.press("Tester");

        driver.deliver(pressed(evdev::KeyCode::KEY_CAPSLOCK));

        driver.expect_shown(&["Escape", "remapped in Default"]);
    }

    /// The panels are the tester's alone.
    #[gpui_kit::test]
    fn the_keyboard_view_has_no_tester_panels(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        assert!(!driver.shows("Becomes"));
        assert!(!driver.shows("Modifiers"));
    }
}
