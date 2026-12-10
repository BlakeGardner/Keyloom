//! The two windows beside the main one: the remapping log, followed
//! live, and the list of open windows as remapping sees them. What they
//! hold is the application's ([`crate::app::log`],
//! [`crate::app::window_list`]); each window reads it from the shell
//! and is drawn again whenever the shell changes.

use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, Bounds, ClickEvent, Context, Entity, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, ScrollHandle,
    StatefulInteractiveElement, Styled, WeakEntity, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions, div, px, size,
};

use super::Shell;
use super::widgets::{
    HEADER_BAR_HEIGHT, body, caption, dot, heading, mono, muted, plain, spacer, text,
};
use crate::app::log::{Health, LogWindow};
use crate::app::window_list::WindowListView;
use crate::app::{Message, SideWindow};
use crate::config::APP_ID;
use crate::journal::{Severity, Source};

/// The log window's title.
pub const LOG_TITLE: &str = "Remapping Log";

/// The window list's title.
pub const LIST_TITLE: &str = "Window List";

/// The options of a window beside the main one.
pub fn options(title: &str, width: f32, height: f32, cx: &mut App) -> WindowOptions {
    let mut options = TitleBar::window_options();
    if let Some(titlebar) = &mut options.titlebar {
        titlebar.title = Some(title.to_owned().into());
    }
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    options.window_bounds = Some(WindowBounds::Windowed(bounds));
    options.app_id = Some(APP_ID.to_owned());
    options.window_decorations = Some(WindowDecorations::Client);
    options.window_background = WindowBackgroundAppearance::Transparent;
    options
}

/// A press that sends `message` to the shell in the main window.
fn sends(
    shell: &WeakEntity<Shell>,
    main: AnyWindowHandle,
    message: Message,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let shell = shell.clone();
    move |_, _, cx| {
        if let Some(shell) = shell.upgrade() {
            Shell::send(&shell, main, message.clone(), cx);
        }
    }
}

/// The message that tells the application the window `which` is gone.
fn closed(which: SideWindow) -> Message {
    match which {
        SideWindow::Log => Message::LogClosed,
        SideWindow::WindowList => Message::WindowListClosed,
    }
}

/// Tell the shell when the view's window goes, however it goes: from
/// its title bar, by the desktop, or with the application. The
/// application then stops following what the window showed.
fn tells_when_closed<V: 'static>(
    shell: &Entity<Shell>,
    main: AnyWindowHandle,
    which: SideWindow,
    cx: &mut Context<V>,
) {
    let shell = shell.downgrade();
    cx.on_release(move |_, cx| {
        if let Some(shell) = shell.upgrade() {
            Shell::send(&shell, main, closed(which), cx);
        }
    })
    .detach();
}

/// The window's frame: its title bar, which tells the shell when the
/// window is closed, and the content under it.
fn frame(
    title: &'static str,
    which: SideWindow,
    shell: &WeakEntity<Shell>,
    main: AnyWindowHandle,
    content: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    // The window's frame is the kit's, drawn by its root.
    v_flex()
        .size_full()
        .bg(colors.background)
        .text_color(colors.foreground)
        .text_size(px(13.0))
        .child(
            TitleBar::new()
                .h(HEADER_BAR_HEIGHT)
                .on_close_window(sends(shell, main, closed(which)))
                .child(
                    h_flex()
                        .w_full()
                        .h_full()
                        .items_center()
                        .pl(px(8.0))
                        .child(text(title, 13.0).font_weight(FontWeight::SEMIBOLD)),
                ),
        )
        .child(content)
}

/// The dot beside a status, and the status.
fn status(health: Health, label: impl Into<gpui_kit::SharedString>, cx: &App) -> impl IntoElement {
    let colors = cx.theme().colors;
    let color = match health {
        Health::Waiting => colors.muted_foreground,
        Health::Good => colors.success,
        Health::Stopped => colors.danger,
    };
    h_flex()
        .items_center()
        .gap(px(8.0))
        .child(dot(color))
        .child(body(label))
}

