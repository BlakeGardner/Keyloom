//! Keyloom as a libcosmic application: the window system's side of
//! [`App`].
//!
//! [`App`] holds the state and decides what a message changes; it names
//! no toolkit. This is everything that does: the `cosmic::Application`
//! the runtime drives, the windows it opens and what it calls them, the
//! runtime's own events, and the doing of what a message asked for
//! ([`Effects`]). Another toolkit would replace this module and the
//! views in `ui`, and keep `App`.

use cosmic::app::{Core, Task};
use cosmic::desktop::{self, fde};
use cosmic::iced::widget::operation::snap_to_end;
use cosmic::iced::{Event, Size, Subscription, event, keyboard as iced_keyboard, window};
use cosmic::prelude::*;
use cosmic::theme::ThemeType;
use futures::future::BoxFuture;

use super::{
    App, Effect, Effects, Host, MIN_WINDOW_SIZE, Message, NameField, SideWindow, View, WINDOW_SIZE,
    WindowAction, WindowSize, log_stream, monitor_stream, service_stream, window_list_stream,
};
use crate::apps::{Icon, KnownApp};
use crate::config::{self, Store};
use crate::cosmic_store::CosmicStore;
use crate::model::AppRef;
use crate::ui;
use crate::ui::zoom::shortcut;
use crate::zoom;

/// Run Keyloom as a libcosmic application, until its window closes.
pub fn run() -> cosmic::iced::Result {
    // Before anything else: the icon lookup reads `XDG_DATA_DIRS` once,
    // the first time libcosmic draws an icon.
    if let Some(data_dirs) = crate::icons::fallback_data_dirs() {
        // SAFETY: changing the environment is unsound only while another
        // thread may be reading it, and no thread has been started yet:
        // this is the first thing `main` does (it only calls this), and the runtime that
        // starts them is created by `cosmic::app::run` below.
        unsafe { std::env::set_var("XDG_DATA_DIRS", data_dirs) };
    }

    let settings = cosmic::app::Settings::default()
        // Follow the desktop's light/dark preference live; the design
        // tokens in `ui::theme` adapt to the mode.
        .theme(startup_theme())
        // Fit the 100% keyboard deck like a purpose-built tool.
        .size(cosmic::iced::Size::new(
            WINDOW_SIZE.width,
            WINDOW_SIZE.height,
        ))
        .size_limits(
            cosmic::iced::core::layout::Limits::NONE
                .min_width(MIN_WINDOW_SIZE.width)
                .min_height(MIN_WINDOW_SIZE.height),
        );

    cosmic::app::run::<Shell>(settings, ())
}

/// The theme to start from, always one libcosmic treats as the system's.
///
/// libcosmic's default reads COSMIC's theme-mode config and, when that is
/// missing (every non-COSMIC desktop), falls back to a fixed dark theme.
/// Its XDG portal handler then applies light/dark changes only to a
/// *system* theme, so the fixed fallback would never follow GNOME or
/// KDE. Starting from the system dark theme instead lets the portal's
/// first report pick the mode and later changes keep applying.
fn startup_theme() -> cosmic::Theme {
    let preferred = cosmic::theme::system_preference();
    if matches!(preferred.theme_type, ThemeType::System { .. }) {
        preferred
    } else {
        cosmic::theme::system_dark()
    }
}

/// What reaches the application from the runtime: a message for
/// [`App`], or something about one of the windows, which only the
/// shell can tell apart.
#[derive(Clone, Debug)]
pub enum ShellMessage {
    App(Message),
    /// A zoom shortcut pressed in a window: the deck's zoom only when
    /// that is the main window.
    ZoomKey(window::Id, zoom::Step),
    /// A window's new size, in logical pixels.
    Resized(window::Id, Size),
    /// A window is closing; the log's or the window list's, it may be.
    Closed(window::Id),
}

