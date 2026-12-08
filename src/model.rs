//! UI data model ported from the design export's prototype script:
//! key geometry, the action catalog, and the starter profiles seeded
//! on first launch, plus the per-form-factor deck assembly.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use evdev::KeyCode;
use serde::{Deserialize, Serialize};

use crate::keyboard;
use crate::known::{AppleLegends, Corner, Recognized};

/// One key unit in the deck, in logical pixels (`U` in the export).
pub const UNIT: f32 = 49.0;

/// The modifier chips offered by the combo editors. A chord modifier
/// named like this matches either key of the pair.
pub const MODS: [&str; 4] = ["Ctrl", "Shift", "Alt", "Super"];

/// The same modifiers by side, in [`MODS`] order. A chord modifier
/// named like this matches that key alone, for setups that give the
/// two keys of a pair different jobs.
pub const SIDED_MODS: [[&str; 2]; 4] = [
    ["Left Ctrl", "Right Ctrl"],
    ["Left Shift", "Right Shift"],
    ["Left Alt", "Right Alt"],
    ["Left Super", "Right Super"],
];

/// Which key of a modifier pair a chord modifier matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierSide {
    Either,
    Left,
    Right,
}

/// A chord modifier as its family (an index into [`MODS`]) and side, or
/// `None` for a name that is no modifier key (the design's "Any").
pub fn parse_modifier(name: &str) -> Option<(usize, ModifierSide)> {
    if let Some(family) = MODS.iter().position(|family| *family == name) {
        return Some((family, ModifierSide::Either));
    }
    SIDED_MODS
        .iter()
        .enumerate()
        .find_map(|(family, [left, right])| {
            if *left == name {
                Some((family, ModifierSide::Left))
            } else if *right == name {
                Some((family, ModifierSide::Right))
            } else {
                None
            }
        })
}

/// The chord modifier name for a family and side.
pub fn modifier_name(family: usize, side: ModifierSide) -> &'static str {
    match side {
        ModifierSide::Either => MODS[family],
        ModifierSide::Left => SIDED_MODS[family][0],
        ModifierSide::Right => SIDED_MODS[family][1],
    }
}

/// Compact form of a chord modifier for pills: `R Ctrl` for `Right
/// Ctrl`; other names as they are.
pub fn modifier_short(name: &str) -> String {
    match parse_modifier(name) {
        Some((family, ModifierSide::Left)) => format!("L {}", MODS[family]),
        Some((family, ModifierSide::Right)) => format!("R {}", MODS[family]),
        _ => name.to_owned(),
    }
}

/// One physical key cap on the rendered keyboard.
#[derive(Clone, Copy, Debug)]
pub struct KeyCap {
    /// Stable identifier, using web `KeyboardEvent.code` names as in the
    /// design export (e.g. `KeyA`, `CapsLock`).
    pub code: &'static str,
    /// Printed cap legend.
    pub label: &'static str,
    /// Linux input-event scancode produced by this key.
    pub evdev: u16,
    /// Position and size in key units, relative to the block offset.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Horizontal block offset in logical pixels (main / nav / numpad).
    pub gx: f32,
    /// A smaller second legend under the main one: the F number on an
    /// Apple function key, the word under a modifier's symbol. Empty
    /// on most caps.
    pub sub: &'static str,
    /// The key's name where the printed legend calls it something else
    /// than the registry does (Command for the Super key); empty to
    /// use [`key_name`].
    pub name: &'static str,
}

/// Blocks a key can belong to, used by the TKL filter in the export.
pub const NUMPAD_GX: f32 = 908.0;
const NAV_GX: f32 = 748.0;

macro_rules! caps {
    ($($code:literal, $label:literal, $ev:expr, $x:expr, $y:expr, $w:expr, $h:expr, $gx:expr;)*) => {
        &[$(KeyCap {
            code: $code,
            label: $label,
            evdev: $ev.0,
            x: $x,
            y: $y,
            w: $w,
            h: $h,
            gx: $gx,
            sub: "",
            name: "",
        },)*]
    };
}

/// Every key of the 100% ANSI deck, positioned exactly as in the export.
#[rustfmt::skip]
pub const ALL_KEYS: &[KeyCap] = caps![
    // Function row.
    "Escape", "Esc", KeyCode::KEY_ESC, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F1", "F1", KeyCode::KEY_F1, 2.0, 0.0, 1.0, 1.0, 0.0;
    "F2", "F2", KeyCode::KEY_F2, 3.0, 0.0, 1.0, 1.0, 0.0;
    "F3", "F3", KeyCode::KEY_F3, 4.0, 0.0, 1.0, 1.0, 0.0;
    "F4", "F4", KeyCode::KEY_F4, 5.0, 0.0, 1.0, 1.0, 0.0;
    "F5", "F5", KeyCode::KEY_F5, 6.5, 0.0, 1.0, 1.0, 0.0;
    "F6", "F6", KeyCode::KEY_F6, 7.5, 0.0, 1.0, 1.0, 0.0;
    "F7", "F7", KeyCode::KEY_F7, 8.5, 0.0, 1.0, 1.0, 0.0;
    "F8", "F8", KeyCode::KEY_F8, 9.5, 0.0, 1.0, 1.0, 0.0;
    "F9", "F9", KeyCode::KEY_F9, 11.0, 0.0, 1.0, 1.0, 0.0;
    "F10", "F10", KeyCode::KEY_F10, 12.0, 0.0, 1.0, 1.0, 0.0;
    "F11", "F11", KeyCode::KEY_F11, 13.0, 0.0, 1.0, 1.0, 0.0;
    "F12", "F12", KeyCode::KEY_F12, 14.0, 0.0, 1.0, 1.0, 0.0;
    // Number row.
    "Backquote", "`", KeyCode::KEY_GRAVE, 0.0, 1.5, 1.0, 1.0, 0.0;
    "Digit1", "1", KeyCode::KEY_1, 1.0, 1.5, 1.0, 1.0, 0.0;
    "Digit2", "2", KeyCode::KEY_2, 2.0, 1.5, 1.0, 1.0, 0.0;
    "Digit3", "3", KeyCode::KEY_3, 3.0, 1.5, 1.0, 1.0, 0.0;
    "Digit4", "4", KeyCode::KEY_4, 4.0, 1.5, 1.0, 1.0, 0.0;
    "Digit5", "5", KeyCode::KEY_5, 5.0, 1.5, 1.0, 1.0, 0.0;
    "Digit6", "6", KeyCode::KEY_6, 6.0, 1.5, 1.0, 1.0, 0.0;
    "Digit7", "7", KeyCode::KEY_7, 7.0, 1.5, 1.0, 1.0, 0.0;
    "Digit8", "8", KeyCode::KEY_8, 8.0, 1.5, 1.0, 1.0, 0.0;
    "Digit9", "9", KeyCode::KEY_9, 9.0, 1.5, 1.0, 1.0, 0.0;
    "Digit0", "0", KeyCode::KEY_0, 10.0, 1.5, 1.0, 1.0, 0.0;
    "Minus", "-", KeyCode::KEY_MINUS, 11.0, 1.5, 1.0, 1.0, 0.0;
    "Equal", "=", KeyCode::KEY_EQUAL, 12.0, 1.5, 1.0, 1.0, 0.0;
    "Backspace", "⌫", KeyCode::KEY_BACKSPACE, 13.0, 1.5, 2.0, 1.0, 0.0;
    // Top letter row.
    "Tab", "Tab", KeyCode::KEY_TAB, 0.0, 2.5, 1.5, 1.0, 0.0;
    "KeyQ", "Q", KeyCode::KEY_Q, 1.5, 2.5, 1.0, 1.0, 0.0;
    "KeyW", "W", KeyCode::KEY_W, 2.5, 2.5, 1.0, 1.0, 0.0;
    "KeyE", "E", KeyCode::KEY_E, 3.5, 2.5, 1.0, 1.0, 0.0;
    "KeyR", "R", KeyCode::KEY_R, 4.5, 2.5, 1.0, 1.0, 0.0;
    "KeyT", "T", KeyCode::KEY_T, 5.5, 2.5, 1.0, 1.0, 0.0;
    "KeyY", "Y", KeyCode::KEY_Y, 6.5, 2.5, 1.0, 1.0, 0.0;
    "KeyU", "U", KeyCode::KEY_U, 7.5, 2.5, 1.0, 1.0, 0.0;
    "KeyI", "I", KeyCode::KEY_I, 8.5, 2.5, 1.0, 1.0, 0.0;
    "KeyO", "O", KeyCode::KEY_O, 9.5, 2.5, 1.0, 1.0, 0.0;
    "KeyP", "P", KeyCode::KEY_P, 10.5, 2.5, 1.0, 1.0, 0.0;
    "BracketLeft", "[", KeyCode::KEY_LEFTBRACE, 11.5, 2.5, 1.0, 1.0, 0.0;
    "BracketRight", "]", KeyCode::KEY_RIGHTBRACE, 12.5, 2.5, 1.0, 1.0, 0.0;
    "Backslash", "\\", KeyCode::KEY_BACKSLASH, 13.5, 2.5, 1.5, 1.0, 0.0;
    // Home row.
    "CapsLock", "Caps", KeyCode::KEY_CAPSLOCK, 0.0, 3.5, 1.75, 1.0, 0.0;
    "KeyA", "A", KeyCode::KEY_A, 1.75, 3.5, 1.0, 1.0, 0.0;
    "KeyS", "S", KeyCode::KEY_S, 2.75, 3.5, 1.0, 1.0, 0.0;
    "KeyD", "D", KeyCode::KEY_D, 3.75, 3.5, 1.0, 1.0, 0.0;
    "KeyF", "F", KeyCode::KEY_F, 4.75, 3.5, 1.0, 1.0, 0.0;
    "KeyG", "G", KeyCode::KEY_G, 5.75, 3.5, 1.0, 1.0, 0.0;
    "KeyH", "H", KeyCode::KEY_H, 6.75, 3.5, 1.0, 1.0, 0.0;
    "KeyJ", "J", KeyCode::KEY_J, 7.75, 3.5, 1.0, 1.0, 0.0;
    "KeyK", "K", KeyCode::KEY_K, 8.75, 3.5, 1.0, 1.0, 0.0;
    "KeyL", "L", KeyCode::KEY_L, 9.75, 3.5, 1.0, 1.0, 0.0;
    "Semicolon", ";", KeyCode::KEY_SEMICOLON, 10.75, 3.5, 1.0, 1.0, 0.0;
    "Quote", "'", KeyCode::KEY_APOSTROPHE, 11.75, 3.5, 1.0, 1.0, 0.0;
    "Enter", "Enter", KeyCode::KEY_ENTER, 12.75, 3.5, 2.25, 1.0, 0.0;
    // Bottom letter row.
    "ShiftLeft", "Shift", KeyCode::KEY_LEFTSHIFT, 0.0, 4.5, 2.25, 1.0, 0.0;
    "KeyZ", "Z", KeyCode::KEY_Z, 2.25, 4.5, 1.0, 1.0, 0.0;
    "KeyX", "X", KeyCode::KEY_X, 3.25, 4.5, 1.0, 1.0, 0.0;
    "KeyC", "C", KeyCode::KEY_C, 4.25, 4.5, 1.0, 1.0, 0.0;
    "KeyV", "V", KeyCode::KEY_V, 5.25, 4.5, 1.0, 1.0, 0.0;
    "KeyB", "B", KeyCode::KEY_B, 6.25, 4.5, 1.0, 1.0, 0.0;
    "KeyN", "N", KeyCode::KEY_N, 7.25, 4.5, 1.0, 1.0, 0.0;
    "KeyM", "M", KeyCode::KEY_M, 8.25, 4.5, 1.0, 1.0, 0.0;
    "Comma", ",", KeyCode::KEY_COMMA, 9.25, 4.5, 1.0, 1.0, 0.0;
    "Period", ".", KeyCode::KEY_DOT, 10.25, 4.5, 1.0, 1.0, 0.0;
    "Slash", "/", KeyCode::KEY_SLASH, 11.25, 4.5, 1.0, 1.0, 0.0;
    "ShiftRight", "Shift", KeyCode::KEY_RIGHTSHIFT, 12.25, 4.5, 2.75, 1.0, 0.0;
    // Modifier row.
    "ControlLeft", "Ctrl", KeyCode::KEY_LEFTCTRL, 0.0, 5.5, 1.25, 1.0, 0.0;
    "MetaLeft", "Super", KeyCode::KEY_LEFTMETA, 1.25, 5.5, 1.25, 1.0, 0.0;
    "AltLeft", "Alt", KeyCode::KEY_LEFTALT, 2.5, 5.5, 1.25, 1.0, 0.0;
    "Space", "", KeyCode::KEY_SPACE, 3.75, 5.5, 6.25, 1.0, 0.0;
    "AltRight", "Alt", KeyCode::KEY_RIGHTALT, 10.0, 5.5, 1.25, 1.0, 0.0;
    "MetaRight", "Super", KeyCode::KEY_RIGHTMETA, 11.25, 5.5, 1.25, 1.0, 0.0;
    "ContextMenu", "Menu", KeyCode::KEY_COMPOSE, 12.5, 5.5, 1.25, 1.0, 0.0;
    "ControlRight", "Ctrl", KeyCode::KEY_RIGHTCTRL, 13.75, 5.5, 1.25, 1.0, 0.0;
    // Navigation cluster.
    "PrintScreen", "PrtSc", KeyCode::KEY_SYSRQ, 0.0, 0.0, 1.0, 1.0, NAV_GX;
    "ScrollLock", "ScrLk", KeyCode::KEY_SCROLLLOCK, 1.0, 0.0, 1.0, 1.0, NAV_GX;
    "Pause", "Pause", KeyCode::KEY_PAUSE, 2.0, 0.0, 1.0, 1.0, NAV_GX;
    "Insert", "Ins", KeyCode::KEY_INSERT, 0.0, 1.5, 1.0, 1.0, NAV_GX;
    "Home", "Home", KeyCode::KEY_HOME, 1.0, 1.5, 1.0, 1.0, NAV_GX;
    "PageUp", "PgUp", KeyCode::KEY_PAGEUP, 2.0, 1.5, 1.0, 1.0, NAV_GX;
    "Delete", "Del", KeyCode::KEY_DELETE, 0.0, 2.5, 1.0, 1.0, NAV_GX;
    "End", "End", KeyCode::KEY_END, 1.0, 2.5, 1.0, 1.0, NAV_GX;
    "PageDown", "PgDn", KeyCode::KEY_PAGEDOWN, 2.0, 2.5, 1.0, 1.0, NAV_GX;
    "ArrowUp", "↑", KeyCode::KEY_UP, 1.0, 4.5, 1.0, 1.0, NAV_GX;
    "ArrowLeft", "←", KeyCode::KEY_LEFT, 0.0, 5.5, 1.0, 1.0, NAV_GX;
    "ArrowDown", "↓", KeyCode::KEY_DOWN, 1.0, 5.5, 1.0, 1.0, NAV_GX;
    "ArrowRight", "→", KeyCode::KEY_RIGHT, 2.0, 5.5, 1.0, 1.0, NAV_GX;
    // Numpad.
    "NumLock", "NumLk", KeyCode::KEY_NUMLOCK, 0.0, 1.5, 1.0, 1.0, NUMPAD_GX;
    "NumpadDivide", "/", KeyCode::KEY_KPSLASH, 1.0, 1.5, 1.0, 1.0, NUMPAD_GX;
    "NumpadMultiply", "*", KeyCode::KEY_KPASTERISK, 2.0, 1.5, 1.0, 1.0, NUMPAD_GX;
    "NumpadSubtract", "−", KeyCode::KEY_KPMINUS, 3.0, 1.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad7", "7", KeyCode::KEY_KP7, 0.0, 2.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad8", "8", KeyCode::KEY_KP8, 1.0, 2.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad9", "9", KeyCode::KEY_KP9, 2.0, 2.5, 1.0, 1.0, NUMPAD_GX;
    "NumpadAdd", "+", KeyCode::KEY_KPPLUS, 3.0, 2.5, 1.0, 2.0, NUMPAD_GX;
    "Numpad4", "4", KeyCode::KEY_KP4, 0.0, 3.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad5", "5", KeyCode::KEY_KP5, 1.0, 3.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad6", "6", KeyCode::KEY_KP6, 2.0, 3.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad1", "1", KeyCode::KEY_KP1, 0.0, 4.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad2", "2", KeyCode::KEY_KP2, 1.0, 4.5, 1.0, 1.0, NUMPAD_GX;
    "Numpad3", "3", KeyCode::KEY_KP3, 2.0, 4.5, 1.0, 1.0, NUMPAD_GX;
    "NumpadEnter", "⏎", KeyCode::KEY_KPENTER, 3.0, 4.5, 1.0, 2.0, NUMPAD_GX;
    "Numpad0", "0", KeyCode::KEY_KP0, 0.0, 5.5, 2.0, 1.0, NUMPAD_GX;
    "NumpadDecimal", ".", KeyCode::KEY_KPDOT, 2.0, 5.5, 1.0, 1.0, NUMPAD_GX;
];

