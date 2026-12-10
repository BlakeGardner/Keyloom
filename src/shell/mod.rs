//! Keyloom drawn with GPUI and GPUI Kit: the window system's side of
//! [`Keyloom`].
//!
//! [`Keyloom`] holds the state and decides what a message changes. This
//! hosts it in a GPUI view: messages go to [`Keyloom::update`] through
//! [`Shell::deliver`], what they ask for ([`Effects`]) is done in GPUI's
//! terms, and the window is drawn from the state afresh on every frame
//! ([`Render`]). Settings are kept in a file of Keyloom's own
//! ([`crate::file_store`]).

mod deck;
mod editor;
mod header;
mod host;
mod icons;
mod overlay;
mod picker;
mod remaps;
#[cfg(test)]
mod screenshots;
mod setup;
mod shortcuts;
mod side;
mod tester;
#[cfg(test)]
pub mod testing;
mod theme;
mod toolbar;
mod widgets;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use futures::StreamExt;
use futures::channel::mpsc;
use futures::stream::Stream;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Sizable, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, ClipboardItem, Context, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, ScrollDelta, ScrollEvent,
    Styled, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations,
    WindowOptions, div, px, size,
};
use tokio::runtime::Runtime;

use crate::app::{
    App as Keyloom, Effect, Effects, MIN_WINDOW_SIZE, Message, NameField, SideWindow, View,
    WINDOW_SIZE, WindowAction, WindowSize, log_stream, monitor_stream, service_stream,
    window_list_stream,
};
use crate::config::APP_ID;
use crate::zoom::{Step, Wheel};

/// The space around the deck inside the window, on each side.
const DECK_PADDING: f32 = 24.0;

/// Run Keyloom as a GPUI application, until its window closes.
pub fn run() -> ExitCode {
    let runtime = match Runtime::new() {
        Ok(runtime) => Arc::new(runtime),
        Err(error) => {
            eprintln!("keyloom: could not start the background runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    let (app, starting) = Keyloom::new(host::host());
    let init = Init {
        app,
        starting,
        watch: true,
        runs: Runs::Performed,
        runtime,
        quits_on_close: true,
    };
    gpui_kit::application()
        .with_assets(icons::Assets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            theme::apply(gpui_kit::component::theme::ThemeMode::Dark, cx);
            let bounds = Bounds::centered(
                None,
                size(px(WINDOW_SIZE.width), px(WINDOW_SIZE.height)),
                cx,
            );
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(
                        px(MIN_WINDOW_SIZE.width),
                        px(MIN_WINDOW_SIZE.height),
                    )),
                    app_id: Some(APP_ID.to_owned()),
                    window_decorations: Some(WindowDecorations::Client),
                    window_background: WindowBackgroundAppearance::Transparent,
                    ..TitleBar::window_options()
                },
                cx,
                move |window, cx| cx.new(|cx| Shell::new(init, window, cx)),
            )
            .detach();
            cx.activate(true);
        });
    ExitCode::SUCCESS
}

/// What the shell starts from.
pub struct Init {
    pub app: Keyloom,
    /// What starting the application asked for.
    pub starting: Effects,
    /// Whether to follow the keyboards and the remapping service. A
    /// test does not: they are the machine's own.
    pub watch: bool,
    /// What becomes of the work the application asks to have run.
    pub runs: Runs,
    /// Where that work, and the watchers, run: the application's
    /// futures are tokio's.
    pub runtime: Arc<Runtime>,
    /// Whether the application ends with the window; a test's does not.
    pub quits_on_close: bool,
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
    #[cfg(test)]
    Dropped,
}

/// A stream being followed in the background, and what ends it: the
/// stream runs on tokio and its messages are handed to the shell on
/// GPUI's thread, until the stream ends or this is dropped.
struct Following {
    task: tokio::task::AbortHandle,
    _delivery: gpui_kit::Task<()>,
}

