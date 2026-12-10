//! First-run setup and its undoing, as dialogs: a welcome page, one
//! page per system step, and a summary; and what Keyloom installed and
//! will take out again. What the pages say, and what their buttons do,
//! is worked out in [`crate::app::setup_view`]; this lays it out.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestTextExt;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme, Disableable, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Div, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
    px,
};

use super::Shell;
use super::icons::icon;
use super::widgets::{
    Dialog, body, caption, code_block, destructive, disabled_if, dot, flat, heading, link, muted,
    palette, plain, row, sends, separator, spacer, suggested, title,
};
use crate::app::setup_view::{
    Body, Details, Next, SETUP_PAGES, StepTone, checking, detail_actions, finish_words,
    main_action, matching_note, page_done, page_index, removal_commands, removal_intro,
    removal_items, removal_label, removal_offers, resume_step, step_name, step_status, step_view,
};
use crate::app::{Message, Setup, SetupPage};
use crate::setup::{ActionError, Facts, INPUT_GROUP, Step};

/// Prose, with its link when it has one.
fn prose(body: &Body, id: &'static str, cx: &mut Context<Shell>) -> Option<AnyElement> {
    match body {
        Body::None => None,
        Body::Plain(text) => Some(muted(text.clone(), cx).into_any_element()),
        Body::Linked {
            before,
            link: label,
            url,
            after,
        } => Some(
            h_flex()
                .flex_wrap()
                .items_baseline()
                .child(muted(before.clone(), cx))
                .child(link(id, *label, Message::OpenUrl(url), cx))
                .child(muted(after.clone(), cx))
                .into_any_element(),
        ),
    }
}

/// A colored dot beside a state.
fn status_line(
    tone: StepTone,
    text: impl Into<gpui_kit::SharedString>,
    cx: &Context<Shell>,
) -> Div {
    let colors = cx.theme().colors;
    let color = match tone {
        StepTone::Unknown => colors.muted_foreground,
        StepTone::Ok => colors.success,
        StepTone::Attention => colors.warning,
        StepTone::Blocked => colors.danger,
    };
    h_flex()
        .items_center()
        .gap(px(8.0))
        .child(dot(color))
        .child(heading(text))
}

/// A button that sends `message`; `None` leaves it disabled.
fn button(
    id: (&'static str, usize),
    label: &'static str,
    message: Option<Message>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let button = disabled_if(plain(id, label, cx), message.is_none());
    match message {
        Some(message) => button.on_click(sends(cx, message)),
        None => button,
    }
    .into_any_element()
}

/// The row of progress dots under a setup page.
fn progress_dots(current: usize, facts: Option<&Facts>, cx: &Context<Shell>) -> Div {
    let colors = cx.theme().colors;
    let palette = palette(cx);
    h_flex()
        .w_full()
        .justify_center()
        .gap(px(10.0))
        .children((0..SETUP_PAGES).map(|index| {
            let (color, size) = if index == current {
                (palette.accent, 9.0)
            } else if page_done(index, facts) {
                (palette.accent_wash(0.5), 7.0)
            } else {
                (colors.border, 7.0)
            };
            div().size(px(size)).rounded_full().bg(color)
        }))
}

/// The first-run setup wizard. Each step page's one suggested button
/// does what the step needs and moves on; steps already in order are
/// passed over. "Set up later", Finish, and Escape are the ways out.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let setup = shell.app.setup.as_ref()?;
    let (dialog_title, content, buttons) = match setup.page {
        SetupPage::Welcome => welcome(cx),
        SetupPage::Step(step) => step_page(setup, step, cx),
        SetupPage::Finish => finish(setup, cx),
    };
    let facts = setup.facts.as_ref();
    Some(
        Dialog::new("setup", dialog_title)
            .size(560.0, 460.0)
            .body(content)
            .footer(
                v_flex()
                    .gap(px(14.0))
                    .child(progress_dots(page_index(setup.page), facts, cx))
                    .child(buttons),
            )
            .render(cx)
            .into_any_element(),
    )
}