/// Physical keys that appear only on some decks: the ISO 102nd key and
/// the compact boards' Fn key. Geometry here is their canonical spot;
/// deck assembly repositions copies as needed.
pub const EXTRA_KEYS: &[KeyCap] = caps![
    "IntlBackslash", "\\", KeyCode::KEY_102ND, 1.25, 4.5, 1.0, 1.0, 0.0;
    "Fn", "Fn", KeyCode::KEY_FN, 11.0, 5.5, 1.0, 1.0, 0.0;
];

/// Keys no standard deck draws: media and brightness keys, and the keys
/// of Apple keyboards (drawn on the Apple decks). They are still
/// physical keys the monitor sees, so they can be remapped (by pressing
/// them from the remaps list), recorded as a chord's key, and named by
/// the tester. Their geometry is unused. Labels are what the tester's
/// cap shows.
#[rustfmt::skip]
pub const OFF_DECK_KEYS: &[KeyCap] = caps![
    "AudioVolumeUp", "Vol +", KeyCode::KEY_VOLUMEUP, 0.0, 0.0, 1.0, 1.0, 0.0;
    "AudioVolumeDown", "Vol −", KeyCode::KEY_VOLUMEDOWN, 0.0, 0.0, 1.0, 1.0, 0.0;
    "AudioVolumeMute", "Mute", KeyCode::KEY_MUTE, 0.0, 0.0, 1.0, 1.0, 0.0;
    "MediaPlayPause", "Play", KeyCode::KEY_PLAYPAUSE, 0.0, 0.0, 1.0, 1.0, 0.0;
    "MediaTrackNext", "Next", KeyCode::KEY_NEXTSONG, 0.0, 0.0, 1.0, 1.0, 0.0;
    "MediaTrackPrevious", "Prev", KeyCode::KEY_PREVIOUSSONG, 0.0, 0.0, 1.0, 1.0, 0.0;
    "BrightnessUp", "Bri +", KeyCode::KEY_BRIGHTNESSUP, 0.0, 0.0, 1.0, 1.0, 0.0;
    "BrightnessDown", "Bri −", KeyCode::KEY_BRIGHTNESSDOWN, 0.0, 0.0, 1.0, 1.0, 0.0;
    "MissionControl", "▦", KeyCode::KEY_SCALE, 0.0, 0.0, 1.0, 1.0, 0.0;
    "Launchpad", "⁙", KeyCode::KEY_DASHBOARD, 0.0, 0.0, 1.0, 1.0, 0.0;
    "Spotlight", "⚲", KeyCode::KEY_SEARCH, 0.0, 0.0, 1.0, 1.0, 0.0;
    "Dictation", "mic", KeyCode::KEY_MICMUTE, 0.0, 0.0, 1.0, 1.0, 0.0;
    "DoNotDisturb", "☾", KeyCode::KEY_SLEEP, 0.0, 0.0, 1.0, 1.0, 0.0;
    "Power", "power", KeyCode::KEY_POWER, 0.0, 0.0, 1.0, 1.0, 0.0;
    "Eject", "⏏", KeyCode::KEY_EJECTCD, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F13", "F13", KeyCode::KEY_F13, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F14", "F14", KeyCode::KEY_F14, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F15", "F15", KeyCode::KEY_F15, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F16", "F16", KeyCode::KEY_F16, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F17", "F17", KeyCode::KEY_F17, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F18", "F18", KeyCode::KEY_F18, 0.0, 0.0, 1.0, 1.0, 0.0;
    "F19", "F19", KeyCode::KEY_F19, 0.0, 0.0, 1.0, 1.0, 0.0;
    "NumpadEqual", "=", KeyCode::KEY_KPEQUAL, 0.0, 0.0, 1.0, 1.0, 0.0;
];

/// Every physical key the app knows, across all decks and variants,
/// plus the keys no deck draws.
pub fn registry() -> impl Iterator<Item = &'static KeyCap> {
    ALL_KEYS.iter().chain(EXTRA_KEYS).chain(OFF_DECK_KEYS)
}

/// Whether a key is one no standard deck draws (see [`OFF_DECK_KEYS`]).
pub fn is_off_deck(code: &str) -> bool {
    OFF_DECK_KEYS.iter().any(|cap| cap.code == code)
}

/// Find a key cap by its code identifier.
pub fn key(code: &str) -> Option<&'static KeyCap> {
    registry().find(|cap| cap.code == code)
}

/// Find a key cap by the evdev scancode reported by the monitor.
pub fn key_by_evdev(scancode: u16) -> Option<&'static KeyCap> {
    registry().find(|cap| cap.evdev == scancode)
}

/// The decks for every form factor and variant, assembled once.
/// Index: `form * 2 + iso`.
static DECKS: LazyLock<Vec<Vec<KeyCap>>> = LazyLock::new(|| {
    (0..keyboard::FORM_FACTORS.len())
        .flat_map(|form| [build_deck(form, false), build_deck(form, true)])
        .collect()
});

/// The key caps of one deck: a form factor in the ANSI or ISO variant.
pub fn deck(form: usize, iso: bool) -> &'static [KeyCap] {
    let index = form.min(keyboard::FORM_FACTORS.len() - 1) * 2 + usize::from(iso);
    &DECKS[index]
}

/// Rendered size of a deck in logical pixels, matching the export's
/// canvas insets (keys are drawn slightly smaller than their unit box).
pub fn deck_size(keys: &[KeyCap]) -> (f32, f32) {
    let width = keys
        .iter()
        .map(|cap| cap.gx + (cap.x + cap.w) * UNIT)
        .fold(0.0, f32::max);
    let height = keys
        .iter()
        .map(|cap| (cap.y + cap.h) * UNIT)
        .fold(0.0, f32::max);
    (width - 5.0, height - 5.5)
}