impl Following {
    fn start(
        stream: impl Stream<Item = Message> + Send + 'static,
        runtime: &Runtime,
        window: &Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let (sender, mut receiver) = mpsc::unbounded::<Message>();
        let task = runtime.spawn(async move {
            let mut stream = std::pin::pin!(stream);
            while let Some(message) = stream.next().await {
                if sender.unbounded_send(message).is_err() {
                    break;
                }
            }
        });
        let delivery = cx.spawn_in(window, async move |this, cx| {
            while let Some(message) = receiver.next().await {
                let delivered =
                    this.update_in(cx, |this, window, cx| this.deliver(message, window, cx));
                if delivered.is_err() {
                    break;
                }
            }
        });
        Self {
            task: task.abort_handle(),
            _delivery: delivery,
        }
    }
}

impl Drop for Following {
    fn drop(&mut self) {
        self.task.abort();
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

/// A text field of the interface and what it has sent.
#[derive(Clone)]
pub struct Field {
    pub state: Entity<InputState>,
    /// What the field shows while empty, which is how a test names it.
    #[cfg(test)]
    pub hint: &'static str,
    typing: Typing,
}

impl Field {
    /// A field sending `typed` as it is typed in and `commit` on Enter.
    fn new(
        hint: &'static str,
        typed: fn(String) -> Message,
        commit: Option<Message>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let state = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let typing = Typing::default();
        let sent = typing.clone();
        cx.subscribe_in(
            &state,
            window,
            move |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = state.read(cx).value().to_string();
                    sent.sent(&text);
                    this.deliver(typed(text), window, cx);
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(commit) = &commit {
                        this.deliver(commit.clone(), window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {}
            },
        )
        .detach();
        Self {
            state,
            #[cfg(test)]
            hint,
            typing,
        }
    }

    /// Put `held`, what the application holds, into the field, unless
    /// it is the field's own doing.
    fn show(&self, held: &str, window: &mut Window, cx: &mut App) {
        if self.typing.echoed(held) || self.state.read(cx).value() == held {
            return;
        }
        let held = held.to_owned();
        self.state
            .update(cx, |state, cx| state.set_value(held, window, cx));
    }

    /// Put the cursor in the field, with what it holds selected, ready
    /// to be typed over.
    fn edit(&self, window: &mut Window, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
    }
}

/// The text fields of the interface. Each lives for the window, shown
/// where the state calls for it.
pub struct Fields {
    pub profile: Field,
    pub layer: Field,
    pub app: Field,
    /// The key editor's search.
    pub query: Field,
    /// The application picker's search, and its custom name.
    pub picker: Field,
    pub custom: Field,
    /// The note of the shortcut being edited.
    pub note: Field,
}

impl Fields {
    fn new(window: &mut Window, cx: &mut Context<Shell>) -> Self {
        Self {
            profile: Field::new(
                "Profile name",
                Message::RenameInput,
                Some(Message::RenameCommit),
                window,
                cx,
            ),
            layer: Field::new(
                "Layer name",
                Message::RenameLayerInput,
                Some(Message::RenameLayerCommit),
                window,
                cx,
            ),
            app: Field::new(
                "Application name",
                Message::RenameAppInput,
                Some(Message::RenameAppCommit),
                window,
                cx,
            ),
            query: Field::new(editor::SEARCH_HINT, Message::Query, None, window, cx),
            picker: Field::new(picker::SEARCH_HINT, Message::PickerQuery, None, window, cx),
            custom: Field::new(
                picker::CUSTOM_HINT,
                Message::PickerCustom,
                Some(Message::PickerAddCustom),
                window,
                cx,
            ),
            note: Field::new(shortcuts::NOTE_HINT, Message::RuleNote, None, window, cx),
        }
    }
}

/// A window beside the main one, while it is open: its handle, and
/// the view drawn in it.
pub struct Beside<V> {
    pub handle: AnyWindowHandle,
    /// The window's view, which the window alone keeps: when the window
    /// goes, the view goes with it and tells the application so.
    pub view: WeakEntity<V>,
}

/// The window: the application, and GPUI's side of it.
pub struct Shell {
    pub app: Keyloom,
    runs: Runs,
    watch: bool,
    runtime: Arc<Runtime>,
    /// Whether the application ends with this window; a test's does not.
    quits_on_close: bool,
    /// This window, for a message sent from beside it.
    main: AnyWindowHandle,
    /// The remapping log's window, while it is open.
    pub log_window: Option<Beside<side::LogView>>,
    /// The window list's window, while it is open.
    pub list_window: Option<Beside<side::ListView>>,
    /// A side window being opened, which takes a turn of the loop.
    opening: Option<SideWindow>,
    /// Keyboard focus while no field has it: Escape and the zoom keys.
    focus: FocusHandle,
    /// Ctrl+scroll over the deck, gathered into zoom steps.
    wheel: Wheel,
    pub fields: Fields,
    /// The keyboards and the remapping service being followed.
    _watching: Vec<Following>,
    /// The journal being read for the log, by the attempt it is.
    reading_log: Option<(u64, Following)>,
    /// xremap being asked for the open windows.
    listing_windows: Option<Following>,
}

impl Shell {
    pub fn new(init: Init, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Init {
            mut app,
            starting,
            watch,
            runs,
            runtime,
            quits_on_close,
        } = init;
        app.set_deck_margin(2.0 * (DECK_PADDING + deck::CASE_INSET));
        let _ = app.update(Message::WindowResized(viewport(window)));

        theme::apply(theme::mode_for(window.appearance()), cx);
        cx.observe_window_appearance(window, |_, window, cx| {
            theme::apply(theme::mode_for(window.appearance()), cx);
        })
        .detach();
        cx.observe_window_bounds(window, |this, window, cx| {
            let size = viewport(window);
            if this.app.window_size() != size {
                this.deliver(Message::WindowResized(size), window, cx);
            }
        })
        .detach();
        // The side windows go with the main one, and so does the
        // application when it is not a test's.
        cx.on_release(|this: &mut Self, cx| {
            for beside in [
                this.log_window.take().map(|beside| beside.handle),
                this.list_window.take().map(|beside| beside.handle),
            ]
            .into_iter()
            .flatten()
            {
                let _ = beside.update(cx, |_, window, _| window.remove_window());
            }
            if this.quits_on_close {
                cx.quit();
            }
        })
        .detach();

        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let fields = Fields::new(window, cx);
        let watching = if watch {
            let events = futures::stream::select(monitor_stream(), service_stream());
            vec![Following::start(events, &runtime, window, cx)]
        } else {
            Vec::new()
        };
        let mut shell = Self {
            app,
            runs,
            watch,
            runtime,
            quits_on_close,
            main: window.window_handle(),
            log_window: None,
            list_window: None,
            opening: None,
            focus,
            wheel: Wheel::default(),
            fields,
            _watching: watching,
            reading_log: None,
            listing_windows: None,
        };
        shell.settle(window, cx);
        shell.perform(starting, window, cx);
        shell
    }

    /// Give the application a message, do what it asks for, and draw
    /// the state it left.
    pub fn deliver(&mut self, message: Message, window: &mut Window, cx: &mut Context<Self>) {
        let effects = self.app.update(message);
        self.settle(window, cx);
        self.perform(effects, window, cx);
        cx.notify();
    }

    /// Give the shell in the main window a message from a window beside
    /// it, or from anywhere else that has only the application.
    pub fn send(shell: &Entity<Self>, main: AnyWindowHandle, message: Message, cx: &mut App) {
        let shell = shell.clone();
        let _ = main.update(cx, move |_, window, cx| {
            shell.update(cx, |this, cx| this.deliver(message, window, cx));
        });
    }

    /// Escape: the application dismisses its topmost surface.
    pub fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let effects = self.app.escape();
        self.settle(window, cx);
        self.perform(effects, window, cx);
        cx.notify();
    }

    /// Bring GPUI's own state in line with the application's: what the
    /// fields show, and what is followed in the background.
    fn settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = &self.app;
        let fields = &self.fields;
        let held: [(&Field, Option<&str>); 7] = [
            (&fields.profile, app.rename.as_deref()),
            (&fields.layer, app.rename_layer.as_deref()),
            (&fields.app, app.rename_app.as_deref()),
            (&fields.query, Some(app.query.as_str())),
            (
                &fields.picker,
                app.picker.as_ref().map(|picker| picker.query.as_str()),
            ),
            (
                &fields.custom,
                app.picker.as_ref().map(|picker| picker.custom.as_str()),
            ),
            (&fields.note, app.rule_note()),
        ];
        for (field, held) in held {
            if let Some(held) = held {
                field.show(held, window, cx);
            }
        }

        // What the side windows show is followed only while they are
        // open, and only by a window on a machine of its own.
        match self.app.log.as_ref().filter(|_| self.watch) {
            // Another attempt is another reading: journalctl starts
            // afresh.
            Some(log) => {
                if self.reading_log.as_ref().map(|(attempt, _)| *attempt) != Some(log.attempt) {
                    let following =
                        Following::start(log_stream(&log.attempt), &self.runtime, window, cx);
                    self.reading_log = Some((log.attempt, following));
                }
            }
            None => self.reading_log = None,
        }
        if self.app.window_list.is_some() && self.watch {
            if self.listing_windows.is_none() {
                self.listing_windows = Some(Following::start(
                    window_list_stream(),
                    &self.runtime,
                    window,
                    cx,
                ));
            }
        } else {
            self.listing_windows = None;
        }

        // A side window goes when the application no longer has it,
        // however that came about: closed from its own title bar, or
        // by the application. It is removed once this update is done:
        // a press in that window is still being handled, and a window
        // busy with a press cannot be removed from outside it.
        let gone = [
            self.app
                .log
                .is_none()
                .then(|| self.log_window.take())
                .flatten()
                .map(|beside| beside.handle),
            self.app
                .window_list
                .is_none()
                .then(|| self.list_window.take())
                .flatten()
                .map(|beside| beside.handle),
        ];
        for handle in gone.into_iter().flatten() {
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    /// Open the side window `which`, or bring it forward if it is open.
    fn show_side(&mut self, which: SideWindow, action: WindowAction, cx: &mut Context<Self>) {
        let open = match which {
            SideWindow::Log => self.log_window.as_ref().map(|beside| beside.handle),
            SideWindow::WindowList => self.list_window.as_ref().map(|beside| beside.handle),
        };
        if let Some(handle) = open {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
            return;
        }
        if action == WindowAction::Focus || self.opening == Some(which) {
            return;
        }
        self.opening = Some(which);
        let shell = cx.entity();
        let main = self.main;
        match which {
            SideWindow::Log => {
                let options = side::options(side::LOG_TITLE, 820.0, 560.0, cx);
                let opened = gpui_kit::open_window(options, cx, move |_, cx| {
                    cx.new(|cx| side::LogView::new(shell, main, cx))
                });
                cx.spawn(async move |this, cx| {
                    let opened = opened.await.ok();
                    let _ = this.update(cx, |this, cx| {
                        this.opening = None;
                        if let Some((handle, view)) = opened {
                            this.log_window = Some(Beside {
                                handle,
                                view: view.downgrade(),
                            });
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            SideWindow::WindowList => {
                let options = side::options(side::LIST_TITLE, 760.0, 480.0, cx);
                let opened = gpui_kit::open_window(options, cx, move |_, cx| {
                    cx.new(|cx| side::ListView::new(shell, main, cx))
                });
                cx.spawn(async move |this, cx| {
                    let opened = opened.await.ok();
                    let _ = this.update(cx, |this, cx| {
                        this.opening = None;
                        if let Some((handle, view)) = opened {
                            this.list_window = Some(Beside {
                                handle,
                                view: view.downgrade(),
                            });
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }
    }

    /// Do what handling a message asked for, in GPUI's terms.
    fn perform(&mut self, effects: Effects, window: &mut Window, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Effect::Run(future) => match self.runs {
                    Runs::Performed => self.run(future, window, cx),
                    #[cfg(test)]
                    Runs::Dropped => drop(future),
                },
                Effect::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                Effect::Edit(field) => {
                    let field = match field {
                        NameField::Profile => &self.fields.profile,
                        NameField::Layer => &self.fields.layer,
                        NameField::App => &self.fields.app,
                    };
                    field.edit(window, cx);
                }
                Effect::ScrollLogToEnd => {
                    if let Some(beside) = &self.log_window {
                        let _ = beside.view.update(cx, |view, cx| view.jump_to_end(cx));
                    }
                }
                Effect::Window(which, action) => self.show_side(which, action, cx),
            }
        }
    }

    /// Run `future` on tokio and hand its message back to the
    /// application on GPUI's thread.
    fn run(
        &self,
        future: Pin<Box<dyn Future<Output = Message> + Send>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = self.runtime.spawn(future);
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(message) = outcome.await {
                let _ = this.update_in(cx, |this, window, cx| this.deliver(message, window, cx));
            }
        })
        .detach();
    }

    /// The window's own keys: Escape, and the zoom shortcuts. A focused
    /// text field has taken the keys it wants before they reach here.
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control;
        if key == "escape" {
            self.escape(window, cx);
        } else if ctrl && let Some(step) = zoom_key(key) {
            self.deliver(Message::Zoom(step), window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// Ctrl+scroll over the deck zooms it. Plain scrolling is left to
    /// the scroller around it.
    fn scroll_wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !event.modifiers.control {
            self.wheel.rest();
            return;
        }
        // A wheel reports notches and a touchpad pixels, a few dozen
        // at most; scrolling up is positive.
        let notches = match event.delta {
            ScrollDelta::Lines(lines) => lines.y,
            ScrollDelta::Pixels(pixels) => f32::from(pixels.y) / Wheel::PIXELS_PER_NOTCH,
        };
        for step in self.wheel.turn(notches) {
            self.deliver(Message::Zoom(step), window, cx);
        }
        cx.stop_propagation();
    }

    /// While the sheet moves, tell the application the time that
    /// passed once this frame is drawn; that asks for the next.
    fn animate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let moving = self.app.sheet_visible()
            && (self.app.sheet_progress() < 1.0 || self.app.sheet_closes_in().is_some());
        if moving {
            cx.defer_in(window, |this, window, cx| {
                this.deliver(Message::SheetAnimate, window, cx);
            });
        }
    }

    /// What fills the window under the header: the toolbar and the deck
    /// (with the tester's panels above it), or the shortcuts page.
    fn content(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        match self.app.view {
            View::Keyboard => vec![
                toolbar::render(self, cx).into_any_element(),
                self.deck_page(cx).into_any_element(),
            ],
            View::Tester => vec![
                toolbar::render(self, cx).into_any_element(),
                tester::render(self, cx).into_any_element(),
                self.deck_page(cx).into_any_element(),
            ],
            View::Shortcuts => vec![shortcuts::render(self, cx).into_any_element()],
        }
    }

    /// The dialogs over the window, lowest first: the remaps list and
    /// the editors over the deck, the picker over them, then setup and
    /// its undoing, About, and on top of everything a question.
    fn overlays(&self, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let app = &self.app;
        let keyboard = app.view == View::Keyboard;
        let sheet = app.sheet_visible() && app.sheet_progress() > 0.0;
        let mut overlays = Vec::with_capacity(6);
        if keyboard {
            overlays.extend(remaps::render(self, cx));
        }
        if sheet && keyboard {
            overlays.extend(editor::render(self, cx));
        }
        if sheet && app.view == View::Shortcuts {
            overlays.extend(shortcuts::rule_editor(self, cx));
        }
        overlays.extend(picker::render(self, cx));
        overlays.extend(overlay::choosing_key(self, cx));
        overlays.extend(setup::render(self, cx));
        overlays.extend(setup::removal(self, cx));
        overlays.extend(overlay::about(self, cx));
        overlays.extend(overlay::confirmation(self, cx));
        overlays
    }

    /// The deck's page: the deck in a scroller, centered while it fits,
    /// and under it how to begin or the way to the remaps list.
    fn deck_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app = &self.app;
        let colors = cx.theme().colors;
        let keyboard = app.view == View::Keyboard;
        let getting_started =
            keyboard && app.layer.is_none() && app.selected.is_none() && app.maps().is_empty();
        let view_remaps =
            keyboard && app.layer.is_none() && app.selected.is_none() && !app.maps().is_empty();
        let remaps_label = format!("View remaps · {}", app.maps().len());
        div()
            .id("deck-scroll")
            .flex_1()
            .min_h_0()
            .overflow_scrollbar()
            .child(
                v_flex()
                    .min_w_full()
                    .min_h_full()
                    .items_center()
                    .justify_center()
                    .gap(px(20.0))
                    .p(px(DECK_PADDING))
                    .on_scroll(cx.listener(Self::scroll_wheel))
                    .child({
                        let palette = widgets::palette(cx);
                        deck::case(deck::render(self, cx).into_any_element(), &palette)
                    })
                    .when(getting_started, |page| {
                        page.child(
                            widgets::muted(
                                "No mappings in this profile yet. Click a key above to choose \
                                 its new action.",
                                cx,
                            )
                            .text_center(),
                        )
                    })
                    .when(view_remaps, |page| {
                        page.child(
                            h_flex().w_full().justify_end().child(
                                widgets::control("view-remaps", cx)
                                    .icon(icons::icon(gpui_kit::assets::IconName::List))
                                    .label(remaps_label)
                                    .child(div().text_color(colors.muted_foreground).child(
                                        icons::icon(gpui_kit::assets::IconName::ChevronRight),
                                    ))
                                    .on_click(widgets::sends(cx, Message::OpenRemaps)),
                            ),
                        )
                    }),
            )
            .text_color(colors.foreground)
    }

    /// The toast, with the one thing it offers: the log, when it
    /// reports a failure of the service, or else taking back what was
    /// just done.
    fn toast(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let app = &self.app;
        let toast = app.toast.as_ref()?;
        let offer = if toast.offers_log {
            Some(("Show log", Message::OpenLog))
        } else if app.undo.is_some() && app.view != View::Tester {
            Some(("Undo", Message::Undo))
        } else {
            None
        };
        let colors = cx.theme().colors;
        let sub = toast.sub.clone();
        Some(
            div()
                .absolute()
                .bottom(px(18.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    h_flex()
                        .id("toast")
                        .items_center()
                        .gap(px(12.0))
                        .pl(px(16.0))
                        .pr(px(8.0))
                        .py(px(8.0))
                        .rounded_full()
                        .bg(colors.popover)
                        .border_1()
                        .border_color(colors.border)
                        .shadow_lg()
                        .child(widgets::body(toast.text.clone()))
                        .when(!sub.is_empty(), |toast| {
                            toast.child(widgets::muted(sub, cx))
                        })
                        .children(offer.map(|(label, message)| {
                            Button::new("toast-action")
                                .ghost()
                                .small()
                                .label(label)
                                .on_click(widgets::sends(cx, message))
                        })),
                ),
        )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.animate(window, cx);
        let colors = cx.theme().colors;
        // The window's frame, shadow, and rounded corners are the
        // kit's: its root draws them around this.
        v_flex()
            .id("keyloom")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .relative()
            .size_full()
            .bg(colors.background)
            .text_color(colors.foreground)
            .text_size(px(13.0))
            .child(header::render(self, cx))
            .children(self.content(cx))
            .children(self.overlays(cx))
            .children(self.toast(cx))
    }
}

/// The window's size, in logical pixels, as the application counts it.
fn viewport(window: &Window) -> WindowSize {
    let size = window.viewport_size();
    WindowSize::new(f32::from(size.width), f32::from(size.height))
}

/// The zoom step a key pressed with Ctrl asks for: + or = zooms in, −
/// out, and 0 fits the deck to the window again.
fn zoom_key(key: &str) -> Option<Step> {
    match key {
        "=" | "+" => Some(Step::In),
        "-" | "_" => Some(Step::Out),
        "0" => Some(Step::Reset),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::testing::Driver;
    use super::*;

    use super::deck::Mark;
    use crate::model;

    #[gpui_kit::test]
    fn the_deck_draws_the_keyboard_shown(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        let keys = driver.app(|app| app.deck().len());
        assert_eq!(driver.caps().len(), keys);
        driver.expect_shown(&["Esc", "Caps", "Enter"]);
    }

    #[gpui_kit::test]
    fn pressing_a_cap_selects_its_key(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Caps");

        assert_eq!(driver.app(|app| app.selected), Some("CapsLock"));
        // Under the editor this opens, the cap is marked.
        assert_eq!(
            driver.marked(Mark::Selected),
            1,
            "one cap is drawn as selected"
        );
    }

    #[gpui_kit::test]
    fn a_remapped_key_shows_what_it_sends(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        driver.wait_for(|driver| driver.app(|app| app.selected.is_none()));

        // The cap's own legend, small, above what the key now sends.
        driver.expect_shown(&["Caps", model::short("Escape")]);
        assert_eq!(driver.marked(Mark::Mapped), 1);
    }

    /// What a message asks to have run is run, and comes back as a
    /// message. Tests drop such work, since it acts on the machine;
    /// this one lets it run, and so asks for nothing but a page to be
    /// opened by a browser that is not there.
    #[gpui_kit::test]
    fn what_a_message_asks_to_run_is_run_and_answered(cx: &mut TestAppContext) {
        let mut driver = Driver::running_what_is_asked(cx);

        driver.deliver(Message::OpenUrl("https://example.invalid/"));
        driver.wait_for(|driver| driver.app(|app| app.toast.is_some()));

        let toast = driver.app(|app| app.toast.as_ref().map(|toast| toast.text.clone()));
        assert_eq!(toast.as_deref(), Some("Could not open a browser"));
        // And the window says so: the toast, then the application's
        // note on it.
        driver.expect_shown(&["Could not open a browser"]);
    }

    /// What is set up in one session is there in the next: the remaps,
    /// how the deck is drawn, and that setup was put off.
    #[gpui_kit::test]
    fn settings_are_kept_between_sessions(cx: &mut TestAppContext) {
        let dir = crate::testing::TempDir::new("shell-settings");
        {
            let mut driver = Driver::start_keeping_settings(cx, dir.path());
            // A first launch walks through setup.
            driver.expect_shown(&["Your keyboard, the way you want it"]);
            driver.press("Set up later");
            driver.press("Caps");
            driver.press("Escape");
            driver.press("Done");
            driver.wait_for(|driver| driver.app(|app| app.selected.is_none()));
            driver.press("Main Menu");
            driver.press("Zoom in");
            driver.escape();
            let size = driver.app(|app| app.size_label());
            driver.press(&size);
            driver.press("60%");
        }

        let mut driver = Driver::start_keeping_settings(cx, dir.path());

        assert!(
            driver.app(|app| app.setup.is_none()),
            "setup waits in the menu now"
        );
        let tap = driver.app(|app| {
            app.mapping("CapsLock")
                .and_then(|mapping| mapping.tap.clone())
        });
        assert_eq!(tap.as_deref(), Some("Escape"));
        assert_ne!(driver.app(|app| app.zoom.label()), "Fit");
        assert_eq!(driver.app(|app| app.form), crate::keyboard::FORM_SIXTY);
        driver.expect_shown(&[model::short("Escape"), "60% · ANSI", "View remaps · 1"]);
    }

    /// A window that keeps no settings starts afresh every time.
    #[gpui_kit::test]
    fn without_a_store_nothing_is_kept(cx: &mut TestAppContext) {
        {
            let mut driver = Driver::start(cx);
            driver.press("Caps");
            driver.press("Escape");
        }

        assert!(Driver::start(cx).app(|app| app.maps().is_empty()));
    }

    /// Otherwise a test runs none of it: pausing remapping asks for
    /// the service to be stopped, and nothing stops it.
    #[gpui_kit::test]
    fn a_test_runs_none_of_what_is_asked(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);

        driver.deliver(Message::OpenUrl("https://example.invalid/"));
        std::thread::sleep(std::time::Duration::from_millis(50));
        driver.settle();

        assert!(driver.app(|app| app.toast.is_none()), "no answer ever came");
    }

    #[gpui_kit::test]
    fn a_narrower_window_shrinks_a_fitted_deck(cx: &mut TestAppContext) {
        let mut driver = Driver::start(cx);
        let width = |driver: &mut Driver| {
            driver
                .caps()
                .first()
                .map_or(px(0.0), |cap| cap.bounds().size.width)
        };
        let before = width(&mut driver);

        driver.deliver(Message::WindowResized(WindowSize::new(700.0, 500.0)));

        let after = width(&mut driver);
        assert!(after < before, "caps went from {before:?} to {after:?}");
    }

    #[test]
    fn zoom_keys_are_read_as_the_layout_types_them() {
        assert_eq!(zoom_key("="), Some(Step::In));
        assert_eq!(zoom_key("+"), Some(Step::In));
        assert_eq!(zoom_key("-"), Some(Step::Out));
        assert_eq!(zoom_key("0"), Some(Step::Reset));
        assert_eq!(zoom_key("a"), None);
    }

    #[test]
    fn what_a_field_sent_is_not_written_back_to_it() {
        let typing = Typing::default();
        typing.sent("W");
        typing.sent("Wo");
        assert!(typing.echoed("W"), "the first letter came from the field");
        assert!(typing.echoed("Wo"));
        assert!(!typing.echoed("Work"), "a name set some other way is shown");
    }
}
