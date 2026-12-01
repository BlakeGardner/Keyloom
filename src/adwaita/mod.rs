//! Keyloom drawn with GTK 4 and libadwaita: the window system's side
//! of [`App`], as `app::shell` is for libcosmic.
//!
//! [`App`] holds the state and decides what a message changes. This
//! hosts it in a Relm4 component: messages go to [`App::update`], what
//! they ask for ([`Effects`]) is done in GTK's terms, and the widgets,
//! built once, are then brought in line with the state
//! ([`Shell::refresh`]).
//!
//! It is being built screen by screen and is not the interface Keyloom
//! ships yet: so far it has the window and its header, the toolbar
//! with its pickers, layers, and applications, the deck with its zoom,
//! the key editor, the remaps list, the tester, the shortcuts, the log
//! and the window list in windows of their own, first-run setup and
//! its undoing, the About dialog, and toasts. Settings are kept in a
//! file of Keyloom's own ([`crate::file_store`]).

mod deck;
mod editor;
mod header;
mod picker;
mod remaps;
mod setup;
mod shortcuts;
mod side;
mod style;
mod tester;
#[cfg(test)]
mod testing;
mod toolbar;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt;
use futures::future::BoxFuture;
use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, gdk, gio, glib};
use relm4::prelude::*;

use crate::app::{
    App, Effect, Effects, Host, MIN_WINDOW_SIZE, Message, Popover, Side, SideWindow, View,
    WINDOW_SIZE, WindowAction, WindowSize, log_stream, monitor_stream, service_stream,
    window_list_stream,
};
use crate::apps;
use crate::config::{APP_ID, Store};
use crate::file_store::FileStore;
use crate::model::AppRef;
use crate::zoom::{Step, Wheel};

/// How long past the end of the application's closing of a sheet to
/// tell it so: it asks whether the time is up, and must find that it is.
const SHEET_MARGIN: Duration = Duration::from_millis(20);

/// The space around the deck inside the window, on each side.
const DECK_PADDING: i32 = 24;

/// Run Keyloom as a GTK application, until its window closes.
pub fn run() -> ExitCode {
    let (app, starting) = App::new(host());
    RelmApp::new(APP_ID).run::<Shell>(Init {
        app: Rc::new(RefCell::new(app)),
        starting,
        watch: true,
        runs: Runs::Performed,
    });
    ExitCode::SUCCESS
}

/// What GTK's side of the desktop offers the application.
fn host() -> Host {
    Host {
        settings: FileStore::open().map(|store| Box::new(store) as Box<dyn Store>),
        installed_apps,
        open_url,
    }
}

/// Installed applications, from the desktop entries the menus show.
fn installed_apps() -> Vec<apps::KnownApp> {
    // Where desktop entries are kept, the user's own first: an entry
    // there replaces the system's of the same name.
    let entries: Vec<PathBuf> = std::iter::once(glib::user_data_dir())
        .chain(glib::system_data_dirs())
        .map(|dir| dir.join("applications"))
        .collect();
    gio::AppInfo::all()
        .into_iter()
        .filter(gio::prelude::AppInfoExt::should_show)
        .filter_map(|info| {
            let id = info.id()?;
            let id = id.strip_suffix(".desktop").unwrap_or(&id).to_owned();
            let icon = info.icon().and_then(|icon| {
                if let Some(themed) = icon.downcast_ref::<gio::ThemedIcon>() {
                    let name = themed.names().into_iter().next()?;
                    Some(apps::Icon::Name(name.into()))
                } else {
                    let file = icon.downcast_ref::<gio::FileIcon>()?.file();
                    Some(apps::Icon::Path(file.path()?))
                }
            });
            Some(apps::KnownApp {
                app: AppRef {
                    name: info.display_name().into(),
                    aliases: startup_wm_class(&entries, &id).into_iter().collect(),
                    id,
                },
                icon,
                open: false,
                title: None,
            })
        })
        .collect()
}

/// A desktop entry's `StartupWMClass`: the name of the windows of an
/// application that runs through XWayland, which need not be the
/// entry's own. None when the entry has none, or repeats its name.
///
/// The entry is read from the first of `dirs` that has it. GTK itself
/// reaches the key only through a platform library this build does
/// not take on.
fn startup_wm_class(dirs: &[PathBuf], id: &str) -> Option<String> {
    let file = dirs
        .iter()
        .map(|dir| dir.join(format!("{id}.desktop")))
        .find(|file| file.is_file())?;
    let entry = glib::KeyFile::new();
    entry.load_from_file(file, glib::KeyFileFlags::NONE).ok()?;
    let class = entry.string("Desktop Entry", "StartupWMClass").ok()?;
    (!class.is_empty() && class != id).then(|| class.into())
}

/// Hand `url` to the default browser.
fn open_url(url: String) -> BoxFuture<'static, bool> {
    Box::pin(async move {
        gio::AppInfo::launch_default_for_uri(&url, gio::AppLaunchContext::NONE).is_ok()
    })
}

/// What the shell starts from.
pub struct Init {
    /// The application. It is shared so that a test can look at the
    /// state its presses left; nothing else holds on to it.
    pub app: Rc<RefCell<App>>,
    /// What starting the application asked for.
    pub starting: Effects,
    /// Whether to follow the keyboards and the remapping service. A
    /// test does not: they are the machine's own.
    pub watch: bool,
    /// What becomes of the work the application asks to have run.
    pub runs: Runs,
}