/// A registry cap repositioned for a specific deck.
fn place(code: &str, x: f32, y: f32, w: f32) -> KeyCap {
    let cap = key(code).expect("deck key must exist in the registry");
    KeyCap {
        x,
        y,
        w,
        h: 1.0,
        gx: 0.0,
        ..*cap
    }
}

/// Assemble one deck. The 100% and TKL decks reuse the design export's
/// exact geometry; the compact boards follow the classic assemblies
/// (right-hand column, ↑ carved out of right Shift, squeezed bottom row);
/// the Apple decks are their own (see [`apple_deck`]), here with nothing
/// known about the keyboard.
fn build_deck(form: usize, iso: bool) -> Vec<KeyCap> {
    if keyboard::family(form) == keyboard::Family::Apple {
        return apple_deck(&AppleDeck::defaults(form, iso));
    }
    let mut keys = match form {
        keyboard::FORM_TKL => ALL_KEYS
            .iter()
            .filter(|cap| cap.gx < NUMPAD_GX)
            .copied()
            .collect(),
        keyboard::FORM_SEVENTY_FIVE => {
            // Tight function row: Esc, F1–F12, PrtSc, Ins, Del.
            let mut keys = vec![place("Escape", 0.0, 0.0, 1.0)];
            for (i, f) in [
                "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
            ]
            .iter()
            .enumerate()
            {
                #[allow(clippy::cast_precision_loss)]
                keys.push(place(f, 1.0 + i as f32, 0.0, 1.0));
            }
            keys.push(place("PrintScreen", 13.0, 0.0, 1.0));
            keys.push(place("Insert", 14.0, 0.0, 1.0));
            keys.push(place("Delete", 15.0, 0.0, 1.0));
            keys.extend(compact_core(1.5, &["PageUp", "PageDown", "Home", "End"]));
            keys
        }
        keyboard::FORM_SIXTY_FIVE => {
            compact_core(0.0, &["Delete", "PageUp", "PageDown", "End"]).collect()
        }
        keyboard::FORM_SIXTY => ALL_KEYS
            .iter()
            .filter(|cap| cap.gx == 0.0 && cap.y >= 1.5)
            .map(|cap| KeyCap {
                y: cap.y - 1.5,
                ..*cap
            })
            .collect(),
        // 100% and anything out of range.
        _ => ALL_KEYS.to_vec(),
    };
    if iso {
        to_iso(&mut keys);
    }
    keys
}

/// The compact (65%/75%) assembly below the function row: the four core
/// rows plus a right-hand `column` key each, ↑ carved out of a shortened
/// right Shift, and the squeezed bottom row. `dy` shifts everything down
/// to leave room for a function row.
fn compact_core(dy: f32, column: &[&str; 4]) -> impl Iterator<Item = KeyCap> {
    // The core rows of the design deck (number row through bottom letter
    // row), shifted from their 100%-deck positions.
    let mut keys: Vec<KeyCap> = ALL_KEYS
        .iter()
        .filter(|cap| cap.gx == 0.0 && cap.y >= 1.5 && cap.y < 5.5)
        .map(|cap| KeyCap {
            y: cap.y - 1.5 + dy,
            ..*cap
        })
        .collect();

    // Shrink the right Shift to make room for the ↑ key.
    if let Some(shift) = keys.iter_mut().find(|cap| cap.code == "ShiftRight") {
        shift.w = 1.75;
    }
    keys.push(place("ArrowUp", 14.0, 3.0 + dy, 1.0));

    // The right-hand column.
    for (i, code) in column.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        keys.push(place(code, 15.0, i as f32 + dy, 1.0));
    }

    // Squeezed bottom row with the arrow cluster.
    let bottom = 4.0 + dy;
    keys.push(place("ControlLeft", 0.0, bottom, 1.25));
    keys.push(place("MetaLeft", 1.25, bottom, 1.25));
    keys.push(place("AltLeft", 2.5, bottom, 1.25));
    keys.push(place("Space", 3.75, bottom, 6.25));
    keys.push(place("AltRight", 10.0, bottom, 1.0));
    keys.push(place("Fn", 11.0, bottom, 1.0));
    keys.push(place("ControlRight", 12.0, bottom, 1.0));
    keys.push(place("ArrowLeft", 13.0, bottom, 1.0));
    keys.push(place("ArrowDown", 14.0, bottom, 1.0));
    keys.push(place("ArrowRight", 15.0, bottom, 1.0));

    keys.into_iter()
}

/// Convert an ANSI deck to the ISO assembly: two-segment tall Enter, the
/// `#` key beside it, a narrow left Shift plus the 102nd key, and AltGr.
/// The Enter segments share a scancode and highlight together.
fn to_iso(keys: &mut Vec<KeyCap>) {
    let Some(enter) = keys.iter().position(|cap| cap.code == "Enter") else {
        return;
    };
    let home_y = keys[enter].y;

    // Two-segment Enter replacing the ANSI bar Enter and the top-row \.
    keys[enter] = KeyCap {
        x: 13.5,
        y: home_y - 1.0,
        w: 1.5,
        h: 1.0,
        gx: 0.0,
        ..keys[enter]
    };
    let bottom_segment = KeyCap {
        label: "⏎",
        x: 13.75,
        y: home_y,
        w: 1.25,
        h: 1.0,
        gx: 0.0,
        ..keys[enter]
    };
    keys.push(bottom_segment);

    // The top-row \ moves next to Enter on the home row.
    if let Some(backslash) = keys.iter_mut().find(|cap| cap.code == "Backslash") {
        backslash.x = 12.75;
        backslash.y = home_y;
        backslash.w = 1.0;
    }

    // Narrow left Shift with the 102nd key beside it.
    if let Some(shift) = keys.iter_mut().find(|cap| cap.code == "ShiftLeft") {
        shift.w = 1.25;
    }
    keys.push(place("IntlBackslash", 1.25, home_y + 1.0, 1.0));

    // The right Alt becomes AltGr.
    if let Some(alt) = keys.iter_mut().find(|cap| cap.code == "AltRight") {
        alt.label = "AltGr";
    }
}

// ---- Apple decks ------------------------------------------------------

/// Where the navigation cluster and the keypad of the full-size Apple
/// deck start, in logical pixels: after the 14.5-unit main block and a
/// narrow gap, then after the 3-unit cluster and another gap.
const APPLE_NAV_GX: f32 = 14.7 * UNIT;
const APPLE_NUMPAD_GX: f32 = 17.9 * UNIT;

/// Everything that decides how an Apple deck is drawn: the keyboard's
/// shape and printing, and what the kernel's `hid_apple` driver makes
/// its keys send (see [`crate::known::AppleDriver`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppleDeck {
    /// Full-size with the numeric keypad, or compact.
    pub full: bool,
    pub iso: bool,
    pub legends: AppleLegends,
    pub corner: Corner,
    /// The fn key starts the bottom row. Otherwise it starts the
    /// navigation cluster and the bottom row is the older, wider one.
    pub fn_at_left: bool,
    /// The function row sends media keys unless fn is held.
    pub media_first: bool,
    /// The driver swaps the codes of the key in the top-left corner and
    /// the key beside the left shift, as it does for an ISO keyboard.
    pub iso_swapped: bool,
    /// Option and command swapped by the driver: 0 as printed, 1 on
    /// both sides, 2 on the left side only.
    pub swap_opt_cmd: u8,
    pub swap_ctrl_cmd: bool,
    pub swap_fn_leftctrl: bool,
}

impl AppleDeck {
    /// The deck for a form with nothing known about the keyboard: the
    /// current Magic Keyboard with the driver's defaults.
    pub fn defaults(form: usize, iso: bool) -> Self {
        Self {
            full: form == keyboard::FORM_APPLE_FULL,
            iso,
            legends: AppleLegends::Modern,
            corner: Corner::TouchId,
            fn_at_left: true,
            media_first: true,
            iso_swapped: iso,
            swap_opt_cmd: 0,
            swap_ctrl_cmd: false,
            swap_fn_leftctrl: false,
        }
    }

    /// The deck for a recognised Apple keyboard, drawn at `form` in the
    /// `iso` variant: the picker's choices, defaulted by detection.
    pub fn for_keyboard(form: usize, iso: bool, seen: &Recognized) -> Self {
        let mut deck = Self::defaults(form, iso);
        if let Some(model) = seen.apple() {
            deck.legends = model.legends;
            deck.corner = model.corner;
            deck.fn_at_left = model.fn_at_left;
        }
        match seen.apple_driver {
            Some(driver) => {
                deck.media_first = driver.media_keys_first();
                deck.iso_swapped = driver.iso_swapped(seen.variant);
                deck.swap_opt_cmd = driver.swap_opt_cmd;
                deck.swap_ctrl_cmd = driver.swap_ctrl_cmd;
                deck.swap_fn_leftctrl = driver.swap_fn_leftctrl;
            }
            // Another driver than hid_apple: the function row is plain
            // F keys and nothing is swapped.
            None => {
                deck.media_first = false;
                deck.iso_swapped = false;
            }
        }
        deck
    }
}

/// A cap's printing on an Apple deck.
#[derive(Clone, Copy)]
struct Legend {
    label: &'static str,
    sub: &'static str,
    /// The key's name where the printed legend calls it something else
    /// than the registry does; empty to use [`key_name`].
    name: &'static str,
}

const fn printed(label: &'static str, sub: &'static str) -> Legend {
    Legend {
        label,
        sub,
        name: "",
    }
}

const fn named(label: &'static str, sub: &'static str, name: &'static str) -> Legend {
    Legend { label, sub, name }
}

/// A registry key placed on an Apple deck with its printed legend:
/// `at` is `[x, y, w, h]` in key units, `gx` the block offset.
fn apple_cap(code: &str, legend: Legend, at: [f32; 4], gx: f32) -> KeyCap {
    let cap = key(code).expect("Apple deck key must exist in the registry");
    KeyCap {
        label: legend.label,
        sub: legend.sub,
        name: legend.name,
        x: at[0],
        y: at[1],
        w: at[2],
        h: at[3],
        gx,
        ..*cap
    }
}

fn print(cap: &mut KeyCap, legend: Legend) {
    cap.label = legend.label;
    cap.sub = legend.sub;
    cap.name = legend.name;
}

