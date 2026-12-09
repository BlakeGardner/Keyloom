//! Keyloom's look: the tokens of `docs/Design_System.md`, given to GPUI
//! Kit's theme so that every component, Kit's and Keyloom's own, draws
//! from one palette.
//!
//! The design is a keyboard on a desk mat: an indigo room in the dark
//! mode, a lavender-white one in the light, with hot pink kept for what
//! is changed or live. Raised things (key caps, buttons, the keyboard's
//! case) stand on a darker bottom edge, the [`Palette::edge`]; the case
//! is seamed with a dashed [`Palette::stitch`].
//!
//! The mode follows the desktop's appearance setting. The traffic-light
//! colors of a remapping that is held or has failed keep their meaning.
//!
//! The two typefaces, Space Grotesk and JetBrains Mono, are built in
//! (`data/fonts`), so the interface looks the same whether or not the
//! desktop has them installed.

use std::borrow::Cow;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{App, BoxShadow, Hsla, Rgba, SharedString, WindowAppearance, point, px};

/// The interface's typeface.
const UI_FONT: &str = "Space Grotesk";

/// The typeface of key legends, chips, and recorded shortcuts.
const KEY_FONT: &str = "JetBrains Mono";

/// The built-in faces of each typeface, in the weights the interface
/// draws.
const BUNDLED: [(&str, &[&[u8]]); 2] = [
    (
        UI_FONT,
        &[
            include_bytes!("../../data/fonts/SpaceGrotesk-Regular.ttf"),
            include_bytes!("../../data/fonts/SpaceGrotesk-Medium.ttf"),
            include_bytes!("../../data/fonts/SpaceGrotesk-Bold.ttf"),
        ],
    ),
    (
        KEY_FONT,
        &[
            include_bytes!("../../data/fonts/JetBrainsMono-Regular.ttf"),
            include_bytes!("../../data/fonts/JetBrainsMono-Medium.ttf"),
            include_bytes!("../../data/fonts/JetBrainsMono-SemiBold.ttf"),
        ],
    ),
];

/// Give the text system the built-in typefaces it does not already
/// have: a desktop's own copy of one is left to serve.
fn load_fonts(cx: &App) {
    let installed = cx.text_system().all_font_names();
    let missing: Vec<Cow<'static, [u8]>> = BUNDLED
        .iter()
        .filter(|(family, _)| !installed.iter().any(|name| name == family))
        .flat_map(|(_, faces)| faces.iter().map(|face| Cow::Borrowed(*face)))
        .collect();
    if missing.is_empty() {
        return;
    }
    if let Err(error) = cx.text_system().add_fonts(missing) {
        // The theme falls back to the desktop's faces.
        eprintln!("keyloom: could not load the built-in fonts: {error}");
    }
}

/// Which of the two modes a desktop appearance asks for.
pub fn mode_for(appearance: WindowAppearance) -> ThemeMode {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
    }
}

/// Switch Kit's theme to `mode` and put Keyloom's colors and faces on it.
///
/// Kit loads its own palette for a mode when the mode changes, so the
/// colors go on in a second edit, after the switch.
pub fn apply(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
    load_fonts(cx);
    let palette = Palette::new(mode.is_dark());
    let installed = cx.text_system().all_font_names();
    let has = |family: &str| installed.iter().any(|name| name == family);
    let ui_font = has(UI_FONT).then(|| SharedString::from(UI_FONT));
    let key_font = has(KEY_FONT).then(|| SharedString::from(KEY_FONT));
    Theme::update(cx, |theme| {
        let colors = &mut theme.colors;
        colors.background = palette.bg;
        colors.foreground = palette.fg;
        colors.border = palette.border;
        colors.muted = palette.surface;
        colors.muted_foreground = palette.muted;
        colors.secondary = palette.surface_raised;
        colors.secondary_hover = palette.surface_hover;
        colors.secondary_active = palette.surface_active;
        colors.secondary_foreground = palette.fg;
        colors.popover = palette.surface;
        colors.popover_foreground = palette.fg;
        colors.title_bar = palette.bg;
        colors.title_bar_border = palette.border;
        colors.input = palette.border;
        colors.list = palette.surface;
        colors.list_hover = palette.surface_hover;
        colors.list_active = palette.surface_active;
        colors.list_active_border = palette.accent_wash(0.6);
        colors.tab_bar = palette.surface;
        colors.tab = Hsla::transparent_black();
        colors.tab_active = palette.surface_hover;
        colors.tab_foreground = palette.muted;
        colors.tab_active_foreground = palette.fg;
        colors.tab_bar_segmented = palette.surface;
        colors.accent = palette.surface_hover;
        colors.accent_foreground = palette.fg;
        colors.primary = palette.accent;
        colors.primary_hover = palette.accent_hover;
        colors.primary_active = palette.accent_active;
        colors.primary_foreground = palette.on_accent;
        colors.button_primary = palette.accent;
        colors.button_primary_hover = palette.accent_hover;
        colors.button_primary_active = palette.accent_active;
        colors.button_primary_foreground = palette.on_accent;
        colors.button = palette.surface_raised;
        colors.button_hover = palette.surface_hover;
        colors.button_active = palette.surface_active;
        colors.button_foreground = palette.fg;
        colors.button_secondary = palette.surface_raised;
        colors.button_secondary_hover = palette.surface_hover;
        colors.button_secondary_active = palette.surface_active;
        colors.button_secondary_foreground = palette.fg;
        colors.danger = palette.danger;
        colors.danger_foreground = palette.on_accent;
        colors.ring = palette.accent;
        colors.selection = palette.accent_wash(0.3);
        colors.caret = palette.accent;
        colors.link = palette.accent_text;
        colors.link_hover = palette.accent_hover;
        colors.link_active = palette.accent_active;
        colors.switch = palette.border;
        colors.scrollbar_thumb = palette.wash(0.25);
        colors.scrollbar_thumb_hover = palette.wash(0.4);
        colors.scrollbar = Hsla::transparent_black();
        colors.window_border = palette.border;
        colors.overlay = palette.scrim;
        theme.radius = px(8.0);
        theme.radius_lg = px(14.0);
        theme.window_radius = px(12.0);
        if let Some(family) = ui_font {
            theme.font_family = family;
        }
        if let Some(family) = key_font {
            theme.mono_font_family = family;
        }
    });
}