/// What becomes of the work the application asks to have run
/// ([`Effect::Run`]): restarting the remapping service, installing
/// xremap, asking systemd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// It is run, and its message handed back.
    Performed,
    /// It is dropped unrun, as a test needs: that work acts on the
    /// machine, and a test must leave the machine as it found it. The
    /// test delivers the outcome itself.
    Dropped,
}

/// What reaches the shell: a message for [`App`], or something about
/// the window, which only the shell knows of.
#[derive(Debug)]
pub enum Input {
    App(Message),
    /// The window's width or height changed.
    Resized,
    /// Escape, or a dialog asked to be closed: the application
    /// dismisses its topmost surface.
    Escape,
    /// The editor's button that starts, or calls off, recording a key.
    ToggleCapture,
    /// A shortcut's Record button: listen for that side, or stop.
    ToggleRecording(Side),
    /// The remapping status was pressed: what that does depends on
    /// where remapping stands.
    StatusPressed,
    /// GTK showed a popover, or closed one: the application is told,
    /// unless it already has it so.
    PopoverShown(Popover),
    PopoverClosed(Popover),
    /// The About dialog went away.
    AboutClosed,
    /// A confirmation was answered, or dismissed.
    Confirmed(Answer),
    /// Listening for a key to remap was called off from its dialog.
    ChoosingCancelled,
    /// A side window was closed, however it was closed.
    SideClosed(SideWindow),
    /// The log was scrolled: whether that left it at its end.
    LogScrolled(bool),
    /// The button on the toast was pressed.
    ToastPressed,
}

/// How a confirmation was answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Cancel,
    /// Go ahead.
    Confirm,
    /// Go ahead the second way offered.
    Also,
}

/// A stream being followed in the background, and what ends it.
struct Following(relm4::JoinHandle<()>);

impl Following {
    /// Follow `stream`, handing each of its messages to the shell,
    /// until the stream ends, the shell goes, or this is dropped.
    fn start(
        stream: impl futures::Stream<Item = Message> + Send + 'static,
        sender: &ComponentSender<Shell>,
    ) -> Self {
        let input = sender.input_sender().clone();
        Self(relm4::spawn(async move {
            let mut stream = std::pin::pin!(stream);
            while let Some(message) = stream.next().await {
                if input.send(Input::App(message)).is_err() {
                    break;
                }
            }
        }))
    }
}

impl Drop for Following {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What a text field has sent that the application has not been seen
/// to take in yet, oldest first.
///
/// A field leads while it is typed in. What the application holds
/// because the field sent it must never be written back to the field,
/// or a letter typed since would be lost to it; only text changed some
/// other way is. This is how the two are told apart.
#[derive(Clone, Default)]
pub struct Typing(Rc<RefCell<VecDeque<String>>>);

impl Typing {
    /// The field sent `text`.
    pub fn sent(&self, text: &str) {
        self.0.borrow_mut().push_back(text.to_owned());
    }

    /// Whether `held`, what the application holds now, is the field's
    /// own doing: something it sent, or older than something it sent
    /// that is still on its way.
    pub fn echoed(&self, held: &str) -> bool {
        let mut sent = self.0.borrow_mut();
        match sent.iter().position(|sent| sent == held) {
            Some(taken) => {
                sent.drain(..=taken);
                true
            }
            None => !sent.is_empty(),
        }
    }
}

pub struct Shell {
    app: Rc<RefCell<App>>,
    runs: Runs,
    header: header::Header,
    /// The About dialog, while it is open.
    about: Option<adw::AboutDialog>,
    /// The question being asked before something is deleted or
    /// replaced, while one is, and the messages its answers send:
    /// cancelling, going ahead, and going ahead the second way.
    confirming: Option<(adw::AlertDialog, Message, Message, Option<Message>)>,
    /// The notice that a key to remap is being listened for.
    choosing: Option<adw::AlertDialog>,
    /// First-run setup, and its undoing, while each is open.
    setup: Option<setup::SetupDialog>,
    removal: Option<setup::RemovalDialog>,
    /// The remaps list, while it is open.
    remaps: Option<remaps::RemapsDialog>,
    view_remaps: gtk::Button,
    /// The log's window and the window list's, while they are open.
    log: Option<side::LogView>,
    windows: Option<side::ListView>,
    /// Whether the machine's keyboards, service, and journal are
    /// followed; a test follows none of them.
    watch: bool,
    /// The journal being read for the log, by the attempt it is.
    reading_log: Option<(u64, Following)>,
    /// xremap being asked for the open windows.
    listing_windows: Option<Following>,
    toolbar: toolbar::Toolbar,
    tester: tester::Tester,
    shortcuts: shortcuts::Shortcuts,
    /// The shortcut editor, while a shortcut is being edited.
    rule_editor: Option<shortcuts::RuleEditor>,
    /// The application picker, while it is open.
    picker: Option<picker::PickerDialog>,
    /// What stands under an unmapped deck: how to begin.
    getting_started: gtk::Label,
    /// The deck, or what stands in for a page that has none.
    pages: gtk::Stack,
    deck: deck::Deck,
    /// The key editor, while a key is selected.
    editor: Option<editor::Editor>,
    /// Whether the application has been promised word that its closing
    /// sheet has closed.
    sheet_closing: bool,
    toasts: adw::ToastOverlay,
    /// The application's toast that is on screen, by its id, and the
    /// widget showing it.
    toast_shown: Option<(u64, Option<&'static str>, adw::Toast)>,
    /// What the toast's button sends.
    toast_press: Option<Message>,
    theme_css: gtk::CssProvider,
}

impl Shell {
    /// Give [`App`] a message, do what it asks for, and show the
    /// state it left.
    fn deliver(
        &mut self,
        message: Message,
        sender: &ComponentSender<Self>,
        root: &adw::ApplicationWindow,
    ) {
        let effects = self.app.borrow_mut().update(message);
        // The widgets first: what is asked for may act on one that the
        // new state brings (the field a rename just opened).
        self.refresh(sender, root);
        self.perform(effects, sender, root);
    }