/// The code a modifier sends after the driver's swaps, applied in the
/// driver's order: fn with the left control, then option with command,
/// then control with command.
fn swapped_modifier(code: &'static str, spec: &AppleDeck) -> &'static str {
    let mut code = code;
    if spec.swap_fn_leftctrl {
        code = match code {
            "Fn" => "ControlLeft",
            "ControlLeft" => "Fn",
            other => other,
        };
    }
    code = match (spec.swap_opt_cmd, code) {
        (1 | 2, "AltLeft") => "MetaLeft",
        (1 | 2, "MetaLeft") => "AltLeft",
        (1, "AltRight") => "MetaRight",
        (1, "MetaRight") => "AltRight",
        (_, other) => other,
    };
    if spec.swap_ctrl_cmd {
        code = match code {
            "ControlLeft" => "MetaLeft",
            "MetaLeft" => "ControlLeft",
            "ControlRight" => "MetaRight",
            "MetaRight" => "ControlRight",
            other => other,
        };
    }
    code
}

/// The function row as printed: each F key with the media key it sends
/// under the driver's default settings and that key's legend, or `None`
/// for a blank cap that sends the F key. The legends are code points
/// the colour emoji font does not cover, so they draw as text in the
/// interface's own style (`☀` and `⏏` would come out as emoji).
fn apple_f_keys(
    legends: AppleLegends,
) -> [(&'static str, Option<(&'static str, &'static str)>); 12] {
    let (f4, f5, f6) = match legends {
        AppleLegends::Classic => (Some(("Launchpad", "⁙")), None, None),
        AppleLegends::Modern => (
            Some(("Spotlight", "⚲")),
            Some(("Dictation", "mic")),
            Some(("DoNotDisturb", "☾")),
        ),
    };
    [
        ("F1", Some(("BrightnessDown", "☼"))),
        ("F2", Some(("BrightnessUp", "✺"))),
        ("F3", Some(("MissionControl", "▦"))),
        ("F4", f4),
        ("F5", f5),
        ("F6", f6),
        ("F7", Some(("MediaTrackPrevious", "◁◁"))),
        ("F8", Some(("MediaPlayPause", "▷‖"))),
        ("F9", Some(("MediaTrackNext", "▷▷"))),
        ("F10", Some(("AudioVolumeMute", "mute"))),
        ("F11", Some(("AudioVolumeDown", "vol −"))),
        ("F12", Some(("AudioVolumeUp", "vol +"))),
    ]
}

/// The function row: a wide esc, F1 to F12 carrying the code each sends
/// and the other legend small, and the corner key.
fn apple_function_row(spec: &AppleDeck) -> Vec<KeyCap> {
    let mut row = Vec::with_capacity(14);
    row.push(apple_cap(
        "Escape",
        printed("esc", ""),
        [0.0, 0.0, 1.5, 1.0],
        0.0,
    ));
    for (i, (f, media)) in apple_f_keys(spec.legends).into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let at = [1.5 + i as f32, 0.0, 1.0, 1.0];
        row.push(match media {
            Some((code, glyph)) if spec.media_first => apple_cap(code, printed(glyph, f), at, 0.0),
            Some((_, glyph)) => apple_cap(f, printed(f, glyph), at, 0.0),
            None => apple_cap(f, printed(f, ""), at, 0.0),
        });
    }
    let corner = [13.5, 0.0, 1.0, 1.0];
    row.push(match spec.corner {
        Corner::Eject => apple_cap("Eject", printed("▲", "eject"), corner, 0.0),
        Corner::Lock => apple_cap("Power", named("lock", "", "Lock"), corner, 0.0),
        Corner::TouchId => apple_cap("Power", named("○", "Touch ID", "Touch ID"), corner, 0.0),
    });
    row
}

/// The number row through the letter rows: the design's rows drawn
/// directly under the function row with Apple's widths, legends, and
/// names.
fn apple_main_rows(spec: &AppleDeck) -> Vec<KeyCap> {
    const DELETE: Legend = named("⌫", "delete", "Delete");
    const TAB: Legend = printed("⇥", "tab");
    const CAPS_LOCK: Legend = printed("⇪", "caps lock");
    const RETURN: Legend = named("⏎", "return", "Return");
    const SHIFT: Legend = printed("⇧", "shift");

    let mut keys: Vec<KeyCap> = ALL_KEYS
        .iter()
        .filter(|cap| cap.gx == 0.0 && cap.y >= 1.5 && cap.y < 5.5)
        .map(|cap| KeyCap {
            y: cap.y - 0.5,
            ..*cap
        })
        .collect();
    for cap in &mut keys {
        match cap.code {
            "Backspace" => {
                cap.w = 1.5;
                print(cap, DELETE);
            }
            "Backslash" => cap.w = 1.0,
            "Enter" => {
                cap.x = 12.75;
                cap.w = 1.75;
                print(cap, RETURN);
            }
            "ShiftLeft" => print(cap, SHIFT),
            "ShiftRight" => {
                cap.w = 2.25;
                print(cap, SHIFT);
            }
            "Tab" => print(cap, TAB),
            "CapsLock" => print(cap, CAPS_LOCK),
            _ => {}
        }
    }
    if spec.iso {
        apple_iso(&mut keys, spec.iso_swapped);
    }
    keys
}

/// Apple's ISO assembly: the tall return in two segments, the `\` key
/// beside its lower one, a narrow left shift, the `§` key in the corner,
/// and the `` ` `` key beside the shift. The driver swaps the codes of
/// those two small keys on an ISO keyboard (`swapped`), so the caps
/// carry the codes the keys send.
fn apple_iso(keys: &mut Vec<KeyCap>, swapped: bool) {
    if let Some(index) = keys.iter().position(|cap| cap.code == "Enter") {
        keys[index].x = 13.5;
        keys[index].y = 2.0;
        keys[index].w = 1.0;
        let lower = KeyCap {
            label: "",
            sub: "",
            x: 13.75,
            y: 3.0,
            w: 0.75,
            ..keys[index]
        };
        keys.push(lower);
    }
    if let Some(backslash) = keys.iter_mut().find(|cap| cap.code == "Backslash") {
        backslash.x = 12.75;
        backslash.y = 3.0;
        backslash.w = 1.0;
    }
    if let Some(shift) = keys.iter_mut().find(|cap| cap.code == "ShiftLeft") {
        shift.w = 1.25;
    }
    keys.retain(|cap| cap.code != "Backquote");
    let (corner, beside_shift) = if swapped {
        ("IntlBackslash", "Backquote")
    } else {
        ("Backquote", "IntlBackslash")
    };
    keys.push(apple_cap(
        corner,
        named("§", "±", "Section"),
        [0.0, 1.0, 1.0, 1.0],
        0.0,
    ));
    keys.push(apple_cap(
        beside_shift,
        named("`", "~", "Backtick"),
        [1.25, 4.0, 1.0, 1.0],
        0.0,
    ));
}

/// The bottom row as printed, each modifier carrying the code it sends
/// after the driver's swaps.
fn apple_bottom_row(spec: &AppleDeck) -> Vec<KeyCap> {
    const FN: Legend = named("fn", "", "Fn");
    const CONTROL_LEFT: Legend = named("⌃", "control", "Left Control");
    const OPTION_LEFT: Legend = named("⌥", "option", "Left Option");
    const COMMAND_LEFT: Legend = named("⌘", "command", "Left Command");
    const SPACE: Legend = printed("", "");
    const COMMAND_RIGHT: Legend = named("⌘", "command", "Right Command");
    const OPTION_RIGHT: Legend = named("⌥", "option", "Right Option");
    const CONTROL_RIGHT: Legend = named("⌃", "control", "Right Control");

    let mut row: Vec<(&'static str, Legend, f32, f32)> = Vec::with_capacity(8);
    if spec.full && !spec.fn_at_left {
        row.extend([
            ("ControlLeft", CONTROL_LEFT, 0.0, 1.5),
            ("AltLeft", OPTION_LEFT, 1.5, 1.25),
            ("MetaLeft", COMMAND_LEFT, 2.75, 1.5),
        ]);
    } else {
        row.extend([
            ("Fn", FN, 0.0, 1.0),
            ("ControlLeft", CONTROL_LEFT, 1.0, 1.0),
            ("AltLeft", OPTION_LEFT, 2.0, 1.0),
            ("MetaLeft", COMMAND_LEFT, 3.0, 1.25),
        ]);
    }
    if spec.full {
        row.extend([
            ("Space", SPACE, 4.25, 6.0),
            ("MetaRight", COMMAND_RIGHT, 10.25, 1.5),
            ("AltRight", OPTION_RIGHT, 11.75, 1.25),
            ("ControlRight", CONTROL_RIGHT, 13.0, 1.5),
        ]);
    } else {
        row.extend([
            ("Space", SPACE, 4.25, 5.0),
            ("MetaRight", COMMAND_RIGHT, 9.25, 1.25),
            ("AltRight", OPTION_RIGHT, 10.5, 1.0),
        ]);
    }
    row.into_iter()
        .map(|(code, legend, x, w)| {
            apple_cap(swapped_modifier(code, spec), legend, [x, 5.0, w, 1.0], 0.0)
        })
        .collect()
}

/// The compact deck's arrows: full-height left and right with up and
/// down stacked between them.
fn apple_compact_arrows() -> [KeyCap; 4] {
    [
        apple_cap("ArrowLeft", printed("←", ""), [11.5, 5.0, 1.0, 1.0], 0.0),
        apple_cap("ArrowUp", printed("↑", ""), [12.5, 5.0, 1.0, 0.5], 0.0),
        apple_cap("ArrowDown", printed("↓", ""), [12.5, 5.5, 1.0, 0.5], 0.0),
        apple_cap("ArrowRight", printed("→", ""), [13.5, 5.0, 1.0, 1.0], 0.0),
    ]
}

/// The full-size deck's navigation cluster under F13 to F15, with the
/// full-height arrows below it.
fn apple_nav_cluster(spec: &AppleDeck) -> Vec<KeyCap> {
    let gx = APPLE_NAV_GX;
    let first = if spec.fn_at_left {
        apple_cap(
            "ContextMenu",
            named("menu", "", "Menu"),
            [0.0, 1.0, 1.0, 1.0],
            gx,
        )
    } else {
        apple_cap(
            swapped_modifier("Fn", spec),
            named("fn", "", "Fn"),
            [0.0, 1.0, 1.0, 1.0],
            gx,
        )
    };
    vec![
        apple_cap("F13", printed("F13", ""), [0.0, 0.0, 1.0, 1.0], gx),
        apple_cap("F14", printed("F14", ""), [1.0, 0.0, 1.0, 1.0], gx),
        apple_cap("F15", printed("F15", ""), [2.0, 0.0, 1.0, 1.0], gx),
        first,
        apple_cap("Home", printed("⇱", "home"), [1.0, 1.0, 1.0, 1.0], gx),
        apple_cap("PageUp", printed("⇞", "page up"), [2.0, 1.0, 1.0, 1.0], gx),
        apple_cap(
            "Delete",
            named("⌦", "delete", "Forward Delete"),
            [0.0, 2.0, 1.0, 1.0],
            gx,
        ),
        apple_cap("End", printed("⇲", "end"), [1.0, 2.0, 1.0, 1.0], gx),
        apple_cap(
            "PageDown",
            printed("⇟", "page down"),
            [2.0, 2.0, 1.0, 1.0],
            gx,
        ),
        apple_cap("ArrowUp", printed("↑", ""), [1.0, 4.0, 1.0, 1.0], gx),
        apple_cap("ArrowLeft", printed("←", ""), [0.0, 5.0, 1.0, 1.0], gx),
        apple_cap("ArrowDown", printed("↓", ""), [1.0, 5.0, 1.0, 1.0], gx),
        apple_cap("ArrowRight", printed("→", ""), [2.0, 5.0, 1.0, 1.0], gx),
    ]
}

/// The full-size deck's keypad under F16 to F19: clear, =, /, and * on
/// its top row, a tall enter, and a wide 0.
fn apple_keypad() -> Vec<KeyCap> {
    let gx = APPLE_NUMPAD_GX;
    let plain =
        |code: &str, label: &'static str, at: [f32; 4]| apple_cap(code, printed(label, ""), at, gx);
    vec![
        plain("F16", "F16", [0.0, 0.0, 1.0, 1.0]),
        plain("F17", "F17", [1.0, 0.0, 1.0, 1.0]),
        plain("F18", "F18", [2.0, 0.0, 1.0, 1.0]),
        plain("F19", "F19", [3.0, 0.0, 1.0, 1.0]),
        apple_cap(
            "NumLock",
            named("⌧", "clear", "Clear"),
            [0.0, 1.0, 1.0, 1.0],
            gx,
        ),
        plain("NumpadEqual", "=", [1.0, 1.0, 1.0, 1.0]),
        plain("NumpadDivide", "/", [2.0, 1.0, 1.0, 1.0]),
        plain("NumpadMultiply", "*", [3.0, 1.0, 1.0, 1.0]),
        plain("Numpad7", "7", [0.0, 2.0, 1.0, 1.0]),
        plain("Numpad8", "8", [1.0, 2.0, 1.0, 1.0]),
        plain("Numpad9", "9", [2.0, 2.0, 1.0, 1.0]),
        plain("NumpadSubtract", "−", [3.0, 2.0, 1.0, 1.0]),
        plain("Numpad4", "4", [0.0, 3.0, 1.0, 1.0]),
        plain("Numpad5", "5", [1.0, 3.0, 1.0, 1.0]),
        plain("Numpad6", "6", [2.0, 3.0, 1.0, 1.0]),
        plain("NumpadAdd", "+", [3.0, 3.0, 1.0, 1.0]),
        plain("Numpad1", "1", [0.0, 4.0, 1.0, 1.0]),
        plain("Numpad2", "2", [1.0, 4.0, 1.0, 1.0]),
        plain("Numpad3", "3", [2.0, 4.0, 1.0, 1.0]),
        apple_cap(
            "NumpadEnter",
            printed("⏎", "enter"),
            [3.0, 4.0, 1.0, 2.0],
            gx,
        ),
        plain("Numpad0", "0", [0.0, 5.0, 2.0, 1.0]),
        plain("NumpadDecimal", ".", [2.0, 5.0, 1.0, 1.0]),
    ]
}

/// The Apple deck `spec` describes: the 14.5-unit main block with its
/// full-height function row, and either the compact arrows or the
/// navigation cluster and keypad.
pub fn apple_deck(spec: &AppleDeck) -> Vec<KeyCap> {
    let mut keys = apple_function_row(spec);
    keys.extend(apple_main_rows(spec));
    keys.extend(apple_bottom_row(spec));
    if spec.full {
        keys.extend(apple_nav_cluster(spec));
        keys.extend(apple_keypad());
    } else {
        keys.extend(apple_compact_arrows());
    }
    keys
}

/// Friendly display name for a key code (`keyName` in the export).
pub fn key_name(code: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("Backquote", "Backtick"),
        ("Minus", "Minus"),
        ("Equal", "Equal"),
        ("BracketLeft", "Left Bracket"),
        ("BracketRight", "Right Bracket"),
        ("Backslash", "Backslash"),
        ("Semicolon", "Semicolon"),
        ("Quote", "Quote"),
        ("Comma", "Comma"),
        ("Period", "Period"),
        ("Slash", "Slash"),
        ("CapsLock", "Caps Lock"),
        ("ShiftLeft", "Left Shift"),
        ("ShiftRight", "Right Shift"),
        ("ControlLeft", "Left Control"),
        ("ControlRight", "Right Control"),
        ("AltLeft", "Left Alt"),
        ("AltRight", "Right Alt"),
        ("MetaLeft", "Left Super"),
        ("MetaRight", "Right Super"),
        ("ContextMenu", "Menu"),
        ("Space", "Space"),
        ("Enter", "Enter"),
        ("Tab", "Tab"),
        ("Backspace", "Backspace"),
        ("Escape", "Escape"),
        ("ArrowUp", "Arrow Up"),
        ("ArrowDown", "Arrow Down"),
        ("ArrowLeft", "Arrow Left"),
        ("ArrowRight", "Arrow Right"),
        ("PrintScreen", "Print Screen"),
        ("ScrollLock", "Scroll Lock"),
        ("Pause", "Pause"),
        ("Insert", "Insert"),
        ("Delete", "Delete"),
        ("Home", "Home"),
        ("End", "End"),
        ("PageUp", "Page Up"),
        ("PageDown", "Page Down"),
        ("NumLock", "Num Lock"),
        ("IntlBackslash", "ISO Backslash"),
        // Keys no deck draws, named as the action catalog names them.
        ("AudioVolumeUp", "Volume Up"),
        ("AudioVolumeDown", "Volume Down"),
        ("AudioVolumeMute", "Mute"),
        ("MediaPlayPause", "Play/Pause"),
        ("MediaTrackNext", "Next"),
        ("MediaTrackPrevious", "Previous"),
        ("BrightnessUp", "Brightness Up"),
        ("BrightnessDown", "Brightness Down"),
        ("MissionControl", "Mission Control"),
        ("Launchpad", "Launchpad"),
        ("Spotlight", "Spotlight"),
        ("Dictation", "Dictation"),
        ("DoNotDisturb", "Do Not Disturb"),
        ("Power", "Power"),
        ("Eject", "Eject"),
        ("NumpadEqual", "Numpad Equal"),
    ];
    if let Some((_, name)) = NAMES.iter().find(|(c, _)| *c == code) {
        return (*name).to_owned();
    }
    if let Some(rest) = code.strip_prefix("Key") {
        return rest.to_owned();
    }
    if let Some(rest) = code.strip_prefix("Digit") {
        return rest.to_owned();
    }
    if let Some(rest) = code.strip_prefix("Numpad") {
        return format!("Numpad {rest}");
    }
    code.to_owned()
}

/// Compact display form of an action, for key caps and pills.
pub fn short(action: &str) -> &str {
    const SHORT: &[(&str, &str)] = &[
        ("Escape", "Esc"),
        ("Control", "Ctrl"),
        ("Super", "Super"),
        ("Alt", "Alt"),
        ("Shift", "Shift"),
        ("Left Control", "LCtrl"),
        ("Left Alt", "LAlt"),
        ("Left Super", "LSuper"),
        ("Left Shift", "LShift"),
        ("Right Control", "RCtrl"),
        ("Right Alt", "RAlt"),
        ("Right Super", "RSuper"),
        ("Right Shift", "RShift"),
        ("Caps Lock", "Caps"),
        ("Hyper", "Hyper"),
        ("Home", "Home"),
        ("End", "End"),
        ("Page Up", "PgUp"),
        ("Page Down", "PgDn"),
        ("Left", "←"),
        ("Right", "→"),
        ("Up", "↑"),
        ("Down", "↓"),
        ("Arrow Left", "←"),
        ("Arrow Right", "→"),
        ("Arrow Up", "↑"),
        ("Arrow Down", "↓"),
        ("Backspace", "⌫"),
        ("Delete", "Del"),
        ("Tab", "Tab"),
        ("Enter", "⏎"),
        ("Play/Pause", "Play"),
        ("Next", "Next"),
        ("Previous", "Prev"),
        ("Mute", "Mute"),
        ("Volume Up", "Vol +"),
        ("Volume Down", "Vol −"),
        ("Brightness Up", "Bri +"),
        ("Brightness Down", "Bri −"),
        ("Mission Control", "Mission"),
        ("Launchpad", "Launch"),
        ("Spotlight", "Search"),
        ("Dictation", "Dictate"),
        ("Do Not Disturb", "DND"),
        ("Numpad Equal", "Num ="),
        ("Disabled", "Off"),
        ("Print Screen", "PrtSc"),
        ("Scroll Lock", "ScrLk"),
        ("Menu", "Menu"),
        ("Insert", "Ins"),
        ("Minus", "-"),
        ("Equal", "="),
        ("Bracket Left", "["),
        ("Bracket Right", "]"),
        ("Left Bracket", "["),
        ("Right Bracket", "]"),
        ("Backslash", "\\"),
        ("Semicolon", ";"),
        ("Quote", "'"),
        ("Comma", ","),
        ("Period", "."),
        ("Slash", "/"),
        ("Backtick", "`"),
        ("Space", "Space"),
        ("ISO Backslash", "ISO \\"),
        ("Num Lock", "NumLk"),
        ("Numpad Add", "Num +"),
        ("Numpad Subtract", "Num −"),
        ("Numpad Multiply", "Num *"),
        ("Numpad Divide", "Num /"),
        ("Numpad Enter", "Num ⏎"),
        ("Numpad Decimal", "Num ."),
    ];
    if let Some((_, s)) = SHORT.iter().find(|(name, _)| *name == action) {
        return s;
    }
    if let Some(rest) = action.strip_prefix("Numpad ") {
        // "Numpad 7" → "Num 7"; symbolic numpad keys are listed above.
        if rest.chars().all(|c| c.is_ascii_digit()) {
            const NUM: [&str; 10] = [
                "Num 0", "Num 1", "Num 2", "Num 3", "Num 4", "Num 5", "Num 6", "Num 7", "Num 8",
                "Num 9",
            ];
            if let Some(digit) = rest.parse::<usize>().ok().filter(|d| *d < 10) {
                return NUM[digit];
            }
        }
    }
    action
}

/// The searchable action catalog offered by the key editor. Names for
/// physical keys match [`key_name`] so the generator and the
/// self-mapping check treat them identically; older generic names
/// ("Control", "Left", …) remain accepted from stored mappings.
pub const ACTION_GROUPS: &[(&str, &[&str])] = &[
    (
        "Modifiers",
        &[
            "Escape",
            "Left Control",
            "Right Control",
            "Left Super",
            "Right Super",
            "Left Alt",
            "Right Alt",
            "Left Shift",
            "Right Shift",
            "Caps Lock",
            "Hyper",
        ],
    ),
    (
        "Navigation",
        &[
            "Home",
            "End",
            "Page Up",
            "Page Down",
            "Arrow Left",
            "Arrow Down",
            "Arrow Up",
            "Arrow Right",
            "Tab",
            "Enter",
            "Backspace",
            "Delete",
        ],
    ),
    (
        "Media",
        &[
            "Play/Pause",
            "Next",
            "Previous",
            "Mute",
            "Volume Up",
            "Volume Down",
            "Brightness Up",
            "Brightness Down",
            "Mission Control",
            "Launchpad",
            "Spotlight",
            "Dictation",
            "Do Not Disturb",
            "Eject",
        ],
    ),
    (
        "Letters",
        &[
            "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
            "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
        ],
    ),
    (
        "Numbers",
        &["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    ),
    (
        "Numpad",
        &[
            "Num Lock",
            "Numpad 0",
            "Numpad 1",
            "Numpad 2",
            "Numpad 3",
            "Numpad 4",
            "Numpad 5",
            "Numpad 6",
            "Numpad 7",
            "Numpad 8",
            "Numpad 9",
            "Numpad Add",
            "Numpad Subtract",
            "Numpad Multiply",
            "Numpad Divide",
            "Numpad Enter",
            "Numpad Decimal",
            "Numpad Equal",
        ],
    ),
    (
        "Function keys",
        &[
            "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13",
            "F14", "F15", "F16", "F17", "F18", "F19",
        ],
    ),
    (
        "Punctuation",
        &[
            "Minus",
            "Equal",
            "Left Bracket",
            "Right Bracket",
            "Backslash",
            "Semicolon",
            "Quote",
            "Comma",
            "Period",
            "Slash",
            "Backtick",
            "ISO Backslash",
        ],
    ),
    (
        "Other",
        &[
            "Space",
            "Print Screen",
            "Scroll Lock",
            "Pause",
            "Menu",
            "Insert",
            "Fn",
            "Power",
            "Disabled",
        ],
    ),
];

/// Category preselected in the editor for a given key (`autoGroup`).
pub fn auto_group(code: &str) -> &'static str {
    let function_key =
        code.len() >= 2 && code.starts_with('F') && code[1..].chars().all(|c| c.is_ascii_digit());
    if function_key {
        "Function keys"
    } else if code == "Fn" || code == "Power" {
        "Other"
    } else if code.starts_with("Numpad") || code == "NumLock" {
        "Numpad"
    } else if is_off_deck(code) {
        "Media"
    } else if code.starts_with("Key") {
        "Letters"
    } else if code.starts_with("Digit") {
        "Numbers"
    } else if [
        "Minus",
        "Equal",
        "BracketLeft",
        "BracketRight",
        "Backslash",
        "IntlBackslash",
        "Semicolon",
        "Quote",
        "Comma",
        "Period",
        "Slash",
        "Backquote",
    ]
    .contains(&code)
    {
        "Punctuation"
    } else {
        "Modifiers"
    }
}

/// What a remapped key does in one profile, within one scope: a
/// keyboard or every keyboard, an application scope or every
/// application. A key can have one mapping per scope; the most specific
/// one applies (see [`scope_rank`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
    pub tap: Option<String>,
    pub hold: Option<String>,
    /// Device scope id: `all`, or one keyboard's
    /// [`crate::monitor::KeyboardId::scope_id`]. Profiles saved before
    /// keyboards had one hold the keyboard's `/dev/input/event*` node
    /// until a keyboard is seen there.
    pub device: String,
    /// Application scope id ([`AppScope::id`]); empty for every
    /// application. Absent from stores written before application
    /// scopes existed.
    #[serde(default)]
    pub app: String,
    /// Two-way swap with the tap action.
    pub swap: bool,
    /// The key keeps its original behavior in this scope, standing in
    /// for a remap it would otherwise inherit from a more general one
    /// ("Normal key here"). Absent from older stores.
    #[serde(default)]
    pub normal: bool,
}

impl Mapping {
    /// Whether this mapping applies on `device` in the application
    /// scope `app`: its own scope, or a more general one.
    pub fn applies_in(&self, device: &str, app: &str) -> bool {
        (every_device(&self.device) || self.device == device)
            && (self.app.is_empty() || self.app == app)
    }

    /// Whether this mapping's scope is exactly `device` and `app`.
    pub fn scoped_to(&self, device: &str, app: &str) -> bool {
        same_device(&self.device, device) && self.app == app
    }

    /// Whether the mapping applies on every keyboard in every
    /// application.
    pub fn is_general(&self) -> bool {
        every_device(&self.device) && self.app.is_empty()
    }

    /// How specific the mapping's scope is; see [`scope_rank`].
    pub fn rank(&self) -> u8 {
        scope_rank(every_device(&self.device), self.app.is_empty())
    }
}

/// Insertion-ordered key → mapping list, as the summary chips expect.
/// A key appears once per scope it is mapped in.
pub type Maps = Vec<(String, Mapping)>;

/// Whether a device scope id means every keyboard.
pub fn every_device(id: &str) -> bool {
    matches!(id, "" | "all")
}

/// Whether two device scope ids name the same keyboard (or both every
/// keyboard).
pub fn same_device(a: &str, b: &str) -> bool {
    (every_device(a) && every_device(b)) || a == b
}

/// A keyboard that a device scope id names, as Keyloom last saw it.
/// Kept with the profiles, so a remap limited to a keyboard still names
/// and matches it while the keyboard is unplugged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedKeyboard {
    /// The name the keyboard reports.
    pub name: String,
    /// Its USB or Bluetooth vendor and product ids; zero when it
    /// reports none.
    pub vendor: u16,
    pub product: u16,
}

