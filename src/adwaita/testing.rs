//! Driving the GTK interface in tests, the way a user would: find a
//! control by the text it shows, press it, and read what the window
//! shows afterwards. It is what `app::e2e` is to the libcosmic
//! interface.
//!
//! GTK needs a display even to lay a window out, so these tests only
//! run where one that draws to no screen has been set up for them
//! (`scripts/gtk/test.sh`), and refuse to run anywhere else: a test
//! must never open a window on the desktop of whoever runs it.
//!
//! Nor may a test change the machine. The application's own tests
//! guarantee that by never running what `update` asks for; here the
//! shell is told to drop it ([`Runs::Dropped`]), and files are not
//! written because this is a test build.
//!
//! Tests that use this are marked `#[gtk::test]`, which runs them one
//! at a time on the one thread GTK allows.

use std::cell::{Ref, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, glib};
use relm4::prelude::*;

use super::{Init, Input, Runs, Shell};
use crate::app::{App, Host, Message, Popover};
use crate::config::Store;
use crate::file_store::FileStore;

/// Set by `scripts/gtk/test.sh` once the display is one of its own.
const HEADLESS: &str = "KEYLOOM_GTK_TEST_DISPLAY";

/// The application in its window, driven through its interface.
pub struct Driver {
    shell: Controller<Shell>,
    app: Rc<RefCell<App>>,
}

/// A page that cannot be opened, so the application says so.
fn no_browser(_: String) -> BoxFuture<'static, bool> {
    Box::pin(async { false })
}

impl Driver {
    /// Open the window on the tests' display, on a machine that offers
    /// the application nothing: no settings, no installed
    /// applications, no browser.
    ///
    /// Nothing the application asks to have run is run: that work acts
    /// on the machine (it restarts the remapping service, installs
    /// xremap), and a test leaves the machine as it found it. A test
    /// delivers the outcome itself ([`Self::deliver`]).
    #[track_caller]
    pub fn start() -> Self {
        Self::open(Runs::Dropped, None)
    }

    /// [`start`](Self::start), keeping settings under `dir`: what a
    /// window there saved, the next one starts from.
    #[track_caller]
    pub fn start_keeping_settings(dir: &Path) -> Self {
        let store = FileStore::at(dir.to_path_buf());
        Self::open(Runs::Dropped, Some(Box::new(store)))
    }

    /// [`start`](Self::start), but running what the application asks
    /// to have run. Only for a test of that running itself, which must
    /// then ask for nothing that touches the machine.
    #[track_caller]
    pub fn running_what_is_asked() -> Self {
        Self::open(Runs::Performed, None)
    }

    #[track_caller]
    fn open(runs: Runs, settings: Option<Box<dyn Store>>) -> Self {
        let host = Host {
            settings,
            installed_apps: Vec::new,
            open_url: no_browser,
        };
        assert!(
            std::env::var_os(HEADLESS).is_some(),
            "the GTK interface tests need a display of their own: run them with \
             scripts/gtk/in-container.sh scripts/gtk/test.sh"
        );
        adw::init().expect("libadwaita starts on the tests' display");
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_enable_animations(false);
        }

