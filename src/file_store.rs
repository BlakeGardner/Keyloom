//! Keyloom's settings kept in a file of its own:
//! `$XDG_CONFIG_HOME/keyloom/settings.json` (usually under `~/.config`).
//!
//! The file is one JSON document holding everything
//! [`KeyloomConfig`] does. It is replaced whole on every save, by
//! writing a new file beside it and renaming that over it, so a save
//! that is interrupted leaves the old settings, never half of the new.
//! Fields a newer Keyloom added are missing from an older file, and
//! read as their defaults.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::{
    DeckZoom, KeyboardLayouts, KeyloomConfig, LayoutOverride, SetupState, Store, StoreError,
    StoredProfile,
};
use crate::model::Keyboards;
use crate::monitor::KeyboardId;

/// The layout of the document, should it ever have to change.
const VERSION: u32 = 1;

/// The file's name inside Keyloom's configuration directory.
const FILE: &str = "settings.json";

/// What the file holds. It is [`KeyloomConfig`] with one difference:
/// JSON objects are keyed by strings, so the display choices made for
/// each keyboard are a list of pairs rather than a map.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Document {
    version: u32,
    active_profile: String,
    profiles: Vec<StoredProfile>,
    custom_profiles: u32,
    layout: LayoutOverride,
    keyboard_layouts: Vec<(KeyboardId, LayoutOverride)>,
    setup: SetupState,
    deck_zoom: DeckZoom,
    keyboards: Keyboards,
}

impl Default for Document {
    fn default() -> Self {
        Self::from(&KeyloomConfig::default())
    }
}

impl From<&KeyloomConfig> for Document {
    fn from(config: &KeyloomConfig) -> Self {
        // In a settled order, so the file changes only where the
        // settings did.
        let mut keyboard_layouts: Vec<_> = config
            .keyboard_layouts
            .devices
            .iter()
            .map(|(keyboard, layout)| (keyboard.clone(), *layout))
            .collect();
        keyboard_layouts.sort_by_key(|(keyboard, _)| keyboard.scope_id());
        Self {
            version: VERSION,
            active_profile: config.active_profile.clone(),
            profiles: config.profiles.clone(),
            custom_profiles: config.custom_profiles,
            layout: config.keyboard_layouts.all,
            keyboard_layouts,
            setup: config.setup,
            deck_zoom: config.deck_zoom,
            keyboards: config.keyboards.clone(),
        }
    }
}

impl From<Document> for KeyloomConfig {
    fn from(document: Document) -> Self {
        Self {
            active_profile: document.active_profile,
            profiles: document.profiles,
            custom_profiles: document.custom_profiles,
            keyboard_layouts: KeyboardLayouts {
                all: document.layout,
                devices: document.keyboard_layouts.into_iter().collect(),
            },
            setup: document.setup,
            deck_zoom: document.deck_zoom,
            keyboards: document.keyboards,
        }
    }
}

/// The store kept in a file.
pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    /// The store for this user, or `None` (having said why) when there
    /// is no home directory to keep it in.
    #[cfg(feature = "gtk")]
    pub fn open() -> Option<Self> {
        let Some(home) = crate::xremap::config_home() else {
            eprintln!("keyloom: settings store unavailable: no home directory");
            return None;
        };
        Some(Self::at(home.join("keyloom")))
    }

    /// The store kept under `dir`.
    pub fn at(dir: PathBuf) -> Self {
        Self {
            path: dir.join(FILE),
        }
    }

    /// What the file holds, or `None` when there is no file yet.
    ///
    /// # Errors
    ///
    /// Fails when the file is there and cannot be read, or is not a
    /// document this Keyloom understands.
    fn read(&self) -> io::Result<Option<Document>> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let document: Document = serde_json::from_str(&text)?;
        if document.version > VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "it was written by a newer Keyloom (layout {}, this one reads {VERSION})",
                    document.version
                ),
            ));
        }
        Ok(Some(document))
    }

    /// Replace the file with `document`.
    fn write(&self, document: &Document) -> io::Result<()> {
        let Some(dir) = self.path.parent() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the settings file has no directory",
            ));
        };
        fs::create_dir_all(dir)?;
        let mut text = serde_json::to_string_pretty(document)?;
        text.push('\n');
        // Beside the file, so the rename stays on one filesystem.
        let draft = self.path.with_extension("json.new");
        fs::write(&draft, text)?;
        fs::rename(&draft, &self.path)
    }

    /// Change one part of what is stored, leaving the rest as the file
    /// has it.
    fn update(&self, change: impl FnOnce(&mut Document)) -> Result<(), StoreError> {
        let mut document = self.read()?.unwrap_or_default();
        change(&mut document);
        Ok(self.write(&document)?)
    }

    /// Where a file that could not be read is kept, out of the way of
    /// the settings that replace it.
    fn set_aside(path: &Path) -> PathBuf {
        path.with_extension("unreadable.json")
    }
}

