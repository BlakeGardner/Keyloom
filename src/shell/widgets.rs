//! The pieces Keyloom's screens are built from, over GPUI Kit's
//! components: text in the design's sizes, chips, key caps, the rows
//! of a picker, the frame of a dialog, and the way a control sends the
//! application a message.
//!
//! Every line of text goes through [`text`], which records it for the
//! interface's tests ([`super::testing`]) in a test build and costs
//! nothing in any other.

use gpui_kit::assets::IconName;
use gpui_kit::base::{ObservedTextElement, TestTextExt};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels,
    SharedString, Stateful, Styled, Window, div, px, rems,
};

use super::Shell;
use super::icons::icon;
use super::theme::Palette;
use crate::app::Message;

/// The height of a window's header bar, its bottom border included:
/// taller than the kit's own title bar, so the controls in it have room
/// around them.
pub const HEADER_BAR_HEIGHT: Pixels = px(47.0);

/// The room a dialog leaves under it for the toast, which is drawn
/// over the dialog's shade and must not cover the dialog's footer.
const TOAST_ROOM: f32 = 76.0;

/// A line of text, as [`text`] builds it.
pub type Text = ObservedTextElement<Div>;

/// What pressing a control sends, from inside the shell's own render.
pub fn sends(
    cx: &mut Context<Shell>,
    message: Message,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this: &mut Shell, _: &ClickEvent, window, cx| {
        this.deliver(message.clone(), window, cx);
    })
}

/// What pressing a control sends, from a view that only holds the
/// shell: a popover's content, a window beside the main one.
pub fn sends_to(
    shell: &Entity<Shell>,
    message: Message,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let shell = shell.clone();
    move |_, window, cx| {
        shell.update(cx, |this, cx| this.deliver(message.clone(), window, cx));
    }
}

/// A press that asks the application to dismiss its topmost surface,
/// as Escape does: the scrim behind a dialog.
pub fn escapes(
    cx: &mut Context<Shell>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this: &mut Shell, _: &MouseDownEvent, window, cx| {
        this.escape(window, cx);
    })
}

/// The palette of the mode the theme is in.
pub fn palette(cx: &App) -> Palette {
    Palette::new(cx.theme().mode.is_dark())
}

/// A line of text, recorded for the interface's tests.
pub fn text(content: impl Into<SharedString>, size: f32) -> Text {
    let content = content.into();
    div()
        .text_size(px(size))
        .line_height(rems(1.35))
        .child(content.clone())
        .test_text(content)
}

/// Body text.
pub fn body(content: impl Into<SharedString>) -> Text {
    text(content, 13.0)
}

/// Quieter text beside or under the main line.
pub fn muted(content: impl Into<SharedString>, cx: &App) -> Text {
    text(content, 13.0).text_color(cx.theme().colors.muted_foreground)
}

/// A small, quiet line: a hint, a detail.
pub fn caption(content: impl Into<SharedString>, cx: &App) -> Text {
    text(content, 11.5).text_color(cx.theme().colors.muted_foreground)
}

/// A line that heads what follows it.
pub fn heading(content: impl Into<SharedString>) -> Text {
    text(content, 15.0).font_weight(FontWeight::SEMIBOLD)
}

/// A page's title.
pub fn title(content: impl Into<SharedString>) -> Text {
    text(content, 22.0).font_weight(FontWeight::SEMIBOLD)
}

/// A small heading in capitals over a group.
pub fn eyebrow(content: impl Into<SharedString>, cx: &App) -> Text {
    let content: SharedString = content.into();
    // Drawn in capitals, read (by a test) as written.
    div()
        .text_size(px(10.5))
        .line_height(rems(1.35))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().colors.muted_foreground)
        .child(SharedString::from(content.to_uppercase()))
        .test_text(content)
}

/// Text in the monospace face used for key codes.
pub fn mono(content: impl Into<SharedString>, cx: &App) -> Text {
    text(content, 12.5).font_family(cx.theme().mono_font_family.clone())
}

/// Commands, files, and paths, set apart from the prose: a block in
/// the monospace face, wrapping where it must.
pub fn code_block(content: impl Into<SharedString>, cx: &App) -> Text {
    let colors = cx.theme().colors;
    mono(content, cx)
        .w_full()
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(8.0))
        .bg(colors.secondary)
        .border_1()
        .border_color(colors.border)
        .whitespace_normal()
}

/// A hairline between groups.
pub fn separator() -> Separator {
    Separator::horizontal()
}

