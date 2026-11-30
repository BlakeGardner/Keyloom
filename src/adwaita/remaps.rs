//! The remaps list: every mapping in the profile in use, in a dialog
//! of its own instead of crowding the window. It is
//! `ui::overlays::remaps_dialog` in libadwaita's terms.

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk;

use super::{Input, Shell, clear, sends};
use crate::app::{App, Message, RemapRow};

pub struct RemapsDialog {
    dialog: adw::Dialog,
    description: gtk::Label,
    rows: gtk::Box,
    /// The rows last listed, to list them again only when they change.
    listed: Option<Vec<RemapRow>>,
}

impl RemapsDialog {
    /// Build the dialog and show it over `parent`.
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        let description = gtk::Label::builder()
            .css_classes(["dim-label"])
            .xalign(0.0)
            .wrap(true)
            .build();
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&rows)
            .build();

        // Keys no deck draws (media, brightness, Mission Control) are
        // reached by pressing them.
        let choose = gtk::Button::with_label("Remap a key that isn't shown…");
        sends(&choose, sender, Message::ChooseKey);
        let about = gtk::Label::builder()
            .label(
                "Press it on your keyboard: media, brightness, and Apple function keys aren't drawn above.",
            )
            .css_classes(["dim-label", "caption"])
            .xalign(0.0)
            .wrap(true)
            .hexpand(true)
            .build();
        let unlisted = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        unlisted.append(&choose);
        unlisted.append(&about);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 14);
        column.set_margin_top(6);
        column.set_margin_bottom(18);
        column.set_margin_start(18);
        column.set_margin_end(18);
        column.append(&description);
        column.append(&scroller);
        column.append(&unlisted);

        let header = adw::HeaderBar::builder()
            .title_widget(&adw::WindowTitle::new("Remaps", ""))
            .build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&column));
        let dialog = adw::Dialog::builder()
            .content_width(620)
            .content_height(520)
            .child(&view)
            // Closing is the application's to decide.
            .can_close(false)
            .build();
        let escape = sender.clone();
        dialog.connect_close_attempt(move |_| escape.input(Input::Escape));
        dialog.present(Some(parent));

        Self {
            dialog,
            description,
            rows,
            listed: None,
        }
    }

    /// Take the dialog away.
    pub fn close(&self) {
        self.dialog.force_close();
    }

    /// Bring the dialog in line with `app`.
    pub fn refresh(&mut self, app: &App, sender: &ComponentSender<Shell>) {
        self.description.set_label(&app.remaps_description());
        let wanted = app.remap_rows();
        if self.listed.as_ref() == Some(&wanted) {
            return;
        }
        clear(&self.rows);
        if wanted.is_empty() {
            let none = gtk::Label::builder()
                .label("No mappings in this profile. Click a key on the keyboard to add one.")
                .css_classes(["dim-label"])
                .xalign(0.0)
                .wrap(true)
                .build();
            self.rows.append(&none);
        }
        for remap in &wanted {
            let key = gtk::Label::builder()
                .label(remap.key.as_str())
                .css_classes(["monospace"])
                .build();
            let becomes = gtk::Label::builder()
                .label(remap.becomes.as_str())
                .css_classes(["heading"])
                .build();
            let mapping = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            mapping.append(&key);
            mapping.append(&gtk::Label::new(Some("→")));
            mapping.append(&becomes);
            let scope = gtk::Label::builder()
                .label(remap.scope.as_str())
                .css_classes(["dim-label", "caption"])
                .xalign(0.0)
                .build();
            let words = gtk::Box::new(gtk::Orientation::Vertical, 3);
            words.append(&mapping);
            words.append(&scope);
            let edit = gtk::Button::builder()
                .child(&words)
                .css_classes(["flat", "menu-item"])
                .hexpand(true)
                .build();
            sends(&edit, sender, Message::EditMapping(remap.index));
            let remove = gtk::Button::builder()
                .icon_name("user-trash-symbolic")
                .tooltip_text(format!("Remove the remap for {}", remap.key))
                .css_classes(["flat"])
                .valign(gtk::Align::Center)
                .build();
            sends(&remove, sender, Message::RemoveMapping(remap.index));
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            row.append(&edit);
            row.append(&remove);
            self.rows.append(&row);
        }
        self.listed = Some(wanted);
    }
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;

    /// The window with Caps Lock remapped to Escape and its editor
    /// closed again.
    fn one_remap() -> Driver {
        let driver = Driver::start();
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        driver.wait_for(|driver| driver.app().selected.is_none());
        driver
    }

    #[gtk::test]
    fn the_remaps_are_listed_from_under_the_deck() {
        let driver = one_remap();

        driver.press("View remaps · 1");

        assert!(driver.app().remaps_open);
        driver.expect_shown(&[
            "Remaps",
            &driver.app().remaps_description(),
            "Caps Lock",
            "→",
            "Escape",
            "Remap a key that isn't shown…",
        ]);
    }

    #[gtk::test]
    fn a_listed_remap_opens_its_editor() {
        let driver = one_remap();
        driver.press("View remaps · 1");

        driver.press("Caps Lock");

        assert_eq!(driver.app().selected, Some("CapsLock"));
        assert!(!driver.app().remaps_open);
        driver.expect_shown(&["Make Caps act as…"]);
    }

    #[gtk::test]
    fn removing_a_remap_is_asked_about_first() {
        let driver = one_remap();
        driver.press("View remaps · 1");

        driver.press("Remove the remap for Caps Lock");
        driver.expect_shown(&["Remove remap for Caps Lock?", "Cancel", "Remove remap"]);
        driver.press("Remove remap");

        assert!(driver.app().maps().is_empty());
        assert!(driver.app().confirm_remove_mapping.is_none());
    }

    #[gtk::test]
    fn a_key_that_is_not_drawn_is_chosen_by_pressing_it() {
        let driver = one_remap();
        driver.press("View remaps · 1");

        driver.press("Remap a key that isn't shown…");

        assert!(driver.app().choosing_key);
        driver.expect_shown(&["Press the key you want to remap", "Cancel"]);
        driver.press("Cancel");
        assert!(!driver.app().choosing_key);
    }

    #[gtk::test]
    fn escape_closes_the_list() {
        let driver = one_remap();
        driver.press("View remaps · 1");

        driver.escape();

        assert!(!driver.app().remaps_open);
        assert!(!driver.shows("Remap a key that isn't shown…"));
    }

    #[gtk::test]
    fn a_remap_can_be_undone_from_its_toast() {
        let driver = Driver::start();
        driver.press("Caps");
        driver.press("Escape");
        assert!(driver.app().mapping("CapsLock").is_some());

        driver.press_toast("Undo");

        assert!(driver.app().mapping("CapsLock").is_none());
    }

    #[gtk::test]
    fn resetting_all_mappings_is_asked_about_first() {
        let driver = one_remap();
        driver.press("Main Menu");
        driver.press("Troubleshooting");

        driver.press("Reset all mappings");
        driver.expect_shown(&["Reset all mappings?", &driver.app().reset_mappings_body()]);
        driver.press_last("Reset all mappings");

        assert!(driver.app().maps().is_empty());
    }

    /// Not a check: a picture of the list for a person to judge.
    #[gtk::test]
    fn screenshot_the_remaps() {
        let driver = one_remap();
        driver.press("View remaps · 1");
        driver.capture("remaps");
    }
}
