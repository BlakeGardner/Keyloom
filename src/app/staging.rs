//! States of the window for tests to start from, built from values
//! rather than read off the machine the tests run on.
//!
//! A setup page is rendered from one value, [`Facts`], plus a few fields
//! of the open wizard ([`Setup`]), so a state is staged by building
//! those directly: nothing is read from `/etc`, `/dev`, or systemd, and
//! nothing is written. The interface tests (`e2e`) and the
//! screenshots (`screenshots`) share these builders, so what is
//! asserted on and what is pictured is one and the same state.

use std::path::PathBuf;

use cosmic::app::Core;
use cosmic::iced::core::Size;
use cosmic::{Application, Element, widget};

pub use super::fixtures::*;
use super::shell::Shell;
use super::*;
use crate::setup::{Facts, Step};
use crate::ui;

/// The window's default size, in logical pixels, so pages get exactly
/// the room they have at runtime, clipping included.
pub const WINDOW: Size = Size::new(WINDOW_SIZE.width, WINDOW_SIZE.height);

/// The smallest the window can be made.
pub const MIN_WINDOW: Size = Size::new(MIN_WINDOW_SIZE.width, MIN_WINDOW_SIZE.height);

/// The window as the runtime composes it: the header bar with the
/// application's own header widgets, the content beneath, and any
/// dialog centered over both (`libcosmic/src/app/mod.rs`).
pub fn window(app: &App) -> Element<'_, Message> {
    let mut header = widget::header_bar();
    for element in ui::header::start(app) {
        header = header.start(element);
    }
    for element in ui::header::center(app) {
        header = header.center(element);
    }
    for element in ui::header::end(app) {
        header = header.end(element);
    }
    let column = widget::column::with_capacity(2)
        .push(header)
        .push(ui::view(app));
    let mut popover = widget::popover(column).modal(true);
    if let Some(dialog) = app.dialog() {
        popover = popover.popup(dialog);
    }
    popover.into()
}

/// The log window as the runtime composes it
/// (`Shell::view_window`): it draws its own header.
pub fn log_window(app: &App) -> Element<'_, Message> {
    ui::log::window(app.log.as_ref().expect("the log window is open"), false)
}

/// The window list's window as the runtime composes it
/// (`Shell::view_window`): it draws its own header.
pub fn window_list_window(app: &App) -> Element<'_, Message> {
    let view = app.window_list.as_ref().expect("the window list is open");
    ui::windows::window(view, false)
}

/// What xremap lists for a desktop with a terminal, two browser
/// windows, a window without an id, and Keyloom open.
pub fn listed_windows() -> crate::apps::WindowList {
    let window = |app_id: &str, title: &str| crate::apps::Window {
        app_id: app_id.to_owned(),
        title: title.to_owned(),
    };
    crate::apps::WindowList {
        binary: Some(PathBuf::from("/usr/bin/xremap")),
        windows: Ok(vec![
            window("com.system76.CosmicTerm", "~ — fish"),
            window("firefox", "Keyloom · GitHub — Firefox"),
            window("firefox", "Second window"),
            window("", "untitled"),
            window(crate::config::APP_ID, "Keyloom"),
        ]),
    }
}

/// What the service's watcher delivers when the unit is in `status`:
/// a report newer than any before it.
pub fn service_is(status: service::Status) -> Message {
    Message::ServiceStatus(service::Snapshot::latest(status))
}

// ---- The wizard --------------------------------------------------------

/// The application as tests start it: nothing read from or written to
/// the user's configuration, and setup closed.
pub fn app() -> App {
    Shell::init(Core::default(), ()).0.app
}

/// The wizard open on a page with the checks done (or, without facts,
/// still running).
pub fn app_on(page: SetupPage, facts: Option<Facts>) -> App {
    let mut app = app();
    app.setup = Some(Setup {
        page,
        probing: facts.is_none(),
        facts,
        ..Setup::new()
    });
    app
}

/// The wizard open on a step, with the open wizard's fields adjusted.
pub fn app_on_step(step: Step, facts: Facts, edit: impl FnOnce(&mut Setup)) -> App {
    let mut app = app_on(SetupPage::Step(step), Some(facts));
    edit(setup_of(&mut app));
    app
}

