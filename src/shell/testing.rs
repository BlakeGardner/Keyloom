//! Driving the interface in tests, the way a user would: find a
//! control by the text it shows, press it, and read what the window
//! shows afterwards.
//!
//! The window is GPUI's headless test window: it lays out and paints
//! like the real one, into no screen, so these tests run anywhere.
//!
//! A test may not change the machine. The application's own tests
//! guarantee that by never running what `update` asks for; here the
//! shell is told to drop it ([`Runs::Dropped`]), and files are not
//! written because this is a test build.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use gpui_kit::base::Root;
use gpui_kit::base::test_support::{self, ElementSnapshot, TextSnapshot};
use gpui_kit::component::theme::Theme;
use gpui_kit::test::{TestEventExt, TestQueryExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App as Gpui, AppContext, Bounds, ElementId, Entity, InputEvent, MouseButton,
    Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, Window, WindowHandle, point, px, size,
};

use super::{Field, Init, Runs, Shell, deck, side};
use crate::app::{App, Host, Message, Popover, WINDOW_SIZE};
use crate::config::Store;
use crate::file_store::FileStore;

/// The dialogs, lowest first, as [`Shell::overlays`] stacks them. The
/// last one open covers everything under it.
const DIALOGS: [&str; 9] = [
    "remaps",
    "editor",
    "rule-editor",
    "picker",
    "choosing-key",
    "setup",
    "removal",
    "about",
    "confirmation",
];

/// The application in its window, driven through its interface.
pub struct Driver<'a> {
    cx: &'a mut TestAppContext,
    window: WindowHandle<Root>,
    shell: Entity<Shell>,
}

/// A page that cannot be opened, so the application says so.
fn no_browser(_: String) -> BoxFuture<'static, bool> {
    Box::pin(async { false })
}

/// Something the window shows that a press can land on: what it says,
/// and where.
struct Control {
    text: String,
    bounds: Bounds<Pixels>,
    /// Whether it takes presses; `None` for plain text.
    enabled: Option<bool>,
    /// Whether any of it is within the window and what clips it.
    visible: bool,
    path: Vec<ElementId>,
}

impl Control {
    fn center(&self) -> Point<Pixels> {
        self.bounds.center()
    }
}

impl<'a> Driver<'a> {
    /// Open the window on a machine that offers the application
    /// nothing: no settings, no installed applications, no browser.
    ///
    /// Nothing the application asks to have run is run: that work acts
    /// on the machine (it restarts the remapping service, installs
    /// xremap), and a test leaves the machine as it found it. A test
    /// delivers the outcome itself ([`Self::deliver`]).
    #[track_caller]
    pub fn start(cx: &'a mut TestAppContext) -> Self {
        Self::open(cx, Runs::Dropped, None)
    }

    /// [`start`](Self::start), keeping settings under `dir`: what a
    /// window there saved, the next one starts from.
    #[track_caller]
    pub fn start_keeping_settings(cx: &'a mut TestAppContext, dir: &Path) -> Self {
        let store = FileStore::at(dir.to_path_buf());
        Self::open(cx, Runs::Dropped, Some(Box::new(store)))
    }

    /// [`start`](Self::start), but running what the application asks
    /// to have run. Only for a test of that running itself, which must
    /// then ask for nothing that touches the machine.
    #[track_caller]
    pub fn running_what_is_asked(cx: &'a mut TestAppContext) -> Self {
        Self::open(cx, Runs::Performed, None)
    }

