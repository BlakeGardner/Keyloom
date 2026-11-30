//! The two windows beside the main one: the remapping log, followed
//! live, and the list of open windows as remapping sees them. They are
//! `ui::log` and `ui::windows` in libadwaita's terms; what they hold is
//! the application's ([`crate::app::log`], [`crate::app::window_list`]).

use std::cell::Cell;
use std::rc::Rc;

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, glib};

use super::{Input, Shell, clear, sends, set_class};
use crate::app::log::{Health, LogWindow};
use crate::app::window_list::WindowListView;
use crate::app::{Message, SideWindow};
use crate::journal::{Severity, Source};

/// The log window's title.
pub const LOG_TITLE: &str = "Remapping Log";

/// The window list's title.
pub const LIST_TITLE: &str = "Window List";

/// The dot beside a status, and the status.
fn status() -> (gtk::Box, gtk::Label, gtk::Label) {
    let dot = gtk::Label::builder()
        .label("●")
        .css_classes(["status-dot"])
        .build();
    let label = gtk::Label::builder().xalign(0.0).hexpand(true).build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_top(10);
    row.set_margin_bottom(10);
    row.set_margin_start(14);
    row.set_margin_end(14);
    row.append(&dot);
    row.append(&label);
    (row, dot, label)
}

fn show_health(dot: &gtk::Label, health: Health) {
    set_class(dot, "idle", health == Health::Waiting);
    set_class(dot, "running", health == Health::Good);
    set_class(dot, "failed", health == Health::Stopped);
}

/// A window of its own beside the main one, telling the shell when it
/// is closed.
fn window(
    title: &str,
    size: (i32, i32),
    which: SideWindow,
    content: &impl IsA<gtk::Widget>,
    sender: &ComponentSender<Shell>,
) -> adw::Window {
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(content));
    let window = adw::Window::builder()
        .title(title)
        .default_width(size.0)
        .default_height(size.1)
        .content(&view)
        .build();
    let closed = sender.clone();
    window.connect_close_request(move |_| {
        closed.input(Input::SideClosed(which));
        glib::Propagation::Proceed
    });
    window.present();
    window
}

/// A card saying what is wrong, above what it is wrong with.
fn banner() -> gtk::Box {
    let banner = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    banner.add_css_class("card");
    banner.add_css_class("side-banner");
    banner.set_margin_start(14);
    banner.set_margin_end(14);
    banner.set_margin_bottom(10);
    banner
}

fn line(text: &str, classes: &[&str]) -> gtk::Label {
    gtk::Label::builder()
        .label(text)
        .css_classes(classes.to_vec())
        .xalign(0.0)
        .wrap(true)
        .build()
}

/// A line that can be selected and copied: an id, a title, what a
/// program said. It is not a stop for the keyboard's focus, which
/// would otherwise land on the first of them as the window opens and
/// select it whole.
fn copyable(text: &str, classes: &[&str]) -> gtk::Label {
    let line = line(text, classes);
    line.set_selectable(true);
    line.set_focusable(false);
    line
}

/// The remapping log's window.
pub struct LogView {
    window: adw::Window,
    dot: gtk::Label,
    status: gtk::Label,
    jump: gtk::Button,
    copy: gtk::Button,
    banner: gtk::Box,
    /// What the banner was last built for.
    bannered: Option<(Option<crate::app::log::Banner>, Vec<String>)>,
    scroller: gtk::ScrolledWindow,
    entries: gtk::TextView,
    /// How many entries were drawn, and the last of them, to draw them
    /// again only when they change.
    drawn: Option<(usize, Option<String>, bool)>,
    standing_in: gtk::Box,
    standing_title: gtk::Label,
    standing_body: gtk::Label,
    /// Set while the entries are being drawn, when the list's own
    /// scrolling is not the reader's doing.
    drawing: Rc<Cell<bool>>,
}

