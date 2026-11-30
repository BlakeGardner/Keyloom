//! Keyloom's persistent configuration model, stored via cosmic-config.
//!
//! This internal model — not the generated xremap YAML — is the source
//! of truth for profiles and their mappings. It is saved under
//! `~/.config/cosmic/io.github.blakegardner.Keyloom/` and reloaded on
//! the next launch; the xremap file is regenerated from it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::{self, AppScope, Group, Keyboards, Layer, Maps, Profile};
use crate::monitor::KeyboardId;

/// The application id, shared with the `cosmic::Application` impl.
pub const APP_ID: &str = "io.github.blakegardner.Keyloom";

/// One stored profile: identity plus its ordered key mappings,
/// layers, application scopes, and shortcut groups.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredProfile {
    pub id: String,
    pub name: String,
    pub mappings: Maps,
    /// Absent from stores written before layers existed.
    #[serde(default)]
    pub layers: Vec<Layer>,
    /// Absent from stores written before application scopes existed.
    #[serde(default)]
    pub apps: Vec<AppScope>,
    /// Absent from stores written before shortcut groups were kept.
    #[serde(default)]
    pub groups: Vec<Group>,
}

/// The app's in-memory profile state, as loaded from the store.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileState {
    pub profiles: Vec<Profile>,
    pub maps: HashMap<String, Maps>,
    pub layers: HashMap<String, Vec<Layer>>,
    pub apps: HashMap<String, Vec<AppScope>>,
    pub groups: HashMap<String, Vec<Group>>,
    /// The keyboards that mappings and layer jobs are limited to, by
    /// device scope id.
    pub keyboards: Keyboards,
    /// The active profile id, falling back to the first profile.
    pub active: String,
    pub custom_profiles: u32,
}

/// Manual display choices; each absent value follows automatic detection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutOverride {
    pub form: Option<usize>,
    pub iso: Option<bool>,
}

/// Display preferences belong to keyboards, independently of remap profiles.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardLayouts {
    pub all: LayoutOverride,
    pub devices: HashMap<KeyboardId, LayoutOverride>,
}

/// How large the deck is drawn: fitted to the window, or a chosen
/// percentage of its natural size ([`crate::zoom`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeckZoom {
    /// As large as the window allows, up to the natural size.
    #[default]
    Fit,
    /// A fixed percentage of the natural size, whatever the window.
    Percent(u16),
}

/// Where first-run setup stands, so it opens on its own only until the
/// user has been through it once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetupState {
    /// Never shown: it opens with the next launch.
    #[default]
    NotStarted,
    /// Closed before everything was in order; reopen it from the menu.
    Deferred,
    /// Every step was in order (or only waiting for a new login).
    Complete,
}

/// What went wrong saving something.
pub type StoreError = Box<dyn std::error::Error>;

/// Where Keyloom keeps what it remembers between sessions.
///
/// The application reads it once, as it starts, and afterwards only
/// writes: everything after a change to the profiles, or one display
/// choice on its own, which rewrites nothing else. It names no
/// storage: [`crate::cosmic_store::CosmicStore`] is the one there is.
pub trait Store {
    /// Everything stored, with defaults for whatever is missing (a
    /// fresh install has nothing stored at all).
    fn load(&self) -> KeyloomConfig;

    /// Save everything.
    fn save(&self, config: &KeyloomConfig) -> Result<(), StoreError>;

    fn save_setup(&self, setup: SetupState) -> Result<(), StoreError>;

    fn save_keyboard_layouts(&self, layouts: &KeyboardLayouts) -> Result<(), StoreError>;

    fn save_deck_zoom(&self, zoom: DeckZoom) -> Result<(), StoreError>;
}

/// Everything Keyloom persists between sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyloomConfig {
    /// Profile that was active when the app last saved.
    pub active_profile: String,
    /// All profiles with their mappings; empty on a fresh install.
    pub profiles: Vec<StoredProfile>,
    /// Counter used to mint unique ids for user-created profiles.
    pub custom_profiles: u32,
    pub keyboard_layouts: KeyboardLayouts,
    pub setup: SetupState,
    /// Absent from stores written before the deck could be zoomed.
    pub deck_zoom: DeckZoom,
    /// The keyboards remaps are limited to, so they keep naming and
    /// matching them while unplugged. Absent from stores written before
    /// keyboards were remembered, whose remaps name event nodes instead.
    pub keyboards: Keyboards,
}

