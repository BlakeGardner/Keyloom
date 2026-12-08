//! The deck of key caps: one cap per key of the shown keyboard, placed
//! and sized from the key model, at the deck's zoom, drawn afresh from
//! the application's state on every frame.

use gpui_kit::TestSupportExt;
use gpui_kit::base::TestTextExt;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use super::Shell;
use super::widgets::{palette, sends};
use crate::app::Message;
use crate::model::{self, KeyCap, UNIT};
use crate::xremap;

/// The space between two caps at 100%, in pixels.
const GAP: f32 = 5.0;

/// The size of a cap's main legend at 100% zoom.
const LEGEND_PX: f32 = 13.0;

/// How a cap stands in the application's state: what it shows and how
/// it is marked.
struct Face {
    /// The printed legend, shown small above a remapped key's action.
    original: Option<&'static str>,
    main: String,
    /// The printed second legend: the word under a symbol, the F
    /// number under a media key.
    sub: Option<&'static str>,
    /// What else the key does: held, swapped, holding a layer.
    note: Option<String>,
    /// How many shortcuts start from the key.
    shortcuts: usize,
    /// Remapped differently in a scope not shown.
    elsewhere: bool,
    mapped: bool,
    inherited: bool,
    job: bool,
    held: bool,
    dimmed: bool,
    locked: bool,
    selected: bool,
    pressed: bool,
}

/// A cap as the application has it.
fn face(shell: &Shell, cap: &KeyCap) -> Face {
    let app = &shell.app;
    // While a layer is shown the deck is that layer: the key held for
    // it, the keys it gives a job, and the rest dimmed.
    let layer = app.active_layer();
    let is_trigger = layer.is_some_and(|layer| layer.trigger == cap.code);
    let job = layer
        .and_then(|layer| layer.key(cap.code))
        .map(|job| model::short(&job.action));
    // Keys that cannot take a job in this layer: physical modifiers,
    // and the keys holding other layers.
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

    let shown = job.or(tap);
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
    // A layer's deck is about the layer alone.
    let shortcuts = if layer.is_some() {
        0
    } else {
        app.combos_for(&model::key_name(cap.code)).len()
    };
    let mapped = mapping.is_some() || holds_layer;
    // The second legend is shown where a plain cap has room.
    let sub = (!cap.sub.is_empty() && cap.h >= 1.0 && shown.is_none() && note.is_none())
        .then_some(cap.sub);
    Face {
        original: shown.map(|_| cap.label),
        main: shown.unwrap_or(cap.label).to_owned(),
        sub,
        note,
        shortcuts,
        elsewhere: layer.is_none() && app.other_scopes(cap.code) > 0,
        mapped: mapped && (own || holds_layer),
        inherited: mapped && !own && !holds_layer,
        job: job.is_some(),
        held: is_trigger,
        dimmed: layer.is_some() && job.is_none() && !is_trigger,
        locked,
        selected: app.selected == Some(cap.code),
        pressed: app.highlights_key(cap.evdev),
    }
}

/// The deck, as wide and tall as its keys at the zoom.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> impl IntoElement {
    let keys = shell.app.deck();
    let scale = shell.app.deck_scale();
    let (width, height) = model::deck_size(keys);
    div()
        .id("deck")
        .relative()
        .flex_shrink_0()
        .w(px(width * scale))
        .h(px(height * scale))
        .children(keys.iter().map(|key| cap(shell, key, scale, cx)))
}