impl Store for FileStore {
    fn load(&self) -> KeyloomConfig {
        match self.read() {
            Ok(Some(document)) => document.into(),
            Ok(None) => KeyloomConfig::default(),
            Err(error) => {
                // The next save replaces the file, so what could not be
                // read is kept beside it rather than lost.
                let kept = Self::set_aside(&self.path);
                eprintln!(
                    "keyloom: settings in {} could not be read ({error}); starting afresh",
                    self.path.display()
                );
                match fs::copy(&self.path, &kept) {
                    Ok(_) => eprintln!("keyloom: the old file is kept as {}", kept.display()),
                    Err(error) => eprintln!("keyloom: and could not be kept aside: {error}"),
                }
                KeyloomConfig::default()
            }
        }
    }

    fn save(&self, config: &KeyloomConfig) -> Result<(), StoreError> {
        Ok(self.write(&Document::from(config))?)
    }

    fn save_setup(&self, setup: SetupState) -> Result<(), StoreError> {
        self.update(|document| document.setup = setup)
    }

    fn save_keyboard_layouts(&self, layouts: &KeyboardLayouts) -> Result<(), StoreError> {
        self.update(|document| {
            let whole = Document::from(&KeyloomConfig {
                keyboard_layouts: layouts.clone(),
                ..KeyloomConfig::default()
            });
            document.layout = whole.layout;
            document.keyboard_layouts = whole.keyboard_layouts;
        })
    }