/// Keyboards by device scope id.
pub type Keyboards = BTreeMap<String, SavedKeyboard>;

/// Every keyboard (by device scope id) that some of these mappings and
/// layer jobs are limited to.
pub fn keyboard_scopes<'a>(
    maps: impl IntoIterator<Item = &'a Maps>,
    layers: impl IntoIterator<Item = &'a Vec<Layer>>,
) -> BTreeSet<&'a str> {
    let mapped = maps
        .into_iter()
        .flatten()
        .map(|(_, mapping)| mapping.device.as_str());
    let jobs = layers
        .into_iter()
        .flatten()
        .flat_map(|layer| layer.keys.iter().map(|key| key.device.as_str()));
    mapped
        .chain(jobs)
        .filter(|device| !every_device(device))
        .collect()
}

/// Precedence of a scope, lowest first. Among the mappings of one key
/// that apply somewhere, the most specific wins: an application's
/// remap beats a keyboard's (an exception made for an application has
/// to hold on every keyboard), and both beat the general one. The
/// generated configuration lists blocks in the same order.
pub fn scope_rank(every_device: bool, every_app: bool) -> u8 {
    match (every_app, every_device) {
        (false, false) => 0,
        (false, true) => 1,
        (true, false) => 2,
        (true, true) => 3,
    }
}