/// A card: a bordered panel on the window's background.
pub fn card(cx: &App) -> Div {
    let colors = cx.theme().colors;
    v_flex()
        .gap(px(8.0))
        .px(px(16.0))
        .py(px(14.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(colors.border)
        .bg(colors.popover)
}

/// How a chip or a cap stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Nothing special.
    Plain,
    /// Remapped here, or chosen.
    Mapped,
    /// Held down, or holding a layer.
    Held,
    /// Remapped somewhere this view inherits from.
    Inherited,
}

/// A key or an action named inline in text, drawn as a small key cap
/// in the keys' face, standing on its edge.
pub fn keycap(label: impl Into<SharedString>, tone: Tone, cx: &App) -> Text {
    let palette = palette(cx);
    let theme = cx.theme();
    let (bg, border, fg, edge) = chip_colors(tone, &palette, theme.colors.foreground);
    text(label, 12.0)
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .shadow(palette.raised(2.0, edge, false))
        .text_color(fg)
        .font_family(theme.mono_font_family.clone())
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
}

/// How one part of a shortcut's chord is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pill {
    /// A modifier.
    Modifier,
    /// The key the chord ends in.
    Key,
    /// Any modifier at all.
    Any,
    /// Nothing recorded yet.
    Empty,
}

/// One part of a chord: a modifier, a key, or what stands in for one.
pub fn pill(label: impl Into<SharedString>, kind: Pill, cx: &App) -> Text {
    let palette = palette(cx);
    let theme = cx.theme();
    let (bg, border, fg, edge) = match kind {
        Pill::Modifier => (
            palette.surface_raised,
            palette.border,
            theme.colors.foreground,
            palette.edge,
        ),
        Pill::Key => (
            palette.remapped,
            palette.accent,
            palette.accent_text,
            palette.remapped_edge,
        ),
        Pill::Any => (
            palette.surface_raised,
            palette.accent_wash(0.45),
            palette.accent_text,
            palette.edge,
        ),
        Pill::Empty => (
            palette.inset,
            palette.border,
            theme.colors.muted_foreground,
            palette.edge,
        ),
    };
    text(label, 12.0)
        .px(px(7.0))
        .py(px(1.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .shadow(palette.raised(2.0, edge, false))
        .text_color(fg)
        .font_family(theme.mono_font_family.clone())
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
}

/// The fill, border, text, and edge of a chip in `tone`.
fn chip_colors(tone: Tone, palette: &Palette, fg: Hsla) -> (Hsla, Hsla, Hsla, Hsla) {
    match tone {
        Tone::Plain => (palette.surface_raised, palette.border, fg, palette.edge),
        Tone::Mapped => (
            palette.remapped,
            palette.accent,
            palette.accent_text,
            palette.remapped_edge,
        ),
        Tone::Held => (
            palette.remapped_hover,
            palette.accent,
            palette.accent_text,
            palette.remapped_edge,
        ),
        Tone::Inherited => (
            palette.surface_raised,
            palette.accent_wash(0.45),
            Hsla {
                a: 0.8,
                ..palette.accent_text
            },
            palette.edge,
        ),
    }
}

/// A chip that can be pressed: a layer or an application in the
/// toolbar, with a quieter detail after its name.
pub fn chip(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let palette = palette(cx);
    let colors = &cx.theme().colors;
    let tone = if active { Tone::Held } else { Tone::Plain };
    let (bg, border, fg, edge) = chip_colors(tone, &palette, colors.foreground);
    let detail: SharedString = detail.into();
    let hover = if active {
        palette.remapped_hover
    } else {
        palette.surface_hover
    };
    h_flex()
        .id(id)
        .gap(px(6.0))
        .px(px(10.0))
        .py(px(4.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(border)
        .bg(bg)
        .shadow(palette.raised(2.0, edge, false))
        .text_color(fg)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(text(name, 12.0).font_weight(FontWeight::SEMIBOLD))
        .when(!detail.is_empty(), |chip| {
            chip.child(text(detail, 12.0).opacity(if active { 0.85 } else { 0.7 }))
        })
}

/// The chip that adds one of whatever stands beside it.
pub fn add_chip(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .primary()
        .small()
        .icon(icon(IconName::Plus))
        .label(label)
}

/// A row of a picker: a name, quieter lines under it, and a check mark
/// when it is the one in use.
pub fn choice(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    detail: &[String],
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let colors = &cx.theme().colors;
    let hover = colors.list_hover;
    h_flex()
        .id(id)
        .w_full()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(1.0))
                .child(body(name).font_weight(FontWeight::SEMIBOLD))
                .children(detail.iter().map(|line| caption(line.clone(), cx))),
        )
        .when(active, |row| row.child(check_mark(cx)))
}

/// The mark of the chosen one of several.
pub fn check_mark(cx: &App) -> Text {
    text("✓", 13.0)
        .text_color(palette(cx).accent_text)
        .font_weight(FontWeight::BOLD)
}

/// A row that can be pressed, laid out by its caller: a remap in the
/// list, an application in the picker, a shortcut in its group.
pub fn row(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    let hover = cx.theme().colors.list_hover;
    h_flex()
        .id(id)
        .w_full()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(8.0))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
}

/// The height of a control: a button, a picker, a toggle.
const CONTROL_HEIGHT: f32 = 32.0;

/// A control raised on its edge, by the design's tactile rule: the
/// surface fill, a border, and a 2px edge under it.
fn tactile(button: Button, cx: &App) -> Button {
    let palette = palette(cx);
    button
        .outline()
        .small()
        .h(px(CONTROL_HEIGHT))
        .px(px(12.0))
        .bg(palette.surface_raised)
        .shadow(palette.raised(2.0, palette.edge, false))
}

/// A control the rest of a button is built on: a picker, a toggle, a
/// secondary action, raised on its edge.
pub fn control(id: impl Into<ElementId>, cx: &App) -> Button {
    tactile(Button::new(id), cx)
}

/// A square button that shows an icon, named for whoever cannot see
/// it.
pub fn icon_button(
    id: impl Into<ElementId>,
    name: IconName,
    label: &'static str,
    cx: &App,
) -> Button {
    tactile(Button::new(id), cx)
        .icon(icon(name))
        .w(px(CONTROL_HEIGHT + 2.0))
        .h(px(CONTROL_HEIGHT + 2.0))
        .px(px(0.0))
        .accessibility_label(label)
        .tooltip(label)
}

/// A row of a menu: an icon, when it has one, then its label, at the
/// row's left. Whatever the caller adds after goes at its right.
pub fn menu_item(
    id: impl Into<ElementId>,
    icon_name: Option<IconName>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    let label: SharedString = label.into();
    let muted = cx.theme().colors.muted_foreground;
    Button::new(id)
        .ghost()
        .w_full()
        .h(px(36.0))
        .px(px(10.0))
        .accessibility_label(label.clone())
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(10.0))
                .items_center()
                .child(
                    div()
                        .size(px(16.0))
                        .flex_shrink_0()
                        .text_color(muted)
                        .children(icon_name.map(icon)),
                )
                .child(body(label)),
        )
}

