//! Interface tests for the spike, without a display.
//!
//! The question these answer is whether a GTK port can keep what
//! Keyloom's `app::e2e` tests do today: build the window, find controls
//! by the text a user reads, press them, and check what the window
//! then shows, on a machine with no screen.
//!
//! GTK needs a display server even for that, and must be driven from
//! one thread, so this file is its own test program (`harness = false`
//! in Cargo.toml). Run plainly it starts weston with its headless
//! backend, a Wayland compositor that draws to no screen, and runs
//! itself again against it. The second run is forced onto that
//! display, so a window can never open on the desktop of whoever runs
//! the tests.
//!
//! GTK's own screenless server, broadwayd, is not enough: it stops
//! giving a window frames while no browser is watching, so nothing
//! laid out after the first frame ever gets a size.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use keyloom_gtk_spike::editor;
use keyloom_gtk_spike::keyboard::{FORM_FACTORS, FORM_FULL, FORM_SIXTY};
use keyloom_gtk_spike::screen::Screen;
use keyloom_gtk_spike::ui::model;
use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, glib};
use relm4::prelude::*;

/// Set for the run that owns a headless display.
const HEADLESS: &str = "KEYLOOM_SPIKE_HEADLESS";

/// One test: what went wrong, if anything did.
type Case = fn() -> Result<(), String>;

