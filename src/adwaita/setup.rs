//! First-run setup and its undoing, as dialogs: a welcome page, one
//! page per system step, and a summary; and what Keyloom installed and
//! will take out again. They are `ui::overlays`' setup and removal
//! dialogs in libadwaita's terms. What the pages say, and what their
//! buttons do, is worked out in [`crate::app::setup_view`] for both
//! interfaces; this lays it out.

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, glib};

use super::{Input, Shell, clear};
use crate::app::setup_view::{
    Body, Details, Next, SETUP_PAGES, StepTone, checking, detail_actions, finish_words,
    main_action, matching_note, page_done, page_index, removal_commands, removal_intro,
    removal_items, removal_label, removal_offers, resume_step, step_name, step_status, step_view,
};
use crate::app::{Message, Removal, Setup, SetupPage};
use crate::setup::{ActionError, Facts, INPUT_GROUP, Step};

/// A dialog whose content is laid out anew whenever what it shows
/// changes: a scrolling page above buttons that stay in view.
struct Pages {
    dialog: adw::Dialog,
    title: adw::WindowTitle,
    content: gtk::Box,
    footer: gtk::Box,
    /// What the dialog was last laid out for.
    shown: Option<String>,
}

impl Pages {
    fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 16);
        content.set_margin_top(6);
        content.set_margin_bottom(18);
        content.set_margin_start(24);
        content.set_margin_end(24);
        // A tall page (details in a short window) scrolls instead of
        // pushing its buttons out of view.
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&content)
            .build();
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 14);
        footer.set_margin_top(10);
        footer.set_margin_bottom(14);
        footer.set_margin_start(24);
        footer.set_margin_end(24);

        let title = adw::WindowTitle::new("", "");
        let header = adw::HeaderBar::builder()
            .title_widget(&title)
            // Escape and the pages' own buttons are the ways out.
            .show_end_title_buttons(false)
            .build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&scroller));
        view.add_bottom_bar(&footer);
        // The dialog keeps one size from page to page, so its buttons
        // stay put as setup moves on. (Sized to its content instead, it
        // is measured while still empty, and stays that small.)
        let dialog = adw::Dialog::builder()
            .content_width(560)
            .content_height(460)
            .child(&view)
            // Closing is the application's to decide: a stray press
            // must not skip setup, nor interrupt a removal.
            .can_close(false)
            .build();
        let escape = sender.clone();
        dialog.connect_close_attempt(move |_| escape.input(Input::Escape));
        dialog.present(Some(parent));
        Self {
            dialog,
            title,
            content,
            footer,
            shown: None,
        }
    }

    /// Whether the dialog has to be laid out again for `state`; if so,
    /// it is emptied for that.
    fn stale(&mut self, state: String) -> bool {
        if self.shown.as_ref() == Some(&state) {
            return false;
        }
        self.shown = Some(state);
        clear(&self.content);
        clear(&self.footer);
        true
    }
}

/// A page's heading.
fn heading(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["title-1"])
        .xalign(0.0)
        .wrap(true)
        .build()
}

/// A paragraph in the quieter body color.
fn paragraph(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(["dim-label"])
        .xalign(0.0)
        .wrap(true)
        .build()
}

/// Prose, with its link when it has one.
fn prose(body: &Body, sender: &ComponentSender<Shell>) -> Option<gtk::Label> {
    match body {
        Body::None => None,
        Body::Plain(text) => Some(paragraph(text)),
        Body::Linked {
            before,
            link,
            url,
            after,
        } => {
            let markup = format!(
                "{}<a href=\"{}\">{}</a>{}",
                glib::markup_escape_text(before),
                glib::markup_escape_text(url),
                glib::markup_escape_text(link),
                glib::markup_escape_text(after),
            );
            let label = paragraph("");
            label.set_markup(&markup);
            // The application opens the page, and says so when it
            // cannot; GTK is not left to.
            let url: &'static str = url;
            let opened = sender.clone();
            label.connect_activate_link(move |_, _| {
                opened.input(Input::App(Message::OpenUrl(url)));
                glib::Propagation::Stop
            });
            Some(label)
        }
    }
}