    #[track_caller]
    fn open(cx: &'a mut TestAppContext, runs: Runs, settings: Option<Box<dyn Store>>) -> Self {
        let host = Host {
            settings,
            installed_apps: Vec::new,
            open_url: no_browser,
        };
        // Once per test: a second window in the same test finds the
        // theme in place.
        if cx.update(|cx| cx.try_global::<Theme>().is_none()) {
            cx.update(gpui_kit::init);
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio starts");
        let (app, starting) = App::new(host);
        let init = Init {
            app,
            starting,
            watch: false,
            runs,
            runtime: Arc::new(runtime),
            quits_on_close: false,
        };
        let mut shell = None;
        let window = cx.open_window(
            size(px(WINDOW_SIZE.width), px(WINDOW_SIZE.height)),
            |window, cx| {
                let view = cx.new(|cx| Shell::new(init, window, cx));
                shell = Some(view.clone());
                Root::new(view, window, cx)
            },
        );
        let mut driver = Self {
            cx,
            window,
            shell: shell.expect("the window ran its builder"),
        };
        driver.settle();
        driver
    }

    /// Read the application's state, as the last message left it.
    pub fn app<R>(&self, read: impl FnOnce(&App) -> R) -> R {
        self.cx.read(|cx| read(&self.shell.read(cx).app))
    }

    /// Do something in the window and read what it shows after.
    fn in_window<R>(&mut self, act: impl FnOnce(&mut Window, &mut Gpui) -> R) -> R {
        self.cx
            .update_window(self.window.into(), |_, window, cx| act(window, cx))
            .expect("the window is open")
    }

    /// Do something to the shell in its window.
    fn with_shell(
        &mut self,
        act: impl FnOnce(&mut Shell, &mut Window, &mut gpui_kit::Context<Shell>),
    ) {
        let shell = self.shell.clone();
        self.in_window(|window, cx| shell.update(cx, |this, cx| act(this, window, cx)));
        self.settle();
    }

    /// Give the application a message the runtime would deliver on its
    /// own: the outcome of something it ran, or what a watcher saw.
    pub fn deliver(&mut self, message: Message) {
        self.with_shell(|this, window, cx| this.deliver(message, window, cx));
    }

    /// Let messages, layout, and drawing run until the window is idle.
    pub fn settle(&mut self) {
        self.cx.run_until_parked();
        // A frame, then the frame its next-frame callbacks ask for.
        for _ in 0..2 {
            let _ = self
                .cx
                .update_window(self.window.into(), |_, window, cx| window.render_frame(cx));
            self.cx.run_until_parked();
        }
    }

    /// Keep the window running until `done`, for what happens off the
    /// main loop: something the application asked to have run, or the
    /// moment an animation takes.
    #[track_caller]
    pub fn wait_for(&mut self, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done(self) {
            assert!(Instant::now() < deadline, "waited five seconds in vain");
            std::thread::sleep(Duration::from_millis(5));
            self.settle();
        }
    }

    /// Everything the window shows, whatever covers it: its texts, and
    /// its controls by the names they answer to.
    fn drawn(&mut self) -> Vec<Control> {
        self.in_window(|window, cx| {
            window.render_frame(cx);
            drawn_in(window)
        })
    }

    /// Everything showing in the window, toasts included. While a
    /// dialog is open that is the dialog alone: it covers the rest,
    /// and nothing under it can be read as current or pressed.
    fn showing(&mut self) -> Vec<Control> {
        let drawn = self.drawn();
        let covering = DIALOGS
            .iter()
            .rev()
            .find(|dialog| drawn.iter().any(|control| within(&control.path, dialog)))
            .copied();
        match covering {
            Some(dialog) => drawn
                .into_iter()
                .filter(|control| within(&control.path, dialog) || within(&control.path, "toast"))
                .collect(),
            None => drawn,
        }
    }

    /// Every text the window shows.
    pub fn texts(&mut self) -> Vec<String> {
        self.showing()
            .into_iter()
            .map(|control| control.text)
            .collect()
    }

    /// Fail unless the window shows every one of `texts`.
    #[track_caller]
    pub fn expect_shown(&mut self, texts: &[&str]) {
        let shown = self.texts();
        for text in texts {
            assert!(
                shown.iter().any(|shown| shown == text),
                "expected {text:?} on screen; the window shows {shown:#?}"
            );
        }
    }

    /// Whether the window shows `text`.
    pub fn shows(&mut self, text: &str) -> bool {
        self.texts().iter().any(|shown| shown == text)
    }

    /// The deck's caps, as drawn, under a dialog or not.
    pub fn caps(&mut self) -> Vec<ElementSnapshot> {
        self.in_window(|window, cx| {
            window.render_frame(cx);
            window
                .elements()
                .into_iter()
                .filter(|element| {
                    element.path().last().is_some_and(|id| {
                        matches!(id, ElementId::NamedChild(base, _) if **base == ElementId::Name("cap".into()))
                    })
                })
                .collect()
        })
    }

    /// How many caps carry a mark: the marks have no text to find them
    /// by.
    pub fn marked(&self, mark: deck::Mark) -> usize {
        self.cx.read(|cx| deck::marked(self.shell.read(cx), mark))
    }

    /// Press the control showing `text` (or, for a button with only an
    /// icon, named `text` by its tooltip). Fails when there is none.
    #[track_caller]
    pub fn press(&mut self, text: &str) {
        self.press_one(text, false);
    }

    /// [`press`](Self::press), for the last control showing `text`
    /// where several do: a dialog's own button, after one in its
    /// content that reads the same.
    #[track_caller]
    pub fn press_last(&mut self, text: &str) {
        self.press_one(text, true);
    }

    #[track_caller]
    fn press_one(&mut self, text: &str, last: bool) {
        // A control further down a dialog than fits is scrolled to, as
        // a person would.
        for _ in 0..20 {
            let showing = self.showing();
            let mut named = showing.iter().filter(|control| control.text == text);
            let target = if last {
                named.next_back()
            } else {
                named.next()
            };
            let Some(target) = target else {
                panic!(
                    "nothing to press shows {text:?}; the window shows {:#?}",
                    showing
                        .iter()
                        .map(|control| control.text.as_str())
                        .collect::<Vec<_>>()
                );
            };
            if target.visible {
                let at = target.center();
                self.click(at);
                return;
            }
            // The wheel turns over the dialog's body, where something of
            // it can be seen.
            let Some(dialog) = DIALOGS.iter().find(|dialog| within(&target.path, dialog)) else {
                panic!("{text:?} is drawn out of sight, and in no dialog to scroll");
            };
            let body = format!("{dialog}-body");
            let over = showing
                .iter()
                .find(|control| control.visible && within(&control.path, &body))
                .map(Control::center)
                .unwrap_or_else(|| panic!("nothing of {dialog}'s body is in sight to scroll"));
            let down = if target.bounds.origin.y > over.y {
                -200.0
            } else {
                200.0
            };
            self.in_window(|window, cx| {
                let modifiers = window.modifiers();
                window.dispatch_event(
                    ScrollEvent {
                        position: over,
                        delta: ScrollDelta::Pixels(point(px(0.0), px(down))),
                        modifiers,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
            });
            self.settle();
        }
        panic!("{text:?} could not be scrolled into sight");
    }

    /// Press the button on the toast, which says `label`. A toast
    /// stays within reach under a dialog's shade.
    #[track_caller]
    pub fn press_toast(&mut self, label: &str) {
        let drawn = self.drawn();
        let target = drawn
            .iter()
            .find(|control| within(&control.path, "toast") && control.text == label)
            .unwrap_or_else(|| panic!("no toast offers {label:?}"));
        self.click(target.center());
    }

    /// A press and release at `at`, as the pointer would make it.
    fn click(&mut self, at: Point<Pixels>) {
        self.in_window(|window, cx| {
            window.pointer_down(at, MouseButton::Left, cx);
            window.pointer_up(at, MouseButton::Left, cx);
        });
        self.settle();
    }

    /// Whether a press can reach the control showing `text`: it is
    /// there, and it takes presses.
    pub fn can_press(&mut self, text: &str) -> bool {
        self.can_press_one(text, false)
    }

    /// [`can_press`](Self::can_press), for the last control showing
    /// `text`.
    pub fn can_press_last(&mut self, text: &str) -> bool {
        self.can_press_one(text, true)
    }

    fn can_press_one(&mut self, text: &str, last: bool) -> bool {
        let showing = self.showing();
        let mut named = showing.iter().filter(|control| control.text == text);
        let target = if last {
            named.next_back()
        } else {
            named.next()
        };
        target.is_some_and(|control| control.enabled.unwrap_or(false))
    }

    /// Press Escape, as the window's own key or as a dialog's.
    pub fn escape(&mut self) {
        self.with_shell(|this, window, cx| this.escape(window, cx));
    }

    /// Open one of the header's popovers, as its button would.
    pub fn open_popover(&mut self, which: Popover) {
        if self.app(|app| app.popover) != Some(which) {
            self.deliver(Message::TogglePopover(which));
        }
    }

    /// The field whose hint is `hint`.
    #[track_caller]
    fn field(&self, hint: &str) -> Field {
        self.cx.read(|cx| {
            let fields = &self.shell.read(cx).fields;
            [
                &fields.profile,
                &fields.layer,
                &fields.app,
                &fields.query,
                &fields.picker,
                &fields.custom,
                &fields.note,
            ]
            .into_iter()
            .find(|field| field.hint == hint)
            .cloned()
            .unwrap_or_else(|| panic!("no field hints {hint:?}"))
        })
    }

    /// Type `text` into the field showing whose hint is `hint`, in
    /// place of what it holds: the field is given focus, what it holds
    /// selected, and the keys pressed.
    #[track_caller]
    pub fn type_into(&mut self, hint: &str, text: &str) {
        assert!(
            self.shows(hint),
            "no field hinting {hint:?} is showing; the window shows {:#?}",
            self.texts()
        );
        let field = self.field(hint);
        self.in_window(|window, cx| {
            window.render_frame(cx);
            field.state.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
            if text.is_empty() {
                window.press("backspace", cx);
            } else {
                window.input(text, cx);
            }
        });
        self.settle();
    }

    /// Press Enter in the field showing whose hint is `hint`.
    #[track_caller]
    pub fn submit(&mut self, hint: &str) {
        assert!(self.shows(hint), "no field hinting {hint:?} is showing");
        let field = self.field(hint);
        self.in_window(|window, cx| {
            field.state.update(cx, |state, cx| state.focus(window, cx));
            window.press("enter", cx);
        });
        self.settle();
    }

    /// Type `text` into the search field showing, in place of what it
    /// holds.
    #[track_caller]
    pub fn search(&mut self, text: &str) {
        let hint = self.search_hint();
        self.type_into(hint, text);
    }

    /// What the search field showing holds.
    #[track_caller]
    pub fn searched(&mut self) -> String {
        let hint = self.search_hint();
        let field = self.field(hint);
        self.cx.read(|cx| field.state.read(cx).value().to_string())
    }

    /// The hint of the search field showing: the picker's over the
    /// editor's.
    #[track_caller]
    fn search_hint(&mut self) -> &'static str {
        for hint in [super::picker::SEARCH_HINT, super::editor::SEARCH_HINT] {
            if self.shows(hint) {
                return hint;
            }
        }
        panic!("a search field is showing");
    }

    /// The window beside the main one titled `title`, if it is open.
    fn side_window(&self, title: &str) -> Option<AnyWindowHandle> {
        let handle = self.cx.read(|cx| {
            let shell = self.shell.read(cx);
            match title {
                side::LOG_TITLE => shell.log_window.as_ref().map(|beside| beside.handle),
                side::LIST_TITLE => shell.list_window.as_ref().map(|beside| beside.handle),
                _ => None,
            }
        })?;
        self.cx.windows().contains(&handle).then_some(handle)
    }

    /// Whether a window titled `title` is open beside the main one.
    pub fn has_window(&self, title: &str) -> bool {
        self.side_window(title).is_some()
    }

    /// How many windows are open, the main one included.
    pub fn open_windows(&self) -> usize {
        self.cx.windows().len()
    }

    /// Everything drawn in the window titled `title`.
    #[track_caller]
    fn drawn_in(&mut self, title: &str) -> Vec<Control> {
        let handle = self
            .side_window(title)
            .unwrap_or_else(|| panic!("no window titled {title:?} is open"));
        self.cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                drawn_in(window)
            })
            .expect("the side window is open")
    }