/// The tokens of one mode.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    dark: bool,
    /// The window, flat.
    pub bg: Hsla,
    /// Dialogs, menus, cards.
    pub surface: Hsla,
    /// Key caps, buttons, and the other raised controls.
    pub surface_raised: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    /// The keyboard's case.
    pub case: Hsla,
    /// Recessed wells: the chips of shortcut hints.
    pub inset: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    /// The underside a raised thing stands on.
    pub edge: Hsla,
    /// The dashed seam inside the keyboard's case.
    pub stitch: Hsla,
    /// Outlines, dots, rings, and the one suggested action's fill.
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_active: Hsla,
    /// Pink text, which on a light surface needs a deeper pink than
    /// outlines do.
    pub accent_text: Hsla,
    /// Text on an accent fill.
    pub on_accent: Hsla,
    /// The fill of a remapped key.
    pub remapped: Hsla,
    pub remapped_hover: Hsla,
    /// The underside of a remapped key.
    pub remapped_edge: Hsla,
    /// Text that destroys something.
    pub danger: Hsla,
    pub scrim: Hsla,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                bg: hex(0x11101D),
                surface: hex(0x1E1C30),
                surface_raised: hex(0x1E1C30),
                surface_hover: hex(0x26243D),
                surface_active: hex(0x2B2845),
                case: hex(0x1E1C30),
                inset: hex(0x11101D),
                fg: hex(0xF4F3FF),
                muted: hex(0x9E9AC2),
                border: hex(0x343052),
                edge: hex(0x151324),
                stitch: hex(0x4A4472),
                accent: hex(0xFF5C8D),
                accent_hover: hex(0xFF7AA3),
                accent_active: hex(0xE84E7E),
                accent_text: hex(0xFF5C8D),
                on_accent: hex(0x11101D),
                remapped: hex_alpha(0x7A2340, 0.35),
                remapped_hover: hex_alpha(0x7A2340, 0.55),
                remapped_edge: hex(0x7A2340),
                danger: hex(0xFF8A8A),
                scrim: hex_alpha(0x11101D, 0.75),
            }
        } else {
            Self {
                dark,
                bg: hex(0xF4F3FA),
                surface: hex(0xFFFFFF),
                surface_raised: hex(0xFFFFFF),
                surface_hover: hex(0xEEECF7),
                surface_active: hex(0xE6E3F3),
                case: hex(0xECEAF6),
                inset: hex(0xF4F3FA),
                fg: hex(0x1B1930),
                muted: hex(0x615C84),
                border: hex(0xD9D6EA),
                edge: hex(0xC4BEDE),
                stitch: hex(0xB9B4D6),
                accent: hex(0xD6246A),
                accent_hover: hex(0xE23D7C),
                accent_active: hex(0xBC1F5D),
                accent_text: hex(0xB81D5A),
                on_accent: hex(0xFFFFFF),
                remapped: hex(0xFCE4EE),
                remapped_hover: hex(0xFAD5E5),
                remapped_edge: hex(0xD6246A),
                danger: hex(0xB3261E),
                scrim: hex_alpha(0x1B1930, 0.4),
            }
        }
    }

    /// Contrast overlay against the surface: white on dark, black on
    /// light.
    pub fn wash(&self, alpha: f32) -> Hsla {
        let value = if self.dark { 1.0 } else { 0.0 };
        Hsla::from(Rgba {
            r: value,
            g: value,
            b: value,
            a: alpha,
        })
    }

    /// The accent, washed to `alpha`: fills and borders in its family.
    pub fn accent_wash(&self, alpha: f32) -> Hsla {
        Hsla {
            a: alpha,
            ..self.accent
        }
    }

    /// The shadows of a thing raised `depth` pixels on its edge, with a
    /// soft one under it when it floats over the window.
    pub fn raised(&self, depth: f32, edge: Hsla, floating: bool) -> Vec<BoxShadow> {
        let mut shadows = vec![BoxShadow {
            color: edge,
            offset: point(px(0.0), px(depth)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: false,
        }];
        if floating {
            shadows.push(BoxShadow {
                color: if self.dark {
                    hex_alpha(0x0A0912, 0.7)
                } else {
                    hex_alpha(0x1B1930, 0.1)
                },
                offset: point(px(0.0), px(24.0)),
                blur_radius: px(48.0),
                spread_radius: px(-12.0),
                inset: false,
            });
        }
        shadows
    }
}