/// A colored dot beside a state.
fn status_line(tone: StepTone, text: &str) -> gtk::Box {
    let dot = gtk::Label::builder()
        .label("●")
        .css_classes(["status-dot"])
        .build();
    dot.add_css_class(match tone {
        StepTone::Unknown => "idle",
        StepTone::Ok => "running",
        StepTone::Attention => "holding",
        StepTone::Blocked => "failed",
    });
    let label = gtk::Label::builder()
        .label(text)
        .css_classes(["heading"])
        .xalign(0.0)
        .build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.append(&dot);
    row.append(&label);
    row
}

/// Commands, files, and paths, set apart from the prose and selectable.
fn detail_block(text: &str) -> gtk::Label {
    let block = gtk::Label::builder()
        .label(text)
        .css_classes(["card", "detail-block", "monospace"])
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .selectable(true)
        .build();
    // Not a stop for the keyboard's focus, which would select it whole
    // as the page opens.
    block.set_focusable(false);
    block
}

/// A button that sends `message`; `None` leaves it disabled.
fn button(
    label: &str,
    message: Option<Message>,
    classes: &[&str],
    sender: &ComponentSender<Shell>,
) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .css_classes(classes.to_vec())
        .sensitive(message.is_some())
        .build();
    if let Some(message) = message {
        let sender = sender.clone();
        button.connect_clicked(move |_| sender.input(Input::App(message.clone())));
    }
    button
}

/// What fills the room between the buttons on a row's two ends.
fn spacer() -> gtk::Box {
    gtk::Box::builder().hexpand(true).build()
}

/// The row of progress dots under a setup page.
fn progress_dots(current: usize, facts: Option<&Facts>) -> gtk::Box {
    let dots = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    dots.set_halign(gtk::Align::Center);
    for index in 0..SETUP_PAGES {
        let dot = gtk::Box::builder().css_classes(["progress-dot"]).build();
        if index == current {
            dot.add_css_class("current");
        } else if page_done(index, facts) {
            dot.add_css_class("done");
        }
        dots.append(&dot);
    }
    dots
}

/// The first-run setup wizard. Each step page's one suggested button
/// does what the step needs and moves on; steps already in order are
/// passed over. "Set up later", Finish, and Escape are the ways out.
pub struct SetupDialog(Pages);