/// A card saying what is wrong, above what it is wrong with.
fn banner(cx: &App) -> gpui_kit::Div {
    super::widgets::card(cx)
        .flex_row()
        .items_center()
        .gap(px(16.0))
        .mx(px(14.0))
        .mb(px(10.0))
}

/// The remapping log's window.
pub struct LogView {
    /// The shell, which outlives this window but not the main one.
    shell: WeakEntity<Shell>,
    main: AnyWindowHandle,
    scroll: ScrollHandle,
    /// How many entries were drawn, and the last of them: a change
    /// scrolls to the end while the reader is there.
    drawn: Option<(usize, Option<String>)>,
    /// Scroll to the newest entry once the next frame has laid them
    /// out.
    to_end: bool,
    /// Whether the reader was last seen at the end of the list.
    at_end: bool,
}

impl LogView {
    pub fn new(shell: Entity<Shell>, main: AnyWindowHandle, cx: &mut Context<Self>) -> Self {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        tells_when_closed(&shell, main, SideWindow::Log, cx);
        Self {
            shell: shell.downgrade(),
            main,
            scroll: ScrollHandle::new(),
            drawn: None,
            to_end: false,
            at_end: true,
        }
    }

    /// Scroll the list to its newest entry, once it has been laid out.
    pub fn jump_to_end(&mut self, cx: &mut Context<Self>) {
        self.to_end = true;
        cx.notify();
    }

    /// Whether the list is scrolled to its end, give or take a line.
    fn scrolled_to_end(&self) -> bool {
        let offset = -self.scroll.offset().y;
        let max = self.scroll.max_offset().y;
        offset >= max - px(2.0)
    }

    /// Write the entries out, grouped by run.
    fn entries(&self, log: &LogWindow, cx: &App) -> Vec<AnyElement> {
        let colors = cx.theme().colors;
        let mut lines = Vec::with_capacity(log.entries().len() + 2);
        if log.has_earlier() {
            lines.push(
                caption(LogWindow::earlier_note(), cx)
                    .pb(px(6.0))
                    .into_any_element(),
            );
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
                lines.push(
                    caption(started, cx)
                        .font_weight(FontWeight::BOLD)
                        .pt(px(10.0))
                        .pb(px(2.0))
                        .into_any_element(),
                );
            }
            let color = match entry.severity() {
                Severity::Error => colors.danger,
                Severity::Warning => colors.warning,
                // systemd's notes about starting and stopping frame
                // xremap's own output rather than compete with it.
                Severity::Normal if entry.source == Source::Systemd => colors.muted_foreground,
                Severity::Normal => colors.foreground,
            };
            lines.push(
                mono(format!("{}  {}", entry.clock, entry.text), cx)
                    .text_color(color)
                    .whitespace_normal()
                    .into_any_element(),
            );
            previous = Some(entry);
        }
        lines
    }
}

