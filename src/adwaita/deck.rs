//! The deck of key caps: one button per key of the shown keyboard,
//! placed and sized from the key model, at the deck's zoom.
//!
//! The widgets are built once for a deck and a scale, and afterwards
//! only told what changed ([`Deck::refresh`]): a cap's legends, its
//! marks, and whether it is remapped, selected, or held down.

use std::hash::{DefaultHasher, Hash, Hasher};

use relm4::ComponentSender;
use relm4::gtk::{self, prelude::*};

use super::style;
use super::{Input, Shell, set_class};
use crate::app::{App, Message};
use crate::model::{self, KeyCap, UNIT};
use crate::xremap;

/// The space between two caps at 100%, in pixels.
const GAP: f32 = 5.0;

/// The widgets of one cap that change with the application's state.
struct Cap {
    code: &'static str,
    label: &'static str,
    evdev: u16,
    button: gtk::Button,
    /// The printed legend, shown small above a remapped key's action.
    original: gtk::Label,
    main: gtk::Label,
    /// The printed second legend: the word under a symbol, the F
    /// number under a media key.
    sub: gtk::Label,
    /// What else the key does: held, swapped, holding a layer.
    note: gtk::Label,
    /// How many shortcuts start from the key, in a corner.
    badge: gtk::Label,
    /// The mark of a key remapped differently in a scope not shown.
    elsewhere: gtk::Box,
}

pub struct Deck {
    root: gtk::Fixed,
    caps: Vec<Cap>,
    /// The rule that sets the deck's font size, which is its zoom.
    zoom_css: gtk::CssProvider,
    /// What the caps were last built for: the keys and the scale.
    built: Option<u64>,
}

impl Deck {
    pub fn new() -> Self {
        let root = gtk::Fixed::new();
        root.add_css_class("deck");
        root.set_halign(gtk::Align::Center);
        root.set_valign(gtk::Align::Center);
        let zoom_css = gtk::CssProvider::new();
        style::install(&zoom_css);
        Self {
            root,
            caps: Vec::new(),
            zoom_css,
            built: None,
        }
    }

    pub fn widget(&self) -> &gtk::Fixed {
        &self.root
    }

    /// Take the deck's stylesheet off the display again.
    pub fn shutdown(&self) {
        style::uninstall(&self.zoom_css);
    }

    /// Bring the deck in line with `app`: other caps when the keyboard
    /// shown or the zoom changed, and every cap's legend and state.
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        let keys = app.deck();
        let scale = app.deck_scale();
        let wanted = signature(keys, scale);
        if self.built != Some(wanted) {
            self.build(keys, scale, sender);
            self.built = Some(wanted);
        }