fn welcome(cx: &mut Context<Shell>) -> (String, Div, Div) {
    let content = v_flex()
        .gap(px(16.0))
        .child(title("Your keyboard, the way you want it"))
        .child(muted(
            "Keyloom will help you get remapping working on this system. It takes a few quick \
             steps, and nothing changes until you say so.",
            cx,
        ));
    let buttons = h_flex()
        .gap(px(10.0))
        .child(flat("setup-later", "Set up later").on_click(sends(cx, Message::SetupLater)))
        .child(spacer())
        .child(suggested("setup-start", "Start setup").on_click(sends(cx, Message::SetupContinue)));
    ("First-run setup".to_owned(), content, buttons)
}

fn step_page(setup: &Setup, step: Step, cx: &mut Context<Shell>) -> (String, Div, Div) {
    let (view, next, error) = step_status(setup, step);
    let dialog_title = format!(
        "First-run setup · Step {} of {}",
        step.index() + 1,
        Step::ALL.len()
    );
    let colors = cx.theme().colors;

    // What the step changes, and how to do it by hand, stay behind a
    // toggle beside the status: most people never need them.
    let mut status = status_line(view.tone, view.status.clone(), cx);
    if !view.details.is_empty() {
        status = status.child(spacer()).child(
            flat(
                "setup-details",
                if setup.details {
                    "Hide details"
                } else {
                    "Show details"
                },
            )
            .on_click(sends(cx, Message::SetupToggleDetails)),
        );
    }
    let mut content = v_flex()
        .gap(px(16.0))
        .child(title(view.title.clone()))
        .child(status)
        .children(prose(&view.body, "step-link", cx));
    // A failure stays above the details it opens, where it is seen.
    if let Some(error) = error {
        content = content
            .child(body(format!("Couldn't finish this step: {error}")).text_color(colors.danger));
    }
    if setup.details && !view.details.is_empty() {
        content = content.child(details_panel(
            setup,
            step,
            next,
            &view.details,
            view.keep.is_none(),
            cx,
        ));
    }

    let back = step.previous().map_or(SetupPage::Welcome, SetupPage::Step);
    let mut buttons = h_flex()
        .gap(px(10.0))
        .child(flat("setup-later", "Set up later").on_click(sends(cx, Message::SetupLater)))
        .child(spacer())
        .child(plain("setup-back", "Back", cx).on_click(sends(cx, Message::SetupPage(back))));
    // A second way on that leaves the system as it is, for a page that
    // puts a choice to the user.
    if let Some(keep) = view.keep {
        let message = (!setup.is_working(step)).then_some(Message::SetupContinue);
        buttons = buttons.child(button(("setup-keep", 0), keep, message, cx));
    }
    let (label, message) = main_action(setup, step, next);
    let main = disabled_if(suggested("setup-main", label), message.is_none());
    buttons = buttons.child(match message {
        Some(message) => main.on_click(sends(cx, message)),
        None => main,
    });
    (dialog_title, content, buttons)
}