impl KeyloomConfig {
    /// Snapshot the app's in-memory profile state for saving.
    pub fn snapshot(
        state: &ProfileState,
        keyboard_layouts: &KeyboardLayouts,
        setup: SetupState,
        deck_zoom: DeckZoom,
    ) -> Self {
        Self {
            active_profile: state.active.clone(),
            profiles: state
                .profiles
                .iter()
                .map(|profile| StoredProfile {
                    id: profile.id.clone(),
                    name: profile.name.clone(),
                    mappings: state.maps.get(&profile.id).cloned().unwrap_or_default(),
                    layers: state.layers.get(&profile.id).cloned().unwrap_or_default(),
                    apps: state.apps.get(&profile.id).cloned().unwrap_or_default(),
                    groups: state.groups.get(&profile.id).cloned().unwrap_or_default(),
                })
                .collect(),
            custom_profiles: state.custom_profiles,
            keyboard_layouts: keyboard_layouts.clone(),
            setup,
            deck_zoom,
            keyboards: state.keyboards.clone(),
        }
    }

    /// Expand the stored entry back into the app's in-memory state.
    pub fn into_state(self) -> ProfileState {
        let mut state = ProfileState {
            custom_profiles: self.custom_profiles,
            ..ProfileState::default()
        };
        for stored in self.profiles {
            state.profiles.push(Profile {
                id: stored.id.clone(),
                name: stored.name,
            });
            state.maps.insert(stored.id.clone(), stored.mappings);
            state.layers.insert(stored.id.clone(), stored.layers);
            state.apps.insert(stored.id.clone(), stored.apps);
            state.groups.insert(stored.id, stored.groups);
        }
        // Keyboards no remap refers to anymore are forgotten.
        let scoped = model::keyboard_scopes(state.maps.values(), state.layers.values());
        state.keyboards = self
            .keyboards
            .into_iter()
            .filter(|(id, _)| scoped.contains(id.as_str()))
            .collect();
        state.active = if state
            .profiles
            .iter()
            .any(|profile| profile.id == self.active_profile)
        {
            self.active_profile
        } else {
            state
                .profiles
                .first()
                .map_or_else(|| "default".to_owned(), |profile| profile.id.clone())
        };
        state
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::{AppRef, Chord, Mapping, Rule, SavedKeyboard, navigation_layer};

    /// A Bluetooth Magic Keyboard's scope id and what is saved for it.
    pub(crate) fn magic_keyboard() -> (String, SavedKeyboard) {
        (
            "0005:004c:029a:uniq=a4:83:e7:0b:52:10".to_owned(),
            SavedKeyboard {
                name: "Magic Keyboard".to_owned(),
                vendor: 0x004c,
                product: 0x029a,
            },
        )
    }

    /// A scope covering one application, for the tests.
    pub(crate) fn terminal_scope() -> AppScope {
        AppScope {
            id: "app-1".to_owned(),
            name: "COSMIC Terminal".to_owned(),
            apps: vec![AppRef {
                id: "com.system76.CosmicTerm".to_owned(),
                name: "COSMIC Terminal".to_owned(),
                aliases: Vec::new(),
            }],
        }
    }

    /// A shortcut group limited to [`terminal_scope`].
    pub(crate) fn terminal_group() -> Group {
        Group {
            id: "g1".to_owned(),
            name: "Terminals".to_owned(),
            scope: "app-1".to_owned(),
            enabled: true,
            any_mod: false,
            rules: vec![Rule {
                from: Chord {
                    mods: vec!["Super".to_owned()],
                    key: "C".to_owned(),
                },
                to: Chord {
                    mods: vec!["Ctrl".to_owned(), "Shift".to_owned()],
                    key: "C".to_owned(),
                },
                note: "Copy".to_owned(),
            }],
        }
    }

    #[test]
    fn snapshot_round_trips_through_state() {
        let profiles = vec![
            Profile {
                id: "default".to_owned(),
                name: "Default".to_owned(),
            },
            Profile {
                id: "custom-1".to_owned(),
                name: "Untitled 1".to_owned(),
            },
        ];
        let (magic, keyboard) = magic_keyboard();
        let mut maps = HashMap::new();
        maps.insert(
            "custom-1".to_owned(),
            vec![
                (
                    "CapsLock".to_owned(),
                    Mapping {
                        tap: Some("Escape".to_owned()),
                        device: "all".to_owned(),
                        ..Mapping::default()
                    },
                ),
                (
                    "MetaLeft".to_owned(),
                    Mapping {
                        tap: Some("Left Control".to_owned()),
                        device: magic.clone(),
                        ..Mapping::default()
                    },
                ),
            ],
        );
        let layers = HashMap::from([("custom-1".to_owned(), vec![navigation_layer()])]);
        let apps = HashMap::from([("custom-1".to_owned(), vec![terminal_scope()])]);
        let groups = HashMap::from([("custom-1".to_owned(), vec![terminal_group()])]);
        let keyboards = Keyboards::from([(magic, keyboard)]);
        let state = ProfileState {
            profiles: profiles.clone(),
            maps: maps.clone(),
            layers: layers.clone(),
            apps: apps.clone(),
            groups: groups.clone(),
            keyboards: keyboards.clone(),
            active: "custom-1".to_owned(),
            custom_profiles: 1,
        };

        let layouts = KeyboardLayouts {
            all: LayoutOverride {
                form: Some(3),
                iso: Some(true),
            },
            ..KeyboardLayouts::default()
        };
        let snapshot = KeyloomConfig::snapshot(
            &state,
            &layouts,
            SetupState::Deferred,
            DeckZoom::Percent(125),
        );
        assert_eq!(
            snapshot.keyboard_layouts, layouts,
            "profile saves preserve display preferences"
        );
        assert_eq!(snapshot.setup, SetupState::Deferred);
        assert_eq!(snapshot.deck_zoom, DeckZoom::Percent(125));
        let restored = snapshot.into_state();

        assert_eq!(restored.profiles, profiles);
        assert_eq!(restored.maps.get("custom-1"), maps.get("custom-1"));
        assert_eq!(restored.maps.get("default"), Some(&Vec::new()));
        assert_eq!(restored.layers.get("custom-1"), layers.get("custom-1"));
        assert_eq!(
            restored.layers.get("default"),
            Some(&Vec::new()),
            "every profile gets a layer list"
        );
        assert_eq!(restored.apps.get("custom-1"), apps.get("custom-1"));
        assert_eq!(restored.groups.get("custom-1"), groups.get("custom-1"));
        assert_eq!(restored.apps.get("default"), Some(&Vec::new()));
        assert_eq!(restored.groups.get("default"), Some(&Vec::new()));
        assert_eq!(restored.keyboards, keyboards);
        assert_eq!(restored.active, "custom-1");
        assert_eq!(restored.custom_profiles, 1);
    }

    /// A keyboard is remembered for as long as some remap or layer job
    /// in some profile is limited to it.
    #[test]
    fn keyboards_no_remap_refers_to_are_forgotten_on_load() {
        let (magic, keyboard) = magic_keyboard();
        let mut layer = navigation_layer();
        layer.keys[0].device = "0003:3434:0220:phys=usb-1".to_owned();
        let config = KeyloomConfig {
            profiles: vec![StoredProfile {
                id: "mac".to_owned(),
                name: "Mac".to_owned(),
                mappings: vec![(
                    "MetaLeft".to_owned(),
                    Mapping {
                        tap: Some("Left Control".to_owned()),
                        device: magic.clone(),
                        ..Mapping::default()
                    },
                )],
                layers: vec![layer],
                ..StoredProfile::default()
            }],
            keyboards: Keyboards::from([
                (magic.clone(), keyboard.clone()),
                (
                    "0003:3434:0220:phys=usb-1".to_owned(),
                    SavedKeyboard {
                        name: "Keychron K2".to_owned(),
                        vendor: 0x3434,
                        product: 0x0220,
                    },
                ),
                (
                    "0003:046d:c52b:uniq=gone".to_owned(),
                    SavedKeyboard {
                        name: "Unused".to_owned(),
                        ..SavedKeyboard::default()
                    },
                ),
            ]),
            ..KeyloomConfig::default()
        };
        let state = config.into_state();
        assert_eq!(
            state.keyboards.keys().collect::<Vec<_>>(),
            [&"0003:3434:0220:phys=usb-1".to_owned(), &magic],
            "the layer job's keyboard and the mapping's stay"
        );
        assert_eq!(state.keyboards.get(&magic), Some(&keyboard));
    }

    #[test]
    fn unknown_active_profile_falls_back_to_the_first() {
        let config = KeyloomConfig {
            active_profile: "gone".to_owned(),
            profiles: vec![StoredProfile {
                id: "default".to_owned(),
                name: "Default".to_owned(),
                ..StoredProfile::default()
            }],
            custom_profiles: 0,
            ..KeyloomConfig::default()
        };
        assert_eq!(config.into_state().active, "default");
    }
}
