//! The application picker: a dialog listing the applications open
//! right now, named exactly as remapping sees them, then the installed
//! ones, with a way to type a name for anything else.

use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, IntoElement, ParentElement, Stateful, StatefulInteractiveElement,
    Styled, div, img, px,
};

use super::Shell;
use super::widgets::{
    Dialog, body, caption, check_mark, disabled_if, eyebrow, flat, footer, heading, muted, plain,
    row, sends, suggested,
};
use crate::app::{Message, Picker, PickerTarget};
use crate::apps;

/// What the search field offers to look for.
pub const SEARCH_HINT: &str = "Search applications…";

/// What the field for an unlisted application asks for.
pub const CUSTOM_HINT: &str = "Not listed? Type the id its windows report…";

/// The picker, while one is open.
pub fn render(shell: &Shell, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let app = &shell.app;
    let picker = app.picker.as_ref()?;
    let (title, confirm) = match &picker.target {
        PickerTarget::Scope(_) => ("Change applications", "Save"),
        PickerTarget::NewScope | PickerTarget::Group(_) => ("Add an application", "Add"),
    };

    let search = Input::new(&shell.fields.picker.state)
        .id("picker-search")
        .small()
        .w_full();
    let list = list(shell, picker, cx);
    // Anything not listed: open it and it shows under "Open now", or
    // name it by the id its windows report.
    let unlisted = h_flex()
        .items_center()
        .gap(px(8.0))
        .child(
            Input::new(&shell.fields.custom.state)
                .id("picker-custom")
                .small()
                .flex_1(),
        )
        .child(plain("add-custom", "Add", cx).on_click(sends(cx, Message::PickerAddCustom)));

    let names: Vec<&str> = picker.chosen.iter().map(|app| app.name.as_str()).collect();
    let chosen = if names.is_empty() {
        muted("Choose one or more applications.", cx)
    } else {
        body(format!("Chosen: {}", names.join(", ")))
    };
    let foot = footer(
        [chosen.flex_1().into_any_element()],
        [
            flat("picker-cancel", "Cancel")
                .on_click(sends(cx, Message::PickerCancel))
                .into_any_element(),
            disabled_if(
                suggested("picker-confirm", confirm),
                picker.chosen.is_empty(),
            )
            .on_click(sends(cx, Message::PickerConfirm))
            .into_any_element(),
        ],
    );

    Some(
        Dialog::new("picker", title)
            .size(520.0, 560.0)
            .body(search)
            .body(list)
            .footer(v_flex().gap(px(10.0)).child(unlisted).child(foot))
            .render(cx)
            .into_any_element(),
    )
}

/// The list: the open applications, then the installed ones, or what
/// stands in for them.
fn list(shell: &Shell, picker: &Picker, cx: &mut Context<Shell>) -> Div {
    let mut list = v_flex().gap(px(2.0));
    let Some(catalog) = &picker.catalog else {
        return list.child(muted("Looking for applications…", cx).mt(px(12.0)));
    };
    let editing = match &picker.target {
        PickerTarget::Scope(id) => Some(id.as_str()),
        PickerTarget::NewScope | PickerTarget::Group(_) => None,
    };
    let query = picker.query.trim().to_lowercase();
    let matches = |known: &&apps::KnownApp| {
        query.is_empty()
            || known.app.name.to_lowercase().contains(&query)
            || known.app.id.to_lowercase().contains(&query)
    };
    let (open, installed): (Vec<_>, Vec<_>) = catalog
        .apps
        .iter()
        .filter(matches)
        .partition(|known| known.open);

    let section = |label: &'static str, about: &'static str, cx: &Context<Shell>| {
        h_flex()
            .items_baseline()
            .gap(px(8.0))
            .mt(px(8.0))
            .px(px(10.0))
            .child(eyebrow(label, cx))
            .when(!about.is_empty(), |row| row.child(caption(about, cx)))
    };
    if !open.is_empty() {
        list = list.child(section(
            "Open now",
            "named exactly as remapping sees them",
            cx,
        ));
        for (index, known) in open.iter().enumerate() {
            list = list.child(app_row(
                shell,
                picker,
                known,
                editing,
                ("open-app", index),
                cx,
            ));
        }
    } else if let Some(error) = &catalog.windows_error {
        list = list.child(
            muted(
                format!("Keyloom could not ask which applications are open: {error}"),
                cx,
            )
            .mt(px(12.0))
            .px(px(10.0)),
        );
    }
    if !installed.is_empty() {
        list = list.child(section("Installed", "", cx));
        for (index, known) in installed.iter().enumerate() {
            list = list.child(app_row(
                shell,
                picker,
                known,
                editing,
                ("installed-app", index),
                cx,
            ));
        }
    }
    if open.is_empty() && installed.is_empty() && (catalog.apps.is_empty() || !query.is_empty()) {
        list = list.child(
            muted("No application matches.", cx)
                .mt(px(12.0))
                .px(px(10.0)),
        );
    }
    list
}