/// One key of the deck, at its place in the design's geometry.
fn cap(
    shell: &Shell,
    key: &KeyCap,
    scale: f32,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let face = face(shell, key);
    let palette = palette(cx);
    let colors = cx.theme().colors;
    let legend = LEGEND_PX * scale;

    // The fill, border, and legend color of the cap's state.
    let (bg, border, fg) = if face.pressed || face.held {
        (palette.accent, palette.accent, palette.on_accent)
    } else if face.job {
        (
            palette.accent_wash(0.24),
            palette.accent_wash(0.6),
            palette.accent,
        )
    } else if face.mapped {
        (
            palette.accent_wash(0.14),
            palette.accent_wash(0.5),
            palette.accent,
        )
    } else if face.inherited {
        (
            palette.surface_raised,
            palette.accent_wash(0.25),
            palette.accent_wash(0.6),
        )
    } else {
        (
            palette.surface_raised,
            palette.wash(0.12),
            colors.foreground,
        )
    };
    let border = if face.selected {
        palette.accent
    } else {
        border
    };
    let emphasized = face.mapped || face.job || face.held || face.pressed;
    let long = face.main.chars().count() > 2;
    let opacity = if face.locked {
        0.35
    } else if face.dimmed {
        0.55
    } else {
        1.0
    };
    let hover_bg = if face.pressed || face.held {
        palette.accent_hover
    } else {
        palette.surface_hover
    };
    let name = model::key_name(key.code);
    let code = key.code;
    let muted = colors.muted_foreground;
    let quiet: Hsla = if emphasized {
        Hsla { a: 0.75, ..fg }
    } else {
        muted
    };

    div()
        .id((ElementId::Name("cap".into()), code))
        .test_support()
        .absolute()
        .left(px((key.gx + key.x * UNIT) * scale))
        .top(px(key.y * UNIT * scale))
        .w(px((key.w * UNIT - GAP) * scale))
        .h(px((key.h * UNIT - GAP) * scale))
        .rounded(px(0.5 * legend))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .opacity(opacity)
        .when(face.selected, |cap| {
            cap.shadow(vec![gpui_kit::BoxShadow {
                color: palette.accent_wash(0.3),
                offset: gpui_kit::point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(0.23 * legend),
                inset: false,
            }])
        })
        .hover(move |style| style.bg(hover_bg))
        .cursor_pointer()
        .overflow_hidden()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .children(face.original.map(|original| {
            div()
                .text_size(px(0.6 * legend))
                .line_height(px(0.75 * legend))
                .text_color(quiet)
                .whitespace_nowrap()
                .child(original)
                .test_text(original)
        }))
        .child(
            div()
                .text_size(px(if long { 0.73 * legend } else { legend }))
                .line_height(px(1.2 * legend))
                .font_weight(if emphasized {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .whitespace_nowrap()
                .max_w_full()
                .truncate()
                .child(face.main.clone())
                .test_text(face.main),
        )
        .children(face.sub.map(|sub| {
            div()
                .text_size(px(0.6 * legend))
                .line_height(px(0.75 * legend))
                .text_color(quiet)
                .whitespace_nowrap()
                .child(sub)
                .test_text(sub)
        }))
        .children(face.note.map(|note| {
            div()
                .text_size(px(0.58 * legend))
                .line_height(px(0.75 * legend))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(quiet)
                .whitespace_nowrap()
                .child(note.clone())
                .test_text(note)
        }))
        .when(face.shortcuts > 0, |cap| {
            cap.child(
                div()
                    .absolute()
                    .top(px(0.15 * legend))
                    .right(px(0.25 * legend))
                    .text_size(px(0.54 * legend))
                    .line_height(px(0.6 * legend))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(quiet)
                    .child(shortcut_badge(face.shortcuts))
                    .test_text(shortcut_badge(face.shortcuts)),
            )
        })
        .when(face.elsewhere, |cap| {
            cap.child(
                div()
                    .absolute()
                    .top(px(0.3 * legend))
                    .left(px(0.3 * legend))
                    .size(px(0.38 * legend))
                    .rounded_full()
                    .bg(Hsla { a: 0.55, ..fg }),
            )
        })
        .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
        .on_click(sends(cx, Message::SelectKey(code)))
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

/// A mark a cap can carry, for a test to count: the marks have no
/// text to find them by.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub enum Mark {
    Selected,
    Mapped,
    Held,
    Job,
    Pressed,
    /// Remapped differently in a scope not shown.
    Elsewhere,
    /// Shortcuts start from the key.
    Shortcut,
}

/// How many of the deck's caps carry `mark`, as drawn.
#[cfg(test)]
pub fn marked(shell: &Shell, mark: Mark) -> usize {
    shell
        .app
        .deck()
        .iter()
        .map(|cap| face(shell, cap))
        .filter(|face| match mark {
            Mark::Selected => face.selected,
            Mark::Mapped => face.mapped,
            Mark::Held => face.held,
            Mark::Job => face.job,
            Mark::Pressed => face.pressed,
            Mark::Elsewhere => face.elsewhere,
            Mark::Shortcut => face.shortcuts > 0,
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_badge_counts_shortcuts_past_one() {
        assert_eq!(shortcut_badge(1), "⌘");
        assert_eq!(shortcut_badge(3), "3⌘");
    }
}
