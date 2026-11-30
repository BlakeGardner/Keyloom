//! The remap editor: a dialog listing what a key can send instead.
//!
//! Built by hand, widget by widget, where the screen uses Relm4's
//! `view!`: the rows come from data, which is the imperative half of
//! GTK. libadwaita supplies the dialog, its header, the grouped rows,
//! and the scrolling.

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk;

use crate::screen::{Msg, Screen};
use crate::ui::model::{self, ACTION_GROUPS};

/// The row that puts a remapped key back.
pub const RESET: &str = "Back to normal";

/// The editor's title for a key.
pub fn title(code: &str) -> String {
    format!("Remap {}", model::key_name(code))
}

/// Open the editor for `code` over `parent`. Choosing a row sends
/// [`Msg::Remap`] and closes the dialog; closing it, either way, sends
/// [`Msg::EditorClosed`].
pub fn present(
    parent: &impl IsA<gtk::Widget>,
    code: &'static str,
    current: Option<&str>,
    sender: &ComponentSender<Screen>,
) {
    let dialog = adw::Dialog::builder()
        .title(title(code))
        .content_width(420)
        .content_height(560)
        .build();
    let page = adw::PreferencesPage::new();

    if current.is_some() {
        let group = adw::PreferencesGroup::new();
        group.add(&row(RESET, false, &dialog, sender, code, None));
        page.add(&group);
    }
    for (name, actions) in ACTION_GROUPS {
        let group = adw::PreferencesGroup::builder().title(*name).build();
        for action in *actions {
            let chosen = current == Some(*action);
            group.add(&row(action, chosen, &dialog, sender, code, Some(action)));
        }
        page.add(&group);
    }

    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
    dialog.set_child(Some(&view));

    let closed = sender.clone();
    dialog.connect_closed(move |_| closed.input(Msg::EditorClosed));
    dialog.present(Some(parent));
}

/// One choice: a row that remaps `code` to `action` (or back to
/// normal) and closes the dialog.
fn row(
    title: &str,
    chosen: bool,
    dialog: &adw::Dialog,
    sender: &ComponentSender<Screen>,
    code: &'static str,
    action: Option<&'static str>,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        // Action names include `<` and `&`, which are not markup.
        .use_markup(false)
        .activatable(true)
        .build();
    if chosen {
        row.add_suffix(&gtk::Image::from_icon_name("object-select-symbolic"));
    }
    // The dialog owns the row, so the row must not own the dialog.
    let dialog = dialog.downgrade();
    let sender = sender.clone();
    row.connect_activated(move |_| {
        sender.input(Msg::Remap(code, action.map(str::to_owned)));
        if let Some(dialog) = dialog.upgrade() {
            dialog.close();
        }
    });
    row
}