    /// Do what handling a message asked for, in GTK's terms.
    fn perform(
        &mut self,
        effects: Effects,
        sender: &ComponentSender<Self>,
        root: &adw::ApplicationWindow,
    ) {
        for effect in effects {
            match effect {
                Effect::Run(future) => match self.runs {
                    Runs::Performed => sender.oneshot_command(future),
                    Runs::Dropped => drop(future),
                },
                Effect::Copy(text) => root.clipboard().set_text(&text),
                Effect::Edit(field) => {
                    self.header.edit(field);
                    self.toolbar.edit(field);
                }
                Effect::ScrollLogToEnd => {
                    if let Some(log) = &self.log {
                        log.scroll_to_end();
                    }
                }
                Effect::Window(which, WindowAction::Open) => {
                    let app = self.app.borrow();
                    match which {
                        SideWindow::Log => {
                            let mut view = side::LogView::open(sender);
                            if let Some(log) = &app.log {
                                view.refresh(log, sender);
                            }
                            self.log = Some(view);
                        }
                        SideWindow::WindowList => {
                            let mut view = side::ListView::open(sender);
                            if let Some(list) = &app.window_list {
                                view.refresh(list);
                            }
                            self.windows = Some(view);
                        }
                    }
                }
                Effect::Window(which, action) => {
                    let window = match which {
                        SideWindow::Log => self.log.as_ref().map(side::LogView::window),
                        SideWindow::WindowList => self.windows.as_ref().map(side::ListView::window),
                    };
                    match (window, action) {
                        (Some(window), WindowAction::Focus | WindowAction::Open) => {
                            window.present();
                        }
                        (Some(window), WindowAction::Close) => window.close(),
                        // The windows have GTK's own header bars, which
                        // move, maximize, and minimize them unasked.
                        _ => {}
                    }
                }
            }
        }
    }