/// The libcosmic application around an [`App`].
pub struct Shell {
    core: Core,
    pub app: App,
    /// The runtime's names for the side windows that are open.
    log_window: Option<window::Id>,
    list_window: Option<window::Id>,
}

impl Shell {
    /// The side window `id` names, if it is one.
    pub fn side_window(&self, id: window::Id) -> Option<SideWindow> {
        if self.log_window == Some(id) {
            Some(SideWindow::Log)
        } else if self.list_window == Some(id) {
            Some(SideWindow::WindowList)
        } else {
            None
        }
    }

    /// The runtime's name for a side window, while it is open.
    pub fn side_window_id(&self, which: SideWindow) -> Option<window::Id> {
        match which {
            SideWindow::Log => self.log_window,
            SideWindow::WindowList => self.list_window,
        }
    }

    fn side_window_mut(&mut self, which: SideWindow) -> &mut Option<window::Id> {
        match which {
            SideWindow::Log => &mut self.log_window,
            SideWindow::WindowList => &mut self.list_window,
        }
    }

    /// The width of the window the deck cannot take: libcosmic's
    /// padding on each side of the content (its own default when the
    /// app sets none), and the keyboard area's own around the deck.
    fn deck_margin(&self) -> f32 {
        let window = &self.core.window;
        let inset = if window.content_container {
            f32::from(
                window
                    .border_padding
                    .unwrap_or(if window.is_maximized { 8 } else { 7 }),
            )
        } else {
            0.0
        };
        2.0 * inset + ui::keyboard_view::DECK_MARGIN
    }

    /// Give [`App`] a message and do what it asks for.
    fn deliver(&mut self, message: Message) -> Task<ShellMessage> {
        // Maximizing changes the padding, and arrives as a resize.
        self.app.set_deck_margin(self.deck_margin());
        let effects = self.app.update(message);
        self.perform(effects)
    }

    /// Do what handling a message asked for, in libcosmic's terms.
    fn perform(&mut self, effects: Effects) -> Task<ShellMessage> {
        let tasks: Vec<_> = effects
            .into_iter()
            .map(|effect| self.perform_one(effect))
            .collect();
        Task::batch(tasks)
    }

    fn perform_one(&mut self, effect: Effect) -> Task<ShellMessage> {
        match effect {
            Effect::Run(future) => {
                cosmic::task::future(async move { ShellMessage::App(future.await) })
            }
            Effect::Copy(text) => cosmic::iced::clipboard::write(text),
            Effect::Edit(field) => {
                let id = match field {
                    NameField::Profile => ui::overlays::rename_input_id(),
                    NameField::Layer => ui::keyboard_view::layer_rename_input_id(),
                    NameField::App => ui::keyboard_view::app_rename_input_id(),
                };
                Task::batch([
                    cosmic::widget::text_input::focus(id.clone()),
                    cosmic::widget::text_input::select_all(id),
                ])
            }
            Effect::ScrollLogToEnd => snap_to_end(ui::log::scroll_id()),
            Effect::Window(which, WindowAction::Open) => {
                let (settings, title) = match which {
                    SideWindow::Log => (ui::log::settings(), ui::log::TITLE),
                    SideWindow::WindowList => (ui::windows::settings(), ui::windows::TITLE),
                };
                let (id, opened) = window::open(settings);
                *self.side_window_mut(which) = Some(id);
                Task::batch([
                    opened.discard(),
                    self.set_window_title(title.to_owned(), id),
                ])
            }
            Effect::Window(which, action) => {
                let Some(id) = self.side_window_id(which) else {
                    return Task::none();
                };
                match action {
                    // Opening is handled above; an open window is
                    // only brought forward.
                    WindowAction::Open | WindowAction::Focus => window::gain_focus(id),
                    WindowAction::Close => window::close(id),
                    WindowAction::Drag => self.core.drag(Some(id)),
                    WindowAction::ToggleMaximize => self.core.toggle_maximize(Some(id)),
                    WindowAction::Minimize => self.core.minimize(Some(id)),
                }
            }
        }
    }
}