    /// Every text the window titled `title` shows.
    #[track_caller]
    pub fn texts_in(&mut self, title: &str) -> Vec<String> {
        self.drawn_in(title)
            .into_iter()
            .map(|control| control.text)
            .collect()
    }

    /// Fail unless the window titled `title` shows every one of
    /// `texts`.
    #[track_caller]
    pub fn expect_shown_in(&mut self, title: &str, texts: &[&str]) {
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
    pub fn press_in(&mut self, title: &str, text: &str) {
        let drawn = self.drawn_in(title);
        let target = drawn
            .iter()
            .find(|control| control.text == text && control.enabled.is_some())
            .unwrap_or_else(|| {
                panic!(
                    "no button says {text:?} in {title:?}, which shows {:#?}",
                    drawn
                        .iter()
                        .map(|control| control.text.as_str())
                        .collect::<Vec<_>>()
                )
            });
        let at = target.center();
        let handle = self.side_window(title).expect("the window was just read");
        let _ = self.cx.update_window(handle, |_, window, cx| {
            window.pointer_down(at, MouseButton::Left, cx);
            window.pointer_up(at, MouseButton::Left, cx);
        });
        self.settle();
    }

    /// Scroll the window titled `title` by `down` pixels (negative to
    /// scroll back) over the control showing `over`, as a mouse wheel
    /// does, and draw it.
    #[track_caller]
    pub fn scroll_in(&mut self, title: &str, over: &str, down: f32) {
        let drawn = self.drawn_in(title);
        let at = drawn
            .iter()
            .find(|control| control.text == over)
            .unwrap_or_else(|| panic!("{title:?} shows no {over:?}"))
            .center();
        let handle = self.side_window(title).expect("the window was just read");
        let _ = self.cx.update_window(handle, |_, window, cx| {
            let modifiers = window.modifiers();
            window.dispatch_event(
                ScrollEvent {
                    position: at,
                    delta: ScrollDelta::Pixels(point(px(0.0), px(-down))),
                    modifiers,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
        });
        // The test platform has no frame loop: draw the frame the
        // scroll asked for, and run what waited on it.
        let _ = self.cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.simulate_next_frame(cx);
        });
        self.settle();
    }

    /// Send `message` to the shell from inside the window titled
    /// `title`, as a press on one of its controls does: while that
    /// window is busy handling the press.
    #[track_caller]
    pub fn send_from_window(&mut self, title: &str, message: Message) {
        let handle = self
            .side_window(title)
            .unwrap_or_else(|| panic!("no window titled {title:?} is open"));
        let shell = self.shell.clone();
        let main = self.window.into();
        let _ = self.cx.update_window(handle, |_, _, cx| {
            Shell::send(&shell, main, message, cx);
        });
        self.settle();
    }

    /// Close the window titled `title`, as the desktop does when its
    /// close button is pressed.
    #[track_caller]
    pub fn close_window(&mut self, title: &str) {
        let handle = self
            .side_window(title)
            .unwrap_or_else(|| panic!("no window titled {title:?} is open"));
        let _ = self
            .cx
            .update_window(handle, |_, window, _| window.remove_window());
        self.settle();
    }
}

impl Drop for Driver<'_> {
    fn drop(&mut self) {
        let _ = self
            .cx
            .update_window(self.window.into(), |_, window, _| window.remove_window());
        self.cx.run_until_parked();
    }
}

