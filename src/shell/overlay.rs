//! The small dialogs over the window: a question asked before
//! something is deleted or replaced, the notice while a key is chosen
//! by pressing it, and About.

use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, px};

use super::Shell;
use super::widgets::{
    Dialog, body, caption, destructive, footer, link, muted, plain, sends, spacer, suggested, title,
};
use crate::app::{Message, View};

/// The question being asked, if one is: Cancel, the way it warns
/// about, and a second way where there is one.
pub fn confirmation(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let question = shell.app.confirmation()?;
    let mut right = vec![
        plain("confirm-cancel", "Cancel")
            .on_click(sends(cx, question.no))
            .into_any_element(),
    ];
    if let Some((label, message)) = question.also {
        right.push(
            suggested("confirm-also", label)
                .on_click(sends(cx, message))
                .into_any_element(),
        );
    }
    right.push(
        destructive("confirm-yes", question.confirm)
            .on_click(sends(cx, question.yes))
            .into_any_element(),
    );
    Some(
        Dialog::new("confirmation", question.heading)
            .width(440.0)
            .body(muted(question.body, cx))
            .footer(footer([], right))
            .render(cx)
            .into_any_element(),
    )
}

/// A key no deck draws is chosen by pressing it: the notice while the
/// application listens for it.
pub fn choosing_key(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let app = &shell.app;
    if !(app.view == View::Keyboard && app.choosing_key) {
        return None;
    }
    Some(
        Dialog::new("choosing-key", "Press the key you want to remap")
            .width(440.0)
            .body(muted(
                "Any key works, including the ones the keyboard above doesn't draw: media and \
                 brightness keys, and Mission Control or Launchpad on Apple keyboards. The \
                 editor opens for it.",
                cx,
            ))
            .body(muted(
                "Modifier keys are ignored while listening. Escape cancels.",
                cx,
            ))
            .footer(footer(
                [],
                [plain("choosing-cancel", "Cancel")
                    .on_click(sends(cx, Message::CancelChooseKey))
                    .into_any_element()],
            ))
            .render(cx)
            .into_any_element(),
    )
}

/// The About dialog. The description is the one in
/// `docs/Guiding_Principles.md`.
pub fn about(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    if !shell.app.about_open {
        return None;
    }
    const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
    const ISSUES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");
    const XREMAP: &str = "https://github.com/xremap/xremap";
    let colors = cx.theme().colors;
    let links = v_flex()
        .gap(px(6.0))
        .child(link(
            "about-website",
            "Website",
            Message::OpenUrl(REPOSITORY),
            cx,
        ))
        .child(link(
            "about-issues",
            "Report an issue",
            Message::OpenUrl(ISSUES),
            cx,
        ))
        .child(link(
            "about-xremap",
            "Built on xremap",
            Message::OpenUrl(XREMAP),
            cx,
        ));
    Some(
        Dialog::new("about", "About Keyloom")
            .width(420.0)
            .body(
                v_flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(title("Keyloom"))
                    .child(caption(
                        format!("Version {}", env!("CARGO_PKG_VERSION")),
                        cx,
                    )),
            )
            .body(
                body(
                    "Your keyboard, the way you want it. Keyloom is a visual keyboard \
                     customization app for Linux. Click a key, choose what it should do, and it \
                     takes effect right away.",
                )
                .text_center(),
            )
            .body(h_flex().justify_center().child(links))
            .body(
                caption(
                    "Licensed under the GNU General Public License, version 3.",
                    cx,
                )
                .text_center()
                .text_color(colors.muted_foreground),
            )
            .footer(footer(
                [spacer().into_any_element()],
                [suggested("about-close", "Close")
                    .on_click(sends(cx, Message::CloseAbout))
                    .into_any_element()],
            ))
            .render(cx)
            .into_any_element(),
    )
}
