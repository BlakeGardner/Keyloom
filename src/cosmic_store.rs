//! Keyloom's settings kept with cosmic-config: one key per field of
//! [`KeyloomConfig`], under the app's id.

use cosmic::cosmic_config::{self, ConfigGet, ConfigSet};
use serde::de::DeserializeOwned;

use crate::config::{
    APP_ID, DeckZoom, KeyboardLayouts, KeyloomConfig, SetupState, Store, StoreError,
};

/// The version of the stored layout; cosmic-config keeps each
/// version's keys apart.
const VERSION: u64 = 1;

/// The store kept with cosmic-config.
pub struct CosmicStore(cosmic_config::Config);

impl CosmicStore {
    /// The store for this app, or `None` (having said why) when it
    /// cannot be opened.
    pub fn open() -> Option<Self> {
        match cosmic_config::Config::new(APP_ID, VERSION) {
            Ok(handle) => Some(Self(handle)),
            Err(err) => {
                eprintln!("keyloom: settings store unavailable: {err}");
                None
            }
        }
    }

    /// A store of a test's own, kept under `dir`.
    #[cfg(test)]
    pub fn at(dir: std::path::PathBuf) -> Self {
        Self(
            cosmic_config::Config::with_custom_path(APP_ID, VERSION, dir)
                .expect("a store under a temporary directory"),
        )
    }

    /// What is stored under `key`, if anything readable is: a key that
    /// is missing or no longer parses leaves its field at the default.
    fn stored<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.0.get(key).ok()
    }
}

impl Store for CosmicStore {
    fn load(&self) -> KeyloomConfig {
        let mut config = KeyloomConfig::default();
        if let Some(stored) = self.stored("active_profile") {
            config.active_profile = stored;
        }
        if let Some(stored) = self.stored("profiles") {
            config.profiles = stored;
        }
        if let Some(stored) = self.stored("custom_profiles") {
            config.custom_profiles = stored;
        }
        if let Some(stored) = self.stored("keyboard_layouts") {
            config.keyboard_layouts = stored;
        }
        if let Some(stored) = self.stored("setup") {
            config.setup = stored;
        }
        if let Some(stored) = self.stored("deck_zoom") {
            config.deck_zoom = stored;
        }
        if let Some(stored) = self.stored("keyboards") {
            config.keyboards = stored;
        }
        config
    }

    fn save(&self, config: &KeyloomConfig) -> Result<(), StoreError> {
        // One transaction, so a reader never sees half of a save.
        let tx = self.0.transaction();
        tx.set("active_profile", &config.active_profile)?;
        tx.set("profiles", &config.profiles)?;
        tx.set("custom_profiles", config.custom_profiles)?;
        tx.set("keyboard_layouts", &config.keyboard_layouts)?;
        tx.set("setup", config.setup)?;
        tx.set("deck_zoom", config.deck_zoom)?;
        tx.set("keyboards", &config.keyboards)?;
        Ok(tx.commit()?)
    }

    fn save_setup(&self, setup: SetupState) -> Result<(), StoreError> {
        Ok(self.0.set("setup", setup)?)
    }

    fn save_keyboard_layouts(&self, layouts: &KeyboardLayouts) -> Result<(), StoreError> {
        Ok(self.0.set("keyboard_layouts", layouts)?)
    }