impl SetupDialog {
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        Self(Pages::open(parent, sender))
    }

    /// Take the dialog away.
    pub fn close(&self) {
        self.0.dialog.force_close();
    }

    /// Bring the dialog in line with `setup`.
    pub fn refresh(&mut self, setup: &Setup, sender: &ComponentSender<Shell>) {
        if !self.0.stale(format!("{setup:?}")) {
            return;
        }
        let buttons = match setup.page {
            SetupPage::Welcome => self.welcome(sender),
            SetupPage::Step(step) => self.step(setup, step, sender),
            SetupPage::Finish => self.finish(setup, sender),
        };
        let facts = setup.facts.as_ref();
        self.0
            .footer
            .append(&progress_dots(page_index(setup.page), facts));
        self.0.footer.append(&buttons);
    }

    fn welcome(&self, sender: &ComponentSender<Shell>) -> gtk::Box {
        self.0.title.set_title("First-run setup");
        let content = &self.0.content;
        content.append(&heading("Your keyboard, the way you want it"));
        content.append(&paragraph(
            "Keyloom will help you get remapping working on this system. It takes a few quick \
             steps, and nothing changes until you say so.",
        ));

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        buttons.append(&button(
            "Set up later",
            Some(Message::SetupLater),
            &[],
            sender,
        ));
        buttons.append(&spacer());
        buttons.append(&button(
            "Start setup",
            Some(Message::SetupContinue),
            &["suggested-action"],
            sender,
        ));
        buttons
    }

    fn step(&self, setup: &Setup, step: Step, sender: &ComponentSender<Shell>) -> gtk::Box {
        let (view, next, error) = step_status(setup, step);
        self.0.title.set_title(&format!(
            "First-run setup · Step {} of {}",
            step.index() + 1,
            Step::ALL.len()
        ));
        let content = &self.0.content;
        content.append(&heading(&view.title));

        // What the step changes, and how to do it by hand, stay behind
        // a toggle beside the status: most people never need them.
        let status = status_line(view.tone, &view.status);
        if !view.details.is_empty() {
            status.append(&spacer());
            status.append(&button(
                if setup.details {
                    "Hide details"
                } else {
                    "Show details"
                },
                Some(Message::SetupToggleDetails),
                &["flat"],
                sender,
            ));
        }
        content.append(&status);
        if let Some(body) = prose(&view.body, sender) {
            content.append(&body);
        }
        // A failure stays above the details it opens, where it is seen.
        if let Some(error) = error {
            let failed = paragraph(&format!("Couldn't finish this step: {error}"));
            failed.remove_css_class("dim-label");
            failed.add_css_class("error");
            content.append(&failed);
        }
        if setup.details && !view.details.is_empty() {
            content.append(&details_panel(
                setup,
                step,
                next,
                &view.details,
                view.keep.is_none(),
                sender,
            ));
        }

        let back = step.previous().map_or(SetupPage::Welcome, SetupPage::Step);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        buttons.append(&button(
            "Set up later",
            Some(Message::SetupLater),
            &[],
            sender,
        ));
        buttons.append(&spacer());
        buttons.append(&button("Back", Some(Message::SetupPage(back)), &[], sender));
        // A second way on that leaves the system as it is, for a page
        // that puts a choice to the user.
        if let Some(keep) = view.keep {
            let message = (!setup.is_working(step)).then_some(Message::SetupContinue);
            buttons.append(&button(keep, message, &[], sender));
        }
        let (label, message) = main_action(setup, step, next);
        buttons.append(&button(label, message, &["suggested-action"], sender));
        buttons
    }

    fn finish(&self, setup: &Setup, sender: &ComponentSender<Shell>) -> gtk::Box {
        let facts = setup.facts.as_ref();
        let resume = facts.and_then(resume_step);
        let (title, body) = finish_words(facts);
        self.0.title.set_title("First-run setup");
        let content = &self.0.content;
        content.append(&heading(title));
        content.append(&paragraph(body));

        // Each step's row leads back to its page.
        let summary = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for step in Step::ALL {
            let view = facts.map_or_else(|| checking(step), |facts| step_view(facts, step));
            let row = status_line(view.tone, step_name(step));
            row.append(&spacer());
            let status = gtk::Label::builder()
                .label(view.status.as_str())
                .css_classes(["dim-label", "caption"])
                .build();
            row.append(&status);
            row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
            let open = gtk::Button::builder()
                .child(&row)
                .css_classes(["flat", "menu-item"])
                .tooltip_text(format!("Go to {}", step_name(step)))
                .build();
            let sender = sender.clone();
            open.connect_clicked(move |_| {
                sender.input(Input::App(Message::SetupPage(SetupPage::Step(step))));
            });
            summary.append(&open);
        }
        content.append(&summary);
        // Once remapping works, a word on what application-specific
        // remaps need beyond it, which the steps themselves pass over.
        if let Some(note) = facts
            .filter(|facts| facts.is_configured())
            .and_then(|facts| prose(&matching_note(facts), sender))
        {
            content.append(&note);
        }

        let last = SetupPage::Step(Step::Service);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        buttons.append(&button("Back", Some(Message::SetupPage(last)), &[], sender));
        buttons.append(&spacer());
        // While something is left that the user can do, carrying on is
        // the way forward, and closing is the quiet alternative.
        match resume {
            Some(step) => {
                buttons.append(&button(
                    "Set up later",
                    Some(Message::SetupLater),
                    &[],
                    sender,
                ));
                buttons.append(&button(
                    "Continue setup",
                    Some(Message::SetupPage(SetupPage::Step(step))),
                    &["suggested-action"],
                    sender,
                ));
            }
            None => buttons.append(&button(
                "Finish",
                Some(Message::SetupFinish),
                &["suggested-action"],
                sender,
            )),
        }
        buttons
    }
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
    sender: &ComponentSender<Shell>,
) -> gtk::Box {
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    panel.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    if let Some(about) = prose(&details.about, sender) {
        panel.append(&about);
    }
    if let Some(text) = &details.text {
        panel.append(&detail_block(text));
    }
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    for action in detail_actions(setup, step, next, details, can_skip) {
        if action.apart {
            actions.append(&spacer());
        }
        actions.append(&button(action.label, action.message, &[], sender));
    }
    panel.append(&actions);
    panel
}

