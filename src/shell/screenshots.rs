//! Pictures of the interface's screens and dialogs, for design review.
//!
//! The window opens on GPUI's headless context with a real renderer
//! and text system, so what is saved is what the window draws. The
//! application is moved from screen to screen by the messages its
//! controls send; nothing the application asks to have run is run.
//!
//! It is a test only to share the interface's test build, and is
//! ignored by default. Run it with
//!
//! ```sh
//! KEYLOOM_SCREENSHOTS=docs/screens cargo test --locked screenshots -- --ignored
//! ```

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::base::Root;
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, HeadlessAppContext, WindowHandle, px, size};

use jiff::civil::date;

use super::{Init, Runs, Shell, theme};
use crate::app::fixtures;
use crate::app::{App, Host, Message, Mode, Popover, SetupPage, View, WINDOW_SIZE};
use crate::apps::{self, Window, WindowList};
use crate::journal::{Entry, Event, Source};
use crate::model::AppRef;
use crate::{keyboard, monitor, service, setup};

/// The application in a window that can be pictured.
struct Camera {
    cx: HeadlessAppContext,
    window: WindowHandle<Root>,
    shell: Entity<Shell>,
    dir: PathBuf,
}

fn no_browser(_: String) -> futures::future::BoxFuture<'static, bool> {
    Box::pin(async { false })
}