/// A quiet action: a flat button in a bar.
pub fn flat(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).ghost().small().label(label)
}

/// A quiet action that destroys something.
pub fn flat_danger(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    flat(id, label).text_color(cx.theme().colors.danger)
}

/// A secondary action, raised on its edge: the second-rank actions of
/// a dialog.
pub fn plain(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    control(id, cx).label(label)
}

/// The one action a dialog suggests.
pub fn suggested(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .primary()
        .small()
        .h(px(CONTROL_HEIGHT))
        .px(px(14.0))
        .label(label)
}

/// The action a dialog warns about.
pub fn destructive(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .danger()
        .small()
        .h(px(CONTROL_HEIGHT))
        .px(px(14.0))
        .label(label)
}

/// A toggle, raised on its edge: pressed, and marked in the accent,
/// while `on`.
pub fn toggle(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    cx: &App,
) -> Button {
    lit(control(id, cx).label(label), on, cx)
}

/// A raised control marked in the accent while `on`: it is open, or
/// it is the one chosen. The kit's own selected look would be covered
/// by the control's fill, so the colors are set here.
pub fn lit(button: Button, on: bool, cx: &App) -> Button {
    let palette = palette(cx);
    button.selected(on).when(on, |button| {
        button
            .bg(palette.remapped)
            .border_color(palette.accent)
            .text_color(palette.accent_text)
            .shadow(palette.raised(2.0, palette.remapped_edge, false))
    })
}

/// An action that is there but cannot be taken right now.
pub fn disabled_if(button: Button, disabled: bool) -> Button {
    button.disabled(disabled)
}

/// A link in prose: pressing it sends `message`.
pub fn link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    message: Message,
    cx: &mut Context<Shell>,
) -> impl IntoElement {
    let colors = cx.theme().colors;
    let press = sends(cx, message);
    body(label)
        .id(id)
        .text_color(colors.link)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
            press(&ClickEvent::default(), window, cx);
        })
}

/// The frame of a popover's content: a column of rows, `width` wide.
pub fn menu(width: f32) -> Div {
    v_flex().w(px(width)).gap(px(2.0)).p(px(4.0))
}

/// A colored dot beside a status.
pub fn dot(color: Hsla) -> Div {
    div().size(px(8.0)).rounded_full().flex_shrink_0().bg(color)
}