/// One key's job inside a layer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerKey {
    /// Deck code of the key (`KeyH`).
    pub code: String,
    /// Action from the catalog, or `Disabled`.
    pub action: String,
    /// Device scope id, as for [`Mapping::device`].
    pub device: String,
    /// Application scope id; empty for every application. Absent from
    /// older stores.
    #[serde(default)]
    pub app: String,
}

/// A layer: while its key is held, the keys listed here take on other
/// actions. Keys without an entry keep working normally.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    /// Deck code of the key held to activate the layer (`CapsLock`).
    /// Empty while a new layer is still waiting for its key.
    pub trigger: String,
    /// Insertion-ordered key jobs, one per key.
    pub keys: Vec<LayerKey>,
}

impl Layer {
    /// This layer's job for one key, if it has one.
    pub fn key(&self, code: &str) -> Option<&LayerKey> {
        self.keys.iter().find(|key| key.code == code)
    }
}

/// The Caps Lock navigation layer that ships with the starter profiles:
/// Vim-style arrows on H/J/K/L, paging, line ends, and editing keys.
pub fn navigation_layer() -> Layer {
    const KEYS: [(&str, &str); 10] = [
        ("KeyH", "Arrow Left"),
        ("KeyJ", "Arrow Down"),
        ("KeyK", "Arrow Up"),
        ("KeyL", "Arrow Right"),
        ("KeyU", "Page Up"),
        ("KeyD", "Page Down"),
        ("KeyA", "Home"),
        ("KeyE", "End"),
        ("KeyY", "Backspace"),
        ("KeyN", "Delete"),
    ];
    Layer {
        id: "navigation".to_owned(),
        name: "Navigation".to_owned(),
        trigger: "CapsLock".to_owned(),
        keys: KEYS
            .into_iter()
            .map(|(code, action)| LayerKey {
                code: code.to_owned(),
                action: action.to_owned(),
                device: "all".to_owned(),
                app: String::new(),
            })
            .collect(),
    }
}

/// One application as the compositor names it, for the picker and the
/// generated filters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRef {
    /// The application id of its windows (`com.system76.CosmicTerm`),
    /// which xremap matches on.
    pub id: String,
    /// Display name from its desktop entry, or the id.
    pub name: String,
    /// Other ids the same application may report (a desktop entry's
    /// `StartupWMClass`), matched as well.
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// An application, or a few, whose keys can differ from every other
/// application's: the "Applications" chips on the keyboard view. Keys
/// without a mapping in the scope keep their all-applications
/// behavior.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppScope {
    pub id: String,
    pub name: String,
    pub apps: Vec<AppRef>,
}

impl AppScope {
    /// Every id xremap should match for this scope, without repeats.
    pub fn matchers(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = Vec::with_capacity(self.apps.len());
        for app in &self.apps {
            for id in std::iter::once(app.id.as_str()).chain(app.aliases.iter().map(String::as_str))
            {
                if !id.is_empty() && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        ids
    }

    /// The applications by name ("COSMIC Terminal, Alacritty").
    pub fn members(&self) -> String {
        let names: Vec<&str> = self.apps.iter().map(|app| app.name.as_str()).collect();
        names.join(", ")
    }

    /// The first few applications by name, with a count for the rest
    /// ("COSMIC Terminal, GNOME Terminal, Console + 3 more"), for
    /// places with room for one line.
    pub fn members_short(&self) -> String {
        const SHOWN: usize = 3;
        let names: Vec<&str> = self
            .apps
            .iter()
            .take(SHOWN)
            .map(|app| app.name.as_str())
            .collect();
        let rest = self.apps.len().saturating_sub(SHOWN);
        if rest == 0 {
            names.join(", ")
        } else {
            format!("{} + {rest} more", names.join(", "))
        }
    }

    /// Whether the scope covers the application with this id.
    pub fn has_app(&self, id: &str) -> bool {
        self.apps
            .iter()
            .any(|app| app.id == id || app.aliases.iter().any(|alias| alias == id))
    }
}

/// One side of a shortcut rule: held modifiers plus a key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub mods: Vec<String>,
    pub key: String,
}

impl Chord {
    pub fn is_empty(&self) -> bool {
        self.key.is_empty() && self.mods.is_empty()
    }
}

/// One shortcut rule inside a group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub from: Chord,
    pub to: Chord,
    pub note: String,
}

impl Rule {
    /// Both sides have a key: the rule can be applied.
    pub fn is_complete(&self) -> bool {
        !self.from.key.is_empty() && !self.to.key.is_empty()
    }
}

/// A group of shortcut rules, optionally limited to an application
/// scope.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Application scope id ([`AppScope::id`]) this group is limited
    /// to; empty for every application.
    #[serde(default)]
    pub scope: String,
    pub enabled: bool,
    /// Match even while unrelated modifiers are held.
    pub any_mod: bool,
    pub rules: Vec<Rule>,
}

/// A named remapping profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

fn mapping(tap: &str, hold: Option<&str>, device: &str, swap: bool) -> Mapping {
    Mapping {
        tap: Some(tap.to_owned()),
        hold: hold.map(str::to_owned),
        device: device.to_owned(),
        swap,
        ..Mapping::default()
    }
}

fn entry(code: &str, mapping: Mapping) -> (String, Mapping) {
    (code.to_owned(), mapping)
}

/// A profile seeded on a fresh install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Starter {
    pub profile: Profile,
    pub maps: Maps,
    pub layers: Vec<Layer>,
    pub apps: Vec<AppScope>,
    pub groups: Vec<Group>,
}