impl Render for LogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = self.shell.clone();
        let main = self.main;
        let log = shell
            .upgrade()
            .and_then(|shell| shell.read(cx).app.log.clone());
        let Some(log) = log else {
            return frame(LOG_TITLE, SideWindow::Log, &shell, main, div(), cx).into_any_element();
        };
        let (health, state) = log.status();
        let any = !log.entries().is_empty();

        // A change to the entries keeps the reader at the end while
        // they are there.
        let last = log
            .entries()
            .back()
            .map(|entry| format!("{}{}", entry.clock, entry.text));
        let drawn = (log.entries().len(), last);
        if self.drawn.as_ref() != Some(&drawn) {
            self.drawn = Some(drawn);
            if log.at_end {
                self.to_end = true;
            }
        }
        if self.to_end {
            self.to_end = false;
            let scroll = self.scroll.clone();
            cx.on_next_frame(window, move |this, _, cx| {
                scroll.scroll_to_bottom();
                this.at_end = true;
                cx.notify();
            });
        }

        let mut toolbar = h_flex()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(10.0))
            .child(status(health, state, cx))
            .child(spacer());
        // Nothing read, nothing to show or copy.
        if any && !log.at_end {
            toolbar = toolbar.child(plain("log-jump", "Jump to latest", cx).on_click(sends(
                &shell,
                main,
                Message::LogJumpToEnd,
            )));
        }
        if any {
            toolbar =
                toolbar.child(
                    plain("log-copy", if log.copied { "Copied" } else { "Copy" }, cx)
                        .on_click(sends(&shell, main, Message::LogCopy)),
                );
        }

        let said = log.banner().map(|said| {
            let mut words = v_flex().flex_1().gap(px(4.0));
            if let Some(title) = said.title {
                words = words.child(heading(title));
            }
            if said.notices {
                for notice in &log.notices {
                    words = words.child(mono(notice.clone(), cx).whitespace_normal());
                }
            }
            for (line, fine) in &said.lines {
                words = if *fine {
                    words.child(caption(line.clone(), cx))
                } else {
                    words.child(muted(line.clone(), cx))
                };
            }
            banner(cx)
                .child(words)
                .when(said.title.is_some(), |banner| {
                    banner.child(plain("log-retry", "Try again", cx).on_click(sends(
                        &shell,
                        main,
                        Message::LogRetry,
                    )))
                })
        });

        let (standing_title, standing_body) = log.standing_in();
        let standing_in = (!any).then(|| {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .child(heading(standing_title))
                .children(standing_body.map(|body| muted(body, cx)))
        });
        // Scrolled back, the list stays where it was; at its end, it
        // stays there as new entries arrive. The application is told
        // which, when the reader moves it.
        let entries = any.then(|| {
            div()
                .id("log-entries")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .vertical_scrollbar(&self.scroll)
                // Where the list ended up is known once the next frame
                // has laid it out, which asking for it schedules.
                .on_scroll(cx.listener(|_, _, window, cx| {
                    cx.on_next_frame(window, |this, _, cx| {
                        let at_end = this.scrolled_to_end();
                        if this.at_end != at_end {
                            this.at_end = at_end;
                            if let Some(shell) = this.shell.upgrade() {
                                Shell::send(&shell, this.main, Message::LogScrolled(at_end), cx);
                            }
                        }
                    });
                }))
                .child(
                    v_flex()
                        .gap(px(2.0))
                        .px(px(14.0))
                        .pb(px(14.0))
                        .children(self.entries(&log, cx)),
                )
        });

        let content = v_flex()
            .flex_1()
            .min_h_0()
            .child(toolbar)
            .children(said)
            .children(entries)
            .children(standing_in);
        frame(LOG_TITLE, SideWindow::Log, &shell, main, content, cx).into_any_element()
    }
}

/// The window list's window.
pub struct ListView {
    shell: WeakEntity<Shell>,
    main: AnyWindowHandle,
}

impl ListView {
    pub fn new(shell: Entity<Shell>, main: AnyWindowHandle, cx: &mut Context<Self>) -> Self {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        tells_when_closed(&shell, main, SideWindow::WindowList, cx);
        Self {
            shell: shell.downgrade(),
            main,
        }
    }
}