fn main() -> ExitCode {
    if std::env::var_os(HEADLESS).is_none() {
        return supervise();
    }
    if let Err(error) = adw::init() {
        eprintln!("GTK did not start on the headless display: {error}");
        return ExitCode::FAILURE;
    }
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_enable_animations(false);
    }

    let cases: &[(&str, Case)] = &[
        ("deck_draws_the_chosen_size", deck_draws_the_chosen_size),
        (
            "remapping_a_key_and_undoing_it",
            remapping_a_key_and_undoing_it,
        ),
        ("zoom_steps_through_levels", zoom_steps_through_levels),
        ("screenshot", screenshot),
    ];
    let mut failed = 0;
    for (name, case) in cases {
        match case() {
            Ok(()) => println!("test {name} ... ok"),
            Err(why) => {
                failed += 1;
                println!("test {name} ... FAILED\n    {why}");
            }
        }
    }
    println!("\n{} passed; {failed} failed", cases.len() - failed);
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Start a display that draws to no screen and run the cases on it.
fn supervise() -> ExitCode {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else {
        eprintln!("XDG_RUNTIME_DIR is not set: there is nowhere for a display's socket");
        return ExitCode::FAILURE;
    };
    // A socket of this run's own.
    let display = format!("keyloom-spike-{}", std::process::id());
    let server = Command::new("weston")
        .args(["--backend=headless", "--width=1600", "--height=1000"])
        .arg(format!("--socket={display}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut server = match server {
        Ok(server) => server,
        Err(error) => {
            eprintln!("could not start weston: {error}");
            return ExitCode::FAILURE;
        }
    };
    // The compositor is ready once its socket exists.
    let socket = runtime.join(&display);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !socket.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }

    let status = std::env::current_exe().and_then(|exe| {
        Command::new(exe)
            .env(HEADLESS, "1")
            .env("GDK_BACKEND", "wayland")
            .env("WAYLAND_DISPLAY", &display)
            .env("GSK_RENDERER", "cairo")
            .env_remove("DISPLAY")
            .status()
    });
    // Best effort: the compositor has nothing to save.
    let _ = server.kill();
    let _ = server.wait();
    match status {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("could not run the cases: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The screen in a window, driven the way a user would.
struct Driver {
    screen: Controller<Screen>,
}

impl Driver {
    fn open() -> Self {
        let screen = Screen::builder().launch(()).detach();
        screen.widget().present();
        let driver = Self { screen };
        driver.settle();
        driver
    }

    fn window(&self) -> &adw::ApplicationWindow {
        self.screen.widget()
    }

    /// Let messages, layout, and drawing run until the window is idle.
    fn settle(&self) {
        let context = glib::MainContext::default();
        let quiet = Duration::from_millis(60);
        let mut last_work = Instant::now();
        while last_work.elapsed() < quiet {
            if context.iteration(false) {
                last_work = Instant::now();
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    /// Every widget showing in the window, toasts included. While a
    /// dialog is open that is the dialog alone: it covers the rest,
    /// and nothing under it can be read as current or pressed.
    fn showing(&self) -> Vec<gtk::Widget> {
        fn walk(widget: &gtk::Widget, found: &mut Vec<gtk::Widget>) {
            if !widget.is_mapped() {
                return;
            }
            found.push(widget.clone());
            let mut child = widget.first_child();
            while let Some(widget) = child {
                walk(&widget, found);
                child = widget.next_sibling();
            }
        }
        let mut found = Vec::new();
        walk(self.window().upcast_ref(), &mut found);
        if let Some(dialog) = found.iter().rposition(|widget| widget.is::<adw::Dialog>()) {
            let dialog = found.swap_remove(dialog);
            found.clear();
            walk(&dialog, &mut found);
        }
        found
    }

    /// Every text the window shows.
    fn texts(&self) -> Vec<String> {
        self.showing()
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::Label>())
            .map(|label| label.text().to_string())
            .filter(|text| !text.is_empty())
            .collect()
    }

    fn expect_text(&self, text: &str) -> Result<(), String> {
        let texts = self.texts();
        if texts.iter().any(|shown| shown == text) {
            Ok(())
        } else {
            Err(format!("no \"{text}\" among {texts:?}"))
        }
    }

    fn caps(&self) -> Vec<gtk::Button> {
        self.showing()
            .into_iter()
            .filter(|widget| widget.has_css_class("cap"))
            .filter_map(|widget| widget.downcast().ok())
            .collect()
    }

    /// Press the control showing `text` (or, for a button with only an
    /// icon, named `text` by its tooltip).
    fn press(&self, text: &str) -> Result<(), String> {
        let showing = self.showing();
        let target = showing.iter().find(|widget| {
            widget
                .downcast_ref::<gtk::Label>()
                .is_some_and(|label| label.text() == text)
                || (widget.is::<gtk::Button>() && widget.tooltip_text().as_deref() == Some(text))
        });
        let mut at = target.cloned();
        let mut path = Vec::new();
        while let Some(widget) = at {
            if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                button.emit_clicked();
                self.settle();
                return Ok(());
            }
            if let Some(row) = widget.downcast_ref::<adw::ActionRow>() {
                ActionRowExt::activate(row);
                self.settle();
                return Ok(());
            }
            path.push(widget.css_name().to_string());
            at = widget.parent();
        }
        Err(format!(
            "nothing to press shows \"{text}\" (inside {path:?}): {:?}",
            self.texts()
        ))
    }

    /// Choose `item` in the drop-down named `name` by its tooltip.
    ///
    /// The list a drop-down opens is a popup, and the headless
    /// compositor has no pointer or keyboard to give a popup, so it
    /// never appears there; the choice is made on the widget instead.
    fn choose(&self, name: &str, item: &str) -> Result<(), String> {
        let showing = self.showing();
        let picker = showing
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::DropDown>())
            .find(|picker| picker.tooltip_text().as_deref() == Some(name))
            .ok_or_else(|| format!("no drop-down named \"{name}\""))?;
        let items = picker
            .model()
            .and_downcast::<gtk::StringList>()
            .ok_or("the drop-down does not list strings")?;
        let position = (0..items.n_items())
            .find(|&position| items.string(position).as_deref() == Some(item))
            .ok_or_else(|| format!("\"{name}\" does not offer \"{item}\""))?;
        picker.set_selected(position);
        self.settle();
        Ok(())
    }

    /// The window as a PNG.
    fn capture(&self, path: &Path) -> Result<(), String> {
        let window = self.window();
        let (width, height) = (window.width(), window.height());
        let snapshot = gtk::Snapshot::new();
        gtk::WidgetPaintable::new(Some(window)).snapshot(
            &snapshot,
            f64::from(width),
            f64::from(height),
        );
        let node = snapshot.to_node().ok_or("the window drew nothing")?;
        let renderer = window.renderer().ok_or("the window has no renderer")?;
        let texture = renderer.render_texture(&node, None);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        texture.save_to_png(path).map_err(|error| error.to_string())
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        self.window().destroy();
        self.settle();
    }
}

fn check(holds: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(what()) }
}

/// The deck has the caps of the chosen size, and changes with it.
fn deck_draws_the_chosen_size() -> Result<(), String> {
    let driver = Driver::open();
    let full = model::deck(FORM_FULL, false).len();
    let count = driver.caps().len();
    check(count == full, || {
        format!("{count} caps, not the {full} of a full-size deck")
    })?;
    driver.expect_text("Esc")?;

    driver.choose("Keyboard size", FORM_FACTORS[FORM_SIXTY].name)?;
    let sixty = model::deck(FORM_SIXTY, false).len();
    let count = driver.caps().len();
    check(count == sixty, || {
        format!("{count} caps, not the {sixty} of a 60% deck")
    })
}

/// Pressing a cap opens its editor; choosing an action remaps the key
/// and says so; Undo puts it back.
fn remapping_a_key_and_undoing_it() -> Result<(), String> {
    let driver = Driver::open();
    driver.expect_text("No keys remapped")?;
    let caps_lock = model::key("CapsLock").ok_or("no Caps Lock in the registry")?;

    driver.press(caps_lock.label)?;
    driver.expect_text(&editor::title("CapsLock"))?;
    driver.press("Escape")?;

    driver.expect_text("1 key remapped")?;
    driver.expect_text(&format!("{} now sends Escape", model::key_name("CapsLock")))?;
    driver.expect_text(model::short("Escape"))?;
    let mapped = driver
        .caps()
        .iter()
        .filter(|cap| cap.has_css_class("mapped"))
        .count();
    check(mapped == 1, || format!("{mapped} caps drawn as remapped"))?;

    driver.press("Undo")?;
    driver.expect_text("No keys remapped")
}

/// The stepper moves through the levels and the deck grows with it.
fn zoom_steps_through_levels() -> Result<(), String> {
    let driver = Driver::open();
    driver.expect_text("100%")?;
    let width = |driver: &Driver| driver.caps().first().map_or(0, |cap| cap.width());
    let before = width(&driver);

    driver.press("Zoom in")?;
    driver.expect_text("110%")?;
    let after = width(&driver);
    check(after > before, || {
        format!("caps went from {before}px to {after}px")
    })?;

    driver.press("Reset zoom")?;
    driver.expect_text("100%")
}

/// Not a check: pictures of the deck, plain and with a remap, for a
/// person to judge.
fn screenshot() -> Result<(), String> {
    // Beside the build, which in-container.sh keeps apart for each
    // distribution it builds on.
    let shots = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("target"),
            PathBuf::from,
        )
        .join("spike-shots");
    let driver = Driver::open();
    driver.capture(&shots.join("deck.png"))?;

    let caps_lock = model::key("CapsLock").ok_or("no Caps Lock in the registry")?;
    driver.press(caps_lock.label)?;
    driver.capture(&shots.join("editor.png"))?;
    driver.press("Escape")?;
    driver.capture(&shots.join("remapped.png"))?;

    // The design is a dark one; the desktop's setting decides.
    let appearance = adw::StyleManager::default();
    appearance.set_color_scheme(adw::ColorScheme::ForceDark);
    driver.settle();
    let dark = driver.capture(&shots.join("remapped-dark.png"));
    appearance.set_color_scheme(adw::ColorScheme::Default);
    dark
}