/// The starter profiles seeded on a fresh install, alongside the empty
/// Default profile. They are ordinary profiles: fully editable, stored
/// with the rest, and treated the same as user-created ones from then
/// on. All mappings apply to every keyboard: the seeds cannot know
/// which devices exist.
pub fn starter_profiles() -> Vec<Starter> {
    let profile = |id: &str, name: &str, maps, layers| Starter {
        profile: Profile {
            id: id.to_owned(),
            name: name.to_owned(),
        },
        maps,
        layers,
        apps: Vec::new(),
        groups: Vec::new(),
    };

    vec![
        profile(
            "laptop",
            "Laptop",
            vec![
                entry(
                    "CapsLock",
                    mapping("Escape", Some("Left Control"), "all", false),
                ),
                entry("ContextMenu", mapping("Left Super", None, "all", false)),
                entry("F12", mapping("Play/Pause", None, "all", false)),
            ],
            Vec::new(),
        ),
        profile(
            "mac",
            "Mac-style",
            vec![
                entry("MetaLeft", mapping("Left Alt", None, "all", false)),
                entry("AltLeft", mapping("Left Super", None, "all", false)),
                entry("CapsLock", mapping("Left Control", None, "all", false)),
            ],
            Vec::new(),
        ),
        profile(
            "gaming",
            "Gaming",
            vec![
                entry("MetaLeft", mapping("Disabled", None, "all", false)),
                entry("CapsLock", mapping("Disabled", None, "all", false)),
            ],
            Vec::new(),
        ),
        profile(
            "media",
            "Media F-row",
            vec![
                entry("F1", mapping("Brightness Down", None, "all", true)),
                entry("F2", mapping("Brightness Up", None, "all", true)),
                entry("F7", mapping("Previous", None, "all", true)),
                entry("F8", mapping("Play/Pause", None, "all", true)),
                entry("F9", mapping("Next", None, "all", true)),
                entry("F10", mapping("Mute", None, "all", true)),
                entry("F11", mapping("Volume Down", None, "all", true)),
                entry("F12", mapping("Volume Up", None, "all", true)),
            ],
            Vec::new(),
        ),
        // Caps Lock taps Escape and, held, turns the home row into
        // arrows and friends.
        profile(
            "navigation",
            "Navigation layer",
            vec![entry("CapsLock", mapping("Escape", None, "all", false))],
            vec![navigation_layer()],
        ),
        shortcut_examples_profile(),
    ]
}

/// The starter that shows what shortcut groups do, small enough to
/// read at a glance: three Command-style shortcuts on the Super key
/// (⌘ on an Apple keyboard, the Win key elsewhere), and a Terminals
/// application scope where copy and paste take the terminals'
/// Ctrl+Shift form instead, so Ctrl+C keeps interrupting. The
/// terminal group comes first in the generated rules, which is the
/// precedence the Shortcuts view describes.
fn shortcut_examples_profile() -> Starter {
    let chord = |mods: &[&str], key: &str| Chord {
        mods: mods.iter().map(|m| (*m).to_owned()).collect(),
        key: key.to_owned(),
    };
    let rule = |from: Chord, to: Chord, note: &str| Rule {
        from,
        to,
        note: note.to_owned(),
    };
    let group = |id: &str, name: &str, scope: &str, rules| Group {
        id: id.to_owned(),
        name: name.to_owned(),
        scope: scope.to_owned(),
        enabled: true,
        any_mod: false,
        rules,
    };

    // Common terminals by the ids their windows report; ones that are
    // not installed simply never match.
    let terminals = AppScope {
        id: "app-1".to_owned(),
        name: "Terminals".to_owned(),
        apps: [
            ("com.system76.CosmicTerm", "COSMIC Terminal"),
            ("org.gnome.Terminal", "GNOME Terminal"),
            ("org.gnome.Console", "Console"),
            ("org.kde.konsole", "Konsole"),
        ]
        .into_iter()
        .map(|(id, name)| AppRef {
            id: id.to_owned(),
            name: name.to_owned(),
            aliases: Vec::new(),
        })
        .collect(),
    };

    Starter {
        profile: Profile {
            id: "shortcuts".to_owned(),
            name: "Shortcut examples".to_owned(),
        },
        maps: Vec::new(),
        layers: Vec::new(),
        apps: vec![terminals],
        groups: vec![
            group(
                "command",
                "Super as Command",
                "",
                vec![
                    rule(chord(&["Super"], "C"), chord(&["Ctrl"], "C"), "Copy"),
                    rule(chord(&["Super"], "V"), chord(&["Ctrl"], "V"), "Paste"),
                    rule(chord(&["Super"], "Z"), chord(&["Ctrl"], "Z"), "Undo"),
                ],
            ),
            group(
                "terminals",
                "Terminals",
                "app-1",
                vec![
                    rule(
                        chord(&["Super"], "C"),
                        chord(&["Ctrl", "Shift"], "C"),
                        "Copy",
                    ),
                    rule(
                        chord(&["Super"], "V"),
                        chord(&["Ctrl", "Shift"], "V"),
                        "Paste",
                    ),
                ],
            ),
        ],
    }
}