/// An sRGB color written as `0xRRGGBB`.
fn hex(rgb: u32) -> Hsla {
    hex_alpha(rgb, 1.0)
}

/// An sRGB color written as `0xRRGGBB`, at `alpha`.
fn hex_alpha(rgb: u32, alpha: f32) -> Hsla {
    let channel = |shift: u32| f32::from(((rgb >> shift) & 0xFF) as u8) / 255.0;
    Hsla::from(Rgba {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WCAG relative luminance of an opaque color.
    fn luminance(color: Hsla) -> f32 {
        let rgba = color.to_rgb();
        let linear = |u: f32| {
            if u <= 0.039_28 {
                u / 12.92
            } else {
                ((u + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
    }

    /// `over` laid on an opaque `under`.
    fn composite(over: Hsla, under: Hsla) -> Hsla {
        let (top, bottom) = (over.to_rgb(), under.to_rgb());
        let mix = |a: f32, b: f32| a * top.a + b * (1.0 - top.a);
        Hsla::from(Rgba {
            r: mix(top.r, bottom.r),
            g: mix(top.g, bottom.g),
            b: mix(top.b, bottom.b),
            a: 1.0,
        })
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_built_in_face_is_a_truetype_font() {
        for (family, faces) in BUNDLED {
            assert!(!faces.is_empty(), "{family} has faces");
            for face in faces {
                assert_eq!(
                    face.get(..4),
                    Some(&[0, 1, 0, 0][..]),
                    "a face of {family} is a TrueType font"
                );
            }
        }
    }

    #[test]
    fn hex_colors_come_out_as_written() {
        let color = hex(0xFF5C8D).to_rgb();
        assert!((color.r - 1.0).abs() < 0.002);
        assert!((color.g - 92.0 / 255.0).abs() < 0.002);
        assert!((color.b - 141.0 / 255.0).abs() < 0.002);
    }

    #[test]
    fn text_reads_on_every_surface_in_both_modes() {
        for dark in [true, false] {
            let palette = Palette::new(dark);
            let remapped = composite(palette.remapped, palette.case);
            let pairs = [
                ("text on the window", palette.fg, palette.bg),
                ("text on a surface", palette.fg, palette.surface),
                ("muted on the window", palette.muted, palette.bg),
                ("muted on a surface", palette.muted, palette.surface),
                ("muted on the case", palette.muted, palette.case),
                (
                    "muted on a hovered cap",
                    palette.muted,
                    palette.surface_hover,
                ),
                (
                    "pink text on a surface",
                    palette.accent_text,
                    palette.surface,
                ),
                (
                    "pink legend on a remapped key",
                    palette.accent_text,
                    remapped,
                ),
                ("muted name on a remapped key", palette.muted, remapped),
                ("text on the accent", palette.on_accent, palette.accent),
                ("danger on a surface", palette.danger, palette.surface),
            ];
            for (what, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{what} in the {} mode: {ratio:.2}:1",
                    if dark { "dark" } else { "light" }
                );
            }
        }
    }

    #[test]
    fn raised_things_stand_on_a_darker_edge() {
        for dark in [true, false] {
            let palette = Palette::new(dark);
            assert!(luminance(palette.edge) < luminance(palette.surface_raised));
            assert!(luminance(palette.edge) < luminance(palette.border));
        }
    }

    #[test]
    fn the_accent_is_hot_pink_in_both_modes() {
        for dark in [true, false] {
            let accent = Palette::new(dark).accent;
            // Pink sits just short of a full turn of the hue circle.
            assert!(
                (0.9..1.0).contains(&accent.h),
                "accent hue {} in {}",
                accent.h,
                if dark { "dark" } else { "light" }
            );
        }
    }
}