fn finish(setup: &Setup, cx: &mut Context<Shell>) -> (String, Div, Div) {
    let facts = setup.facts.as_ref();
    let resume = facts.and_then(resume_step);
    let (heading_text, body_text) = finish_words(facts);
    let colors = cx.theme().colors;

    // Each step's row leads back to its page.
    let summary = v_flex()
        .gap(px(2.0))
        .children(Step::ALL.into_iter().enumerate().map(|(index, step)| {
            let view = facts.map_or_else(|| checking(step), |facts| step_view(facts, step));
            row(("setup-step", index), cx)
                .child(status_line(view.tone, step_name(step), cx))
                .child(spacer())
                .child(caption(view.status.clone(), cx))
                .child(
                    div()
                        .text_color(colors.muted_foreground)
                        .child(icon(IconName::ChevronRight)),
                )
                .on_click(sends(cx, Message::SetupPage(SetupPage::Step(step))))
                .test_alt_text(format!("Go to {}", step_name(step)))
        }));
    let mut content = v_flex()
        .gap(px(16.0))
        .child(title(heading_text))
        .child(muted(body_text, cx))
        .child(summary);
    // Once remapping works, a word on what application-specific remaps
    // need beyond it, which the steps themselves pass over.
    if let Some(note) = facts
        .filter(|facts| facts.is_configured())
        .and_then(|facts| prose(&matching_note(facts), "matching-link", cx))
    {
        content = content.child(note);
    }

    let last = SetupPage::Step(Step::Service);
    let mut buttons = h_flex()
        .gap(px(10.0))
        .child(plain("setup-back", "Back", cx).on_click(sends(cx, Message::SetupPage(last))))
        .child(spacer());
    // While something is left that the user can do, carrying on is the
    // way forward, and closing is the quiet alternative.
    buttons = match resume {
        Some(step) => buttons
            .child(flat("setup-later", "Set up later").on_click(sends(cx, Message::SetupLater)))
            .child(
                suggested("setup-continue", "Continue setup")
                    .on_click(sends(cx, Message::SetupPage(SetupPage::Step(step)))),
            ),
        None => buttons
            .child(suggested("setup-finish", "Finish").on_click(sends(cx, Message::SetupFinish))),
    };
    ("First-run setup".to_owned(), content, buttons)
}

/// What "Show details" reveals: what the step changes, how to do it by
/// hand, a way to look again afterwards, and a way past the step for
/// those who would rather not have Keyloom do it.
fn details_panel(
    setup: &Setup,
    step: Step,
    next: Next,
    details: &Details,
    can_skip: bool,
    cx: &mut Context<Shell>,
) -> Div {
    let mut panel = v_flex().gap(px(12.0)).child(separator()).children(prose(
        &details.about,
        "details-link",
        cx,
    ));
    if let Some(text) = &details.text {
        panel = panel.child(code_block(text.clone(), cx));
    }
    let mut actions = h_flex().gap(px(10.0)).flex_wrap();
    for (index, action) in detail_actions(setup, step, next, details, can_skip)
        .into_iter()
        .enumerate()
    {
        if action.apart {
            actions = actions.child(spacer());
        }
        actions = actions.child(button(
            ("detail-action", index),
            action.label,
            action.message,
            cx,
        ));
    }
    panel.child(actions)
}