    /// Bring the widgets in line with the application's state.
    fn refresh(&mut self, sender: &ComponentSender<Self>, root: &adw::ApplicationWindow) {
        let app = self.app.borrow();
        self.header.refresh(&app, sender);
        self.toolbar.refresh(&app, sender);
        self.tester.refresh(&app);
        self.shortcuts.refresh(&app, sender);
        self.deck.refresh(&app, sender);

        // The shortcut editor is open while a shortcut is being edited
        // and the application has not begun closing it.
        let editing_rule =
            app.view == View::Shortcuts && app.edit_rule.is_some() && app.sheet_open();
        if editing_rule {
            self.rule_editor
                .get_or_insert_with(|| shortcuts::RuleEditor::open(root, sender))
                .refresh(&app, sender);
        } else if let Some(editor) = self.rule_editor.take() {
            editor.close();
        }
        self.getting_started.set_visible(
            app.view == View::Keyboard
                && app.layer.is_none()
                && app.selected.is_none()
                && app.maps().is_empty(),
        );
        // The shortcuts page has no deck.
        self.pages
            .set_visible_child_name(if app.view == View::Shortcuts {
                "shortcuts"
            } else {
                "deck"
            });

        if app.about_open && self.about.is_none() {
            let about = about_dialog();
            let closed = sender.clone();
            about.connect_closed(move |_| closed.input(Input::AboutClosed));
            about.present(Some(root));
            self.about = Some(about);
        } else if !app.about_open
            && let Some(about) = self.about.take()
        {
            about.close();
        }

        // Deleting is asked about first.
        let question = app.confirmation();
        if let Some(question) = question
            && self.confirming.is_none()
        {
            let dialog = adw::AlertDialog::builder()
                .heading(question.heading)
                .body(question.body)
                .close_response("cancel")
                .default_response("cancel")
                .build();
            dialog.add_responses(&[("cancel", "Cancel"), ("confirm", question.confirm)]);
            dialog.set_response_appearance("confirm", adw::ResponseAppearance::Destructive);
            if let Some((label, _)) = &question.also {
                dialog.add_response("also", label);
                dialog.set_response_appearance("also", adw::ResponseAppearance::Suggested);
            }
            let answered = sender.clone();
            dialog.connect_response(None, move |_, response| {
                answered.input(Input::Confirmed(match response {
                    "confirm" => Answer::Confirm,
                    "also" => Answer::Also,
                    _ => Answer::Cancel,
                }));
            });
            dialog.present(Some(root));
            let also = question.also.map(|(_, message)| message);
            self.confirming = Some((dialog, question.no, question.yes, also));
        } else if app.confirmation().is_none()
            && let Some((dialog, ..)) = self.confirming.take()
        {
            dialog.force_close();
        }

        // First-run setup and its undoing, each open while the
        // application has it so.
        match &app.setup {
            Some(setup) => self
                .setup
                .get_or_insert_with(|| setup::SetupDialog::open(root, sender))
                .refresh(setup, sender),
            None => {
                if let Some(setup) = self.setup.take() {
                    setup.close();
                }
            }
        }
        match &app.removal {
            Some(removal) => self
                .removal
                .get_or_insert_with(|| setup::RemovalDialog::open(root, sender))
                .refresh(removal, sender),
            None => {
                if let Some(removal) = self.removal.take() {
                    removal.close();
                }
            }
        }

        // The remaps list, and under the deck the way into it.
        let listing = app.view == View::Keyboard && app.remaps_open;
        if listing {
            self.remaps
                .get_or_insert_with(|| remaps::RemapsDialog::open(root, sender))
                .refresh(&app, sender);
        } else if let Some(remaps) = self.remaps.take() {
            remaps.close();
        }
        self.view_remaps.set_visible(
            app.view == View::Keyboard
                && app.layer.is_none()
                && app.selected.is_none()
                && !app.maps().is_empty(),
        );
        self.view_remaps
            .set_label(&format!("View remaps · {}", app.maps().len()));

        // A key no deck draws is chosen by pressing it.
        let choosing = app.view == View::Keyboard && app.choosing_key;
        if choosing && self.choosing.is_none() {
            let notice = adw::AlertDialog::builder()
                .heading("Press the key you want to remap")
                .body(
                    "Any key works, including the ones the keyboard above doesn't draw: media \
                     and brightness keys, and Mission Control or Launchpad on Apple keyboards. \
                     The editor opens for it.\n\nModifier keys are ignored while listening. \
                     Escape cancels.",
                )
                .close_response("cancel")
                .build();
            notice.add_response("cancel", "Cancel");
            let cancelled = sender.clone();
            notice.connect_response(None, move |_, _| cancelled.input(Input::ChoosingCancelled));
            notice.present(Some(root));
            self.choosing = Some(notice);
        } else if !choosing && let Some(notice) = self.choosing.take() {
            notice.force_close();
        }

        // The side windows show what the application holds for them,
        // and what they show is followed only while they are open.
        if let (Some(view), Some(log)) = (&mut self.log, &app.log) {
            view.refresh(log, sender);
        }
        if let (Some(view), Some(list)) = (&mut self.windows, &app.window_list) {
            view.refresh(list);
        }
        match app.log.as_ref().filter(|_| self.watch) {
            // Another attempt is another reading: journalctl starts
            // afresh.
            Some(log) => {
                if self.reading_log.as_ref().map(|(attempt, _)| *attempt) != Some(log.attempt) {
                    let following = Following::start(log_stream(&log.attempt), sender);
                    self.reading_log = Some((log.attempt, following));
                }
            }
            None => self.reading_log = None,
        }
        if app.window_list.is_some() && self.watch {
            self.listing_windows
                .get_or_insert_with(|| Following::start(window_list_stream(), sender));
        } else {
            self.listing_windows = None;
        }

        // The application picker is open while the application has one.
        match &app.picker {
            Some(picker) => self
                .picker
                .get_or_insert_with(|| picker::PickerDialog::open(root, sender))
                .refresh(&app, picker, sender),
            None => {
                if let Some(picker) = self.picker.take() {
                    picker.close();
                }
            }
        }

        // The editor is open while a key is selected and the
        // application has not begun closing it. The application takes a
        // moment over closing, for an interface that animates it by
        // hand; the dialog animates itself, so it goes at once and the
        // application is told when its moment is over.
        let editing = app.view == View::Keyboard && app.selected.is_some() && app.sheet_open();
        match app.sheet_closes_in() {
            Some(wait) if !self.sheet_closing => {
                self.sheet_closing = true;
                sender.oneshot_command(async move {
                    tokio::time::sleep(wait + SHEET_MARGIN).await;
                    Message::SheetAnimate
                });
            }
            Some(_) => {}
            None => self.sheet_closing = false,
        }
        if editing {
            self.editor
                .get_or_insert_with(|| editor::Editor::open(root, sender))
                .refresh(&app, sender);
        } else if let Some(editor) = self.editor.take() {
            editor.close();
        }

        // The toast, with the one thing it offers: the log, when it
        // reports a failure of the service, or else taking back what
        // was just done.
        let toast = app.toast.as_ref();
        let offer = toast.and_then(|toast| {
            if toast.offers_log {
                Some(("Show log", Message::OpenLog))
            } else if app.undo.is_some() && app.view != View::Tester {
                Some(("Undo", Message::Undo))
            } else {
                None
            }
        });
        let wanted = toast.map(|toast| (toast.id, offer.as_ref().map(|(label, _)| *label)));
        let shown = self
            .toast_shown
            .as_ref()
            .map(|(id, label, _)| (*id, *label));
        if shown != wanted {
            if let Some((.., widget)) = self.toast_shown.take() {
                widget.dismiss();
            }
            self.toast_press = None;
            if let Some(toast) = toast {
                let title = if toast.sub.is_empty() {
                    toast.text.clone()
                } else {
                    format!("{} · {}", toast.text, toast.sub)
                };
                let widget = adw::Toast::builder()
                    .title(title)
                    .use_markup(false)
                    // The application ends its toasts itself.
                    .timeout(0)
                    .build();
                let label = offer.as_ref().map(|(label, _)| *label);
                if let Some((label, message)) = offer {
                    widget.set_button_label(Some(label));
                    let pressed = sender.clone();
                    widget.connect_button_clicked(move |_| pressed.input(Input::ToastPressed));
                    self.toast_press = Some(message);
                }
                self.toasts.add_toast(widget.clone());
                self.toast_shown = Some((toast.id, label, widget));
            }
        }
    }
}

/// The About dialog, as libadwaita lays one out. The description is
/// the one in `docs/Guiding_Principles.md`.
fn about_dialog() -> adw::AboutDialog {
    let about = adw::AboutDialog::builder()
        .application_name("Keyloom")
        .application_icon(APP_ID)
        .version(env!("CARGO_PKG_VERSION"))
        .comments(
            "Your keyboard, the way you want it. Keyloom is a visual keyboard customization \
             app for Linux. Click a key, choose what it should do, and it takes effect right \
             away.",
        )
        .website(env!("CARGO_PKG_REPOSITORY"))
        .issue_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues"))
        .license_type(gtk::License::Gpl30Only)
        .build();
    about.add_link("Built on xremap", "https://github.com/xremap/xremap");
    about
}

/// Turn Ctrl+scroll over the deck into zoom steps. Plain scrolling is
/// left to the scroller, which is why this listens before it does.
fn zoom_with_the_wheel(scroller: &gtk::ScrolledWindow, sender: &ComponentSender<Shell>) {
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
    let wheel = RefCell::new(Wheel::default());
    let sender = sender.clone();
    scroll.connect_scroll(move |scroll, _, dy| {
        let ctrl = scroll
            .current_event_state()
            .contains(gdk::ModifierType::CONTROL_MASK);
        if !ctrl {
            wheel.borrow_mut().rest();
            return glib::Propagation::Proceed;
        }
        // GTK counts scrolling down as positive; a wheel reports
        // notches and a touchpad pixels, a few dozen at most.
        let notches = match scroll.unit() {
            gdk::ScrollUnit::Surface => -dy as f32 / Wheel::PIXELS_PER_NOTCH,
            _ => -dy as f32,
        };
        for step in wheel.borrow_mut().turn(notches) {
            sender.input(Input::App(Message::Zoom(step)));
        }
        glib::Propagation::Stop
    });
    scroller.add_controller(scroll);
}

/// The zoom step a key pressed with Ctrl asks for: + or = zooms in, −
/// out, and 0 fits the deck to the window again.
fn zoom_key(key: gdk::Key) -> Option<Step> {
    match key {
        gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => Some(Step::In),
        gdk::Key::minus | gdk::Key::underscore | gdk::Key::KP_Subtract => Some(Step::Out),
        gdk::Key::_0 | gdk::Key::KP_0 => Some(Step::Reset),
        _ => None,
    }
}

/// The window's own keys: Escape, and the zoom shortcuts. They apply
/// only where no widget took the key press, so a focused text field
/// keeps its keys.
fn window_keys(window: &adw::ApplicationWindow, sender: &ComponentSender<Shell>) {
    let keys = gtk::EventControllerKey::new();
    let sender = sender.clone();
    keys.connect_key_pressed(move |_, key, _, modifiers| {
        let ctrl = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
        if key == gdk::Key::Escape {
            sender.input(Input::Escape);
        } else if let Some(step) = zoom_key(key).filter(|_| ctrl) {
            sender.input(Input::App(Message::Zoom(step)));
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    });
    window.add_controller(keys);
}

/// Make pressing `button` send `message`, and nothing else.
fn sends(button: &impl IsA<gtk::Button>, sender: &ComponentSender<Shell>, message: Message) {
    let sender = sender.clone();
    button.connect_clicked(move |_| sender.input(Input::App(message.clone())));
}

/// A button that fills its row and looks like part of a menu.
fn menu_item(label: &str) -> gtk::Button {
    let text = gtk::Label::builder().label(label).xalign(0.0).build();
    gtk::Button::builder()
        .child(&text)
        .css_classes(["flat", "menu-item"])
        .build()
}

/// A row of a picker: a name, a quieter line under it, and a check
/// mark when it is the one in use.
fn choice(name: &str, detail: &[&str], active: bool) -> gtk::Button {
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
    labels.set_hexpand(true);
    let title = gtk::Label::builder()
        .label(name)
        .css_classes(["heading"])
        .xalign(0.0)
        .build();
    labels.append(&title);
    for line in detail {
        let line = gtk::Label::builder()
            .label(*line)
            .css_classes(["dim-label", "caption"])
            .xalign(0.0)
            .build();
        labels.append(&line);
    }
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    content.append(&labels);
    if active {
        content.append(&gtk::Image::from_icon_name("object-select-symbolic"));
    }
    gtk::Button::builder()
        .child(&content)
        .css_classes(["flat", "menu-item"])
        .hexpand(true)
        .build()
}

/// A popover that tells the shell when GTK shows or closes it, and the
/// box its rows go in.
///
/// The application says which popover is open, as it says everything
/// else; GTK also opens and closes them on its own (a press outside one
/// closes it). The two are kept in step both ways: GTK's doing is told
/// to the application here, and [`sync_popover`] opens or closes what
/// the application says.
fn popover(which: Popover, sender: &ComponentSender<Shell>) -> (gtk::Popover, gtk::Box) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let popover = gtk::Popover::builder().child(&content).build();
    popover.add_css_class("menu");
    let shown = sender.clone();
    popover.connect_show(move |_| shown.input(Input::PopoverShown(which)));
    let closed = sender.clone();
    popover.connect_closed(move |_| closed.input(Input::PopoverClosed(which)));
    (popover, content)
}

/// Open or close a popover as the application has it.
fn sync_popover(popover: &gtk::Popover, open: bool) {
    if open && !popover.is_visible() {
        popover.popup();
    } else if !open && popover.is_visible() {
        popover.popdown();
    }
}

/// Take every child out of a box, to fill it again.
fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Put a style class on a widget, or take it off.
fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

#[relm4::component(pub)]
impl Component for Shell {
    type Init = Init;
    type Input = Input;
    type Output = ();
    type CommandOutput = Message;