/// One application in the picker: icon, name, where it stands, and a
/// check mark once chosen.
fn app_row(
    shell: &Shell,
    picker: &Picker,
    known: &apps::KnownApp,
    editing: Option<&str>,
    id: (&'static str, usize),
    cx: &mut Context<Shell>,
) -> Stateful<Div> {
    let app = &shell.app;
    let colors = cx.theme().colors;
    let elsewhere = app
        .scope_of_app(&known.app.id)
        .filter(|scope| Some(scope.id.as_str()) != editing)
        .map(|scope| scope.name.clone());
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
    // The host found the icon's file when it listed the applications.
    let icon = match &known.icon {
        Some(apps::Icon::Path(path)) => Some(path.clone()),
        Some(apps::Icon::Name(_)) | None => None,
    }
    .map(|path| img(path).size(px(20.0)).flex_shrink_0().into_any_element())
    .unwrap_or_else(|| {
        div()
            .size(px(20.0))
            .flex_shrink_0()
            .rounded(px(5.0))
            .bg(colors.secondary)
            .into_any_element()
    });
    let dim = elsewhere.is_some();
    row(id, cx)
        .child(icon)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.0))
                .child(
                    heading(known.app.name.clone())
                        .when(dim, |name| name.text_color(colors.muted_foreground)),
                )
                .child(caption(detail, cx).truncate()),
        )
        .when(picker.has(&known.app.id), |row| row.child(check_mark(cx)))
        .on_click(sends(cx, Message::PickerToggle(known.app.clone())))
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::super::deck::Mark;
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
    fn picking(cx: &mut TestAppContext) -> Driver<'_> {
        let mut driver = Driver::start(cx);
        driver.press("Applications");
        driver.press("Add application");
        driver.expect_shown(&["Add an application", "Looking for applications…"]);
        // A test asks the desktop nothing: its answer is delivered.
        driver.deliver(Message::AppsCatalog(catalog()));
        driver
    }

    #[gpui_kit::test]
    fn the_picker_lists_open_and_installed_applications(cx: &mut TestAppContext) {
        let mut driver = picking(cx);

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

    #[gpui_kit::test]
    fn choosing_an_application_adds_it_to_the_profile(cx: &mut TestAppContext) {
        let mut driver = picking(cx);

        driver.press("Firefox");
        driver.expect_shown(&["Chosen: Firefox"]);
        driver.press_last("Add");

        assert!(driver.app(|app| app.picker.is_none()));
        let scopes = driver.app(|app| app.app_scopes().to_vec());
        assert_eq!(scopes.len(), 1);
        assert_eq!(scopes[0].name, "Firefox");
        assert_eq!(
            driver.app(|app| app.app_scope.clone()).as_deref(),
            Some(scopes[0].id.as_str())
        );
        let hint = driver.app(|app| app.app_scope_hint(&scopes[0]));
        driver.expect_shown(&["Application", "Change apps", "Remove application", &hint]);
    }

    #[gpui_kit::test]
    fn a_key_remapped_for_one_application_is_marked_everywhere_else(cx: &mut TestAppContext) {
        let mut driver = picking(cx);
        driver.press("Firefox");
        driver.press_last("Add");
        driver.press("Caps");
        driver.press("Escape");
        driver.press("Done");
        assert_eq!(
            driver.marked(Mark::Elsewhere),
            0,
            "the remap shown needs no mark"
        );

        driver.deliver(Message::SetAppScope(None));

        assert_eq!(driver.marked(Mark::Elsewhere), 1, "Caps differs in Firefox");
    }

    #[gpui_kit::test]
    fn searching_narrows_the_list(cx: &mut TestAppContext) {
        let mut driver = picking(cx);

        driver.search("editor");

        assert!(!driver.shows("Firefox"));
        driver.expect_shown(&["Text Editor"]);
        driver.search("nothing like it");
        driver.expect_shown(&["No application matches."]);
    }

    #[gpui_kit::test]
    fn an_unlisted_application_is_named_by_its_id(cx: &mut TestAppContext) {
        let mut driver = picking(cx);

        driver.type_into(CUSTOM_HINT, "com.example.Unlisted");
        driver.submit(CUSTOM_HINT);

        let chosen: Vec<String> = driver.app(|app| {
            app.picker
                .as_ref()
                .map(|picker| picker.chosen.iter().map(|app| app.id.clone()).collect())
                .unwrap_or_default()
        });
        assert_eq!(chosen, ["com.example.Unlisted"]);
    }

    #[gpui_kit::test]
    fn cancel_and_escape_close_the_picker(cx: &mut TestAppContext) {
        let mut driver = picking(cx);
        driver.press("Cancel");
        assert!(driver.app(|app| app.picker.is_none()));
        assert!(!driver.shows("Add an application"));

        driver.press("Add application");
        driver.escape();
        assert!(driver.app(|app| app.picker.is_none()));
        assert!(driver.app(|app| app.app_scopes().is_empty()));
    }

    #[gpui_kit::test]
    fn removing_an_application_is_asked_about_first(cx: &mut TestAppContext) {
        let mut driver = picking(cx);
        driver.press("Firefox");
        driver.press_last("Add");

        driver.press("Remove application");
        driver.expect_shown(&[
            "Remove Firefox?",
            "No key differs there yet. You can undo right after removing.",
        ]);
        driver.press("Remove application");

        assert!(driver.app(|app| app.app_scopes().is_empty()));
        assert!(!driver.shows("Change apps"));
    }
}