/// Undo first-run setup: what Keyloom installed and will take out, the
/// choice about the `input` group, and, behind "Show details", the same
/// as commands. Nothing changes until the destructive button is
/// pressed. Cancel and Escape close it, except while a removal runs.
pub fn removal(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let removal = shell.app.removal.as_ref()?;
    let colors = cx.theme().colors;
    let (heading_text, intro) = removal_intro(removal);
    let mut content = v_flex()
        .gap(px(16.0))
        .child(title(heading_text))
        .child(muted(intro, cx));
    if let Some(plan) = &removal.plan {
        for (name, about) in removal_items(plan) {
            content = content.child(
                v_flex()
                    .gap(px(3.0))
                    .child(status_line(StepTone::Attention, name, cx))
                    .child(muted(about, cx).ml(px(18.0))),
            );
        }
        // The choice about the group, with what it means beneath, since
        // leaving the group can affect more than Keyloom.
        if plan.group_member.is_some() {
            let busy = removal.busy;
            content = content.child(
                v_flex()
                    .gap(px(3.0))
                    .child(
                        Checkbox::new("leave-group")
                            .label(format!("Also leave the {INPUT_GROUP} group"))
                            .checked(removal.leave_group)
                            .disabled(busy)
                            .on_click({
                                let press = sends(cx, Message::RemovalToggleGroup);
                                move |_, window, cx| {
                                    press(&gpui_kit::ClickEvent::default(), window, cx);
                                }
                            }),
                    )
                    .child(
                        muted(
                            "Other programs that read keyboards may rely on it. Takes effect \
                             after a restart.",
                            cx,
                        )
                        .ml(px(28.0)),
                    ),
            );
        }
        // Without pkexec nothing will ask; the failure below says so.
        if plan.needs_admin(removal.leave_group) && removal.error != Some(ActionError::NoPolkit) {
            content = content.child(muted("You'll be asked for an administrator password.", cx));
        }
        // A failure stays above the details it opens, where it is seen.
        if let Some(error) = &removal.error {
            content = content.child(
                body(format!("Couldn't finish removing: {error}")).text_color(colors.danger),
            );
        }
        if removal.details && plan.has_work(removal.leave_group) {
            content = content
                .child(separator())
                .child(muted(
                    "Keyloom deletes only files it recognises as its own, and checks each again \
                     as it deletes it. These commands do the same by hand:",
                    cx,
                ))
                .child(code_block(removal_commands(plan, removal.leave_group), cx));
        }
    }

    let plan = removal.plan.as_ref();
    let has_work = plan.is_some_and(|plan| plan.has_work(removal.leave_group));
    let mut buttons = h_flex().gap(px(10.0));
    if has_work {
        buttons = buttons.child(
            flat(
                "removal-details",
                if removal.details {
                    "Hide details"
                } else {
                    "Show details"
                },
            )
            .on_click(sends(cx, Message::RemovalToggleDetails)),
        );
    }
    // Copying stays with the buttons, in view however far the commands
    // have scrolled.
    if let Some(plan) = plan.filter(|_| has_work && removal.details) {
        let commands = removal_commands(plan, removal.leave_group);
        buttons = buttons.child(
            plain(
                "removal-copy",
                if removal.copied { "Copied" } else { "Copy" },
                cx,
            )
            .on_click(sends(cx, Message::RemovalCopy(commands))),
        );
    }
    buttons = buttons.child(spacer());
    // With nothing of Keyloom's to remove and no choice to make, the
    // only way on is out.
    let offers = removal_offers(removal);
    buttons = buttons.child(button(
        ("removal-close", 0),
        if offers { "Cancel" } else { "Close" },
        (!removal.busy).then_some(Message::RemovalClose),
        cx,
    ));
    if offers {
        let confirm = disabled_if(
            destructive("removal-confirm", removal_label(removal)),
            !removal.can_remove(),
        );
        buttons = buttons.child(if removal.can_remove() {
            confirm.on_click(sends(cx, Message::RemovalConfirm))
        } else {
            confirm
        });
    }

    Some(
        Dialog::new("removal", "Undo setup")
            .size(560.0, 460.0)
            .body(content)
            .footer(buttons)
            .render(cx)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::super::testing::Driver;
    use super::*;
    use crate::app::fixtures::{everything_installed, facts, fresh_system, ready};
    use crate::setup::XremapCheck;

    /// The window with setup open and the checks' answer in.
    fn setting_up(cx: &mut TestAppContext, found: Facts) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Main Menu");
        driver.press("Set up remapping");
        // A test checks nothing on the machine: the answer is delivered.
        driver.deliver(Message::SetupProbed(found));
        driver
    }

    /// The page setup is on.
    fn page(driver: &Driver) -> Option<SetupPage> {
        driver.app(|app| app.setup.as_ref().map(|setup| setup.page))
    }

    /// Setup on a system with nothing, at the first step that has
    /// something to do.
    fn at_the_first_step(cx: &mut TestAppContext) -> (Driver<'_>, Step) {
        let mut driver = setting_up(cx, fresh_system());
        if page(&driver) == Some(SetupPage::Welcome) {
            driver.press("Start setup");
        }
        let page = page(&driver);
        let Some(SetupPage::Step(step)) = page else {
            panic!("setup is on a step's page, not {page:?}");
        };
        (driver, step)
    }

    /// The window with the removal dialog open and what was found in.
    fn removing(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Main Menu");
        driver.press("Troubleshooting");
        driver.press("Remove remapping setup");
        driver.expect_shown(&[
            "Remove remapping setup?",
            "Checking what Keyloom installed…",
        ]);
        driver.deliver(Message::RemovalProbed(everything_installed()));
        driver
    }

    #[gpui_kit::test]
    fn setup_opens_from_the_menu(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        driver.press("Main Menu");

        driver.press("Set up remapping");

        assert!(driver.app(|app| app.setup.is_some()));
        assert!(driver.app(|app| app.popover.is_none()), "the menu closed");
        driver.expect_shown(&["Set up later"]);
        assert!(!driver.shows("Applies to"), "the dialog covers the window");
    }

    #[gpui_kit::test]
    fn a_step_page_says_where_the_step_stands_and_offers_its_fix(cx: &mut TestAppContext) {
        let (mut driver, step) = at_the_first_step(cx);
        let view = step_view(&fresh_system(), step);
        let Next::Fix { label, working } = view.next else {
            panic!(
                "the first step of a fresh system has a fix: {:?}",
                view.next
            );
        };

        driver.expect_shown(&[
            &format!(
                "First-run setup · Step {} of {}",
                step.index() + 1,
                Step::ALL.len()
            ),
            &view.title,
            &view.status,
            label,
            "Back",
            "Set up later",
        ]);

        // The fix runs, with its button saying so and taking no more
        // presses; nothing is done to this machine. (The button is the
        // last thing saying what the page's title may say too.)
        driver.press_last(label);
        assert_eq!(
            driver.app(|app| app.setup.as_ref().and_then(|setup| setup.busy)),
            Some(step)
        );
        driver.expect_shown(&[working]);
        assert!(!driver.can_press(working));
    }

    #[gpui_kit::test]
    fn a_fix_that_worked_moves_setup_on(cx: &mut TestAppContext) {
        let (mut driver, step) = at_the_first_step(cx);
        let Next::Fix { label, .. } = step_view(&fresh_system(), step).next else {
            panic!("the first step of a fresh system has a fix");
        };
        driver.press_last(label);

        driver.deliver(Message::SetupActed {
            step,
            result: Ok(()),
        });
        driver.deliver(Message::SetupProbed(ready()));

        assert_ne!(page(&driver), Some(SetupPage::Step(step)), "setup moved on");
    }

    #[gpui_kit::test]
    fn a_fix_that_failed_is_explained_and_can_be_looked_at_again(cx: &mut TestAppContext) {
        let (mut driver, step) = at_the_first_step(cx);
        let Next::Fix { label, .. } = step_view(&fresh_system(), step).next else {
            panic!("the first step of a fresh system has a fix");
        };
        driver.press_last(label);

        driver.deliver(Message::SetupActed {
            step,
            result: Err(ActionError::NoPolkit),
        });
        driver.deliver(Message::SetupProbed(fresh_system()));

        let failure = format!("Couldn't finish this step: {}", ActionError::NoPolkit);
        // Without a way to ask for the password, asking again cannot
        // work: the way on is by hand, then looking again.
        driver.expect_shown(&[&failure, "Check again"]);
    }

    #[gpui_kit::test]
    fn details_say_how_to_do_a_step_by_hand(cx: &mut TestAppContext) {
        let (mut driver, step) = at_the_first_step(cx);
        let details = step_view(&fresh_system(), step).details;
        assert!(!driver.shows("Skip this step"));

        driver.press("Show details");

        driver.expect_shown(&["Hide details", "Skip this step", "Check again"]);
        if let Some(text) = &details.text {
            driver.expect_shown(&[text]);
        }
        driver.press("Skip this step");
        assert_ne!(
            page(&driver),
            Some(SetupPage::Step(step)),
            "the step was passed over"
        );
    }

    #[gpui_kit::test]
    fn a_system_in_order_is_summed_up_and_finished(cx: &mut TestAppContext) {
        let mut driver = setting_up(cx, ready());
        driver.deliver(Message::SetupPage(SetupPage::Finish));

        let (title, body) = finish_words(Some(&ready()));
        driver.expect_shown(&[title, body, "Finish"]);
        for step in Step::ALL {
            driver.expect_shown(&[step_name(step), &step_view(&ready(), step).status]);
        }
        driver.press("Finish");

        assert!(driver.app(|app| app.setup.is_none()));
        driver.expect_shown(&["Applies to"]);
    }

    #[gpui_kit::test]
    fn the_summary_leads_back_to_each_step(cx: &mut TestAppContext) {
        let found = facts(|facts| facts.xremap = XremapCheck::Missing);
        let mut driver = setting_up(cx, found.clone());
        driver.deliver(Message::SetupPage(SetupPage::Finish));
        let (title, _) = finish_words(Some(&found));
        driver.expect_shown(&[title, "Continue setup", "Set up later"]);

        driver.press(&format!("Go to {}", step_name(Step::Xremap)));

        assert_eq!(page(&driver), Some(SetupPage::Step(Step::Xremap)));
        driver.expect_shown(&[&step_view(&found, Step::Xremap).title]);
    }

    #[gpui_kit::test]
    fn set_up_later_and_escape_leave_setup(cx: &mut TestAppContext) {
        let mut driver = setting_up(cx, fresh_system());
        driver.press("Set up later");
        assert!(driver.app(|app| app.setup.is_none()));

        driver.press("Main Menu");
        driver.press("Set up remapping");
        driver.escape();
        assert!(driver.app(|app| app.setup.is_none()));
        assert!(!driver.shows("Set up later"));
    }

    #[gpui_kit::test]
    fn undoing_setup_says_what_will_be_taken_out(cx: &mut TestAppContext) {
        let mut driver = removing(cx);
        let plan = everything_installed();

        for (name, about) in removal_items(&plan) {
            driver.expect_shown(&[name, about]);
        }
        driver.expect_shown(&[
            &format!("Also leave the {INPUT_GROUP} group"),
            "You'll be asked for an administrator password.",
            "Cancel",
            "Remove setup",
            "Show details",
        ]);

        driver.press("Show details");
        driver.expect_shown(&["Hide details", "Copy", &removal_commands(&plan, false)]);
    }

    #[gpui_kit::test]
    fn removing_runs_only_when_asked_and_cannot_be_interrupted(cx: &mut TestAppContext) {
        let mut driver = removing(cx);

        driver.press("Remove setup");

        let busy = driver.app(|app| app.removal.as_ref().is_some_and(|removal| removal.busy));
        assert!(busy, "the removal is under way");
        driver.expect_shown(&["Waiting for approval…"]);
        assert!(!driver.can_press("Cancel"));
        driver.escape();
        assert!(
            driver.app(|app| app.removal.is_some()),
            "Escape waits for it too"
        );

        driver.deliver(Message::RemovalDone(Err(ActionError::Cancelled)));
        let failure = format!("Couldn't finish removing: {}", ActionError::Cancelled);
        driver.expect_shown(&[&failure, "Remove setup"]);
        driver.press("Cancel");
        assert!(driver.app(|app| app.removal.is_none()));
    }

    #[gpui_kit::test]
    fn leaving_the_group_is_a_choice(cx: &mut TestAppContext) {
        let mut driver = removing(cx);
        let plan = everything_installed();

        driver.deliver(Message::RemovalToggleGroup);
        driver.press("Show details");

        let leaving = driver.app(|app| {
            app.removal
                .as_ref()
                .is_some_and(|removal| removal.leave_group)
        });
        assert!(leaving);
        driver.expect_shown(&[&removal_commands(&plan, true)]);
    }
}