    view! {
        adw::ApplicationWindow {
            set_title: Some("Keyloom"),
            // Whole pixels, a little over a thousand: the casts are exact.
            set_default_size: (WINDOW_SIZE.width as i32, WINDOW_SIZE.height as i32),
            // Below this the toolbar and the deck no longer fit.
            set_size_request: (MIN_WINDOW_SIZE.width as i32, MIN_WINDOW_SIZE.height as i32),
            connect_default_width_notify => Input::Resized,
            connect_default_height_notify => Input::Resized,

            adw::ToolbarView {
                #[local_ref]
                add_top_bar = header_bar -> adw::HeaderBar {},

                #[wrap(Some)]
                #[local_ref]
                set_content = toasts -> adw::ToastOverlay {
                  gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,

                    #[local_ref]
                    toolbar -> gtk::Box {},

                    #[local_ref]
                    tester -> gtk::Box {},

                    #[local_ref]
                    pages -> gtk::Stack {
                        set_vexpand: true,

                        #[name = "scroller"]
                        add_named[Some("deck")] = &gtk::ScrolledWindow {
                            set_vexpand: true,

                            gtk::Box {
                                set_orientation: gtk::Orientation::Vertical,
                                set_spacing: 20,
                                set_valign: gtk::Align::Center,
                                set_margin_all: DECK_PADDING,

                                #[local_ref]
                                deck -> gtk::Fixed {},

                                #[local_ref]
                                getting_started -> gtk::Label {
                                    set_label: "No mappings in this profile yet. \
                                        Click a key above to choose its new action.",
                                    add_css_class: "dim-label",
                                },

                                #[local_ref]
                                view_remaps -> gtk::Button {
                                    set_halign: gtk::Align::End,
                                    connect_clicked => Input::App(Message::OpenRemaps),
                                },
                            },
                        },

                        #[local_ref]
                        add_named[Some("shortcuts")] = shortcuts -> gtk::ScrolledWindow {},
                    },
                  },
                },
            },
        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let Init {
            app,
            starting,
            watch,
            runs,
        } = init;
        // DECK_PADDING is a small whole number of pixels.
        app.borrow_mut().set_deck_margin(2.0 * DECK_PADDING as f32);

        let theme_css = gtk::CssProvider::new();
        theme_css.load_from_string(style::RULES);
        style::install(&theme_css);

        let mut model = Self {
            app,
            runs,
            header: header::Header::new(&sender),
            about: None,
            confirming: None,
            choosing: None,
            setup: None,
            removal: None,
            remaps: None,
            view_remaps: gtk::Button::new(),
            log: None,
            windows: None,
            watch,
            reading_log: None,
            listing_windows: None,
            toolbar: toolbar::Toolbar::new(&sender),
            tester: tester::Tester::new(),
            shortcuts: shortcuts::Shortcuts::new(),
            rule_editor: None,
            picker: None,
            getting_started: gtk::Label::new(None),
            pages: gtk::Stack::new(),
            deck: deck::Deck::new(),
            editor: None,
            sheet_closing: false,
            toasts: adw::ToastOverlay::new(),
            toast_shown: None,
            toast_press: None,
            theme_css,
        };
        let deck = &model.deck.widget().clone();
        let toasts = &model.toasts.clone();
        let header_bar = &model.header.widget().clone();
        let pages = &model.pages.clone();
        let toolbar = &model.toolbar.widget().clone();
        let tester = &model.tester.widget().clone();
        let shortcuts = &model.shortcuts.widget().clone();
        let getting_started = &model.getting_started.clone();
        let view_remaps = &model.view_remaps.clone();
        let widgets = view_output!();

        if watch {
            sender.command(|out, shutdown| {
                shutdown
                    .register(async move {
                        let mut events =
                            futures::stream::select(monitor_stream(), service_stream()).boxed();
                        while let Some(message) = events.next().await {
                            if out.send(message).is_err() {
                                break;
                            }
                        }
                    })
                    .drop_on_shutdown()
            });
        }
        zoom_with_the_wheel(&widgets.scroller, &sender);
        window_keys(&root, &sender);
        model.refresh(&sender, &root);
        model.perform(starting, &sender, &root);
        ComponentParts { model, widgets }
    }

