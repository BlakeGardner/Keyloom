//! The application picker: a dialog listing the applications open
//! right now, named exactly as remapping sees them, then the installed
//! ones, with a way to type a name for anything else. It is
//! `ui::overlays::picker_dialog` in libadwaita's terms.

use relm4::ComponentSender;
use relm4::adw::{self, prelude::*};
use relm4::gtk;

use super::{Input, Shell, Typing, clear, sends};
use crate::app::{App, Message, Picker, PickerTarget};
use crate::apps;

/// What the search field offers to look for.
pub const SEARCH_HINT: &str = "Search applications…";

/// What the field for an unlisted application asks for.
pub const CUSTOM_HINT: &str = "Not listed? Type the id its windows report…";

/// What the list was last built for.
#[derive(PartialEq, Eq)]
struct Listed {
    query: String,
    chosen: Vec<String>,
    catalog: Option<apps::Catalog>,
}

pub struct PickerDialog {
    dialog: adw::Dialog,
    title: adw::WindowTitle,
    search: gtk::SearchEntry,
    searching: Typing,
    list: gtk::Box,
    listed: Option<Listed>,
    custom: gtk::Entry,
    naming: Typing,
    chosen: gtk::Label,
    confirm: gtk::Button,
}

impl PickerDialog {
    /// Build the dialog and show it over `parent`.
    pub fn open(parent: &impl IsA<gtk::Widget>, sender: &ComponentSender<Shell>) -> Self {
        let search = gtk::SearchEntry::builder()
            .placeholder_text(SEARCH_HINT)
            .search_delay(0)
            .build();
        let searching = Typing::default();
        let sent = searching.clone();
        let typed = sender.clone();
        search.connect_search_changed(move |search| {
            let text = String::from(search.text());
            sent.sent(&text);
            typed.input(Input::App(Message::PickerQuery(text)));
        });

        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();

        // Anything not listed: open it and it shows under "Open now",
        // or name it by the id its windows report.
        let custom = gtk::Entry::builder()
            .placeholder_text(CUSTOM_HINT)
            .hexpand(true)
            .build();
        let naming = Typing::default();
        let sent = naming.clone();
        let typed = sender.clone();
        custom.connect_changed(move |custom| {
            let text = String::from(custom.text());
            sent.sent(&text);
            typed.input(Input::App(Message::PickerCustom(text)));
        });
        let submitted = sender.clone();
        custom.connect_activate(move |_| submitted.input(Input::App(Message::PickerAddCustom)));
        let add = gtk::Button::with_label("Add");
        sends(&add, sender, Message::PickerAddCustom);
        let unlisted = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        unlisted.append(&custom);
        unlisted.append(&add);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
        column.set_margin_top(6);
        column.set_margin_bottom(12);
        column.set_margin_start(18);
        column.set_margin_end(18);
        column.append(&search);
        column.append(&scroller);
        column.append(&unlisted);

        let chosen = gtk::Label::builder()
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .build();
        let cancel = gtk::Button::with_label("Cancel");
        sends(&cancel, sender, Message::PickerCancel);
        let confirm = gtk::Button::builder()
            .css_classes(["suggested-action"])
            .build();
        sends(&confirm, sender, Message::PickerConfirm);
        let footer = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        footer.set_margin_top(10);
        footer.set_margin_bottom(10);
        footer.set_margin_start(18);
        footer.set_margin_end(18);
        footer.append(&chosen);
        footer.append(&cancel);
        footer.append(&confirm);

        let title = adw::WindowTitle::new("", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&column));
        view.add_bottom_bar(&footer);
        let dialog = adw::Dialog::builder()
            .content_width(520)
            .content_height(560)
            .child(&view)
            // Closing is the application's to decide.
            .can_close(false)
            .build();
        let escape = sender.clone();
        dialog.connect_close_attempt(move |_| escape.input(Input::Escape));
        dialog.present(Some(parent));

