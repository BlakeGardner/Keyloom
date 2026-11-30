//! What handling a message asks of the world outside the application's
//! state: work to run in the background, text for the clipboard, a
//! field to put the cursor in, something to do with a window.
//!
//! [`App::handle`](super::App::handle) changes the state and returns
//! these; it never performs them. Whatever draws the interface does,
//! in its own toolkit's terms, so nothing here names a toolkit, and a
//! test can read what a message asked for without any of it happening.

use std::future::Future;
use std::pin::Pin;

use super::Message;

/// A window beside the main one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideWindow {
    /// The remapping log.
    Log,
    /// The list of open windows as remapping sees them.
    WindowList,
}

/// Something to do with a [`SideWindow`]. All but `Open` do nothing
/// when the window is not open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Open,
    /// Bring it to the front.
    Focus,
    Close,
    /// Start moving it with the pointer.
    Drag,
    ToggleMaximize,
    Minimize,
}

/// A field the interface can put the cursor in: where one of these is
/// renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameField {
    Profile,
    Layer,
    App,
}

/// One thing for the interface to do.
pub enum Effect {
    /// Run this in the background and hand its message back.
    Run(Pin<Box<dyn Future<Output = Message> + Send>>),
    /// Put this text on the clipboard.
    Copy(String),
    /// Focus a field and select what it holds, ready to be typed over.
    Edit(NameField),
    /// Scroll the log to its newest entry.
    ScrollLogToEnd,
    Window(SideWindow, WindowAction),
}

impl std::fmt::Debug for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Run(_) => f.write_str("Run(..)"),
            Self::Copy(text) => f.debug_tuple("Copy").field(text).finish(),
            Self::Edit(field) => f.debug_tuple("Edit").field(field).finish(),
            Self::ScrollLogToEnd => f.write_str("ScrollLogToEnd"),
            Self::Window(window, action) => {
                f.debug_tuple("Window").field(window).field(action).finish()
            }
        }
    }
}

/// Everything one message asked for, in order. Usually nothing.
#[derive(Debug, Default)]
pub struct Effects(Vec<Effect>);

impl Effects {
    pub fn none() -> Self {
        Self::default()
    }

    /// Run `future` in the background; its message comes back to
    /// [`App::handle`](super::App::handle).
    pub fn run(future: impl Future<Output = Message> + Send + 'static) -> Self {
        Effect::Run(Box::pin(future)).into()
    }

    /// Put `text` on the clipboard.
    pub fn copy(text: String) -> Self {
        Effect::Copy(text).into()
    }

    /// Several sets of effects as one, in the order given.
    pub fn batch(parts: impl IntoIterator<Item = Self>) -> Self {
        Self(parts.into_iter().flat_map(|part| part.0).collect())
    }
}

impl From<Effect> for Effects {
    fn from(effect: Effect) -> Self {
        Self(vec![effect])
    }
}

impl IntoIterator for Effects {
    type Item = Effect;
    type IntoIter = std::vec::IntoIter<Effect>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
