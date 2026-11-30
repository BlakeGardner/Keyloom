//! The spike's one screen: a header with the size picker and the zoom
//! stepper, the deck of key caps, and a line saying what is remapped.
//!
//! The shape is Keyloom's own: a model, a message enum, and an `update`
//! that changes the model. What differs is the view. iced rebuilds it
//! from the model on every change; here the widgets are built once and
//! then told what changed (`#[watch]` for the simple cases,
//! [`Screen::refresh_caps`] and [`Screen::rebuild_deck`] by hand).

use std::collections::BTreeMap;

use relm4::adw::{self, prelude::*};
use relm4::gtk::{self, gdk, glib};
use relm4::prelude::*;

use crate::editor;
use crate::keyboard::FORM_FACTORS;
use crate::style;
use crate::ui::model::{self, KeyCap, UNIT};

/// The deck's zoom levels, as percentages of its natural size.
pub const LEVELS: [u16; 11] = [50, 60, 70, 80, 90, 100, 110, 125, 150, 175, 200];

/// The level the deck opens at: 100%.
const NATURAL: usize = 5;

/// The space between two caps at 100%, in pixels.
const GAP: f32 = 5.0;

/// A move through the zoom levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    In,
    Out,
    Reset,
}

/// Everything that can happen on the screen.
#[derive(Debug)]
pub enum Msg {
    /// The size picker chose a form factor.
    Form(usize),
    /// The stepper, or Ctrl+scroll over the deck.
    Zoom(Step),
    /// A cap was pressed: open its editor.
    Edit(&'static str),
    /// The editor chose what a key sends; `None` puts it back.
    Remap(&'static str, Option<String>),
    /// The editor went away.
    EditorClosed,
    /// The toast's Undo.
    Undo,
    /// The desktop switched between light and dark.
    AppearanceChanged,
}

/// The widgets of one cap that change with the model.
struct CapWidgets {
    cap: &'static KeyCap,
    button: gtk::Button,
    /// The printed legend, shown small above a remapped key's action.
    original: gtk::Label,
    main: gtk::Label,
}

pub struct Screen {
    form: usize,
    level: usize,
    /// What each remapped key sends, by key code.
    maps: BTreeMap<&'static str, String>,
    /// The key whose editor is open.
    selected: Option<&'static str>,
    /// The last remap's key and what it sent before.
    undo: Option<(&'static str, Option<String>)>,
    deck: gtk::Fixed,
    caps: Vec<CapWidgets>,
    toasts: adw::ToastOverlay,
    theme_css: gtk::CssProvider,
    zoom_css: gtk::CssProvider,
    /// The watch on the desktop's appearance. It is on an object that
    /// outlives the screen, so the screen has to take it off again.
    appearance: Option<glib::SignalHandlerId>,
}

impl Screen {
    fn scale(&self) -> f32 {
        f32::from(LEVELS[self.level]) / 100.0
    }

    /// The line under the deck.
    fn summary(&self) -> String {
        match self.maps.len() {
            0 => "No keys remapped".to_owned(),
            1 => "1 key remapped".to_owned(),
            count => format!("{count} keys remapped"),
        }
    }

    /// Replace every cap: the form factor or the zoom changed, so
    /// their number, positions, or sizes did.
    fn rebuild_deck(&mut self, sender: &ComponentSender<Self>) {
        while let Some(child) = self.deck.first_child() {
            self.deck.remove(&child);
        }
        let keys = model::deck(self.form, false);
        let scale = self.scale();
        // Sizes are a few hundred pixels: the casts cannot overflow.
        let px = |value: f32| (value * scale).round() as i32;
        let (width, height) = model::deck_size(keys);
        self.deck.set_size_request(px(width), px(height));
        self.zoom_css.load_from_string(&style::zoom(scale));

        self.caps = keys
            .iter()
            .map(|cap| {
                let original = legend("cap-orig");
                let main = legend("cap-main");
                let legends = gtk::Box::new(gtk::Orientation::Vertical, 0);
                legends.set_valign(gtk::Align::Center);
                legends.append(&original);
                legends.append(&main);

                let button = gtk::Button::builder()
                    .child(&legends)
                    .css_classes(["cap"])
                    .tooltip_text(model::key_name(cap.code))
                    .width_request(px(cap.w * UNIT - GAP))
                    .height_request(px(cap.h * UNIT - GAP))
                    .build();
                let code = cap.code;
                let pressed = sender.clone();
                button.connect_clicked(move |_| pressed.input(Msg::Edit(code)));
                self.deck.put(
                    &button,
                    f64::from(px(cap.gx + cap.x * UNIT)),
                    f64::from(px(cap.y * UNIT)),
                );
                CapWidgets {
                    cap,
                    button,
                    original,
                    main,
                }
            })
            .collect();
        self.refresh_caps();
    }

    /// Bring every cap's legend and state in line with the model.
    fn refresh_caps(&self) {
        for widgets in &self.caps {
            let cap = widgets.cap;
            let action = self.maps.get(cap.code).map(|action| model::short(action));
            let shown = action.unwrap_or(cap.label);
            widgets.main.set_label(shown);
            widgets.original.set_label(cap.label);
            widgets.original.set_visible(action.is_some());
            set_class(&widgets.main, "long", shown.chars().count() > 2);
            set_class(&widgets.button, "mapped", action.is_some());
            set_class(&widgets.button, "selected", self.selected == Some(cap.code));
        }
    }

    /// Say what a remap did, and offer to take it back.
    fn announce(&self, code: &str, action: Option<&str>, sender: &ComponentSender<Self>) {
        let key = model::key_name(code);
        let title = match action {
            Some(action) => format!("{key} now sends {action}"),
            None => format!("{key} is back to normal"),
        };
        let toast = adw::Toast::builder()
            .title(title)
            .button_label("Undo")
            .use_markup(false)
            .build();
        let sender = sender.clone();
        toast.connect_button_clicked(move |_| sender.input(Msg::Undo));
        self.toasts.add_toast(toast);
    }
}

/// One line of a cap's legend. It may be cut short rather than widen
/// its cap.
fn legend(class: &str) -> gtk::Label {
    gtk::Label::builder()
        .css_classes([class])
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build()
}

fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

/// Take a stylesheet off the display again.
fn uninstall(provider: &gtk::CssProvider) {
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_remove_provider_for_display(&display, provider);
    }
}

/// Install a stylesheet for the whole display, above the theme's.
fn install(provider: &gtk::CssProvider) {
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

#[relm4::component(pub)]
impl Component for Screen {
    type Init = ();
    type Input = Msg;
    type Output = ();
    type CommandOutput = ();

    view! {
        adw::ApplicationWindow {
            set_title: Some("Keyloom (GTK spike)"),
            set_default_size: (1180, 520),

            adw::ToolbarView {
                add_top_bar = &adw::HeaderBar {
                    #[local_ref]
                    pack_start = sizes -> gtk::DropDown {
                        set_tooltip_text: Some("Keyboard size"),
                        connect_selected_notify[sender] => move |sizes| {
                            sender.input(Msg::Form(sizes.selected() as usize));
                        },
                    },

                    pack_end = &gtk::Box {
                        add_css_class: "linked",

                        gtk::Button {
                            set_icon_name: "zoom-out-symbolic",
                            set_tooltip_text: Some("Zoom out"),
                            connect_clicked => Msg::Zoom(Step::Out),
                        },
                        gtk::Button {
                            #[watch]
                            set_label: &format!("{}%", LEVELS[model.level]),
                            set_tooltip_text: Some("Reset zoom"),
                            connect_clicked => Msg::Zoom(Step::Reset),
                        },
                        gtk::Button {
                            set_icon_name: "zoom-in-symbolic",
                            set_tooltip_text: Some("Zoom in"),
                            connect_clicked => Msg::Zoom(Step::In),
                        },
                    },
                },

                #[wrap(Some)]
                #[local_ref]
                set_content = toasts -> adw::ToastOverlay {
                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,

                        #[name = "scroller"]
                        gtk::ScrolledWindow {
                            set_vexpand: true,

                            #[local_ref]
                            deck -> gtk::Fixed {
                                add_css_class: "deck",
                                set_halign: gtk::Align::Center,
                                set_valign: gtk::Align::Center,
                                set_margin_all: 24,
                            },
                        },

                        gtk::Label {
                            add_css_class: "dim-label",
                            set_margin_all: 12,
                            #[watch]
                            set_label: &model.summary(),
                        },
                    },
                },
            },
        }
    }

    fn init(
        (): Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let mut model = Self {
            form: 0,
            level: NATURAL,
            maps: BTreeMap::new(),
            selected: None,
            undo: None,
            deck: gtk::Fixed::new(),
            caps: Vec::new(),
            toasts: adw::ToastOverlay::new(),
            theme_css: gtk::CssProvider::new(),
            zoom_css: gtk::CssProvider::new(),
            appearance: None,
        };

        let manager = adw::StyleManager::default();
        model
            .theme_css
            .load_from_string(&style::theme(manager.is_dark()));
        install(&model.theme_css);
        install(&model.zoom_css);
        let appearance = sender.clone();
        model.appearance =
            Some(manager.connect_dark_notify(move |_| appearance.input(Msg::AppearanceChanged)));

        let names: Vec<&str> = FORM_FACTORS.iter().map(|form| form.name).collect();
        let sizes = &gtk::DropDown::from_strings(&names);
        let deck = &model.deck.clone();
        let toasts = &model.toasts.clone();
        let widgets = view_output!();

        // Ctrl+scroll zooms; plain scrolling is left to the scroller,
        // which is why this listens before it does.
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        scroll.set_propagation_phase(gtk::PropagationPhase::Capture);
        let zoom = sender.clone();
        scroll.connect_scroll(move |scroll, _, dy| {
            let ctrl = scroll
                .current_event_state()
                .contains(gdk::ModifierType::CONTROL_MASK);
            if ctrl && dy != 0.0 {
                zoom.input(Msg::Zoom(if dy < 0.0 { Step::In } else { Step::Out }));
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        widgets.scroller.add_controller(scroll);

        model.rebuild_deck(&sender);
        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>, root: &Self::Root) {
        match message {
            Msg::Form(form) => {
                if form != self.form && form < FORM_FACTORS.len() {
                    self.form = form;
                    self.rebuild_deck(&sender);
                }
            }
            Msg::Zoom(step) => {
                let level = match step {
                    Step::In => (self.level + 1).min(LEVELS.len() - 1),
                    Step::Out => self.level.saturating_sub(1),
                    Step::Reset => NATURAL,
                };
                if level != self.level {
                    self.level = level;
                    self.rebuild_deck(&sender);
                }
            }
            Msg::Edit(code) => {
                self.selected = Some(code);
                self.refresh_caps();
                let current = self.maps.get(code).map(String::as_str);
                editor::present(root, code, current, &sender);
            }
            Msg::Remap(code, action) => {
                self.announce(code, action.as_deref(), &sender);
                let before = match action {
                    Some(action) => self.maps.insert(code, action),
                    None => self.maps.remove(code),
                };
                self.undo = Some((code, before));
                self.refresh_caps();
            }
            Msg::Undo => {
                if let Some((code, before)) = self.undo.take() {
                    match before {
                        Some(action) => self.maps.insert(code, action),
                        None => self.maps.remove(code),
                    };
                    self.refresh_caps();
                }
            }
            Msg::EditorClosed => {
                self.selected = None;
                self.refresh_caps();
            }
            Msg::AppearanceChanged => {
                let dark = adw::StyleManager::default().is_dark();
                self.theme_css.load_from_string(&style::theme(dark));
            }
        }
    }

    /// Undo what `init` attached to things that outlive the screen: a
    /// message sent to a screen that is gone is a panic.
    fn shutdown(&mut self, _: &mut Self::Widgets, _: relm4::Sender<Self::Output>) {
        if let Some(watch) = self.appearance.take() {
            adw::StyleManager::default().disconnect(watch);
        }
        uninstall(&self.theme_css);
        uninstall(&self.zoom_css);
    }
}