    fn save_deck_zoom(&self, zoom: DeckZoom) -> Result<(), StoreError> {
        Ok(self.0.set("deck_zoom", zoom)?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde::Serialize;

    use super::*;
    use crate::config::tests::{magic_keyboard, terminal_group, terminal_scope};
    use crate::config::{LayoutOverride, StoredProfile};
    use crate::model::{Keyboards, Mapping, navigation_layer};
    use crate::monitor::KeyboardId;

    #[test]
    fn write_and_load_round_trip_through_the_store() {
        let dir = std::env::temp_dir().join(format!("keyloom-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = CosmicStore::at(dir.clone());

        let config = KeyloomConfig {
            active_profile: "laptop".to_owned(),
            profiles: vec![StoredProfile {
                id: "laptop".to_owned(),
                name: "Laptop".to_owned(),
                mappings: vec![
                    (
                        "CapsLock".to_owned(),
                        Mapping {
                            tap: Some("Escape".to_owned()),
                            hold: Some("Control".to_owned()),
                            device: "all".to_owned(),
                            ..Mapping::default()
                        },
                    ),
                    // The same key, kept normal in the terminal.
                    (
                        "CapsLock".to_owned(),
                        Mapping {
                            device: "all".to_owned(),
                            app: "app-1".to_owned(),
                            normal: true,
                            ..Mapping::default()
                        },
                    ),
                ],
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
                devices: HashMap::from([(
                    KeyboardId::new(
                        evdev::InputId::new(evdev::BusType::BUS_USB, 1, 2, 1),
                        Some("serial-1"),
                        None,
                        "Keyboard",
                    ),
                    LayoutOverride {
                        form: Some(3),
                        iso: Some(true),
                    },
                )]),
            },
            setup: SetupState::Complete,
            deck_zoom: DeckZoom::Percent(150),
            keyboards: Keyboards::from([magic_keyboard()]),
        };
        store.save(&config).unwrap();
        assert_eq!(store.load(), config);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn existing_store_without_keyboard_layouts_preserves_profiles() {
        let dir =
            std::env::temp_dir().join(format!("keyloom-legacy-config-test-{}", std::process::id()));
        let store = CosmicStore::at(dir.clone());
        let handle = &store.0;
        let profiles = vec![StoredProfile {
            id: "existing".to_owned(),
            name: "Existing profile".to_owned(),
            ..StoredProfile::default()
        }];
        handle.set("profiles", &profiles).unwrap();
        handle.set("active_profile", "existing").unwrap();
        handle.set("custom_profiles", 5_u32).unwrap();

        let loaded = store.load();
        assert_eq!(loaded.profiles, profiles);
        assert_eq!(loaded.active_profile, "existing");
        assert_eq!(loaded.custom_profiles, 5);
        assert_eq!(loaded.keyboard_layouts, KeyboardLayouts::default());
        assert_eq!(
            loaded.setup,
            SetupState::NotStarted,
            "an existing store without a setup record has not been through setup"
        );
        assert_eq!(
            loaded.deck_zoom,
            DeckZoom::Fit,
            "a store from before zooming shows the deck fitted to the window"
        );
        assert!(
            loaded.keyboards.is_empty(),
            "a store from before keyboards were remembered has none"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Profiles saved before layers, application scopes, and shortcut
    /// groups existed lack those fields, and their mappings lack the
    /// application scope; they load with none rather than failing.
    #[test]
    fn profiles_stored_without_layers_still_load() {
        let dir = std::env::temp_dir().join(format!(
            "keyloom-prelayer-config-test-{}",
            std::process::id()
        ));
        let store = CosmicStore::at(dir.clone());
        let handle = &store.0;
        #[derive(Serialize)]
        struct OldMapping {
            tap: Option<String>,
            hold: Option<String>,
            device: String,
            swap: bool,
        }
        #[derive(Serialize)]
        struct OldProfile {
            id: String,
            name: String,
            mappings: Vec<(String, OldMapping)>,
        }
        let old = vec![OldProfile {
            id: "laptop".to_owned(),
            name: "Laptop".to_owned(),
            mappings: vec![(
                "CapsLock".to_owned(),
                OldMapping {
                    tap: Some("Escape".to_owned()),
                    hold: None,
                    device: "all".to_owned(),
                    swap: false,
                },
            )],
        }];
        handle.set("profiles", &old).unwrap();

        let loaded = store.load();
        assert_eq!(loaded.profiles.len(), 1);
        assert_eq!(loaded.profiles[0].name, "Laptop");
        assert_eq!(
            loaded.profiles[0].mappings,
            vec![(
                "CapsLock".to_owned(),
                Mapping {
                    tap: Some("Escape".to_owned()),
                    device: "all".to_owned(),
                    ..Mapping::default()
                },
            )],
            "an old mapping applies in every application"
        );
        assert!(loaded.profiles[0].layers.is_empty());
        assert!(loaded.profiles[0].apps.is_empty());
        assert!(loaded.profiles[0].groups.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