impl App {
    /// The dialog to draw above the window's content, if one is open:
    /// the topmost of those that are.
    pub fn dialog(&self) -> Option<Element<'_, Message>> {
        if let Some(setup) = &self.setup {
            return Some(ui::overlays::setup_dialog(setup));
        }
        if let Some(removal) = &self.removal {
            return Some(ui::overlays::removal_dialog(removal));
        }
        if self.about_open {
            return Some(ui::overlays::about_dialog());
        }
        // Above the dialogs a change can come from, which may still be
        // open behind it.
        if self.confirm_replace_edits {
            return Some(ui::overlays::replace_edits_dialog());
        }
        if self.confirm_delete.is_some() {
            return Some(ui::overlays::delete_profile_dialog(self));
        }
        if self.confirm_delete_layer.is_some() {
            return Some(ui::overlays::delete_layer_dialog(self));
        }
        if self.confirm_delete_app.is_some() {
            return Some(ui::overlays::delete_app_dialog(self));
        }
        if self.confirm_reset_mappings.is_some() {
            return Some(ui::overlays::reset_mappings_dialog(self));
        }
        if self.confirm_remove_mapping.is_some() {
            return Some(ui::overlays::remove_mapping_dialog(self));
        }
        if let Some(picker) = &self.picker {
            return Some(ui::overlays::picker_dialog(self, picker));
        }
        if self.view == View::Keyboard && self.selected.is_some() && self.capture {
            return Some(ui::overlays::capture_dialog(self));
        }
        if self.view == View::Keyboard && self.choosing_key {
            return Some(ui::overlays::choose_key_dialog());
        }
        if self.view == View::Keyboard && self.remaps_open {
            return Some(ui::overlays::remaps_dialog(self));
        }
        None
    }
}

/// Installed applications, from the desktop entries the menus show.
fn installed_apps() -> Vec<KnownApp> {
    let locales = fde::get_languages_from_env();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
    desktop::load_applications(&locales, false, desktop.as_deref())
        .map(|entry| {
            // A desktop entry's StartupWMClass names the windows of
            // applications that run through XWayland.
            let aliases = entry
                .wm_class
                .filter(|class| !class.is_empty() && class != &entry.id)
                .into_iter()
                .collect();
            KnownApp {
                app: AppRef {
                    id: entry.id,
                    name: entry.name,
                    aliases,
                },
                icon: Some(match entry.icon {
                    fde::IconSource::Name(name) => Icon::Name(name),
                    fde::IconSource::Path(path) => Icon::Path(path),
                }),
                open: false,
                title: None,
            }
        })
        .collect()
}

/// Hand `url` to the default browser with xdg-open; the detached spawn
/// keeps the browser out of Keyloom's process tree.
fn open_url(url: String) -> BoxFuture<'static, bool> {
    Box::pin(async move {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        cosmic_launch::process::spawn(command).await.is_some()
    })
}