impl LogView {
    pub fn open(sender: &ComponentSender<Shell>) -> Self {
        let (toolbar, dot, status) = status();
        let jump = gtk::Button::with_label("Jump to latest");
        sends(&jump, sender, Message::LogJumpToEnd);
        let copy = gtk::Button::new();
        sends(&copy, sender, Message::LogCopy);
        toolbar.append(&jump);
        toolbar.append(&copy);

        let banner = banner();
        let entries = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .left_margin(14)
            .right_margin(14)
            .bottom_margin(14)
            .build();
        let buffer = entries.buffer();
        buffer.create_tag(Some("heading"), &[("weight", &700), ("scale", &0.9)]);
        buffer.create_tag(Some("time"), &[("foreground", &"gray")]);
        buffer.create_tag(Some("quiet"), &[("foreground", &"gray")]);
        buffer.create_tag(Some("error"), &[("foreground", &"#e5484d")]);
        buffer.create_tag(Some("warning"), &[("foreground", &"#d19a1a")]);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&entries)
            .build();

        // Scrolled back, the list stays where it was; at its end, it
        // stays there as new entries arrive. The application is told
        // which, when the reader moves it.
        let drawing = Rc::new(Cell::new(false));
        let moved = sender.clone();
        let busy = Rc::clone(&drawing);
        scroller
            .vadjustment()
            .connect_value_changed(move |position| {
                if !busy.get() {
                    let end = position.upper() - position.page_size();
                    moved.input(Input::LogScrolled(position.value() >= end - 2.0));
                }
            });

        let standing_title = gtk::Label::builder().css_classes(["title-4"]).build();
        let standing_body = gtk::Label::builder().css_classes(["dim-label"]).build();
        let standing_in = gtk::Box::new(gtk::Orientation::Vertical, 6);
        standing_in.set_valign(gtk::Align::Center);
        standing_in.set_vexpand(true);
        standing_in.append(&standing_title);
        standing_in.append(&standing_body);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&toolbar);
        column.append(&banner);
        column.append(&scroller);
        column.append(&standing_in);
        let window = window(LOG_TITLE, (820, 560), SideWindow::Log, &column, sender);

        Self {
            window,
            dot,
            status,
            jump,
            copy,
            banner,
            bannered: None,
            scroller,
            entries,
            drawn: None,
            standing_in,
            standing_title,
            standing_body,
            drawing,
        }
    }

    pub fn window(&self) -> &adw::Window {
        &self.window
    }

    /// Scroll the list to its newest entry, once it has been laid out.
    pub fn scroll_to_end(&self) {
        let position = self.scroller.vadjustment();
        let drawing = Rc::clone(&self.drawing);
        drawing.set(true);
        glib::idle_add_local_once(move || {
            position.set_value(position.upper() - position.page_size());
            drawing.set(false);
        });
    }

    /// Bring the window in line with `log`.
    pub fn refresh(&mut self, log: &LogWindow, sender: &ComponentSender<Shell>) {
        let (health, status) = log.status();
        show_health(&self.dot, health);
        self.status.set_label(status);
        // Nothing read, nothing to show or copy.
        let any = !log.entries().is_empty();
        self.jump.set_visible(any && !log.at_end);
        self.copy.set_visible(any);
        self.copy
            .set_label(if log.copied { "Copied" } else { "Copy" });

        let banner = (log.banner(), log.notices.clone());
        if self.bannered.as_ref() != Some(&banner) {
            clear(&self.banner);
            self.banner.set_visible(banner.0.is_some());
            if let Some(said) = &banner.0 {
                let words = gtk::Box::new(gtk::Orientation::Vertical, 4);
                words.set_hexpand(true);
                if let Some(title) = said.title {
                    words.append(&line(title, &["heading"]));
                }
                if said.notices {
                    for notice in &log.notices {
                        words.append(&copyable(notice, &["monospace"]));
                    }
                }
                for (text, fine) in &said.lines {
                    let classes: &[&str] = if *fine {
                        &["dim-label", "caption"]
                    } else {
                        &["dim-label"]
                    };
                    words.append(&line(text, classes));
                }
                self.banner.append(&words);
                if said.title.is_some() {
                    let retry = gtk::Button::builder()
                        .label("Try again")
                        .valign(gtk::Align::Center)
                        .build();
                    sends(&retry, sender, Message::LogRetry);
                    self.banner.append(&retry);
                }
            }
            self.bannered = Some(banner);
        }

        self.scroller.set_visible(any);
        self.standing_in.set_visible(!any);
        let (title, body) = log.standing_in();
        self.standing_title.set_label(title);
        self.standing_body.set_label(body.unwrap_or_default());

        let last = log
            .entries()
            .back()
            .map(|entry| format!("{}{}", entry.clock, entry.text));
        let wanted = (log.entries().len(), last, log.has_earlier());
        if self.drawn.as_ref() != Some(&wanted) {
            self.draw(log);
            self.drawn = Some(wanted);
            if log.at_end {
                self.scroll_to_end();
            }
        }
    }

    /// Write the entries out, grouped by run.
    fn draw(&self, log: &LogWindow) {
        self.drawing.set(true);
        let buffer = self.entries.buffer();
        buffer.set_text("");
        let mut end = buffer.end_iter();
        if log.has_earlier() {
            buffer.insert_with_tags_by_name(&mut end, &LogWindow::earlier_note(), &["quiet"]);
            buffer.insert(&mut end, "\n");
        }
        let mut previous: Option<&crate::journal::Entry> = None;
        for entry in log.entries() {
            // A new run, or a run carrying on past midnight, gets a
            // heading with the date its entries are from.
            let heading = previous.is_none_or(|previous| {
                (entry.run.is_some() && previous.run != entry.run)
                    || previous.at.date() != entry.at.date()
            });
            if heading {
                let started = entry.at.strftime("%a, %b %-d · %H:%M").to_string();
                buffer.insert_with_tags_by_name(&mut end, &format!("\n{started}\n"), &["heading"]);
            }
            buffer.insert_with_tags_by_name(&mut end, &entry.clock, &["time"]);
            buffer.insert(&mut end, "  ");
            let tags: &[&str] = match entry.severity() {
                Severity::Error => &["error"],
                Severity::Warning => &["warning"],
                // systemd's notes about starting and stopping frame
                // xremap's own output rather than compete with it.
                Severity::Normal if entry.source == Source::Systemd => &["quiet"],
                Severity::Normal => &[],
            };
            buffer.insert_with_tags_by_name(&mut end, &entry.text, tags);
            buffer.insert(&mut end, "\n");
            previous = Some(entry);
        }
        self.drawing.set(false);
    }
}