/// The printed legend of a deck key, falling back to its name for keys
/// whose cap is blank (Space) and for unknown codes.
pub fn legend(code: &str) -> String {
    match key(code).map(|cap| cap.label) {
        Some(label) if !label.is_empty() => label.to_owned(),
        _ => key_name(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard::{
        FORM_APPLE_COMPACT, FORM_APPLE_FULL, FORM_FACTORS, FORM_FULL, FORM_SEVENTY_FIVE,
        FORM_SIXTY, FORM_SIXTY_FIVE, FORM_TKL, Family, family,
    };
    use crate::known::{APPLE_USB, AppleDriver, Variant, identify};

    /// The PC sizes: every form but the Apple decks.
    const STANDARD_FORMS: [usize; 5] = [
        FORM_FULL,
        FORM_TKL,
        FORM_SEVENTY_FIVE,
        FORM_SIXTY_FIVE,
        FORM_SIXTY,
    ];

    fn codes(form: usize, iso: bool) -> Vec<&'static str> {
        deck(form, iso).iter().map(|cap| cap.code).collect()
    }

    /// The 100% ANSI deck is the design export's geometry, untouched.
    #[test]
    fn full_ansi_deck_matches_the_design() {
        let full = deck(FORM_FULL, false);
        assert_eq!(full.len(), ALL_KEYS.len());
        assert_eq!(deck_size(full), (1099.0, 313.0));
    }

    /// Every deck key resolves through the registry, so mappings made on
    /// any deck work everywhere (physical identity is preserved).
    #[test]
    fn deck_keys_share_physical_identity() {
        for form in 0..FORM_FACTORS.len() {
            for iso in [false, true] {
                for cap in deck(form, iso) {
                    let registered = key(cap.code).expect("deck key registered");
                    assert_eq!(registered.evdev, cap.evdev, "{} diverged", cap.code);
                }
            }
        }
    }

    /// No two caps overlap on any deck (hand-positioned tables regress
    /// easily).
    #[test]
    fn deck_keys_do_not_overlap() {
        for form in 0..FORM_FACTORS.len() {
            for iso in [false, true] {
                let keys = deck(form, iso);
                for (i, a) in keys.iter().enumerate() {
                    for b in &keys[i + 1..] {
                        let ax = a.gx + a.x * UNIT;
                        let bx = b.gx + b.x * UNIT;
                        let overlap = ax < bx + b.w * UNIT - 0.5
                            && bx < ax + a.w * UNIT - 0.5
                            && a.y < b.y + b.h - 0.01
                            && b.y < a.y + a.h - 0.01;
                        assert!(
                            !overlap,
                            "form {form} iso {iso}: {} and {} overlap",
                            a.code, b.code
                        );
                    }
                }
            }
        }
    }

    /// Each size drops or gains the expected clusters.
    #[test]
    fn forms_have_their_clusters() {
        assert!(codes(FORM_FULL, false).contains(&"Numpad7"));
        assert!(!codes(FORM_TKL, false).contains(&"Numpad7"));
        assert!(codes(FORM_TKL, false).contains(&"Home"));
        assert!(codes(FORM_SEVENTY_FIVE, false).contains(&"F1"));
        assert!(codes(FORM_SEVENTY_FIVE, false).contains(&"ArrowUp"));
        assert!(!codes(FORM_SIXTY_FIVE, false).contains(&"F1"));
        assert!(codes(FORM_SIXTY_FIVE, false).contains(&"ArrowUp"));
        assert!(codes(FORM_SIXTY_FIVE, false).contains(&"Fn"));
        assert!(!codes(FORM_SIXTY, false).contains(&"ArrowUp"));
        assert!(!codes(FORM_SIXTY, false).contains(&"Escape"));
        assert!(codes(FORM_SIXTY, false).contains(&"KeyA"));
    }

    /// The ISO transform adds the 102nd key, splits Enter into two
    /// segments sharing a scancode, and relabels AltGr on every PC size
    /// (an Apple keyboard keeps its option key).
    #[test]
    fn iso_decks_use_the_iso_assembly() {
        for form in 0..FORM_FACTORS.len() {
            let iso = deck(form, true);
            assert!(
                iso.iter().any(|cap| cap.code == "IntlBackslash"),
                "form {form} has the 102nd key"
            );
            let enters = iso.iter().filter(|cap| cap.code == "Enter").count();
            assert_eq!(enters, 2, "form {form} splits Enter into two segments");
            let alt = iso.iter().find(|cap| cap.code == "AltRight").unwrap();
            match family(form) {
                Family::Standard => assert_eq!(alt.label, "AltGr"),
                Family::Apple => assert_eq!(alt.label, "⌥"),
            }

            let ansi = deck(form, false);
            assert!(!ansi.iter().any(|cap| cap.code == "IntlBackslash"));
            assert_eq!(ansi.iter().filter(|cap| cap.code == "Enter").count(), 1);
        }
    }

    /// A scope names all its applications, or the first few and a count.
    #[test]
    fn app_scope_members_are_listed_or_counted() {
        let app = |name: &str| AppRef {
            id: name.to_lowercase(),
            name: name.to_owned(),
            aliases: Vec::new(),
        };
        let mut scope = AppScope {
            id: "app-1".to_owned(),
            name: "Terminals".to_owned(),
            apps: vec![app("Console"), app("Konsole"), app("kitty")],
        };
        assert_eq!(scope.members(), "Console, Konsole, kitty");
        assert_eq!(scope.members_short(), "Console, Konsole, kitty");
        scope.apps.push(app("foot"));
        scope.apps.push(app("Alacritty"));
        assert_eq!(scope.members(), "Console, Konsole, kitty, foot, Alacritty");
        assert_eq!(scope.members_short(), "Console, Konsole, kitty + 2 more");
    }

    /// Every modifier name round-trips through its family and side,
    /// and anything else is no modifier.
    #[test]
    fn chord_modifiers_parse_by_family_and_side() {
        for (family, name) in MODS.iter().enumerate() {
            assert_eq!(parse_modifier(name), Some((family, ModifierSide::Either)));
            assert_eq!(modifier_name(family, ModifierSide::Either), *name);
            assert_eq!(modifier_short(name), *name);
            let [left, right] = SIDED_MODS[family];
            assert_eq!(parse_modifier(left), Some((family, ModifierSide::Left)));
            assert_eq!(parse_modifier(right), Some((family, ModifierSide::Right)));
            assert_eq!(modifier_name(family, ModifierSide::Left), left);
            assert_eq!(modifier_name(family, ModifierSide::Right), right);
            assert_eq!(modifier_short(left), format!("L {name}"));
            assert_eq!(modifier_short(right), format!("R {name}"));
        }
        assert_eq!(parse_modifier("Any"), None);
        assert_eq!(modifier_short("Any"), "Any");
    }

    /// The keys no standard deck draws are in the registry under the
    /// catalog's names, found by scancode, and absent from every PC deck.
    #[test]
    fn off_deck_keys_are_known_but_never_drawn() {
        for cap in OFF_DECK_KEYS {
            assert!(is_off_deck(cap.code));
            assert_eq!(key(cap.code).map(|found| found.evdev), Some(cap.evdev));
            assert_eq!(
                key_by_evdev(cap.evdev).map(|found| found.code),
                Some(cap.code)
            );
            let name = key_name(cap.code);
            assert!(
                ACTION_GROUPS
                    .iter()
                    .any(|(_, actions)| actions.contains(&name.as_str())),
                "{} is offered as {name}",
                cap.code
            );
            let group = match cap.code {
                "Power" => "Other",
                "NumpadEqual" => "Numpad",
                code if code.starts_with('F') => "Function keys",
                _ => "Media",
            };
            assert_eq!(auto_group(cap.code), group, "{}", cap.code);
            for form in STANDARD_FORMS {
                for iso in [false, true] {
                    assert!(
                        !deck(form, iso).iter().any(|drawn| drawn.code == cap.code),
                        "{} is drawn on form {form}",
                        cap.code
                    );
                }
            }
        }
        let drawn_on_apple: Vec<&str> = deck(FORM_APPLE_FULL, false)
            .iter()
            .filter(|cap| is_off_deck(cap.code))
            .map(|cap| cap.code)
            .collect();
        for code in [
            "Spotlight",
            "Dictation",
            "DoNotDisturb",
            "Power",
            "F13",
            "F19",
            "NumpadEqual",
        ] {
            assert!(
                drawn_on_apple.contains(&code),
                "{code} is drawn on the Apple deck"
            );
        }
        assert_eq!(
            key_by_evdev(KeyCode::KEY_SCALE.0)
                .map(|cap| key_name(cap.code))
                .as_deref(),
            Some("Mission Control")
        );
        assert!(!is_off_deck("KeyA"));
    }

    /// The Apple decks: the compact keyboard's 78 keys in a 14.5-unit
    /// block, the full-size keyboard's 110 (109 before the USB-C
    /// generation, whose fn key sits in the navigation cluster), and
    /// the ISO compact's section key and two-segment return.
    #[test]
    fn apple_decks_match_the_keyboards() {
        let compact = deck(FORM_APPLE_COMPACT, false);
        assert_eq!(compact.len(), 78);
        let right_edge = |keys: &[KeyCap], y: f32| {
            keys.iter()
                .filter(|cap| cap.gx == 0.0 && (cap.y - y).abs() < 0.01)
                .map(|cap| cap.x + cap.w)
                .fold(0.0, f32::max)
        };
        for y in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0] {
            assert!(
                (right_edge(compact, y) - 14.5).abs() < 0.01,
                "row {y} ends at {}",
                right_edge(compact, y)
            );
        }
        assert_eq!(deck_size(compact), (14.5 * UNIT - 5.0, 6.0 * UNIT - 5.5));
        let up = compact.iter().find(|cap| cap.code == "ArrowUp").unwrap();
        assert_eq!((up.h, up.y), (0.5, 5.0), "stacked arrows");
        assert!(
            compact
                .iter()
                .any(|cap| cap.code == "Fn" && cap.x == 0.0 && cap.y == 5.0)
        );

        let full = deck(FORM_APPLE_FULL, false);
        assert_eq!(full.len(), 110);
        for y in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0] {
            assert!((right_edge(full, y) - 14.5).abs() < 0.01, "row {y}");
        }
        assert!(
            full.iter()
                .any(|cap| cap.code == "ContextMenu" && cap.gx == APPLE_NAV_GX)
        );
        assert!(full.iter().any(|cap| cap.code == "Fn" && cap.gx == 0.0));
        assert!(
            full.iter()
                .any(|cap| cap.code == "F19" && cap.gx == APPLE_NUMPAD_GX)
        );
        let up = full.iter().find(|cap| cap.code == "ArrowUp").unwrap();
        assert_eq!((up.h, up.gx), (1.0, APPLE_NAV_GX), "full-height arrows");
        let enter = full.iter().find(|cap| cap.code == "NumpadEnter").unwrap();
        assert_eq!(enter.h, 2.0);
        let older = apple_deck(&AppleDeck {
            fn_at_left: false,
            ..AppleDeck::defaults(FORM_APPLE_FULL, false)
        });
        assert_eq!(older.len(), 109);
        assert!(
            older
                .iter()
                .any(|cap| cap.code == "Fn" && cap.gx == APPLE_NAV_GX)
        );
        assert!(!older.iter().any(|cap| cap.code == "ContextMenu"));
        assert!(
            older
                .iter()
                .any(|cap| cap.code == "ControlLeft" && cap.x == 0.0 && cap.w == 1.5)
        );

        assert_eq!(codes(FORM_APPLE_COMPACT, true).len(), 80);
    }

    /// The function row carries the codes its keys send: media keys
    /// with the driver's default settings, F keys otherwise, and the
    /// blank keys and eject of the classic printing.
    #[test]
    fn apple_function_row_carries_what_the_keys_send() {
        let media = deck(FORM_APPLE_COMPACT, false);
        let f3 = media
            .iter()
            .find(|cap| cap.code == "MissionControl")
            .unwrap();
        assert_eq!((f3.label, f3.sub, f3.x), ("▦", "F3", 3.5));
        assert!(!media.iter().any(|cap| cap.code == "F3"));
        let touch_id = media.iter().find(|cap| cap.code == "Power").unwrap();
        assert_eq!((touch_id.name, touch_id.x), ("Touch ID", 13.5));

        let defaults = AppleDeck::defaults(FORM_APPLE_COMPACT, false);
        let f_first = apple_deck(&AppleDeck {
            media_first: false,
            ..defaults
        });
        let f3 = f_first.iter().find(|cap| cap.code == "F3").unwrap();
        assert_eq!((f3.label, f3.sub), ("F3", "▦"));
        assert!(!f_first.iter().any(|cap| cap.code == "MissionControl"));

        let classic = apple_deck(&AppleDeck {
            legends: AppleLegends::Classic,
            corner: Corner::Eject,
            ..defaults
        });
        assert!(classic.iter().any(|cap| cap.code == "Launchpad"));
        let f5 = classic.iter().find(|cap| cap.code == "F5").unwrap();
        assert_eq!((f5.label, f5.sub), ("F5", ""));
        assert!(classic.iter().any(|cap| cap.code == "Eject"));
        assert!(
            !classic
                .iter()
                .any(|cap| cap.code == "Power" || cap.code == "Spotlight")
        );

        let lock = apple_deck(&AppleDeck {
            corner: Corner::Lock,
            ..defaults
        });
        assert_eq!(
            lock.iter().find(|cap| cap.code == "Power").unwrap().name,
            "Lock"
        );
    }

    /// The driver's swaps move codes between the printed caps, in the
    /// driver's order, and every cap keeps its registry identity.
    #[test]
    fn apple_decks_follow_the_drivers_swaps() {
        let base = AppleDeck::defaults(FORM_APPLE_COMPACT, false);
        let sends = |keys: &[KeyCap], name: &str| {
            keys.iter()
                .find(|cap| cap.name == name)
                .map(|cap| cap.code)
                .unwrap_or_else(|| panic!("{name} is drawn"))
        };
        let plain = apple_deck(&base);
        assert_eq!(sends(&plain, "Left Command"), "MetaLeft");
        assert_eq!(sends(&plain, "Fn"), "Fn");

        let both = apple_deck(&AppleDeck {
            swap_opt_cmd: 1,
            ..base
        });
        assert_eq!(sends(&both, "Left Command"), "AltLeft");
        assert_eq!(sends(&both, "Left Option"), "MetaLeft");
        assert_eq!(sends(&both, "Right Option"), "MetaRight");
        assert_eq!(sends(&both, "Right Command"), "AltRight");

        let left_only = apple_deck(&AppleDeck {
            swap_opt_cmd: 2,
            ..base
        });
        assert_eq!(sends(&left_only, "Left Option"), "MetaLeft");
        assert_eq!(sends(&left_only, "Right Option"), "AltRight");

        let controls = apple_deck(&AppleDeck {
            swap_ctrl_cmd: true,
            swap_fn_leftctrl: true,
            ..base
        });
        // The swaps compose as the driver applies them: fn becomes the
        // left control, which the next swap turns into command.
        assert_eq!(sends(&controls, "Fn"), "MetaLeft");
        assert_eq!(sends(&controls, "Left Control"), "Fn");
        assert_eq!(sends(&controls, "Left Command"), "ControlLeft");
        assert_eq!(sends(&controls, "Right Command"), "ControlRight");

        for cap in plain.iter().chain(&both).chain(&controls) {
            assert_eq!(key(cap.code).unwrap().evdev, cap.evdev, "{}", cap.code);
        }
    }

    /// An ISO Apple deck places the section and backtick keys with the
    /// codes the driver sends for them, swapped or not.
    #[test]
    fn apple_iso_places_the_swapped_keys_as_the_driver_sends_them() {
        fn at(keys: &[KeyCap], x: f32, y: f32) -> &KeyCap {
            keys.iter()
                .find(|cap| cap.gx == 0.0 && cap.x == x && cap.y == y)
                .unwrap_or_else(|| panic!("a key at {x},{y}"))
        }
        let swapped = deck(FORM_APPLE_COMPACT, true);
        assert_eq!(
            (at(swapped, 0.0, 1.0).code, at(swapped, 0.0, 1.0).label),
            ("IntlBackslash", "§")
        );
        assert_eq!(
            (at(swapped, 1.25, 4.0).code, at(swapped, 1.25, 4.0).label),
            ("Backquote", "`")
        );
        assert_eq!(at(swapped, 0.0, 4.0).w, 1.25, "narrow left shift");
        assert_eq!(at(swapped, 12.75, 3.0).code, "Backslash");
        assert_eq!(swapped.iter().filter(|cap| cap.code == "Enter").count(), 2);

        let unswapped = apple_deck(&AppleDeck {
            iso_swapped: false,
            ..AppleDeck::defaults(FORM_APPLE_COMPACT, true)
        });
        assert_eq!(at(&unswapped, 0.0, 1.0).code, "Backquote");
        assert_eq!(at(&unswapped, 1.25, 4.0).code, "IntlBackslash");
    }

    /// A recognised keyboard's deck takes its printing from the model
    /// and its codes from the driver; another driver means plain F
    /// keys and nothing swapped.
    #[test]
    fn apple_deck_for_a_keyboard_reads_the_model_and_driver() {
        let keyboard = identify(APPLE_USB, 0x026c, "Magic Keyboard with Numeric Keypad").unwrap();
        let seen = Recognized {
            keyboard,
            variant: Variant::Iso,
            apple_driver: Some(AppleDriver {
                fnmode: 2,
                ..AppleDriver::default()
            }),
        };
        assert_eq!(
            AppleDeck::for_keyboard(FORM_APPLE_FULL, true, &seen),
            AppleDeck {
                full: true,
                iso: true,
                legends: AppleLegends::Classic,
                corner: Corner::Eject,
                fn_at_left: false,
                media_first: false,
                iso_swapped: true,
                swap_opt_cmd: 0,
                swap_ctrl_cmd: false,
                swap_fn_leftctrl: false,
            }
        );
        let generic = Recognized {
            apple_driver: None,
            ..seen
        };
        let spec = AppleDeck::for_keyboard(FORM_APPLE_COMPACT, false, &generic);
        assert!(!spec.media_first && !spec.iso_swapped && !spec.full);
        assert_eq!(
            spec.corner,
            Corner::Eject,
            "the model's printing still applies"
        );
    }

    /// Physical identities are unique in the registry.
    #[test]
    fn registry_identities_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for cap in registry() {
            assert!(seen.insert(cap.code), "{} registered twice", cap.code);
        }
    }
}