        // While a layer is shown the deck is that layer: the key held
        // for it, the keys it gives a job, and the rest dimmed.
        let layer = app.active_layer();
        for cap in &self.caps {
            let is_trigger = layer.is_some_and(|layer| layer.trigger == cap.code);
            let job = layer
                .and_then(|layer| layer.key(cap.code))
                .map(|job| model::short(&job.action));
            // Keys that cannot take a job in this layer: physical
            // modifiers, and the keys holding other layers.
            let locked = layer.is_some()
                && !is_trigger
                && job.is_none()
                && (xremap::is_modifier_key(cap.code) || app.layer_held_by(cap.code).is_some());
            // In the normal view, a key that holds a layer says so.
            let holds_layer = layer.is_none() && app.layer_held_by(cap.code).is_some();
            let effective = app.effective_mapping(cap.code).filter(|_| layer.is_none());
            let mapping = effective.as_ref().map(|effective| effective.mapping);
            let own = effective.as_ref().is_some_and(|effective| effective.own);
            let normal_here = mapping.is_some_and(|mapping| mapping.normal);
            let tap = mapping
                .and_then(|mapping| mapping.tap.as_deref())
                .map(model::short);

            let shown = job.or(tap).unwrap_or(cap.label);
            cap.main.set_label(shown);
            cap.original.set_visible(job.is_some() || tap.is_some());
            set_class(&cap.main, "long", shown.chars().count() > 2);

            let note = if normal_here {
                Some("normal here".to_owned())
            } else if holds_layer {
                Some("layer key".to_owned())
            } else if is_trigger {
                Some("held".to_owned())
            } else {
                mapping.and_then(|mapping| {
                    mapping
                        .hold
                        .as_deref()
                        .map(|hold| format!("hold {}", model::short(hold)))
                        .or_else(|| mapping.swap.then(|| "⇄ two-way".to_owned()))
                })
            };
            cap.note.set_visible(note.is_some());
            cap.note.set_label(note.as_deref().unwrap_or_default());
            // The second legend is shown where a plain cap has room.
            cap.sub
                .set_visible(!cap.original.is_visible() && note.is_none());

            // A layer's deck is about the layer alone.
            let shortcuts = if layer.is_some() {
                0
            } else {
                app.combos_for(&model::key_name(cap.code)).len()
            };
            cap.badge.set_visible(shortcuts > 0);
            cap.badge.set_label(&shortcut_badge(shortcuts));
            cap.elsewhere
                .set_visible(layer.is_none() && app.other_scopes(cap.code) > 0);

            let mapped = mapping.is_some() || holds_layer;
            set_class(&cap.button, "mapped", mapped && (own || holds_layer));
            set_class(&cap.button, "inherited", mapped && !own && !holds_layer);
            set_class(&cap.button, "job", job.is_some());
            set_class(&cap.button, "held", is_trigger);
            set_class(
                &cap.button,
                "dimmed",
                layer.is_some() && job.is_none() && !is_trigger,
            );
            set_class(&cap.button, "locked", locked);
            set_class(&cap.button, "selected", app.selected == Some(cap.code));
            set_class(&cap.button, "pressed", app.highlights_key(cap.evdev));
        }
    }

    /// Replace every cap: their number, positions, or sizes changed.
    fn build(&mut self, keys: &[KeyCap], scale: f32, sender: &ComponentSender<Shell>) {
        while let Some(child) = self.root.first_child() {
            self.root.remove(&child);
        }
        // Sizes are a few hundred pixels: the casts cannot overflow.
        let px = |value: f32| (value * scale).round() as i32;
        let (width, height) = model::deck_size(keys);
        self.root.set_size_request(px(width), px(height));
        self.zoom_css.load_from_string(&style::zoom(scale));

        self.caps = keys
            .iter()
            .map(|key| {
                let original = legend("cap-orig");
                original.set_label(key.label);
                let main = legend("cap-main");
                let note = legend("cap-note");
                let legends = gtk::Box::new(gtk::Orientation::Vertical, 0);
                legends.set_valign(gtk::Align::Center);
                legends.append(&original);
                legends.append(&main);
                // A short cap has no room for a second line.
                let sub = legend("cap-sub");
                if !key.sub.is_empty() && key.h >= 1.0 {
                    sub.set_label(key.sub);
                    legends.append(&sub);
                }
                legends.append(&note);

                // The marks sit in the cap's corners, over its legends,
                // and take no presses from it.
                let badge = legend("cap-badge");
                badge.set_halign(gtk::Align::End);
                badge.set_valign(gtk::Align::Start);
                badge.set_can_target(false);
                let elsewhere = gtk::Box::builder()
                    .css_classes(["cap-dot"])
                    .halign(gtk::Align::Start)
                    .valign(gtk::Align::Start)
                    .can_target(false)
                    .build();
                let face = gtk::Overlay::builder().child(&legends).build();
                face.add_overlay(&badge);
                face.add_overlay(&elsewhere);

                let button = gtk::Button::builder()
                    .child(&face)
                    .css_classes(["cap"])
                    .tooltip_text(model::key_name(key.code))
                    .width_request(px(key.w * UNIT - GAP))
                    .height_request(px(key.h * UNIT - GAP))
                    .build();
                let code = key.code;
                let pressed = sender.clone();
                button.connect_clicked(move |_| {
                    pressed.input(Input::App(Message::SelectKey(code)));
                });
                self.root.put(
                    &button,
                    f64::from(px(key.gx + key.x * UNIT)),
                    f64::from(px(key.y * UNIT)),
                );
                Cap {
                    code,
                    label: key.label,
                    evdev: key.evdev,
                    button,
                    original,
                    main,
                    sub,
                    note,
                    badge,
                    elsewhere,
                }
            })
            .collect();
    }
}

/// What a set of caps was built for, to tell when they must be built
/// again.
fn signature(keys: &[KeyCap], scale: f32) -> u64 {
    let mut hasher = DefaultHasher::new();
    scale.to_bits().hash(&mut hasher);
    for key in keys {
        key.code.hash(&mut hasher);
        key.label.hash(&mut hasher);
        key.sub.hash(&mut hasher);
        for part in [key.x, key.y, key.w, key.h, key.gx] {
            part.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// The mark of a key that shortcuts start from: their number, when
/// there is more than one.
fn shortcut_badge(shortcuts: usize) -> String {
    if shortcuts > 1 {
        format!("{shortcuts}⌘")
    } else {
        "⌘".to_owned()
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