        Self {
            dialog,
            title,
            search,
            searching,
            list,
            listed: None,
            custom,
            naming,
            chosen,
            confirm,
        }
    }

    /// Take the dialog away.
    pub fn close(&self) {
        self.dialog.force_close();
    }

    /// Bring the dialog in line with the open `picker`.
    pub fn refresh(&mut self, app: &App, picker: &Picker, sender: &ComponentSender<Shell>) {
        let (title, confirm) = match &picker.target {
            PickerTarget::Scope(_) => ("Change applications", "Save"),
            PickerTarget::NewScope | PickerTarget::Group(_) => ("Add an application", "Add"),
        };
        self.title.set_title(title);
        self.confirm.set_label(confirm);
        self.confirm.set_sensitive(!picker.chosen.is_empty());

        if !self.searching.echoed(&picker.query) && self.search.text() != picker.query {
            self.search.set_text(&picker.query);
        }
        if !self.naming.echoed(&picker.custom) && self.custom.text() != picker.custom {
            self.custom.set_text(&picker.custom);
        }

        let names: Vec<&str> = picker.chosen.iter().map(|app| app.name.as_str()).collect();
        if names.is_empty() {
            self.chosen.set_label("Choose one or more applications.");
            self.chosen.add_css_class("dim-label");
        } else {
            self.chosen
                .set_label(&format!("Chosen: {}", names.join(", ")));
            self.chosen.remove_css_class("dim-label");
        }

        let wanted = Listed {
            query: picker.query.trim().to_lowercase(),
            chosen: picker.chosen.iter().map(|app| app.id.clone()).collect(),
            catalog: picker.catalog.clone(),
        };
        if self.listed.as_ref() != Some(&wanted) {
            self.list(app, picker, &wanted, sender);
            self.listed = Some(wanted);
        }
    }

    /// Fill the list: the open applications, then the installed ones,
    /// or what stands in for them.
    fn list(&self, app: &App, picker: &Picker, wanted: &Listed, sender: &ComponentSender<Shell>) {
        clear(&self.list);
        let say = |text: &str| {
            let line = gtk::Label::builder()
                .label(text)
                .css_classes(["dim-label"])
                .xalign(0.0)
                .wrap(true)
                .margin_top(12)
                .margin_start(10)
                .build();
            self.list.append(&line);
        };
        let section = |label: &str, about: &str| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.set_margin_top(8);
            row.set_margin_start(10);
            let heading = gtk::Label::builder()
                .label(label)
                .css_classes(["dim-label", "caption-heading"])
                .build();
            row.append(&heading);
            if !about.is_empty() {
                let about = gtk::Label::builder()
                    .label(about)
                    .css_classes(["dim-label", "caption"])
                    .build();
                row.append(&about);
            }
            self.list.append(&row);
        };
        let Some(catalog) = &wanted.catalog else {
            say("Looking for applications…");
            return;
        };
        let editing = match &picker.target {
            PickerTarget::Scope(id) => Some(id.as_str()),
            PickerTarget::NewScope | PickerTarget::Group(_) => None,
        };
        let query = wanted.query.as_str();
        let matches = |known: &&apps::KnownApp| {
            query.is_empty()
                || known.app.name.to_lowercase().contains(query)
                || known.app.id.to_lowercase().contains(query)
        };
        let (open, installed): (Vec<_>, Vec<_>) = catalog
            .apps
            .iter()
            .filter(matches)
            .partition(|known| known.open);

        if !open.is_empty() {
            section("Open now", "named exactly as remapping sees them");
            for known in &open {
                self.list
                    .append(&app_row(app, picker, known, editing, sender));
            }
        } else if let Some(error) = &catalog.windows_error {
            say(&format!(
                "Keyloom could not ask which applications are open: {error}"
            ));
        }
        if !installed.is_empty() {
            section("Installed", "");
            for known in &installed {
                self.list
                    .append(&app_row(app, picker, known, editing, sender));
            }
        }
        if open.is_empty() && installed.is_empty() && (catalog.apps.is_empty() || !query.is_empty())
        {
            say("No application matches.");
        }
    }
}

