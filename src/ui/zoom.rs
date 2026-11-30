//! Zooming the deck from the keyboard and the pointer: the key presses
//! that step it, and the wrapper that turns Ctrl+scroll over the deck
//! into steps while plain scrolling still reaches the scrollables
//! around it. What a step amounts to is [`crate::zoom`]'s.

use cosmic::iced::core::widget::{Operation, Tree, tree};
use cosmic::iced::core::{
    Clipboard, Element, Event, Layout, Length, Rectangle, Shell, Size, Vector, Widget, layout,
    mouse, overlay, renderer,
};
use cosmic::iced::keyboard::{self, Key, Modifiers};

use crate::zoom::{Step, Wheel};

/// The deck zoom step a key press with Ctrl held asks for: + or =
/// zooms in, − out, and 0 fits the deck to the window again. The key
/// is taken as pressed and as the layout modifies it, so Ctrl+Shift+=
/// counts as the + it types.
pub fn shortcut(key: &Key, modified_key: &Key) -> Option<Step> {
    [key, modified_key].into_iter().find_map(|key| match key {
        Key::Character(character) => match character.as_str() {
            "+" | "=" => Some(Step::In),
            "-" | "_" => Some(Step::Out),
            "0" => Some(Step::Reset),
            _ => None,
        },
        Key::Named(_) | Key::Unidentified => None,
    })
}

/// Wraps the deck so that Ctrl+scroll over it steps the zoom. Every
/// other scroll passes through to the scrollables around it, and the
/// modifiers are tracked here, from the events every widget receives,
/// so the deck needs nothing from the application to know Ctrl is held.
pub struct Area<'a, Message> {
    content: Element<'a, Message, cosmic::Theme, cosmic::Renderer>,
    on_step: fn(Step) -> Message,
}

/// [`Area`] around `content`, producing `on_step` messages.
pub fn area<'a, Message>(
    content: impl Into<Element<'a, Message, cosmic::Theme, cosmic::Renderer>>,
    on_step: fn(Step) -> Message,
) -> Area<'a, Message> {
    Area {
        content: content.into(),
        on_step,
    }
}

/// What the wrapper remembers between events.
#[derive(Default)]
struct State {
    modifiers: Modifiers,
    /// Scrolling with Ctrl held that has not added up to a step yet,
    /// in notches.
    wheel: Wheel,
}

impl<Message> Widget<Message, cosmic::Theme, cosmic::Renderer> for Area<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &cosmic::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &cosmic::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &cosmic::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );

        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
                if !modifiers.control() {
                    state.wheel.rest();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if !shell.is_event_captured()
                    && state.modifiers.control()
                    && cursor.is_over(layout.bounds()) =>
            {
                let notches = match *delta {
                    mouse::ScrollDelta::Lines { y, .. } => y,
                    mouse::ScrollDelta::Pixels { y, .. } => y / Wheel::PIXELS_PER_NOTCH,
                };
                for step in state.wheel.turn(notches) {
                    shell.publish((self.on_step)(step));
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &cosmic::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut cosmic::Renderer,
        theme: &cosmic::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &cosmic::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, cosmic::Theme, cosmic::Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Area<'a, Message>>
    for Element<'a, Message, cosmic::Theme, cosmic::Renderer>
{
    fn from(area: Area<'a, Message>) -> Self {
        Element::new(area)
    }
}

#[cfg(test)]
mod tests {
    use cosmic::iced::keyboard::key::Named;

    use super::*;

    #[test]
    fn shortcuts_read_the_key_as_pressed_or_as_the_layout_types_it() {
        let character = |text: &str| Key::Character(text.into());
        assert_eq!(
            shortcut(&character("="), &character("=")),
            Some(Step::In),
            "Ctrl+= zooms in like a browser"
        );
        // Ctrl+Shift+= on a US layout: the key is "=", typed as "+".
        assert_eq!(shortcut(&character("="), &character("+")), Some(Step::In));
        assert_eq!(shortcut(&character("-"), &character("-")), Some(Step::Out));
        assert_eq!(shortcut(&character("-"), &character("_")), Some(Step::Out));
        assert_eq!(
            shortcut(&character("0"), &character("0")),
            Some(Step::Reset)
        );
        assert_eq!(shortcut(&character("a"), &character("a")), None);
        assert_eq!(
            shortcut(&Key::Named(Named::ArrowUp), &Key::Named(Named::ArrowUp)),
            None
        );
    }
}