        let (app, starting) = App::new(host);
        let app = Rc::new(RefCell::new(app));
        let shell = Shell::builder()
            .launch(Init {
                app: Rc::clone(&app),
                starting,
                watch: false,
                runs,
            })
            .detach();
        shell.widget().present();
        let driver = Self { shell, app };
        driver.settle();
        driver
    }

    pub fn window(&self) -> &adw::ApplicationWindow {
        self.shell.widget()
    }

    /// The application's state, as the last message left it.
    pub fn app(&self) -> Ref<'_, App> {
        self.app.borrow()
    }

    /// Give the application a message the runtime would deliver on its
    /// own: the outcome of something it ran, or what a watcher saw.
    pub fn deliver(&self, message: Message) {
        self.shell.emit(Input::App(message));
        self.settle();
    }

    /// Let messages, layout, and drawing run until the window is idle.
    pub fn settle(&self) {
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

    /// Keep the window running until `done`, for what happens off the
    /// main loop: something the application asked to have run.
    #[track_caller]
    pub fn wait_for(&self, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done(self) {
            assert!(Instant::now() < deadline, "waited five seconds in vain");
            self.settle();
        }
    }

    /// Every widget drawn in the window, whatever covers it.
    fn drawn(&self) -> Vec<gtk::Widget> {
        let mut found = Vec::new();
        walk(self.window().upcast_ref(), &mut found);
        found
    }

    /// Every widget showing in the window, toasts included. While a
    /// dialog is open that is the dialog alone: it covers the rest,
    /// and nothing under it can be read as current or pressed.
    fn showing(&self) -> Vec<gtk::Widget> {
        let mut found = self.drawn();
        if let Some(dialog) = found.iter().rposition(|widget| widget.is::<adw::Dialog>()) {
            let dialog = found.swap_remove(dialog);
            found.clear();
            walk(&dialog, &mut found);
        }
        found
    }

    /// Every text the window shows.
    pub fn texts(&self) -> Vec<String> {
        texts_of(&self.showing())
    }

    /// The window beside the main one titled `title`, if it is open.
    fn side_window(title: &str) -> Option<gtk::Window> {
        gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
            .find(|window| window.is_visible() && window.title().as_deref() == Some(title))
    }

    /// Whether a window titled `title` is open beside the main one.
    pub fn has_window(&self, title: &str) -> bool {
        Self::side_window(title).is_some()
    }

    /// Every widget drawn in the window titled `title`.
    #[track_caller]
    fn drawn_in(&self, title: &str) -> Vec<gtk::Widget> {
        let window = Self::side_window(title)
            .unwrap_or_else(|| panic!("no window titled {title:?} is open"));
        let mut found = Vec::new();
        walk(window.upcast_ref(), &mut found);
        found
    }

    /// Every text the window titled `title` shows: its labels, and the
    /// lines of any text it shows as a page.
    #[track_caller]
    pub fn texts_in(&self, title: &str) -> Vec<String> {
        texts_of(&self.drawn_in(title))
    }

    /// Fail unless the window titled `title` shows every one of
    /// `texts`.
    #[track_caller]
    pub fn expect_shown_in(&self, title: &str, texts: &[&str]) {
        let shown = self.texts_in(title);
        for text in texts {
            assert!(
                shown.iter().any(|shown| shown == text),
                "expected {text:?} in {title:?}, which shows {shown:#?}"
            );
        }
    }

    /// Press the button showing `text` in the window titled `title`.
    #[track_caller]
    pub fn press_in(&self, title: &str, text: &str) {
        let drawn = self.drawn_in(title);
        let button = drawn
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::Button>())
            .find(|button| button.label().as_deref() == Some(text))
            .unwrap_or_else(|| {
                panic!(
                    "no button says {text:?} in {title:?}, which shows {:#?}",
                    texts_of(&drawn)
                )
            });
        button.emit_clicked();
        self.settle();
    }

    /// Close the window titled `title`, as its close button would.
    #[track_caller]
    pub fn close_window(&self, title: &str) {
        Self::side_window(title)
            .unwrap_or_else(|| panic!("no window titled {title:?} is open"))
            .close();
        self.settle();
    }

    /// Press the button on the toast, which says `label`. A toast
    /// stays within reach under a dialog's shade.
    #[track_caller]
    pub fn press_toast(&self, label: &str) {
        let drawn = self.drawn();
        let button = drawn
            .iter()
            .filter(|widget| widget.css_name() == "toast")
            .flat_map(|toast| {
                let mut inside = Vec::new();
                walk(toast, &mut inside);
                inside
            })
            .filter_map(|widget| widget.downcast::<gtk::Button>().ok())
            .find(|button| button.label().as_deref() == Some(label))
            .unwrap_or_else(|| panic!("no toast offers {label:?}"));
        button.emit_clicked();
        self.settle();
    }

    /// Fail unless the window shows every one of `texts`.
    #[track_caller]
    pub fn expect_shown(&self, texts: &[&str]) {
        let shown = self.texts();
        for text in texts {
            assert!(
                shown.iter().any(|shown| shown == text),
                "expected {text:?} on screen; the window shows {shown:#?}"
            );
        }
    }

    /// The deck's caps, as drawn, under a dialog or not.
    pub fn caps(&self) -> Vec<gtk::Button> {
        self.drawn()
            .into_iter()
            .filter(|widget| widget.has_css_class("cap"))
            .filter_map(|widget| widget.downcast().ok())
            .collect()
    }

    /// How many widgets with a style class are drawn: the marks a cap
    /// carries have no text to find them by.
    pub fn marked(&self, class: &str) -> usize {
        self.drawn()
            .iter()
            .filter(|widget| widget.has_css_class(class))
            .count()
    }

    /// Press the control showing `text` (or, for a button with only an
    /// icon, named `text` by its tooltip). Fails when there is none.
    #[track_caller]
    pub fn press(&self, text: &str) {
        self.press_one(text, false);
    }

    /// [`press`](Self::press), for the last control showing `text`
    /// where several do: a dialog's own button, after one in its
    /// content that reads the same.
    #[track_caller]
    pub fn press_last(&self, text: &str) {
        self.press_one(text, true);
    }

    #[track_caller]
    fn press_one(&self, text: &str, last: bool) {
        let showing = self.showing();
        let names = |widget: &&gtk::Widget| {
            widget
                .downcast_ref::<gtk::Label>()
                .is_some_and(|label| label.is_visible() && label.text() == text)
                || ((widget.is::<gtk::Button>() || widget.is::<gtk::MenuButton>())
                    && widget.tooltip_text().as_deref() == Some(text))
        };
        let target = if last {
            showing.iter().rfind(names)
        } else {
            showing.iter().find(names)
        };
        let mut at = target.cloned();
        while let Some(widget) = at {
            if let Some(button) = widget.downcast_ref::<gtk::Button>() {
                button.emit_clicked();
                self.settle();
                return;
            }
            if let Some(menu) = widget.downcast_ref::<gtk::MenuButton>() {
                menu.popup();
                self.settle();
                return;
            }
            if let Some(row) = widget.downcast_ref::<adw::ActionRow>() {
                ActionRowExt::activate(row);
                self.settle();
                return;
            }
            at = widget.parent();
        }
        panic!(
            "nothing to press shows {text:?}; the window shows {:#?}",
            self.texts()
        );
    }

    /// Press Escape, as the window's own key or as a dialog's.
    pub fn escape(&self) {
        self.shell.emit(Input::Escape);
        self.settle();
    }

    /// Type `text` into the search field showing, in place of what it
    /// holds.
    #[track_caller]
    pub fn search(&self, text: &str) {
        let showing = self.showing();
        let field = showing
            .iter()
            .find_map(|widget| widget.downcast_ref::<gtk::SearchEntry>())
            .expect("a search field is showing");
        field.set_text(text);
        self.settle();
    }

    /// What the search field showing holds.
    #[track_caller]
    pub fn searched(&self) -> String {
        self.showing()
            .iter()
            .find_map(|widget| widget.downcast_ref::<gtk::SearchEntry>())
            .expect("a search field is showing")
            .text()
            .into()
    }

    /// Whether a press can reach the control showing `text`: it is
    /// there, and it takes presses.
    pub fn can_press(&self, text: &str) -> bool {
        self.can_press_one(text, false)
    }

    /// [`can_press`](Self::can_press), for the last control showing
    /// `text`.
    pub fn can_press_last(&self, text: &str) -> bool {
        self.can_press_one(text, true)
    }

    fn can_press_one(&self, text: &str, last: bool) -> bool {
        let showing = self.showing();
        let names = |widget: &&gtk::Widget| {
            widget
                .downcast_ref::<gtk::Label>()
                .is_some_and(|label| label.text() == text)
        };
        let target = if last {
            showing.iter().rfind(names)
        } else {
            showing.iter().find(names)
        };
        let mut at = target.cloned();
        while let Some(widget) = at {
            if widget.is::<gtk::Button>() {
                return widget.can_target() && widget.is_sensitive();
            }
            at = widget.parent();
        }
        false
    }

    /// Open one of the header's popovers, as its button would.
    pub fn open_popover(&self, which: Popover) {
        if self.app().popover != Some(which) {
            self.deliver(Message::TogglePopover(which));
        }
    }

    /// Type `text` into the field showing whose hint is `hint`, in
    /// place of what it holds.
    #[track_caller]
    pub fn type_into(&self, hint: &str, text: &str) {
        self.field(hint).set_text(text);
        self.settle();
    }

    /// Press Enter in the field showing whose hint is `hint`.
    #[track_caller]
    pub fn submit(&self, hint: &str) {
        self.field(hint).emit_activate();
        self.settle();
    }

    #[track_caller]
    fn field(&self, hint: &str) -> gtk::Entry {
        self.showing()
            .iter()
            .filter_map(|widget| widget.downcast_ref::<gtk::Entry>())
            .find(|entry| entry.placeholder_text().as_deref() == Some(hint))
            .unwrap_or_else(|| panic!("no field hinting {hint:?} is showing"))
            .clone()
    }

    /// Whether the window shows `text`.
    pub fn shows(&self, text: &str) -> bool {
        self.texts().iter().any(|shown| shown == text)
    }

    /// Picture the window as `name`.png, under the build directory's
    /// `gtk-shots`, for a person to look at.
    #[track_caller]
    pub fn capture(&self, name: &str) {
        picture(self.window().upcast_ref(), name);
    }

    /// Picture the window titled `title` as `name`.png.
    #[track_caller]
    pub fn capture_window(&self, title: &str, name: &str) {
        let window = Self::side_window(title)
            .unwrap_or_else(|| panic!("no window titled {title:?} is open"));
        picture(&window, name);
    }
}