/// One application in the picker: icon, name, where it stands, and a
/// check mark once chosen.
fn app_row(
    app: &App,
    picker: &Picker,
    known: &apps::KnownApp,
    editing: Option<&str>,
    sender: &ComponentSender<Shell>,
) -> gtk::Button {
    let elsewhere = app
        .scope_of_app(&known.app.id)
        .filter(|scope| Some(scope.id.as_str()) != editing)
        .map(|scope| scope.name.clone());
    let icon = match &known.icon {
        Some(apps::Icon::Name(name)) => gtk::Image::from_icon_name(name),
        Some(apps::Icon::Path(path)) => gtk::Image::from_file(path),
        None => gtk::Image::new(),
    };
    icon.set_pixel_size(20);
    let detail = elsewhere.as_ref().map_or_else(
        || {
            known
                .title
                .clone()
                .filter(|_| known.open && known.app.name != known.app.id)
                .unwrap_or_else(|| known.app.id.clone())
        },
        |scope| format!("already in {scope}"),
    );
    let name = gtk::Label::builder()
        .label(known.app.name.as_str())
        .css_classes(["heading"])
        .xalign(0.0)
        .build();
    if elsewhere.is_some() {
        name.add_css_class("dim-label");
    }
    let detail = gtk::Label::builder()
        .label(detail)
        .css_classes(["dim-label", "caption"])
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
    labels.set_hexpand(true);
    labels.append(&name);
    labels.append(&detail);
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    content.append(&icon);
    content.append(&labels);
    if picker.has(&known.app.id) {
        content.append(&gtk::Image::from_icon_name("object-select-symbolic"));
    }
    let row = gtk::Button::builder()
        .child(&content)
        .css_classes(["flat", "menu-item"])
        .build();
    sends(&row, sender, Message::PickerToggle(known.app.clone()));
    row
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::super::testing::Driver;
    use super::*;
    use crate::model::AppRef;

    fn known(id: &str, name: &str, open: bool) -> apps::KnownApp {
        apps::KnownApp {
            app: AppRef {
                id: id.to_owned(),
                name: name.to_owned(),
                aliases: Vec::new(),
            },
            icon: None,
            open,
            title: open.then(|| format!("{name} — a window")),
        }
    }

    /// What the desktop would answer: a browser open, an editor
    /// installed.
    fn catalog() -> apps::Catalog {
        apps::Catalog {
            apps: vec![
                known("org.mozilla.firefox", "Firefox", true),
                known("org.gnome.TextEditor", "Text Editor", false),
            ],
            windows_error: None,
        }
    }

    /// The window with the picker open and the desktop's answer in.
    fn picking() -> Driver {
        let driver = Driver::start();
        driver.press("Applications");
        driver.press("+ Add application");
        driver.expect_shown(&["Add an application", "Looking for applications…"]);
        // A test asks the desktop nothing: its answer is delivered.
        driver.deliver(Message::AppsCatalog(catalog()));
        driver
    }

    #[gtk::test]
    fn the_picker_lists_open_and_installed_applications() {
        let driver = picking();

        driver.expect_shown(&[
            "Open now",
            "named exactly as remapping sees them",
            "Firefox",
            "Firefox — a window",
            "Installed",
            "Text Editor",
            "org.gnome.TextEditor",
            "Choose one or more applications.",
        ]);
        assert!(!driver.can_press_last("Add"), "nothing is chosen yet");
    }

    #[gtk::test]
    fn choosing_an_application_adds_it_to_the_profile() {
        let driver = picking();

        driver.press("Firefox");
        driver.expect_shown(&["Chosen: Firefox"]);
        driver.press_last("Add");

        assert!(driver.app().picker.is_none());
        let scopes = driver.app().app_scopes().to_vec();
        assert_eq!(scopes.len(), 1);
        assert_eq!(scopes[0].name, "Firefox");
        assert_eq!(
            driver.app().app_scope.as_deref(),
            Some(scopes[0].id.as_str())
        );
        driver.expect_shown(&[
            "Application",
            "Change apps",
            "Remove application",
            &driver.app().app_scope_hint(&scopes[0]),
        ]);
    }

    #[gtk::test]
    fn a_key_remapped_for_one_application_is_marked_everywhere_else() {
        let driver = picking();
        driver.press("Firefox");
        driver.press_last("Add");
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        assert_eq!(driver.marked("cap-dot"), 0, "the remap shown needs no mark");

        driver.deliver(Message::SetAppScope(None));

        assert_eq!(driver.marked("cap-dot"), 1, "Caps differs in Firefox");
        driver.capture("deck-differs-elsewhere");
    }

    #[gtk::test]
    fn searching_narrows_the_list() {
        let driver = picking();

        driver.search("editor");

        assert!(!driver.shows("Firefox"));
        driver.expect_shown(&["Text Editor"]);
        driver.search("nothing like it");
        driver.expect_shown(&["No application matches."]);
    }

    #[gtk::test]
    fn an_unlisted_application_is_named_by_its_id() {
        let driver = picking();

        driver.type_into(CUSTOM_HINT, "com.example.Unlisted");
        driver.submit(CUSTOM_HINT);

        let chosen: Vec<String> = driver
            .app()
            .picker
            .as_ref()
            .map(|picker| picker.chosen.iter().map(|app| app.id.clone()).collect())
            .unwrap_or_default();
        assert_eq!(chosen, ["com.example.Unlisted"]);
    }

    #[gtk::test]
    fn cancel_and_escape_close_the_picker() {
        let driver = picking();
        driver.press("Cancel");
        assert!(driver.app().picker.is_none());
        assert!(!driver.shows("Add an application"));

        driver.press("+ Add application");
        driver.escape();
        assert!(driver.app().picker.is_none());
        assert!(driver.app().app_scopes().is_empty());
    }

    #[gtk::test]
    fn removing_an_application_is_asked_about_first() {
        let driver = picking();
        driver.press("Firefox");
        driver.press_last("Add");

        driver.press("Remove application");
        driver.expect_shown(&[
            "Remove Firefox?",
            "No key differs there yet. You can undo right after removing.",
        ]);
        driver.press("Remove application");

        assert!(driver.app().app_scopes().is_empty());
        assert!(!driver.shows("Change apps"));
    }

    /// Not a check: a picture of the picker for a person to judge.
    #[gtk::test]
    fn screenshot_the_picker() {
        let driver = picking();
        driver.press("Firefox");
        driver.capture("picker");
    }
}