    fn save_deck_zoom(&self, zoom: DeckZoom) -> Result<(), StoreError> {
        self.update(|document| document.deck_zoom = zoom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::tests::{magic_keyboard, terminal_group, terminal_scope};
    use crate::model::{Mapping, navigation_layer};
    use crate::testing::TempDir;

    /// A configuration with something in every part.
    fn full() -> KeyloomConfig {
        let keyboard = KeyboardId::new(
            evdev::InputId::new(evdev::BusType::BUS_USB, 1, 2, 1),
            Some("serial-1"),
            None,
            "Keyboard",
        );
        KeyloomConfig {
            active_profile: "laptop".to_owned(),
            profiles: vec![StoredProfile {
                id: "laptop".to_owned(),
                name: "Laptop".to_owned(),
                mappings: vec![(
                    "CapsLock".to_owned(),
                    Mapping {
                        tap: Some("Escape".to_owned()),
                        hold: Some("Left Control".to_owned()),
                        device: "all".to_owned(),
                        ..Mapping::default()
                    },
                )],
                layers: vec![navigation_layer()],
                apps: vec![terminal_scope()],
                groups: vec![terminal_group()],
            }],
            custom_profiles: 3,
            keyboard_layouts: KeyboardLayouts {
                all: LayoutOverride {
                    form: Some(1),
                    iso: None,
                },
                devices: [(
                    keyboard,
                    LayoutOverride {
                        form: Some(5),
                        iso: Some(true),
                    },
                )]
                .into(),
            },
            setup: SetupState::Complete,
            deck_zoom: DeckZoom::Percent(125),
            keyboards: Keyboards::from([magic_keyboard()]),
        }
    }

    #[test]
    fn a_new_store_holds_the_defaults_and_writes_nothing() {
        let dir = TempDir::new("file-store-new");
        let store = FileStore::at(dir.path().join("keyloom"));

        assert_eq!(store.load(), KeyloomConfig::default());
        assert!(
            !dir.path().join("keyloom").exists(),
            "reading makes no file"
        );
    }

    #[test]
    fn everything_saved_is_loaded_again() {
        let dir = TempDir::new("file-store-round-trip");
        let store = FileStore::at(dir.path().join("keyloom"));

        store.save(&full()).unwrap();

        assert_eq!(FileStore::at(dir.path().join("keyloom")).load(), full());
        let leftovers = fs::read_dir(dir.path().join("keyloom")).unwrap().count();
        assert_eq!(leftovers, 1, "only the settings file is left behind");
    }

    #[test]
    fn one_choice_is_saved_without_touching_the_rest() {
        let dir = TempDir::new("file-store-partial");
        let store = FileStore::at(dir.path().to_path_buf());
        store.save(&full()).unwrap();

        store.save_deck_zoom(DeckZoom::Fit).unwrap();
        store.save_setup(SetupState::NotStarted).unwrap();
        let layouts = KeyboardLayouts {
            all: LayoutOverride {
                form: Some(4),
                iso: Some(false),
            },
            ..KeyboardLayouts::default()
        };
        store.save_keyboard_layouts(&layouts).unwrap();

        let expected = KeyloomConfig {
            deck_zoom: DeckZoom::Fit,
            setup: SetupState::NotStarted,
            keyboard_layouts: layouts,
            ..full()
        };
        assert_eq!(store.load(), expected);
    }

    /// A choice can be the first thing ever saved.
    #[test]
    fn one_choice_can_start_the_file() {
        let dir = TempDir::new("file-store-first");
        let store = FileStore::at(dir.path().join("keyloom"));

        store.save_deck_zoom(DeckZoom::Percent(150)).unwrap();

        let loaded = store.load();
        assert_eq!(loaded.deck_zoom, DeckZoom::Percent(150));
        assert!(loaded.profiles.is_empty());
    }

    /// A file from before a field existed reads with that field's
    /// default, and one from a Keyloom with more fields reads the ones
    /// this Keyloom knows.
    #[test]
    fn a_file_with_fewer_or_more_fields_still_loads() {
        let dir = TempDir::new("file-store-fields");
        fs::write(
            dir.path().join(FILE),
            r#"{ "version": 1, "active_profile": "work", "custom_profiles": 2, "later": true }"#,
        )
        .unwrap();

        let loaded = FileStore::at(dir.path().to_path_buf()).load();

        assert_eq!(loaded.active_profile, "work");
        assert_eq!(loaded.custom_profiles, 2);
        assert_eq!(loaded.deck_zoom, DeckZoom::default());
        assert!(loaded.keyboards.is_empty());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_kept_aside_not_lost() {
        let dir = TempDir::new("file-store-unreadable");
        let path = dir.path().join(FILE);
        fs::write(&path, "{ not json").unwrap();
        let store = FileStore::at(dir.path().to_path_buf());

        assert_eq!(store.load(), KeyloomConfig::default());
        store.save(&full()).unwrap();

        let kept = fs::read_to_string(FileStore::set_aside(&path)).unwrap();
        assert_eq!(kept, "{ not json");
        assert_eq!(store.load(), full());
    }

    /// A newer Keyloom's layout is not guessed at, nor written over
    /// without a copy.
    #[test]
    fn a_newer_layout_is_left_alone() {
        let dir = TempDir::new("file-store-newer");
        let path = dir.path().join(FILE);
        let newer = r#"{ "version": 2, "active_profile": "work" }"#;
        fs::write(&path, newer).unwrap();
        let store = FileStore::at(dir.path().to_path_buf());

        assert_eq!(store.load(), KeyloomConfig::default());
        assert!(store.save_deck_zoom(DeckZoom::Fit).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), newer);
        assert_eq!(
            fs::read_to_string(FileStore::set_aside(&path)).unwrap(),
            newer
        );
    }
}
