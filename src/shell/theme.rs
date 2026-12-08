//! Keyloom's look: the design tokens of the original design export,
//! given to GPUI Kit's theme so that every component, Kit's and
//! Keyloom's own, draws from one palette.
//!
//! The export specifies every color in OKLCH for a dark interface;
//! [`oklch`] converts those values to sRGB and, for the light mode,
//! mirrors the lightness axis so the whole set adapts to the desktop's
//! appearance setting. The accent is Keyloom's green on every desktop;
//! the traffic-light colors of the remapping status stay fixed, since
//! they carry meaning.

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, Rgba, WindowAppearance, px};

/// OKLCH hue of Keyloom's green.
const HUE: f32 = 152.0;

/// Which of the two modes a desktop appearance asks for.
pub fn mode_for(appearance: WindowAppearance) -> ThemeMode {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => ThemeMode::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
    }
}

/// Switch Kit's theme to `mode` and put Keyloom's colors on it.
///
/// Kit loads its own palette for a mode when the mode changes, so the
/// colors go on in a second edit, after the switch.
pub fn apply(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
    let dark = mode.is_dark();
    let palette = Palette::new(dark);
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
        colors.input = palette.inset;
        colors.list = palette.surface;
        colors.list_hover = palette.surface_hover;
        colors.list_active = palette.accent_wash(0.24);
        colors.list_active_border = palette.accent_wash(0.6);
        colors.tab_bar = palette.inset;
        colors.tab = Hsla::transparent_black();
        colors.tab_active = palette.surface_raised;
        colors.tab_foreground = palette.muted;
        colors.tab_active_foreground = palette.fg;
        colors.tab_bar_segmented = palette.inset;
        colors.accent = palette.accent_wash(0.18);
        colors.accent_foreground = palette.accent;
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
        colors.ring = palette.accent;
        colors.selection = palette.accent_wash(0.35);
        colors.caret = palette.accent;
        colors.link = palette.accent;
        colors.link_hover = palette.accent_hover;
        colors.link_active = palette.accent_active;
        colors.success = palette.accent;
        colors.success_foreground = palette.on_accent;
        colors.scrollbar_thumb = palette.wash(0.25);
        colors.scrollbar_thumb_hover = palette.wash(0.4);
        colors.scrollbar = Hsla::transparent_black();
        colors.window_border = palette.border;
        colors.overlay = palette.scrim;
        theme.radius = px(8.0);
        theme.radius_lg = px(12.0);
        theme.window_radius = px(12.0);
    });
}

/// The tokens of one mode.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    dark: bool,
    pub bg: Hsla,
    pub surface: Hsla,
    pub surface_raised: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub inset: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_active: Hsla,
    pub on_accent: Hsla,
    pub scrim: Hsla,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let token = |l: f32, c: f32| oklch(dark, l, c, HUE);
        // The mirrored accent would be too dark to read as a brand
        // color; the light mode has a green of its own.
        let (accent, hover, active, on_accent) = if dark {
            (
                raw_oklch(0.78, 0.14, HUE, 1.0),
                raw_oklch(0.83, 0.14, HUE, 1.0),
                raw_oklch(0.73, 0.14, HUE, 1.0),
                raw_oklch(0.18, 0.03, HUE, 1.0),
            )
        } else {
            (
                raw_oklch(0.50, 0.135, HUE, 1.0),
                raw_oklch(0.55, 0.135, HUE, 1.0),
                raw_oklch(0.45, 0.135, HUE, 1.0),
                raw_oklch(0.99, 0.01, HUE, 1.0),
            )
        };
        Self {
            dark,
            bg: token(0.145, 0.006),
            surface: token(0.205, 0.0),
            surface_raised: token(0.26, 0.004),
            surface_hover: token(0.30, 0.006),
            surface_active: token(0.34, 0.006),
            inset: token(0.17, 0.004),
            fg: token(0.93, 0.01),
            muted: token(0.76, 0.01),
            border: token(0.39, 0.008),
            accent,
            accent_hover: hover,
            accent_active: active,
            on_accent,
            scrim: raw_oklch(0.10, 0.006, HUE, if dark { 0.8 } else { 0.45 }),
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
}

/// Mirror a dark-design lightness onto the light end of the scale.
fn adapt(dark: bool, l: f32) -> f32 {
    if dark {
        l
    } else {
        (1.15 - l).clamp(0.03, 0.99)
    }
}

/// An OKLCH color of the dark design, adapted to the mode.
pub fn oklch(dark: bool, l: f32, c: f32, h: f32) -> Hsla {
    raw_oklch(adapt(dark, l), c, h, 1.0)
}

/// An OKLCH color (lightness, chroma, hue in degrees) as sRGB, as it
/// is.
fn raw_oklch(l: f32, c: f32, h: f32, alpha: f32) -> Hsla {
    let h = h.to_radians();
    let (a, b) = (c * h.cos(), c * h.sin());

    // OKLab -> non-linear LMS -> linear LMS (Björn Ottosson's reference).
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);

    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_93 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3;
    let b = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;

    Hsla::from(Rgba {
        r: gamma(r),
        g: gamma(g),
        b: gamma(b),
        a: alpha,
    })
}

/// Linear-light sRGB to gamma-encoded sRGB, clamped to displayable range.
fn gamma(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    if u <= 0.003_130_8 {
        12.92 * u
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_mode_mirrors_the_dark_designs_lightness() {
        let dark = Palette::new(true);
        let light = Palette::new(false);
        assert!(
            dark.bg.l < 0.3,
            "the dark background is dark: {:?}",
            dark.bg
        );
        assert!(
            light.bg.l > 0.8,
            "the light background is light: {:?}",
            light.bg
        );
        assert!(dark.fg.l > 0.8);
        assert!(light.fg.l < 0.3);
    }

    #[test]
    fn the_accent_is_green_in_both_modes() {
        for dark in [true, false] {
            let accent = Palette::new(dark).accent;
            // Green sits around a third of the way round the hue circle.
            assert!(
                (0.3..0.45).contains(&accent.h),
                "accent hue {} in {}",
                accent.h,
                if dark { "dark" } else { "light" }
            );
        }
    }

    #[test]
    fn gamma_is_monotonic_and_bounded() {
        let mut last = 0.0;
        for step in 0..=20 {
            let value = gamma(step as f32 / 20.0);
            assert!((0.0..=1.0).contains(&value));
            assert!(value >= last);
            last = value;
        }
    }
}