impl Render for ListView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = self.shell.clone();
        let main = self.main;
        let view: Option<WindowListView> = shell
            .upgrade()
            .and_then(|shell| shell.read(cx).app.window_list.clone());
        let Some(view) = view else {
            return frame(LIST_TITLE, SideWindow::WindowList, &shell, main, div(), cx)
                .into_any_element();
        };
        let (health, state) = view.status();
        let windows = view.windows().to_vec();

        let mut toolbar = h_flex()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(10.0))
            .child(status(health, state, cx))
            .child(spacer());
        if !windows.is_empty() {
            toolbar = toolbar.child(
                plain(
                    "windows-copy",
                    if view.copied { "Copied" } else { "Copy" },
                    cx,
                )
                .on_click(sends(&shell, main, Message::WindowListCopy)),
            );
        }
        // Where the rows come from, and which column remapping matches
        // on.
        let source = v_flex()
            .gap(px(4.0))
            .px(px(14.0))
            .pb(px(10.0))
            .child(muted(
                "Every window the desktop reports, exactly as remapping sees it. \
                 Application-specific remaps match the application id.",
                cx,
            ))
            .child(mono(view.command(), cx).text_color(cx.theme().colors.muted_foreground));
        let failed = view.error().map(|error| {
            banner(cx).child(
                v_flex()
                    .flex_1()
                    .gap(px(4.0))
                    .child(heading("The open windows can't be listed"))
                    .child(mono(error.to_owned(), cx).whitespace_normal())
                    .child(caption(
                        format!(
                            "Keyloom asks again every {} seconds.",
                            crate::apps::REFRESH.as_secs()
                        ),
                        cx,
                    )),
            )
        });

        let rows: AnyElement = if windows.is_empty() {
            muted(view.standing_in(), cx)
                .mt(px(24.0))
                .text_center()
                .into_any_element()
        } else {
            // The id and the title share the window equally, so a
            // reverse-DNS id fits on one line at the size the window
            // opens at.
            let columns = |left: AnyElement, right: AnyElement| {
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(16.0))
                    .child(div().flex_1().min_w_0().child(left))
                    .child(div().flex_1().min_w_0().child(right))
            };
            v_flex()
                .gap(px(6.0))
                .child(columns(
                    super::widgets::eyebrow("Application id", cx).into_any_element(),
                    super::widgets::eyebrow("Title", cx).into_any_element(),
                ))
                .children(windows.iter().map(|window| {
                    let id = if window.app_id.is_empty() {
                        muted("none", cx).into_any_element()
                    } else {
                        mono(window.app_id.clone(), cx)
                            .whitespace_normal()
                            .into_any_element()
                    };
                    columns(
                        id,
                        body(window.title.clone())
                            .whitespace_normal()
                            .into_any_element(),
                    )
                }))
                .into_any_element()
        };
        let content = v_flex()
            .flex_1()
            .min_h_0()
            .child(toolbar)
            .child(source)
            .children(failed)
            .child(
                div()
                    .id("window-rows")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(div().px(px(14.0)).pb(px(14.0)).child(rows)),
            );
        frame(
            LIST_TITLE,
            SideWindow::WindowList,
            &shell,
            main,
            content,
            cx,
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use jiff::civil::date;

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
    fn troubleshooting(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Main Menu");
        driver.press("Troubleshooting");
        driver
    }

    fn the_log_open(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = troubleshooting(cx);
        driver.press("Remapping log");
        driver
    }

    fn the_window_list_open(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = troubleshooting(cx);
        driver.press("Window list");
        driver
    }

    #[gpui_kit::test]
    fn the_log_opens_from_the_menu_in_one_window_of_its_own(cx: &mut TestAppContext) {
        let mut driver = the_log_open(cx);

        assert!(driver.app(|app| app.log.is_some()));
        assert!(driver.app(|app| app.popover.is_none()), "the menu closed");
        driver.expect_shown_in(LOG_TITLE, &["Reading the log…"]);

        // Asking again brings the open window forward instead.
        let window = driver.app(|app| app.log.is_some());
        assert!(window);
        driver.press("Main Menu");
        driver.press("Troubleshooting");
        driver.press("Remapping log");
        assert!(driver.has_window(LOG_TITLE));
        assert_eq!(driver.open_windows(), 2, "the main window and the log");
    }

    #[gpui_kit::test]
    fn the_log_shows_entries_by_run_and_copies_them(cx: &mut TestAppContext) {
        let mut driver = the_log_open(cx);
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

    #[gpui_kit::test]
    fn scrolling_the_log_away_from_its_end_stops_following_it(cx: &mut TestAppContext) {
        let mut driver = the_log_open(cx);
        driver.deliver(Message::LogEvent(Event::Following));
        let entries = (0..60)
            .map(|line| entry(&format!("line {line}"), "run-1", 9, line % 60))
            .collect();
        driver.deliver(Message::LogEvent(Event::Entries(entries)));
        driver.expect_shown_in(LOG_TITLE, &["09:59:00  line 59"]);
        assert!(driver.app(|app| app.log.as_ref().is_some_and(|log| log.at_end)));

        driver.scroll_in(LOG_TITLE, "09:00:00  line 0", 200.0);

        assert!(driver.app(|app| app.log.as_ref().is_some_and(|log| !log.at_end)));
    }

    #[gpui_kit::test]
    fn a_log_that_cannot_be_read_says_why_and_offers_to_try_again(cx: &mut TestAppContext) {
        let mut driver = the_log_open(cx);

        driver.deliver(Message::LogEvent(Event::Ended(End::Missing)));

        driver.expect_shown_in(
            LOG_TITLE,
            &[
                "Stopped",
                "The log can't be read",
                "Keyloom reads the log with journalctl, which isn't installed on this system.",
            ],
        );
        let attempt = driver.app(|app| app.log.as_ref().map(|log| log.attempt));
        driver.press_in(LOG_TITLE, "Try again");
        assert_ne!(
            driver.app(|app| app.log.as_ref().map(|log| log.attempt)),
            attempt
        );
        driver.expect_shown_in(LOG_TITLE, &["Reading the log…"]);
    }

    #[gpui_kit::test]
    fn closing_the_log_window_ends_following_the_log(cx: &mut TestAppContext) {
        let mut driver = the_log_open(cx);

        driver.close_window(LOG_TITLE);

        assert!(driver.app(|app| app.log.is_none()));
        assert!(!driver.has_window(LOG_TITLE));
    }

    #[gpui_kit::test]
    fn closing_the_log_from_its_own_title_bar_closes_its_window(cx: &mut TestAppContext) {
        let mut driver = the_log_open(cx);

        // The title bar's close button tells the shell from inside the
        // log window, which cannot be closed from outside meanwhile.
        driver.send_from_window(LOG_TITLE, Message::LogClosed);

        assert!(driver.app(|app| app.log.is_none()));
        assert_eq!(driver.open_windows(), 1, "only the main window is left");
    }

    #[gpui_kit::test]
    fn closing_the_window_list_from_its_own_title_bar_closes_its_window(cx: &mut TestAppContext) {
        let mut driver = the_window_list_open(cx);

        driver.send_from_window(LIST_TITLE, Message::WindowListClosed);

        assert!(driver.app(|app| app.window_list.is_none()));
        assert_eq!(driver.open_windows(), 1, "only the main window is left");
    }

    #[gpui_kit::test]
    fn the_window_list_shows_every_window_as_xremap_lists_it(cx: &mut TestAppContext) {
        let mut driver = the_window_list_open(cx);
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

    #[gpui_kit::test]
    fn a_window_list_that_cannot_be_asked_for_says_why(cx: &mut TestAppContext) {
        let mut driver = the_window_list_open(cx);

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

    #[gpui_kit::test]
    fn closing_the_window_list_stops_listing_windows(cx: &mut TestAppContext) {
        let mut driver = the_window_list_open(cx);

        driver.close_window(LIST_TITLE);

        assert!(driver.app(|app| app.window_list.is_none()));
        assert!(!driver.has_window(LIST_TITLE));
    }

    /// The side windows go when the main one does.
    #[gpui_kit::test]
    fn the_side_windows_close_with_the_main_window(cx: &mut TestAppContext) {
        drop(the_log_open(cx));

        let mut driver = Driver::start(cx);
        assert!(
            driver.texts().iter().all(|text| text != "Reading the log…"),
            "a new window starts without the old log"
        );
        assert_eq!(driver.open_windows(), 1, "nothing lingers beside it");
    }
}