impl Camera {
    fn open(dir: &Path, dark: bool) -> Self {
        let platform = gpui_kit::platform::current_platform(true);
        let mut cx = HeadlessAppContext::with_platform(
            platform.text_system(),
            Arc::new(gpui_kit::assets::Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(gpui_kit::init);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio starts");
        let host = Host {
            settings: None,
            installed_apps: Vec::new,
            open_url: no_browser,
        };
        let (app, starting) = App::new(host);
        let init = Init {
            app,
            starting,
            watch: false,
            runs: Runs::Dropped,
            runtime: Arc::new(runtime),
            quits_on_close: false,
        };
        let mut shell = None;
        let window = cx
            .open_window(
                size(px(WINDOW_SIZE.width), px(WINDOW_SIZE.height)),
                |window, cx| {
                    let view = cx.new(|cx| Shell::new(init, window, cx));
                    shell = Some(view.clone());
                    cx.new(|cx| Root::new(view, window, cx))
                },
            )
            .expect("the window opens");
        if dark {
            cx.update(|cx| theme::apply(ThemeMode::Dark, cx));
        }
        let mut camera = Self {
            cx,
            window,
            shell: shell.expect("the window ran its builder"),
            dir: dir.to_path_buf(),
        };
        camera.settle();
        camera
    }

    fn settle(&mut self) {
        self.cx.run_until_parked();
        for _ in 0..3 {
            let _ = self
                .cx
                .update_window(self.window.into(), |_, window, cx| window.render_frame(cx));
            self.cx.run_until_parked();
        }
    }

    fn send(&mut self, message: Message) {
        let shell = self.shell.clone();
        self.cx
            .update_window(self.window.into(), |_, window, cx| {
                shell.update(cx, |this, cx| this.deliver(message, window, cx));
            })
            .expect("the window is open");
        self.settle();
    }

    /// Let the changes made so far count as applied, and the service
    /// as running: the restart they ask for is never run here.
    fn applied(&mut self) {
        self.status(service::Status::Inactive);
        for seq in 0..200 {
            self.send(Message::Apply(seq));
        }
        self.status(service::Status::Active);
    }

    /// Clear the toast a change left.
    fn untoast(&mut self) {
        for id in 0..200 {
            self.send(Message::ToastExpired(id));
        }
    }

    fn status(&mut self, status: service::Status) {
        self.send(Message::ServiceStatus(service::Snapshot::latest(status)));
    }

    fn side(&mut self, which: impl FnOnce(&Shell) -> Option<AnyWindowHandle>) -> AnyWindowHandle {
        let shell = self.shell.clone();
        self.cx
            .update(|cx| which(shell.read(cx)))
            .expect("the window beside is open")
    }

    fn shoot(&mut self, name: &str) {
        self.shoot_window(self.window.into(), name);
    }

    fn shoot_window(&mut self, window: AnyWindowHandle, name: &str) {
        let image = self
            .cx
            .capture_screenshot(window)
            .expect("the window renders");
        let path = self.dir.join(format!("{name}.png"));
        image.save(&path).expect("the picture saves");
    }
}

/// Two keyboards, as the monitor would find them.
fn keyboards() -> Message {
    let device = |path: &str, name: &str, form: usize| monitor::KeyboardDevice {
        path: PathBuf::from(path),
        id: monitor::KeyboardId::new(
            evdev::InputId::new(evdev::BusType::BUS_USB, 1, 1, 1),
            Some(name),
            None,
            name,
        ),
        name: name.to_owned(),
        connected: true,
        form,
        form_hinted: true,
        iso: false,
        virtual_device: false,
        known: None,
    };
    Message::Monitor(monitor::Event::Started(vec![
        device(
            "/dev/input/event0",
            "Mechanical Keyboard",
            keyboard::FORM_FULL,
        ),
        device(
            "/dev/input/event1",
            "Laptop Keyboard",
            keyboard::FORM_SIXTY_FIVE,
        ),
    ]))
}

fn known(id: &str, name: &str, open: bool) -> apps::KnownApp {
    apps::KnownApp {
        app: AppRef {
            id: id.to_owned(),
            name: name.to_owned(),
            aliases: Vec::new(),
        },
        icon: None,
        open,
        title: open.then(|| format!("{name} — a window")),
    }
}

fn catalog() -> apps::Catalog {
    apps::Catalog {
        apps: vec![
            known("org.mozilla.firefox", "Firefox", true),
            known("org.gnome.TextEditor", "Text Editor", false),
            known("org.gnome.Terminal", "Terminal", true),
            known("org.gnome.Nautilus", "Files", false),
        ],
        windows_error: None,
    }
}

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

/// The window as someone who has set Keyloom up finds it: setup done,
/// remapping running, two keyboards, a few keys remapped.
fn in_use(dir: &Path, dark: bool) -> Camera {
    let mut camera = Camera::open(dir, dark);
    camera.send(Message::SetupProbed(fixtures::ready()));
    camera.send(Message::SetupFinish);
    camera.send(keyboards());
    for (key, action) in [("CapsLock", "Escape"), ("ScrollLock", "VolumeUp")] {
        camera.send(Message::SelectKey(key));
        camera.send(Message::PickAction(action.to_owned()));
        camera.send(Message::ClosePanel);
    }
    camera.send(Message::CloseOverlays);
    camera.applied();
    camera
}

/// Shoot one state of the window in use, reached by `steps`.
fn shoot(dir: &Path, dark: bool, name: &str, steps: &[Message]) {
    let mut camera = in_use(dir, dark);
    camera.untoast();
    for step in steps {
        camera.send(step.clone());
    }
    camera.applied();
    camera.shoot(name);
}

#[test]
#[ignore = "writes pictures of the interface; run on purpose"]
fn screenshots() {
    let root = std::env::var_os("KEYLOOM_SCREENSHOTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/screenshots"));
    for (dark, theme) in [(false, "light"), (true, "dark")] {
        let dir = root.join(theme);
        std::fs::create_dir_all(&dir).expect("the folder is made");
        shoot_all(&dir, dark);
    }
}

fn shoot_all(dir: &Path, dark: bool) {
    use Message as M;

    // First run: setup, page by page, on a machine that has nothing.
    let mut camera = Camera::open(dir, dark);
    camera.send(M::MenuShowSetup);
    camera.send(M::SetupProbed(fixtures::fresh_system()));
    camera.shoot("01-setup-1-welcome");
    for (n, step) in setup::Step::ALL.into_iter().enumerate() {
        camera.send(M::SetupPage(SetupPage::Step(step)));
        camera.shoot(&format!("01-setup-{}-{step:?}", n + 2).to_lowercase());
    }
    camera.send(M::SetupProbed(fixtures::ready()));
    camera.send(M::SetupPage(SetupPage::Finish));
    camera.shoot("01-setup-6-finish");

    // The keyboard view and what hangs off it.
    shoot(dir, dark, "02-keyboard", &[]);
    in_use(dir, dark).shoot("02-keyboard-toast");
    shoot(
        dir,
        dark,
        "02-keyboard-profiles-menu",
        &[M::TogglePopover(Popover::Profiles)],
    );
    shoot(
        dir,
        dark,
        "02-keyboard-applies-to-menu",
        &[M::TogglePopover(Popover::Devices)],
    );
    shoot(
        dir,
        dark,
        "02-keyboard-size-menu",
        &[M::TogglePopover(Popover::Size)],
    );
    shoot(
        dir,
        dark,
        "02-keyboard-main-menu",
        &[M::TogglePopover(Popover::Menu)],
    );
    shoot(
        dir,
        dark,
        "02-keyboard-main-menu-troubleshooting",
        &[M::TogglePopover(Popover::Menu), M::MenuTroubleshooting],
    );

    // Editing a key.
    shoot(dir, dark, "03-key-editor", &[M::SelectKey("KeyJ")]);
    shoot(
        dir,
        dark,
        "03-key-editor-mapped",
        &[M::SelectKey("CapsLock")],
    );
    shoot(
        dir,
        dark,
        "03-key-editor-advanced",
        &[M::SelectKey("KeyJ"), M::ToggleAdvanced],
    );
    shoot(
        dir,
        dark,
        "03-key-editor-hold",
        &[
            M::SelectKey("KeyJ"),
            M::ToggleAdvanced,
            M::SetMode(Mode::Hold),
        ],
    );
    shoot(
        dir,
        dark,
        "03-key-editor-combo",
        &[
            M::SelectKey("KeyJ"),
            M::ToggleAdvanced,
            M::SetMode(Mode::Combo),
        ],
    );
    shoot(dir, dark, "04-mappings-list", &[M::OpenRemaps]);
    shoot(
        dir,
        dark,
        "04-mappings-remove-confirmation",
        &[M::OpenRemaps, M::RemoveMapping(0)],
    );

    // Layers and applications.
    shoot(dir, dark, "05-layers", &[M::ToggleLayers]);
    shoot(
        dir,
        dark,
        "05-layers-choosing-key",
        &[M::ToggleLayers, M::AddLayer],
    );
    shoot(dir, dark, "06-applications", &[M::ToggleApps]);
    shoot(
        dir,
        dark,
        "06-applications-picker",
        &[M::ToggleApps, M::AddAppScope, M::AppsCatalog(catalog())],
    );

    // The other views.
    shoot(dir, dark, "07-tester", &[M::SetView(View::Tester)]);
    shoot(dir, dark, "08-shortcuts", &[M::SetView(View::Shortcuts)]);
    shoot(
        dir,
        dark,
        "08-shortcuts-new-group",
        &[M::SetView(View::Shortcuts), M::AddGroup],
    );
    shoot(
        dir,
        dark,
        "08-shortcuts-rule-editor",
        &[
            M::SetView(View::Shortcuts),
            M::AddGroup,
            M::EditRule {
                group: 0,
                rule: None,
            },
        ],
    );

    // Dialogs from the main menu.
    shoot(dir, dark, "09-about", &[M::MenuAbout]);
    shoot(dir, dark, "09-reset-confirmation", &[M::MenuReset]);
    shoot(
        dir,
        dark,
        "09-remove-setup",
        &[
            M::MenuRemoveSetup,
            M::RemovalProbed(fixtures::everything_installed()),
        ],
    );

    // The windows beside the main one.
    let mut camera = in_use(dir, dark);
    camera.send(M::OpenLog);
    camera.send(M::LogEvent(Event::Following));
    camera.send(M::LogEvent(Event::Entries(vec![
        entry("Selected keyboards: Mechanical Keyboard", "run-1", 9, 30),
        entry("watching devices", "run-1", 9, 31),
        entry(
            "Selected keyboards: Mechanical Keyboard, Laptop Keyboard",
            "run-2",
            10,
            2,
        ),
    ])));
    let log = camera.side(|shell| shell.log_window.as_ref().map(|beside| beside.handle));
    camera.shoot_window(log, "10-remapping-log");
    camera.send(M::OpenWindowList);
    camera.send(M::WindowListUpdated(WindowList {
        binary: None,
        windows: Ok(vec![
            Window {
                app_id: "org.mozilla.firefox".to_owned(),
                title: "Keyloom — Mozilla Firefox".to_owned(),
            },
            Window {
                app_id: "org.gnome.Terminal".to_owned(),
                title: "~/Code".to_owned(),
            },
        ]),
    }));
    let list = camera.side(|shell| shell.list_window.as_ref().map(|beside| beside.handle));
    camera.shoot_window(list, "10-window-list");
}