    fn update(&mut self, input: Self::Input, sender: ComponentSender<Self>, root: &Self::Root) {
        match input {
            Input::App(message) => self.deliver(message, &sender, root),
            Input::Resized => {
                // A window is at most a few thousand pixels a side.
                let size =
                    WindowSize::new(root.default_width() as f32, root.default_height() as f32);
                self.deliver(Message::WindowResized(size), &sender, root);
            }
            Input::Escape => {
                let effects = self.app.borrow_mut().escape();
                self.refresh(&sender, root);
                self.perform(effects, &sender, root);
            }
            Input::StatusPressed => {
                let press = self.app.borrow().remapping_press();
                if let Some((message, _)) = press {
                    self.deliver(message, &sender, root);
                }
            }
            Input::PopoverShown(which) => {
                if self.app.borrow().popover != Some(which) {
                    self.deliver(Message::TogglePopover(which), &sender, root);
                }
            }
            Input::PopoverClosed(which) => {
                if self.app.borrow().popover == Some(which) {
                    self.deliver(Message::CloseOverlays, &sender, root);
                }
            }
            Input::Confirmed(answer) => {
                if let Some((_, no, yes, also)) = self.confirming.take() {
                    let message = match answer {
                        Answer::Confirm => yes,
                        Answer::Also => also.unwrap_or(yes),
                        Answer::Cancel => no,
                    };
                    self.deliver(message, &sender, root);
                }
            }
            Input::ChoosingCancelled => {
                self.choosing = None;
                if self.app.borrow().choosing_key {
                    self.deliver(Message::CancelChooseKey, &sender, root);
                }
            }
            Input::SideClosed(which) => {
                let closed = match which {
                    SideWindow::Log => {
                        self.log = None;
                        Message::LogClosed
                    }
                    SideWindow::WindowList => {
                        self.windows = None;
                        Message::WindowListClosed
                    }
                };
                self.deliver(closed, &sender, root);
            }
            Input::LogScrolled(at_end) => {
                let known = self.app.borrow().log.as_ref().map(|log| log.at_end);
                if known.is_some_and(|known| known != at_end) {
                    self.deliver(Message::LogScrolled(at_end), &sender, root);
                }
            }
            Input::ToastPressed => {
                if let Some(message) = self.toast_press.clone() {
                    self.deliver(message, &sender, root);
                }
            }
            Input::AboutClosed => {
                self.about = None;
                if self.app.borrow().about_open {
                    self.deliver(Message::CloseAbout, &sender, root);
                }
            }
            Input::ToggleRecording(side) => {
                let listening = self.app.borrow().recording == Some(side);
                let recording = (!listening).then_some(side);
                self.deliver(Message::SetRecording(recording), &sender, root);
            }
            Input::ToggleCapture => {
                let capture = !self.app.borrow().capture;
                self.deliver(Message::SetCapture(capture), &sender, root);
            }
        }
    }