/// What fills the room between the things at a row's two ends.
pub fn spacer() -> Div {
    div().flex_1()
}

/// A row of a dialog's footer: what goes at its left, then at its right.
pub fn footer(
    left: impl IntoIterator<Item = AnyElement>,
    right: impl IntoIterator<Item = AnyElement>,
) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(10.0))
        .children(left)
        .child(spacer())
        .children(right)
}

/// A dialog over the window: a title, a scrolling body, and a footer
/// that stays in view, on a scrim that dismisses it when pressed.
pub struct Dialog {
    id: &'static str,
    title: SharedString,
    subtitle: Option<SharedString>,
    width: f32,
    height: Option<f32>,
    body: Vec<AnyElement>,
    footer: Option<AnyElement>,
    /// How far open the dialog is drawn, from 0 to 1.
    progress: f32,
    /// On its way out: drawn, but done taking presses.
    closing: bool,
}

impl Dialog {
    pub fn new(id: &'static str, title: impl Into<SharedString>) -> Self {
        Self {
            id,
            title: title.into(),
            subtitle: None,
            width: 560.0,
            height: None,
            body: Vec::new(),
            footer: None,
            progress: 1.0,
            closing: false,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = Some(height);
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Drawn part way: the sheet's animation.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress.clamp(0.0, 1.0);
        self
    }

    /// Whether the dialog is on its way out, when a press on it would
    /// act on what is no longer there.
    pub fn closing(mut self, closing: bool) -> Self {
        self.closing = closing;
        self
    }

    pub fn body(mut self, element: impl IntoElement) -> Self {
        self.body.push(element.into_any_element());
        self
    }

    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer = Some(element.into_any_element());
        self
    }

    /// The dialog over the window, with the scrim behind it.
    pub fn render(self, cx: &mut Context<Shell>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let close = cx.listener(|this: &mut Shell, _: &ClickEvent, window, cx| {
            this.escape(window, cx);
        });
        let palette = palette(cx);
        let progress = self.progress;
        let scrim = Hsla {
            a: palette.scrim.a * progress,
            ..palette.scrim
        };
        let panel = v_flex()
            .id(ElementId::Name(format!("{}-panel", self.id).into()))
            .occlude()
            .w(px(self.width))
            .max_w_full()
            .max_h_full()
            .when_some(self.height, |panel, height| panel.h(px(height)))
            .rounded(px(14.0))
            .border_1()
            .border_color(colors.border)
            .bg(colors.popover)
            .shadow(palette.raised(6.0, palette.edge, true))
            .overflow_hidden()
            .opacity(progress)
            .mt(px(16.0 * (1.0 - progress)))
            .when(self.closing, |panel| {
                panel.capture_any_mouse_down(|_, _, cx| cx.stop_propagation())
            })
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_start()
                    .gap(px(12.0))
                    .pl(px(24.0))
                    .pr(px(14.0))
                    .pt(px(18.0))
                    .pb(px(6.0))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.0))
                            .child(text(self.title, 18.0).font_weight(FontWeight::SEMIBOLD))
                            .children(
                                self.subtitle
                                    .map(|subtitle| muted(subtitle, cx).text_size(px(13.5))),
                            ),
                    )
                    // The close button does what Escape and a press on the
                    // shade do. Its id is not `{id}-close`, which a
                    // dialog's own Close button may already use: two
                    // controls sharing an id share their state.
                    .child(
                        Button::new(ElementId::Name(format!("{}-dismiss", self.id).into()))
                            .ghost()
                            .small()
                            .icon(icon(IconName::Close))
                            .text_color(colors.muted_foreground)
                            .accessibility_label("Close dialog")
                            .tooltip("Close · Esc")
                            .on_click(close),
                    ),
            )
            .child(
                // The body scrolls on its own, with a position of its own:
                // one dialog's scrolling must not carry over to another.
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .id(ElementId::Name(format!("{}-body", self.id).into()))
                    .child(
                        v_flex()
                            .gap(px(14.0))
                            .px(px(24.0))
                            .pt(px(8.0))
                            .pb(px(18.0))
                            .children(self.body),
                    ),
            )
            .children(self.footer.map(|footer| {
                div()
                    .flex_shrink_0()
                    .w_full()
                    .px(px(24.0))
                    .py(px(12.0))
                    .border_t_1()
                    .border_color(colors.border)
                    .child(footer)
            }));
        div()
            .id(self.id)
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(20.0))
            .pb(px(TOAST_ROOM))
            .bg(scrim)
            .on_mouse_down(MouseButton::Left, escapes(cx))
            .child(panel)
    }
}