/// The window list's window.
pub struct ListView {
    window: adw::Window,
    dot: gtk::Label,
    status: gtk::Label,
    copy: gtk::Button,
    command: gtk::Label,
    banner: gtk::Box,
    rows: gtk::Box,
    /// The answer last drawn.
    drawn: Option<Option<crate::apps::WindowList>>,
}

impl ListView {
    pub fn open(sender: &ComponentSender<Shell>) -> Self {
        let (toolbar, dot, status) = status();
        let copy = gtk::Button::new();
        sends(&copy, sender, Message::WindowListCopy);
        toolbar.append(&copy);

        // Where the rows come from, and which column remapping matches
        // on.
        let about = line(
            "Every window the desktop reports, exactly as remapping sees it. Application-specific remaps match the application id.",
            &["dim-label"],
        );
        let command = line("", &["dim-label", "caption", "monospace"]);
        let source = gtk::Box::new(gtk::Orientation::Vertical, 4);
        source.set_margin_start(14);
        source.set_margin_end(14);
        source.set_margin_bottom(10);
        source.append(&about);
        source.append(&command);

        let banner = banner();
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 2);
        rows.set_margin_start(14);
        rows.set_margin_end(14);
        rows.set_margin_bottom(14);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&rows)
            .build();

        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&toolbar);
        column.append(&source);
        column.append(&banner);
        column.append(&scroller);
        let window = window(
            LIST_TITLE,
            (760, 480),
            SideWindow::WindowList,
            &column,
            sender,
        );

        Self {
            window,
            dot,
            status,
            copy,
            command,
            banner,
            rows,
            drawn: None,
        }
    }

    pub fn window(&self) -> &adw::Window {
        &self.window
    }

    /// Bring the window in line with `view`.
    pub fn refresh(&mut self, view: &WindowListView) {
        let (health, status) = view.status();
        show_health(&self.dot, health);
        self.status.set_label(&status);
        self.copy.set_visible(!view.windows().is_empty());
        self.copy
            .set_label(if view.copied { "Copied" } else { "Copy" });
        self.command.set_label(&view.command());

        if self.drawn.as_ref() == Some(&view.list) {
            return;
        }
        self.drawn = Some(view.list.clone());

        clear(&self.banner);
        self.banner.set_visible(view.error().is_some());
        if let Some(error) = view.error() {
            let words = gtk::Box::new(gtk::Orientation::Vertical, 4);
            words.append(&line("The open windows can't be listed", &["heading"]));
            words.append(&copyable(error, &["monospace"]));
            let again = format!(
                "Keyloom asks again every {} seconds.",
                crate::apps::REFRESH.as_secs()
            );
            words.append(&line(&again, &["dim-label", "caption"]));
            self.banner.append(&words);
        }

        clear(&self.rows);
        let windows = view.windows();
        if windows.is_empty() {
            let standing_in = line(view.standing_in(), &["dim-label"]);
            standing_in.set_margin_top(24);
            standing_in.set_halign(gtk::Align::Center);
            self.rows.append(&standing_in);
            return;
        }
        // The id and the title share the window equally, so a
        // reverse-DNS id fits on one line at the size the window opens
        // at.
        let grid = gtk::Grid::builder()
            .column_spacing(16)
            .row_spacing(6)
            .column_homogeneous(true)
            .build();
        grid.attach(
            &line("Application id", &["dim-label", "caption-heading"]),
            0,
            0,
            1,
            1,
        );
        grid.attach(
            &line("Title", &["dim-label", "caption-heading"]),
            1,
            0,
            1,
            1,
        );
        for (place, window) in windows.iter().enumerate() {
            // A few dozen windows at most: the cast is exact.
            let row = place as i32 + 1;
            let id = if window.app_id.is_empty() {
                line("none", &["dim-label"])
            } else {
                copyable(&window.app_id, &["monospace"])
            };
            // Ids have no spaces to break at; they break anywhere
            // rather than run into the next column.
            id.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            grid.attach(&id, 0, row, 1, 1);
            grid.attach(&copyable(&window.title, &[]), 1, row, 1, 1);
        }
        self.rows.append(&grid);
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;
    use crate::apps::{Window, WindowList};
    use crate::journal::{End, Entry, Event};

    /// An entry from xremap in `run`, at `hour`:`minute` on October 2.
    fn entry(text: &str, run: &str, hour: i8, minute: i8) -> Entry {
        Entry {
            at: date(2026, 10, 2).at(hour, minute, 0, 0),
            clock: format!("{hour:02}:{minute:02}:00"),
            text: text.to_owned(),
            writer: "xremap".to_owned(),
            source: Source::Remapper,
            priority: 6,
            run: Some(run.to_owned()),
        }
    }

    /// The window with the troubleshooting tools showing.
    fn troubleshooting() -> Driver {
        let driver = Driver::start();
        driver.press("Main Menu");
        driver.press("Troubleshooting");
        driver
    }

    fn the_log_open() -> Driver {
        let driver = troubleshooting();
        driver.press("Remapping log");
        driver
    }

    fn the_window_list_open() -> Driver {
        let driver = troubleshooting();
        driver.press("Window list");
        driver
    }

    #[gtk::test]
    fn the_log_opens_from_the_menu_in_one_window_of_its_own() {
        let driver = the_log_open();

        assert!(driver.app().log.is_some());
        assert!(driver.app().popover.is_none(), "the menu closed");
        driver.expect_shown_in(LOG_TITLE, &["Reading the log…"]);

        // Asking again brings the open window forward instead.
        driver.press("Main Menu");
        driver.press("Troubleshooting");
        driver.press("Remapping log");
        let open = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
            .filter(|window| window.is_visible() && window.title().as_deref() == Some(LOG_TITLE))
            .count();
        assert_eq!(open, 1);
    }

    #[gtk::test]
    fn the_log_shows_entries_by_run_and_copies_them() {
        let driver = the_log_open();
        driver.deliver(Message::LogEvent(Event::Following));
        driver.expect_shown_in(
            LOG_TITLE,
            &[
                "Following live",
                "Nothing logged yet",
                "Lines appear here as the remapping service writes them.",
            ],
        );

        driver.deliver(Message::LogEvent(Event::Entries(vec![
            entry("Selected keyboards: Test Keyboard", "run-1", 9, 30),
            entry("watching devices", "run-1", 9, 31),
        ])));

        driver.expect_shown_in(
            LOG_TITLE,
            &[
                "Fri, Oct 2 · 09:30",
                "09:30:00  Selected keyboards: Test Keyboard",
                "09:31:00  watching devices",
                "Copy",
            ],
        );
        driver.press_in(LOG_TITLE, "Copy");
        driver.expect_shown_in(LOG_TITLE, &["Copied"]);
    }

    #[gtk::test]
    fn a_log_that_cannot_be_read_says_why_and_offers_to_try_again() {
        let driver = the_log_open();

        driver.deliver(Message::LogEvent(Event::Ended(End::Missing)));

        driver.expect_shown_in(
            LOG_TITLE,
            &[
                "Stopped",
                "The log can't be read",
                "Keyloom reads the log with journalctl, which isn't installed on this system.",
            ],
        );
        let attempt = driver.app().log.as_ref().map(|log| log.attempt);
        driver.press_in(LOG_TITLE, "Try again");
        assert_ne!(driver.app().log.as_ref().map(|log| log.attempt), attempt);
        driver.expect_shown_in(LOG_TITLE, &["Reading the log…"]);
    }

    #[gtk::test]
    fn closing_the_log_window_ends_following_the_log() {
        let driver = the_log_open();

        driver.close_window(LOG_TITLE);

        assert!(driver.app().log.is_none());
        assert!(!driver.has_window(LOG_TITLE));
    }

    #[gtk::test]
    fn the_window_list_shows_every_window_as_xremap_lists_it() {
        let driver = the_window_list_open();
        driver.expect_shown_in(
            LIST_TITLE,
            &["Asking for the open windows…", "xremap --list-windows"],
        );

        driver.deliver(Message::WindowListUpdated(WindowList {
            binary: None,
            windows: Ok(vec![
                Window {
                    app_id: "org.mozilla.firefox".to_owned(),
                    title: "Keyloom — Mozilla Firefox".to_owned(),
                },
                Window {
                    app_id: String::new(),
                    title: "An untitled tool".to_owned(),
                },
            ]),
        }));

        driver.expect_shown_in(
            LIST_TITLE,
            &[
                "Updating every 5 seconds",
                "Application id",
                "Title",
                "org.mozilla.firefox",
                "Keyloom — Mozilla Firefox",
                "none",
                "An untitled tool",
                "Copy",
            ],
        );
    }

    #[gtk::test]
    fn a_window_list_that_cannot_be_asked_for_says_why() {
        let driver = the_window_list_open();

        driver.deliver(Message::WindowListUpdated(WindowList {
            binary: None,
            windows: Err("xremap is not installed".to_owned()),
        }));

        driver.expect_shown_in(
            LIST_TITLE,
            &[
                "Not listed",
                "The open windows can't be listed",
                "xremap is not installed",
                "Keyloom asks again every 5 seconds.",
            ],
        );
    }

    #[gtk::test]
    fn closing_the_window_list_stops_listing_windows() {
        let driver = the_window_list_open();

        driver.close_window(LIST_TITLE);

        assert!(driver.app().window_list.is_none());
        assert!(!driver.has_window(LIST_TITLE));
    }

    /// The side windows go when the main one does.
    #[gtk::test]
    fn the_side_windows_close_with_the_main_window() {
        drop(the_log_open());

        assert!(
            Driver::start()
                .texts()
                .iter()
                .all(|text| text != "Reading the log…"),
            "a new window starts without the old log"
        );
        let lingering = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
            .filter(|window| window.is_visible() && window.title().as_deref() == Some(LOG_TITLE))
            .count();
        assert_eq!(lingering, 0);
    }

    /// Not a check: pictures of the side windows for a person to judge.
    #[gtk::test]
    fn screenshot_the_side_windows() {
        let driver = the_log_open();
        driver.deliver(Message::LogEvent(Event::Entries(vec![
            entry("Selected keyboards: Test Keyboard", "run-1", 9, 30),
            entry("watching devices", "run-1", 9, 31),
            entry("Error: device vanished", "run-2", 11, 2),
        ])));
        driver.deliver(Message::LogEvent(Event::Notice(
            "journal file is truncated, ignoring".to_owned(),
        )));
        driver.capture_window(LOG_TITLE, "log");
        drop(driver);

        let driver = the_window_list_open();
        driver.deliver(Message::WindowListUpdated(WindowList {
            binary: None,
            windows: Ok(vec![
                Window {
                    app_id: "org.mozilla.firefox".to_owned(),
                    title: "Keyloom — Mozilla Firefox".to_owned(),
                },
                Window {
                    app_id: "com.mitchellh.ghostty".to_owned(),
                    title: "~/Code/Keyloom".to_owned(),
                },
            ]),
        }));
        driver.capture_window(LIST_TITLE, "window-list");
    }
}
