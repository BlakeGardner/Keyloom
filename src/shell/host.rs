//! What the desktop offers the application, reached without a toolkit:
//! where settings are kept, the installed applications, and the default
//! browser.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use freedesktop_desktop_entry as fde;
use futures::future::BoxFuture;

use crate::app::Host;
use crate::apps::{Icon, KnownApp};
use crate::config::Store;
use crate::file_store::FileStore;
use crate::model::AppRef;

/// What this desktop offers the application.
pub fn host() -> Host {
    Host {
        settings: FileStore::open().map(|store| Box::new(store) as Box<dyn Store>),
        installed_apps,
        open_url,
    }
}

/// Installed applications, from the desktop entries the menus show:
/// those that are applications, not hidden, and meant for this desktop.
/// The user's own entries come first, and an entry replaces any later
/// one of the same id.
///
/// Each icon is found here, once, as the file the picker draws: finding
/// one asks the desktop for its icon theme, too slow to do as the list
/// is drawn.
pub fn installed_apps() -> Vec<KnownApp> {
    let locales = fde::get_languages_from_env();
    let desktop = fde::current_desktop().unwrap_or_default();
    let theme = freedesktop_icons::default_theme_gtk();
    let mut seen = std::collections::HashSet::new();
    fde::Iter::new(fde::default_paths())
        .entries(Some(&locales))
        .filter(|entry| shown_in_menus(entry, &desktop))
        .filter(|entry| seen.insert(entry.id().to_owned()))
        .filter_map(|entry| known_app(&entry, &locales))
        .map(|mut app| {
            app.icon = app
                .icon
                .and_then(|icon| icon_file(&icon, PICKER_ICON_SIZE, theme.as_deref()))
                .map(Icon::Path);
            app
        })
        .collect()
}

/// The size the picker draws an application's icon at, in pixels.
const PICKER_ICON_SIZE: u16 = 20;

/// Whether an entry is one the menus would show on this desktop.
fn shown_in_menus(entry: &fde::DesktopEntry, desktop: &[String]) -> bool {
    let is_application = entry.type_().is_none_or(|kind| kind == "Application");
    if !is_application || entry.no_display() || entry.hidden() || entry.exec().is_none() {
        return false;
    }
    let on_this_desktop = |names: &[&str]| {
        names.iter().any(|name| {
            desktop
                .iter()
                .any(|current| current.eq_ignore_ascii_case(name))
        })
    };
    if let Some(only) = entry.only_show_in()
        && !on_this_desktop(&only)
    {
        return false;
    }
    if let Some(not) = entry.not_show_in()
        && on_this_desktop(&not)
    {
        return false;
    }
    true
}

/// An entry as the picker offers it, or `None` for one without a name.
fn known_app(entry: &fde::DesktopEntry, locales: &[String]) -> Option<KnownApp> {
    let id = entry.id().to_owned();
    let name = entry.name(locales)?.into_owned();
    // A desktop entry's StartupWMClass names the windows of applications
    // that run through XWayland, which need not be the entry's own.
    let aliases = entry
        .startup_wm_class()
        .filter(|class| !class.is_empty() && *class != id)
        .map(str::to_owned)
        .into_iter()
        .collect();
    let icon = entry.icon().filter(|icon| !icon.is_empty()).map(|icon| {
        if Path::new(icon).is_absolute() {
            Icon::Path(PathBuf::from(icon))
        } else {
            Icon::Name(icon.to_owned())
        }
    });
    Some(KnownApp {
        app: AppRef { id, name, aliases },
        icon,
        open: false,
        title: None,
    })
}

/// Hand `url` to the default browser through `xdg-open`, the desktop's
/// own way to open a page; whether that started.
fn open_url(url: String) -> BoxFuture<'static, bool> {
    Box::pin(async move {
        tokio::process::Command::new("xdg-open")
            .arg(&url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    })
}

/// The file of an icon named by a desktop entry, in the icon theme
/// `theme` or the ones it falls back to, at about `size` pixels.
fn icon_file(icon: &Icon, size: u16, theme: Option<&str>) -> Option<PathBuf> {
    match icon {
        Icon::Path(path) => path.is_file().then(|| path.clone()),
        Icon::Name(name) => {
            let mut lookup = freedesktop_icons::lookup(name).with_size(size).with_cache();
            if let Some(theme) = theme {
                lookup = lookup.with_theme(theme);
            }
            lookup.find()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> fde::DesktopEntry {
        fde::DesktopEntry::from_str(
            PathBuf::from("/usr/share/applications/org.example.App.desktop"),
            text,
            Some(&["en".to_owned()]),
        )
        .expect("a valid entry")
    }

    #[test]
    fn an_entry_is_read_as_the_picker_offers_it() {
        let app = known_app(
            &entry(
                "[Desktop Entry]\nType=Application\nName=Example\nExec=example\n\
                 Icon=example-icon\nStartupWMClass=example-x11\n",
            ),
            &["en".to_owned()],
        )
        .expect("named");

        assert_eq!(app.app.id, "org.example.App");
        assert_eq!(app.app.name, "Example");
        assert_eq!(app.app.aliases, ["example-x11"]);
        assert_eq!(app.icon, Some(Icon::Name("example-icon".to_owned())));
    }

    #[test]
    fn an_icon_given_as_a_file_is_used_only_when_the_file_is_there() {
        let dir = std::env::temp_dir().join(format!("keyloom-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("the folder is made");
        let there = dir.join("app.png");
        std::fs::write(&there, b"").expect("the file is written");

        assert_eq!(
            icon_file(&Icon::Path(there.clone()), PICKER_ICON_SIZE, None),
            Some(there)
        );
        assert_eq!(
            icon_file(&Icon::Path(dir.join("gone.png")), PICKER_ICON_SIZE, None),
            None
        );
        std::fs::remove_dir_all(&dir).expect("the folder is removed");
    }

    #[test]
    fn hidden_entries_and_other_desktops_entries_stay_out_of_the_menus() {
        let desktop = vec!["GNOME".to_owned()];
        let base = "[Desktop Entry]\nType=Application\nName=Example\nExec=example\n";
        assert!(shown_in_menus(&entry(base), &desktop));
        assert!(!shown_in_menus(
            &entry(&format!("{base}NoDisplay=true\n")),
            &desktop
        ));
        assert!(!shown_in_menus(
            &entry(&format!("{base}OnlyShowIn=KDE;\n")),
            &desktop
        ));
        assert!(shown_in_menus(
            &entry(&format!("{base}OnlyShowIn=GNOME;\n")),
            &desktop
        ));
        assert!(!shown_in_menus(
            &entry(&format!("{base}NotShowIn=GNOME;\n")),
            &desktop
        ));
        assert!(!shown_in_menus(
            &entry("[Desktop Entry]\nType=Link\nName=Example\nURL=https://example.org\n"),
            &desktop
        ));
    }
}