/// A view's elements, as the runtime wants them.
fn for_runtime(elements: Vec<Element<'_, Message>>) -> Vec<Element<'_, ShellMessage>> {
    elements
        .into_iter()
        .map(|element| element.map(ShellMessage::App))
        .collect()
}

impl cosmic::Application for Shell {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = ShellMessage;

    const APP_ID: &'static str = config::APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, (): Self::Flags) -> (Self, Task<ShellMessage>) {
        // Keyloom provides its own top-level navigation and has no COSMIC
        // navigation rail. Mark the unused rail closed so the application
        // template keeps equal border padding on both sides of the content.
        core.nav_bar_set_toggled(false);

        // Tests drive the update loop against the demo state; never
        // read or write the real ~/.config from them.
        let settings = if cfg!(test) {
            None
        } else {
            CosmicStore::open().map(|store| Box::new(store) as Box<dyn Store>)
        };
        let (app, effects) = App::new(Host {
            settings,
            installed_apps,
            open_url,
        });
        let mut shell = Self {
            core,
            app,
            log_window: None,
            list_window: None,
        };
        shell.app.set_deck_margin(shell.deck_margin());
        shell.set_header_title(String::new());
        let task = shell.perform(effects);
        (shell, task)
    }

    fn header_start(&self) -> Vec<Element<'_, ShellMessage>> {
        for_runtime(ui::header::start(&self.app))
    }

    fn header_center(&self) -> Vec<Element<'_, ShellMessage>> {
        for_runtime(ui::header::center(&self.app))
    }

    fn header_end(&self) -> Vec<Element<'_, ShellMessage>> {
        for_runtime(ui::header::end(&self.app))
    }

    fn update(&mut self, message: ShellMessage) -> Task<ShellMessage> {
        match message {
            ShellMessage::App(message) => self.deliver(message),
            ShellMessage::ZoomKey(id, step) => {
                if self.side_window(id).is_some() {
                    Task::none()
                } else {
                    self.deliver(Message::Zoom(step))
                }
            }
            ShellMessage::Resized(id, size) => {
                if self.core.main_window_id().is_none_or(|main| main == id)
                    && self.side_window(id).is_none()
                {
                    self.deliver(Message::WindowResized(WindowSize::new(
                        size.width,
                        size.height,
                    )))
                } else {
                    Task::none()
                }
            }
            ShellMessage::Closed(id) => match self.side_window(id) {
                Some(which) => {
                    *self.side_window_mut(which) = None;
                    self.deliver(match which {
                        // Closing the window ends following its log.
                        SideWindow::Log => Message::LogClosed,
                        // Closing the window stops asking xremap.
                        SideWindow::WindowList => Message::WindowListClosed,
                    })
                }
                None => Task::none(),
            },
        }
    }

    fn subscription(&self) -> Subscription<ShellMessage> {
        let app = &self.app;
        let mut subscriptions = vec![
            Subscription::run(monitor_stream).map(ShellMessage::App),
            Subscription::run(service_stream).map(ShellMessage::App),
            event::listen_with(runtime_events),
        ];
        // The log is read while its window is open; another attempt is
        // another subscription, so journalctl starts afresh.
        if let Some(log) = &app.log {
            subscriptions
                .push(Subscription::run_with(log.attempt, log_stream).map(ShellMessage::App));
        }
        // xremap is asked for the open windows while their list is open.
        if app.window_list.is_some() {
            subscriptions.push(Subscription::run(window_list_stream).map(ShellMessage::App));
        }
        // Drive redraws only while the sheet is actively moving.
        let sheet_progress = app.sheet_progress();
        if app.sheet_visible() && (!app.sheet_open() || sheet_progress < 1.0) {
            subscriptions.push(
                cosmic::iced::window::frames().map(|_| ShellMessage::App(Message::SheetAnimate)),
            );
        }
        Subscription::batch(subscriptions)
    }

    /// Modal dialogs render natively above the window content.
    fn dialog(&self) -> Option<Element<'_, ShellMessage>> {
        self.app
            .dialog()
            .map(|dialog| dialog.map(ShellMessage::App))
    }

    fn view(&self) -> Element<'_, ShellMessage> {
        ui::view(&self.app).map(ShellMessage::App)
    }

    fn view_window(&self, id: window::Id) -> Element<'_, ShellMessage> {
        let focused = self.core.focused_window() == Some(id);
        let window = match (self.side_window(id), &self.app.log, &self.app.window_list) {
            (Some(SideWindow::Log), Some(log), _) => ui::log::window(log, focused),
            (Some(SideWindow::WindowList), _, Some(view)) => ui::windows::window(view, focused),
            // A window on its way out has nothing left to draw.
            _ => cosmic::widget::Space::new().into(),
        };
        window.map(ShellMessage::App)
    }

    fn on_close_requested(&self, id: window::Id) -> Option<ShellMessage> {
        self.side_window(id).map(|_| ShellMessage::Closed(id))
    }

    fn on_escape(&mut self) -> Task<ShellMessage> {
        // Only window keyboard events reach this callback, so typing Escape
        // in another application cannot dismiss Keyloom's surfaces; nor
        // can typing it in the log window or the window list.
        if self
            .core
            .focused_window()
            .is_some_and(|id| self.side_window(id).is_some())
        {
            return Task::none();
        }
        let effects = self.app.escape();
        self.perform(effects)
    }
}

