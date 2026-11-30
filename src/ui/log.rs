//! The remapping log: the service's journal ([`crate::journal`]),
//! followed live in a window of its own, so a failure can be looked
//! into beside the main window and without a terminal.

use cosmic::iced::widget::scrollable::Viewport;
use cosmic::iced::{Alignment, Border, Color, Font, Length, Size, window};
use cosmic::widget::{self, container};
use cosmic::{Element, theme as ctheme};

use crate::app::Message;
use crate::app::log::LogWindow;
use crate::journal::{Entry, Severity, Source};
use crate::ui::keyboard_view::rule;
use crate::ui::theme::{ghost_button, muted, oklch, white};
use crate::ui::{hspace, txt, txt_semibold};

/// The window's title.
pub const TITLE: &str = "Remapping Log";

/// The window's size when it opens, in logical pixels.
pub const SIZE: Size = Size::new(820.0, 560.0);

/// The smallest the window can be made.
pub const MIN_SIZE: Size = Size::new(480.0, 320.0);

/// How the window is made ([`crate::ui::side_window_settings`]).
pub fn settings() -> window::Settings {
    crate::ui::side_window_settings(SIZE, MIN_SIZE)
}

/// The scrolling list of entries, for keeping it at the latest one.
pub fn scroll_id() -> widget::Id {
    widget::Id::new("log-entries")
}

/// Whether a scroll left the list at its end, within a pixel or two.
pub fn at_end(viewport: Viewport) -> bool {
    viewport.absolute_offset_reversed().y <= 2.0
}

/// Red for errors, in text: lighter than the status dot's red, to read
/// on the dark surface.
fn error_text() -> Color {
    oklch(0.74, 0.15, 25.0)
}

/// Amber for warnings, the header's "holding" color.
fn warning_text() -> Color {
    oklch(0.8, 0.13, 85.0)
}

/// The whole window: its header, then the log.
pub fn window(log: &LogWindow, focused: bool) -> Element<'_, Message> {
    let mut header = widget::header_bar()
        .title(TITLE)
        .focused(focused)
        .on_drag(Message::LogDrag)
        .on_double_click(Message::LogMaximize)
        .on_close(Message::LogClose);
    if cosmic::config::show_maximize() {
        header = header.on_maximize(Message::LogMaximize);
    }
    if cosmic::config::show_minimize() {
        header = header.on_minimize(Message::LogMinimize);
    }

    crate::ui::side_window(
        header,
        widget::column::with_capacity(3)
            .push(toolbar(log))
            .push_maybe(banner(log))
            .push(entries(log)),
    )
}

/// The toolbar's height, the same with its buttons or without, so the
/// log does not shift when the first entries bring them.
const TOOLBAR_HEIGHT: f32 = 50.0;

/// Whether the log is being followed, and what can be done with it.
fn toolbar(log: &LogWindow) -> Element<'_, Message> {
    let (health, label) = log.status();
    let dot_color = crate::ui::health_color(health);
    let dot = container(widget::Space::new().width(7.0).height(7.0)).class(
        ctheme::Container::custom(move |_| container::Style {
            background: Some(dot_color.into()),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }),
    );

    let mut row = widget::row::with_capacity(6)
        .spacing(8)
        .padding([0, 14])
        .height(Length::Fixed(TOOLBAR_HEIGHT))
        .align_y(Alignment::Center)
        .push(dot)
        .push(txt(label, 12.0, oklch(0.85, 0.01, 152.0)))
        .push(hspace());
    // Nothing read, nothing to show or copy.
    if log.entries().is_empty() {
        return row.into();
    }

    if !log.at_end {
        row = row.push(
            widget::button::custom(txt_semibold(
                "Jump to latest",
                12.0,
                oklch(0.9, 0.01, 152.0),
            ))
            .class(ghost_button())
            .padding([6, 10])
            .on_press(Message::LogJumpToEnd),
        );
    }

    let copy = widget::button::custom(txt_semibold(
        if log.copied { "Copied" } else { "Copy" },
        12.0,
        oklch(0.9, 0.01, 152.0),
    ))
    .class(ghost_button())
    .padding([6, 12])
    .on_press(Message::LogCopy);
    row.push(copy).into()
}