    fn update_cmd(
        &mut self,
        message: Self::CommandOutput,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        self.deliver(message, &sender, root);
    }

    /// Undo what `init` attached to things that outlive the window: a
    /// message sent to a shell that is gone is a panic.
    fn shutdown(&mut self, _: &mut Self::Widgets, _: relm4::Sender<Self::Output>) {
        style::uninstall(&self.theme_css);
        self.deck.shutdown();
        // The side windows go with the main one.
        if let Some(log) = self.log.take() {
            log.window().destroy();
        }
        if let Some(windows) = self.windows.take() {
            windows.window().destroy();
        }
    }
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::testing::Driver;
    use super::*;
    use crate::model;

    fn driver() -> Driver {
        Driver::start()
    }

    #[test]
    fn zoom_keys_are_read_as_the_layout_types_them() {
        assert_eq!(zoom_key(gdk::Key::equal), Some(Step::In));
        assert_eq!(zoom_key(gdk::Key::plus), Some(Step::In));
        assert_eq!(zoom_key(gdk::Key::minus), Some(Step::Out));
        assert_eq!(zoom_key(gdk::Key::_0), Some(Step::Reset));
        assert_eq!(zoom_key(gdk::Key::a), None);
    }

    #[test]
    fn an_entrys_window_class_is_read_from_the_first_place_that_has_it() {
        let dir = crate::testing::TempDir::new("gtk-wm-class");
        let (user, system) = (dir.path().join("user"), dir.path().join("system"));
        for place in [&user, &system] {
            std::fs::create_dir_all(place).unwrap();
        }
        let entry = |class: &str| format!("[Desktop Entry]\nName=Editor\nStartupWMClass={class}\n");
        std::fs::write(system.join("org.example.Editor.desktop"), entry("editor")).unwrap();
        std::fs::write(
            system.join("org.example.Same.desktop"),
            entry("org.example.Same"),
        )
        .unwrap();
        std::fs::write(
            system.join("org.example.Plain.desktop"),
            "[Desktop Entry]\nName=Plain\n",
        )
        .unwrap();
        let dirs = [user.clone(), system];

        assert_eq!(
            startup_wm_class(&dirs, "org.example.Editor").as_deref(),
            Some("editor")
        );
        assert_eq!(startup_wm_class(&dirs, "org.example.Same"), None);
        assert_eq!(startup_wm_class(&dirs, "org.example.Plain"), None);
        assert_eq!(startup_wm_class(&dirs, "org.example.Missing"), None);

        // The user's own entry replaces the system's.
        std::fs::write(user.join("org.example.Editor.desktop"), entry("Editor-X11")).unwrap();
        assert_eq!(
            startup_wm_class(&dirs, "org.example.Editor").as_deref(),
            Some("Editor-X11")
        );
    }