/// The runtime events the app follows on its own: a window's size,
/// for what fitting the deck amounts to, and the zoom shortcuts, which
/// apply only where no widget took the key press, so a focused text
/// input keeps its keys.
fn runtime_events(event: Event, status: event::Status, id: window::Id) -> Option<ShellMessage> {
    match event {
        Event::Window(window::Event::Resized(size) | window::Event::Opened { size, .. }) => {
            Some(ShellMessage::Resized(id, size))
        }
        Event::Keyboard(iced_keyboard::Event::KeyPressed {
            key,
            modified_key,
            modifiers,
            ..
        }) if status == event::Status::Ignored && modifiers.control() => {
            shortcut(&key, &modified_key).map(|step| ShellMessage::ZoomKey(id, step))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use cosmic::Application;

    use super::*;
    use crate::config::DeckZoom;

    fn shell() -> Shell {
        Shell::init(Core::default(), ()).0
    }

    /// Deliver a message as the runtime would. The task is what doing
    /// it would take; it is never run.
    fn deliver(shell: &mut Shell, message: ShellMessage) {
        let _task = shell.update(message);
    }

    #[test]
    fn startup_theme_is_a_system_theme_so_portal_changes_apply() {
        // Without this, libcosmic ignores portal light/dark reports.
        assert!(matches!(
            startup_theme().theme_type,
            ThemeType::System { .. }
        ));
    }

    #[test]
    fn initialization_disables_the_unused_navigation_rail() {
        let shell = shell();

        assert!(!shell.core.nav_bar_active());
    }

    #[test]
    fn nothing_delays_closing_the_window() {
        let mut shell = shell();

        assert!(shell.on_app_exit().is_none());
    }

    /// Ctrl with =, +, −, and 0 zoom the deck when no widget took the
    /// key press, and a window's new size is followed.
    #[test]
    fn runtime_events_carry_the_zoom_shortcuts_and_the_window_size() {
        use cosmic::iced::keyboard::key::{NativeCode, Physical};
        use cosmic::iced::keyboard::{Key, Location, Modifiers};

        let press = |text: &str, ctrl: bool| {
            Event::Keyboard(iced_keyboard::Event::KeyPressed {
                key: Key::Character(text.into()),
                modified_key: Key::Character(text.into()),
                physical_key: Physical::Unidentified(NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: if ctrl {
                    Modifiers::CTRL
                } else {
                    Modifiers::empty()
                },
                text: None,
                repeat: false,
            })
        };
        let id = window::Id::unique();
        let ignored = event::Status::Ignored;
        assert!(matches!(
            runtime_events(press("=", true), ignored, id),
            Some(ShellMessage::ZoomKey(from, zoom::Step::In)) if from == id
        ));
        assert!(matches!(
            runtime_events(press("+", true), ignored, id),
            Some(ShellMessage::ZoomKey(from, zoom::Step::In)) if from == id
        ));
        assert!(matches!(
            runtime_events(press("-", true), ignored, id),
            Some(ShellMessage::ZoomKey(from, zoom::Step::Out)) if from == id
        ));
        assert!(matches!(
            runtime_events(press("0", true), ignored, id),
            Some(ShellMessage::ZoomKey(from, zoom::Step::Reset)) if from == id
        ));
        assert!(
            runtime_events(press("=", false), ignored, id).is_none(),
            "without Ctrl, = is typing"
        );
        assert!(
            runtime_events(press("=", true), event::Status::Captured, id).is_none(),
            "a focused text input keeps its keys"
        );
        let resized = Event::Window(window::Event::Resized(Size::new(800.0, 500.0)));
        assert!(matches!(
            runtime_events(resized, ignored, id),
            Some(ShellMessage::Resized(from, size))
                if from == id && size == Size::new(800.0, 500.0)
        ));
    }

    #[test]
    fn the_main_window_s_size_reaches_the_application() {
        let mut shell = shell();
        let main = window::Id::unique();

        deliver(
            &mut shell,
            ShellMessage::Resized(main, Size::new(800.0, 500.0)),
        );

        assert_eq!(shell.app.window, WindowSize::new(800.0, 500.0));
    }

    #[test]
    fn the_log_window_keeps_the_deck_zoom_and_size_to_the_main_window() {
        let mut shell = shell();
        deliver(&mut shell, ShellMessage::App(Message::OpenLog));
        let log = shell.log_window.expect("the log window is open");
        let window = shell.app.window;

        deliver(&mut shell, ShellMessage::ZoomKey(log, zoom::Step::In));
        assert_eq!(
            shell.app.zoom,
            DeckZoom::Fit,
            "a shortcut in the log window"
        );
        deliver(
            &mut shell,
            ShellMessage::Resized(log, Size::new(500.0, 400.0)),
        );
        assert_eq!(shell.app.window, window, "the log window's size");

        let main = window::Id::unique();
        deliver(&mut shell, ShellMessage::ZoomKey(main, zoom::Step::In));
        assert_ne!(
            shell.app.zoom,
            DeckZoom::Fit,
            "a shortcut in the main window"
        );
    }

    /// Asking for an open window again opens no second one.
    #[test]
    fn a_side_window_opens_once() {
        let mut shell = shell();
        deliver(&mut shell, ShellMessage::App(Message::OpenLog));
        let log = shell.log_window.expect("the log window is open");

        deliver(&mut shell, ShellMessage::App(Message::OpenLog));

        assert_eq!(shell.log_window, Some(log));
        assert_eq!(shell.side_window(log), Some(SideWindow::Log));
    }

    #[test]
    fn closing_the_log_window_closes_the_log() {
        let mut shell = shell();
        assert!(shell.on_close_requested(window::Id::unique()).is_none());

        deliver(&mut shell, ShellMessage::App(Message::OpenLog));
        let log = shell.log_window.expect("the log window is open");
        let other = window::Id::unique();

        assert!(shell.on_close_requested(other).is_none());
        assert!(matches!(
            shell.on_close_requested(log),
            Some(ShellMessage::Closed(id)) if id == log
        ));
        // A window on its way out still draws, if with nothing.
        let _ = shell.view_window(other);

        // Closing it, however it is closed, ends following the log.
        deliver(&mut shell, ShellMessage::Closed(other));
        assert!(shell.app.log.is_some(), "another window closing");
        deliver(&mut shell, ShellMessage::Closed(log));
        assert!(shell.app.log.is_none());
        assert!(shell.log_window.is_none());
    }

    #[test]
    fn closing_the_window_list_stops_listing_windows() {
        let mut shell = shell();
        deliver(&mut shell, ShellMessage::App(Message::OpenWindowList));
        let list = shell.list_window.expect("the window list is open");

        assert!(matches!(
            shell.on_close_requested(list),
            Some(ShellMessage::Closed(id)) if id == list
        ));
        deliver(&mut shell, ShellMessage::Closed(window::Id::unique()));
        assert!(shell.app.window_list.is_some(), "another window closing");
        deliver(&mut shell, ShellMessage::Closed(list));
        assert!(shell.app.window_list.is_none());
        assert!(shell.list_window.is_none());
    }
}