/// Undo first-run setup: what Keyloom installed and will take out, the
/// choice about the `input` group, and, behind "Show details", the same
/// as commands. Nothing changes until the destructive button is
/// pressed. Cancel and Escape close it, except while a removal runs.
pub struct RemovalDialog(Pages);

impl RemovalDialog {
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        let pages = Pages::open(parent, sender);
        pages.title.set_title("Undo setup");
        Self(pages)
    }

    /// Take the dialog away.
    pub fn close(&self) {
        self.0.dialog.force_close();
    }

    /// Bring the dialog in line with `removal`.
    pub fn refresh(&mut self, removal: &Removal, sender: &ComponentSender<Shell>) {
        if !self.0.stale(format!("{removal:?}")) {
            return;
        }
        let content = &self.0.content;
        let (title, intro) = removal_intro(removal);
        content.append(&heading(title));
        content.append(&paragraph(intro));

        if let Some(plan) = &removal.plan {
            for (name, about) in removal_items(plan) {
                let item = gtk::Box::new(gtk::Orientation::Vertical, 3);
                item.append(&status_line(StepTone::Attention, name));
                let about = paragraph(about);
                about.set_margin_start(18);
                item.append(&about);
                content.append(&item);
            }
            // The choice about the group, with what it means beneath,
            // since leaving the group can affect more than Keyloom.
            if plan.group_member.is_some() {
                let leave = gtk::CheckButton::builder()
                    .label(format!("Also leave the {INPUT_GROUP} group"))
                    .active(removal.leave_group)
                    .sensitive(!removal.busy)
                    .build();
                let toggled = sender.clone();
                leave.connect_toggled(move |_| {
                    toggled.input(Input::App(Message::RemovalToggleGroup));
                });
                let about = paragraph(
                    "Other programs that read keyboards may rely on it. Takes effect after a restart.",
                );
                about.set_margin_start(28);
                let choice = gtk::Box::new(gtk::Orientation::Vertical, 3);
                choice.append(&leave);
                choice.append(&about);
                content.append(&choice);
            }
            // Without pkexec nothing will ask; the failure below says so.
            if plan.needs_admin(removal.leave_group) && removal.error != Some(ActionError::NoPolkit)
            {
                content.append(&paragraph("You'll be asked for an administrator password."));
            }
            // A failure stays above the details it opens, where it is
            // seen.
            if let Some(error) = &removal.error {
                let failed = paragraph(&format!("Couldn't finish removing: {error}"));
                failed.remove_css_class("dim-label");
                failed.add_css_class("error");
                content.append(&failed);
            }
            if removal.details && plan.has_work(removal.leave_group) {
                content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
                content.append(&paragraph(
                    "Keyloom deletes only files it recognises as its own, and checks each again \
                     as it deletes it. These commands do the same by hand:",
                ));
                content.append(&detail_block(&removal_commands(plan, removal.leave_group)));
            }
        }

        let plan = removal.plan.as_ref();
        let has_work = plan.is_some_and(|plan| plan.has_work(removal.leave_group));
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        if has_work {
            buttons.append(&button(
                if removal.details {
                    "Hide details"
                } else {
                    "Show details"
                },
                Some(Message::RemovalToggleDetails),
                &["flat"],
                sender,
            ));
        }
        // Copying stays with the buttons, in view however far the
        // commands have scrolled.
        if let Some(plan) = plan.filter(|_| has_work && removal.details) {
            let commands = removal_commands(plan, removal.leave_group);
            buttons.append(&button(
                if removal.copied { "Copied" } else { "Copy" },
                Some(Message::RemovalCopy(commands)),
                &[],
                sender,
            ));
        }
        buttons.append(&spacer());
        // With nothing of Keyloom's to remove and no choice to make,
        // the only way on is out.
        let offers = removal_offers(removal);
        buttons.append(&button(
            if offers { "Cancel" } else { "Close" },
            (!removal.busy).then_some(Message::RemovalClose),
            &[],
            sender,
        ));
        if offers {
            buttons.append(&button(
                removal_label(removal),
                removal.can_remove().then_some(Message::RemovalConfirm),
                &["destructive-action"],
                sender,
            ));
        }
        self.0.footer.append(&buttons);
    }
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;
    use crate::app::fixtures::{everything_installed, facts, fresh_system, ready};
    use crate::setup::XremapCheck;

    /// The window with setup open and the checks' answer in.
    fn setting_up(found: Facts) -> Driver {
        let driver = Driver::start();
        driver.press("Main Menu");
        driver.press("Set up remapping");
        // A test checks nothing on the machine: the answer is delivered.
        driver.deliver(Message::SetupProbed(found));
        driver
    }

    /// Setup on a system with nothing, at the first step that has
    /// something to do.
    fn at_the_first_step() -> (Driver, Step) {
        let driver = setting_up(fresh_system());
        if driver.app().setup.as_ref().map(|setup| setup.page) == Some(SetupPage::Welcome) {
            driver.press("Start setup");
        }
        let page = driver.app().setup.as_ref().map(|setup| setup.page);
        let Some(SetupPage::Step(step)) = page else {
            panic!("setup is on a step's page, not {page:?}");
        };
        (driver, step)
    }

    /// The window with the removal dialog open and what was found in.
    fn removing() -> Driver {
        let driver = Driver::start();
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

    #[gtk::test]
    fn setup_opens_from_the_menu() {
        let driver = Driver::start();
        driver.press("Main Menu");

        driver.press("Set up remapping");

        assert!(driver.app().setup.is_some());
        assert!(driver.app().popover.is_none(), "the menu closed");
        driver.expect_shown(&["Set up later"]);
        assert!(!driver.shows("Applies to"), "the dialog covers the window");
    }

    #[gtk::test]
    fn a_step_page_says_where_the_step_stands_and_offers_its_fix() {
        let (driver, step) = at_the_first_step();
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
            driver.app().setup.as_ref().and_then(|setup| setup.busy),
            Some(step)
        );
        driver.expect_shown(&[working]);
        assert!(!driver.can_press(working));
    }

    #[gtk::test]
    fn a_fix_that_worked_moves_setup_on() {
        let (driver, step) = at_the_first_step();
        let Next::Fix { label, .. } = step_view(&fresh_system(), step).next else {
            panic!("the first step of a fresh system has a fix");
        };
        driver.press_last(label);

        driver.deliver(Message::SetupActed {
            step,
            result: Ok(()),
        });
        driver.deliver(Message::SetupProbed(ready()));

        let page = driver.app().setup.as_ref().map(|setup| setup.page);
        assert_ne!(page, Some(SetupPage::Step(step)), "setup moved on");
    }

    #[gtk::test]
    fn a_fix_that_failed_is_explained_and_can_be_looked_at_again() {
        let (driver, step) = at_the_first_step();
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

    #[gtk::test]
    fn details_say_how_to_do_a_step_by_hand() {
        let (driver, step) = at_the_first_step();
        let details = step_view(&fresh_system(), step).details;
        assert!(!driver.shows("Skip this step"));

        driver.press("Show details");

        driver.expect_shown(&["Hide details", "Skip this step", "Check again"]);
        if let Some(text) = &details.text {
            driver.expect_shown(&[text]);
        }
        driver.press("Skip this step");
        let page = driver.app().setup.as_ref().map(|setup| setup.page);
        assert_ne!(
            page,
            Some(SetupPage::Step(step)),
            "the step was passed over"
        );
    }

    #[gtk::test]
    fn a_system_in_order_is_summed_up_and_finished() {
        let driver = setting_up(ready());
        driver.deliver(Message::SetupPage(SetupPage::Finish));

        let (title, body) = finish_words(Some(&ready()));
        driver.expect_shown(&[title, body, "Finish"]);
        for step in Step::ALL {
            driver.expect_shown(&[step_name(step), &step_view(&ready(), step).status]);
        }
        driver.press("Finish");

        assert!(driver.app().setup.is_none());
        driver.expect_shown(&["Applies to"]);
    }

    #[gtk::test]
    fn the_summary_leads_back_to_each_step() {
        let found = facts(|facts| facts.xremap = XremapCheck::Missing);
        let driver = setting_up(found.clone());
        driver.deliver(Message::SetupPage(SetupPage::Finish));
        let (title, _) = finish_words(Some(&found));
        driver.expect_shown(&[title, "Continue setup", "Set up later"]);

        driver.press(&format!("Go to {}", step_name(Step::Xremap)));

        let page = driver.app().setup.as_ref().map(|setup| setup.page);
        assert_eq!(page, Some(SetupPage::Step(Step::Xremap)));
        driver.expect_shown(&[&step_view(&found, Step::Xremap).title]);
    }

    #[gtk::test]
    fn set_up_later_and_escape_leave_setup() {
        let driver = setting_up(fresh_system());
        driver.press("Set up later");
        assert!(driver.app().setup.is_none());

        driver.press("Main Menu");
        driver.press("Set up remapping");
        driver.escape();
        assert!(driver.app().setup.is_none());
        assert!(!driver.shows("Set up later"));
    }

    #[gtk::test]
    fn undoing_setup_says_what_will_be_taken_out() {
        let driver = removing();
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

    #[gtk::test]
    fn removing_runs_only_when_asked_and_cannot_be_interrupted() {
        let driver = removing();

        driver.press("Remove setup");

        let busy = driver
            .app()
            .removal
            .as_ref()
            .is_some_and(|removal| removal.busy);
        assert!(busy, "the removal is under way");
        driver.expect_shown(&["Waiting for approval…"]);
        assert!(!driver.can_press("Cancel"));
        driver.escape();
        assert!(driver.app().removal.is_some(), "Escape waits for it too");

        driver.deliver(Message::RemovalDone(Err(ActionError::Cancelled)));
        let failure = format!("Couldn't finish removing: {}", ActionError::Cancelled);
        driver.expect_shown(&[&failure, "Remove setup"]);
        driver.press("Cancel");
        assert!(driver.app().removal.is_none());
    }

    #[gtk::test]
    fn leaving_the_group_is_a_choice() {
        let driver = removing();
        let plan = everything_installed();

        driver.deliver(Message::RemovalToggleGroup);
        driver.press("Show details");

        let leaving = driver
            .app()
            .removal
            .as_ref()
            .is_some_and(|removal| removal.leave_group);
        assert!(leaving);
        driver.expect_shown(&[&removal_commands(&plan, true)]);
    }

    /// Not a check: pictures of setup for a person to judge.
    #[gtk::test]
    fn screenshot_setup() {
        let (driver, _) = at_the_first_step();
        driver.capture("setup-step");
        driver.press("Show details");
        driver.capture("setup-step-details");
        drop(driver);

        let driver = setting_up(ready());
        driver.deliver(Message::SetupPage(SetupPage::Finish));
        driver.capture("setup-finish");
        drop(driver);

        let driver = removing();
        driver.press("Show details");
        driver.capture("removal");
    }
}