/// Write a picture of `window` as `name`.png under the build
/// directory's `gtk-shots`.
#[track_caller]
fn picture(window: &gtk::Window, name: &str) {
    let snapshot = gtk::Snapshot::new();
    gtk::WidgetPaintable::new(Some(window)).snapshot(
        &snapshot,
        f64::from(window.width()),
        f64::from(window.height()),
    );
    let node = snapshot.to_node().expect("the window drew something");
    let renderer = window.renderer().expect("a shown window has a renderer");
    let texture = renderer.render_texture(&node, None);

    let shots = std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| PathBuf::from("target"), PathBuf::from)
        .join("gtk-shots");
    std::fs::create_dir_all(&shots).expect("the shots directory can be made");
    texture
        .save_to_png(shots.join(format!("{name}.png")))
        .expect("the picture can be written");
}

/// The texts among `widgets`: what their labels say, and the lines of
/// any text shown as a page.
fn texts_of(widgets: &[gtk::Widget]) -> Vec<String> {
    let mut texts = Vec::new();
    for widget in widgets {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            texts.push(label.text().to_string());
        } else if let Some(page) = widget.downcast_ref::<gtk::TextView>() {
            let buffer = page.buffer();
            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
            texts.extend(text.lines().map(str::to_owned));
        }
    }
    texts.retain(|text| !text.is_empty());
    texts
}

/// `widget` and everything drawn inside it, outermost first.
///
/// A popover is taken as drawn once it has been opened. The tests'
/// display has no pointer or keyboard, and a compositor gives a popup
/// to nobody without one, so an open popover never reaches the screen
/// there; what it holds is read from the widgets instead.
fn walk(widget: &gtk::Widget, found: &mut Vec<gtk::Widget>) {
    fn opened(widget: &gtk::Widget, found: &mut Vec<gtk::Widget>) {
        if !widget.is_visible() {
            return;
        }
        found.push(widget.clone());
        let mut child = widget.first_child();
        while let Some(widget) = child {
            opened(&widget, found);
            child = widget.next_sibling();
        }
    }

    if widget.is::<gtk::Popover>() {
        opened(widget, found);
        return;
    }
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

impl Drop for Driver {
    fn drop(&mut self) {
        self.window().destroy();
        self.settle();
    }
}