    #[gtk::test]
    fn the_window_cannot_be_made_smaller_than_its_layout() {
        let driver = driver();

        // Whole pixels: the casts are exact.
        let least = (MIN_WINDOW_SIZE.width as i32, MIN_WINDOW_SIZE.height as i32);
        assert_eq!(driver.window().size_request(), least);
    }

    #[gtk::test]
    fn the_deck_draws_the_keyboard_shown() {
        let driver = driver();

        let keys = driver.app().deck().len();
        assert_eq!(driver.caps().len(), keys);
        driver.expect_shown(&["Esc", "Caps", "Enter"]);
    }

    #[gtk::test]
    fn pressing_a_cap_selects_its_key() {
        let driver = driver();

        driver.press("Caps");

        assert_eq!(driver.app().selected, Some("CapsLock"));
        // Under the editor this opens, the cap is marked.
        let selected: Vec<_> = driver
            .caps()
            .into_iter()
            .filter(|cap| cap.has_css_class("selected"))
            .collect();
        assert_eq!(selected.len(), 1, "one cap is drawn as selected");
    }

    #[gtk::test]
    fn a_remapped_key_shows_what_it_sends() {
        let driver = driver();

        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");

        // The cap's own legend, small, above what the key now sends.
        driver.expect_shown(&["Caps", model::short("Escape")]);
        let mapped = driver
            .caps()
            .iter()
            .filter(|cap| cap.has_css_class("mapped"))
            .count();
        assert_eq!(mapped, 1);
    }

    /// What a message asks to have run is run, and comes back as a
    /// message. Tests drop such work, since it acts on the machine;
    /// this one lets it run, and so asks for nothing but a page to be
    /// opened by a browser that is not there.
    #[gtk::test]
    fn what_a_message_asks_to_run_is_run_and_answered() {
        let driver = Driver::running_what_is_asked();

        driver.deliver(Message::OpenUrl("https://example.invalid/"));
        driver.wait_for(|driver| driver.app().toast.is_some());

        let toast = driver.app().toast.as_ref().map(|toast| toast.text.clone());
        assert_eq!(toast.as_deref(), Some("Could not open a browser"));
        // And the window says so: the toast, then the application's
        // note on it.
        let shown = driver.texts();
        assert!(
            shown
                .iter()
                .any(|text| text.starts_with("Could not open a browser · ")),
            "{shown:#?}"
        );
    }

    /// What is set up in one session is there in the next: the remaps,
    /// how the deck is drawn, and that setup was put off.
    #[gtk::test]
    fn settings_are_kept_between_sessions() {
        let dir = crate::testing::TempDir::new("gtk-settings");
        {
            let driver = Driver::start_keeping_settings(dir.path());
            // A first launch walks through setup.
            driver.expect_shown(&["Your keyboard, the way you want it"]);
            driver.press("Set up later");
            driver.press("Caps");
            driver.press("Escape");
            driver.press("Done");
            driver.press("Main Menu");
            driver.press("Zoom in");
            let size = driver.app().size_label();
            driver.press(&size);
            driver.press("60%");
        }

        let driver = Driver::start_keeping_settings(dir.path());

        assert!(driver.app().setup.is_none(), "setup waits in the menu now");
        let tap = driver
            .app()
            .mapping("CapsLock")
            .and_then(|mapping| mapping.tap.clone());
        assert_eq!(tap.as_deref(), Some("Escape"));
        assert_ne!(driver.app().zoom.label(), "Fit");
        assert_eq!(driver.app().form, crate::keyboard::FORM_SIXTY);
        driver.expect_shown(&[model::short("Escape"), "60% · ANSI", "View remaps · 1"]);
    }

    /// A window that keeps no settings starts afresh every time.
    #[gtk::test]
    fn without_a_store_nothing_is_kept() {
        {
            let driver = driver();
            driver.press("Caps");
            driver.press("Escape");
        }

        assert!(driver().app().maps().is_empty());
    }

    /// Otherwise a test runs none of it: pausing remapping asks for
    /// the service to be stopped, and nothing stops it.
    #[gtk::test]
    fn a_test_runs_none_of_what_is_asked() {
        let driver = driver();

        driver.deliver(Message::OpenUrl("https://example.invalid/"));
        driver.settle();
        std::thread::sleep(std::time::Duration::from_millis(50));
        driver.settle();

        assert!(driver.app().toast.is_none(), "no answer ever came");
    }

    #[gtk::test]
    fn a_narrower_window_shrinks_a_fitted_deck() {
        let driver = driver();
        let width = |driver: &Driver| driver.caps().first().map_or(0, |cap| cap.width());
        let before = width(&driver);

        driver.deliver(Message::WindowResized(WindowSize::new(700.0, 500.0)));

        let after = width(&driver);
        assert!(after < before, "caps went from {before}px to {after}px");
    }

    /// Not a check: pictures of the window for a person to judge.
    #[gtk::test]
    fn screenshot_the_deck() {
        let driver = driver();
        driver.capture("deck");
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        driver.capture("deck-remapped");
    }
}