/// The open wizard, to adjust.
pub fn setup_of(app: &mut App) -> &mut Setup {
    app.setup.as_mut().expect("setup is open")
}

// ---- Undoing setup -----------------------------------------------------

/// The dialog for undoing setup open on what was found (or, without a
/// plan, still looking), with its fields adjusted.
pub fn app_removing(plan: Option<removal::Plan>, edit: impl FnOnce(&mut Removal)) -> App {
    let mut app = app();
    let mut removal = Removal {
        plan,
        ..Removal::new()
    };
    edit(&mut removal);
    app.removal = Some(removal);
    app
}

// ---- The remapping log -------------------------------------------------

/// The log window open, having been told `events`.
pub fn app_with_log(events: Vec<journal::Event>) -> App {
    let mut app = app();
    let _ = app.update(Message::OpenLog);
    for event in events {
        let _ = app.update(Message::LogEvent(event));
    }
    app
}

/// An entry of the log on October 2, 2026.
fn logged(source: journal::Source, run: &str, clock: &str, text: &str) -> journal::Entry {
    let mut parts = clock
        .split(':')
        .map(|part| part.parse::<i8>().expect("a clock"));
    let mut next = || parts.next().expect("hours, minutes, and seconds");
    let at = jiff::civil::date(2026, 10, 2).at(next(), next(), next(), 0);
    journal::Entry {
        at,
        clock: clock.to_owned(),
        text: text.to_owned(),
        writer: match source {
            journal::Source::Remapper => "xremap",
            journal::Source::Systemd => "systemd",
        }
        .to_owned(),
        source,
        priority: 6,
        run: Some(run.to_owned()),
    }
}

/// A log of two runs, the way journalctl reports one: a run that
/// started, watched the keyboards, and was restarted to apply a change,
/// then a run that failed on the configuration.
pub fn log_of_two_runs() -> Vec<journal::Entry> {
    use journal::Source::{Remapper, Systemd};
    const UNIT: &str = "xremap.service - Keyboard remapping for Keyloom (xremap)";
    const RULE: &str =
        "------------------------------------------------------------------------------";
    let a = |source, clock, text: &str| logged(source, "a", clock, text);
    let b = |source, clock, text: &str| logged(source, "b", clock, text);
    let mut entries = vec![
        a(Systemd, "20:58:15", &format!("Starting {UNIT}...")),
        a(Systemd, "20:58:15", &format!("Started {UNIT}.")),
        a(
            Remapper,
            "20:58:16",
            "Selecting devices from the following list:",
        ),
        a(Remapper, "20:58:16", RULE),
        a(Remapper, "20:58:16", "/dev/input/event0 : Power Button"),
        a(
            Remapper,
            "20:58:16",
            "/dev/input/event4 : TESmart DKS202-P24",
        ),
        a(Remapper, "20:58:16", "/dev/input/event6 : @HFD NEO80"),
        a(Remapper, "20:58:16", RULE),
        a(
            Remapper,
            "20:58:16",
            "Selected keyboards automatically since --device options weren't specified:",
        ),
        a(Remapper, "20:58:16", "/dev/input/event6 : @HFD NEO80"),
        a(
            Remapper,
            "21:07:12",
            "application-client: COSMIC (supported: true)",
        ),
        a(Remapper, "21:07:40", "application: google-chrome"),
        a(
            Remapper,
            "21:30:02",
            "Failed to ungrab device: No such device (os error 19)",
        ),
        a(Systemd, "21:30:05", &format!("Stopping {UNIT}...")),
        a(Systemd, "21:30:05", &format!("Stopped {UNIT}.")),
        b(Systemd, "21:30:05", &format!("Starting {UNIT}...")),
        b(Systemd, "21:30:06", &format!("Started {UNIT}.")),
        b(
            Remapper,
            "21:30:06",
            "Error: Failed to load config: unknown key `remapp` at line 4 column 5",
        ),
        b(
            Systemd,
            "21:30:06",
            "xremap.service: Main process exited, code=exited, status=1/FAILURE",
        ),
        b(
            Systemd,
            "21:30:06",
            "xremap.service: Failed with result 'exit-code'.",
        ),
    ];
    // systemd says how a run ended at notice and warning priority.
    let len = entries.len();
    entries[len - 2].priority = 5;
    entries[len - 1].priority = 4;
    entries
}