/// What stands in the way of following the log, or what journalctl
/// said about itself, above the entries.
fn banner(log: &LogWindow) -> Option<Element<'_, Message>> {
    let said = || {
        log.notices.iter().fold(
            widget::column::with_capacity(log.notices.len()),
            |column, notice| {
                column.push(
                    widget::text(notice.as_str())
                        .font(Font::MONOSPACE)
                        .size(12.0)
                        .class(ctheme::Text::Color(oklch(0.85, 0.01, 152.0))),
                )
            },
        )
    };
    let banner = log.banner()?;
    let Some(title) = banner.title else {
        // Only what journalctl said about itself.
        return Some(
            container(said())
                .padding([0, 14, 8, 14])
                .width(Length::Fill)
                .into(),
        );
    };
    let mut body = widget::column::with_capacity(3).spacing(6);
    if banner.notices {
        body = body.push(said());
    }
    for (line, fine) in banner.lines {
        body = body.push(txt(line, if fine { 11.5 } else { 12.0 }, muted()));
    }

    let card = widget::row::with_capacity(2)
        .spacing(16)
        .align_y(Alignment::Center)
        .push(
            widget::column::with_capacity(2)
                .spacing(4)
                .width(Length::Fill)
                .push(txt_semibold(title, 13.0, oklch(0.93, 0.01, 152.0)))
                .push(body),
        )
        .push(
            widget::button::custom(txt_semibold("Try again", 12.0, oklch(0.92, 0.01, 152.0)))
                .class(ghost_button())
                .padding([6, 12])
                .on_press(Message::LogRetry),
        );
    Some(
        container(container(card).padding([12, 14]).width(Length::Fill).class(
            ctheme::Container::custom(|_| container::Style {
                background: Some(oklch(0.27, 0.035, 25.0).into()),
                border: Border {
                    color: oklch(0.45, 0.09, 25.0),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..container::Style::default()
            }),
        ))
        .padding([0, 14, 10, 14])
        .into(),
    )
}

/// The entries, grouped by run, or what stands in for them.
fn entries(log: &LogWindow) -> Element<'_, Message> {
    if log.entries().is_empty() {
        return empty(log);
    }

    let mut column = widget::column::with_capacity(log.entries().len() + 16)
        .spacing(2)
        .padding([2, 18, 16, 16]);
    if log.has_earlier() {
        column = column
            .push(container(txt(LogWindow::earlier_note(), 11.5, muted())).padding([6, 0, 0, 0]));
    }
    let mut previous: Option<&Entry> = None;
    for entry in log.entries() {
        // A new run, or a run carrying on past midnight, gets a heading
        // with the date its entries are from.
        let heading = previous.is_none_or(|previous| {
            (entry.run.is_some() && previous.run != entry.run)
                || previous.at.date() != entry.at.date()
        });
        if heading {
            column = column.push(run_heading(entry, previous.is_none()));
        }
        column = column.push(line(entry));
        previous = Some(entry);
    }

    widget::scrollable(column)
        .id(scroll_id())
        .on_scroll(|viewport| Message::LogScrolled(at_end(viewport)))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// The heading over a run's entries: when it starts, and a rule.
fn run_heading(entry: &Entry, first: bool) -> Element<'static, Message> {
    widget::row::with_capacity(2)
        .spacing(10)
        .padding([if first { 6 } else { 14 }, 0, 4, 0])
        .align_y(Alignment::Center)
        .push(txt_semibold(
            entry.at.strftime("%a, %b %-d · %H:%M").to_string(),
            11.0,
            muted(),
        ))
        .push(rule(white(0.09)))
        .into()
}

/// One entry: its time, then its text, colored by what it calls for.
fn line(entry: &Entry) -> Element<'_, Message> {
    let color = match entry.severity() {
        Severity::Error => error_text(),
        Severity::Warning => warning_text(),
        // systemd's notes about starting and stopping frame xremap's own
        // output rather than compete with it.
        Severity::Normal if entry.source == Source::Systemd => muted(),
        Severity::Normal => oklch(0.88, 0.01, 152.0),
    };
    widget::row::with_capacity(2)
        .spacing(12)
        .push(
            widget::text(entry.clock.as_str())
                .font(Font::MONOSPACE)
                .size(12.0)
                .class(ctheme::Text::Color(oklch(0.6, 0.01, 152.0)))
                .width(Length::Fixed(62.0)),
        )
        .push(
            widget::text(entry.text.as_str())
                .font(Font::MONOSPACE)
                .size(12.0)
                .class(ctheme::Text::Color(color))
                .width(Length::Fill),
        )
        .into()
}

/// What the list shows with nothing to draw.
fn empty(log: &LogWindow) -> Element<'_, Message> {
    let (title, body) = log.standing_in();
    let mut column = widget::column::with_capacity(2)
        .spacing(6)
        .align_x(Alignment::Center);
    if !title.is_empty() {
        column = column.push(txt_semibold(title, 14.0, oklch(0.9, 0.01, 152.0)));
    }
    if let Some(body) = body {
        column = column.push(txt(body, 12.0, muted()));
    }
    container(column)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
}