/// Whether `path` runs through the element named `id`.
fn within(path: &[ElementId], id: &str) -> bool {
    path.iter()
        .any(|step| matches!(step, ElementId::Name(name) if name.as_ref() == id))
}

/// Everything drawn in `window`, top to bottom: its texts, then the
/// controls that answer to a name of their own (a button's label, a
/// field's hint).
fn drawn_in(window: &Window) -> Vec<Control> {
    let mut drawn: Vec<Control> = test_support::texts(window)
        .iter()
        .map(|text: &TextSnapshot| Control {
            text: text.text().to_string(),
            bounds: text.bounds(),
            enabled: None,
            visible: text.visible(),
            path: text.path().to_vec(),
        })
        .collect();
    drawn.extend(window.elements().iter().filter_map(|element| {
        let label = element.label()?;
        // A field answers to its hint; it takes typing, not presses.
        let enabled = element
            .placeholder()
            .is_none()
            .then(|| element.disabled() != Some(true));
        Some(Control {
            text: label.to_string(),
            bounds: element.bounds(),
            enabled,
            visible: element.visible(),
            path: element.path().to_vec(),
        })
    }));
    drawn.retain(|control| !control.text.is_empty());
    drawn.sort_by(|a, b| {
        (a.bounds.origin.y, a.bounds.origin.x)
            .partial_cmp(&(b.bounds.origin.y, b.bounds.origin.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    drawn
}
