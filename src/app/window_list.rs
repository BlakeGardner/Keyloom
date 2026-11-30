//! The window list while its window is open: xremap's latest answer
//! about the open windows ([`crate::apps::watch_windows`]). Drawing it
//! is `ui::windows`'s.

use crate::apps::{self, Window};

/// The window list while it is open.
#[derive(Clone, Debug)]
pub struct WindowListView {
    /// xremap's latest answer, once one came.
    pub list: Option<apps::WindowList>,
    /// The rows were just copied, which the Copy button acknowledges
    /// for a moment.
    pub copied: bool,
    /// Copies made so far, so only the latest one's acknowledgment
    /// ends it.
    copies: u64,
}

impl WindowListView {
    pub fn new() -> Self {
        Self {
            list: None,
            copied: false,
            copies: 0,
        }
    }

    /// The windows of the latest answer, when it listed any.
    pub fn windows(&self) -> &[Window] {
        match &self.list {
            Some(apps::WindowList {
                windows: Ok(windows),
                ..
            }) => windows,
            _ => &[],
        }
    }

    /// Count a copy, returning its number for the acknowledgment to end.
    pub fn copy(&mut self) -> u64 {
        self.copies += 1;
        self.copied = true;
        self.copies
    }

    /// End the acknowledgment of copy number `copy`, unless another
    /// copy came after it.
    pub fn copy_shown(&mut self, copy: u64) {
        if self.copies == copy {
            self.copied = false;
        }
    }

    /// The rows, as the plain text Copy puts on the clipboard: xremap's
    /// application id and title columns, separated by tabs.
    pub fn text(&self) -> String {
        std::iter::once("APP_CLASS\tTITLE\n".to_owned())
            .chain(
                self.windows()
                    .iter()
                    .map(|window| format!("{}\t{}\n", window.app_id, window.title)),
            )
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn window(app_id: &str, title: &str) -> Window {
        Window {
            app_id: app_id.to_owned(),
            title: title.to_owned(),
        }
    }

    fn open() -> WindowListView {
        WindowListView::new()
    }

    #[test]
    fn the_copied_text_is_xremaps_columns_one_row_per_window() {
        let mut view = open();
        assert_eq!(view.text(), "APP_CLASS\tTITLE\n", "nothing yet");

        view.list = Some(apps::WindowList {
            binary: Some(PathBuf::from("/usr/bin/xremap")),
            windows: Ok(vec![
                window("firefox", "Keyloom · GitHub — Firefox"),
                window("", "untitled"),
            ]),
        });

        assert_eq!(
            view.text(),
            "APP_CLASS\tTITLE\n\
             firefox\tKeyloom · GitHub — Firefox\n\
             \tuntitled\n"
        );
    }

    #[test]
    fn a_failed_answer_lists_no_windows() {
        let mut view = open();
        view.list = Some(apps::WindowList {
            binary: None,
            windows: Err("xremap is not installed".to_owned()),
        });

        assert!(view.windows().is_empty());
    }

    #[test]
    fn only_the_latest_copy_ends_the_acknowledgment() {
        let mut view = open();

        let first = view.copy();
        let second = view.copy();
        view.copy_shown(first);
        assert!(view.copied);
        view.copy_shown(second);
        assert!(!view.copied);
    }
}
