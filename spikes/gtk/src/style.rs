//! The deck's look, as a GTK stylesheet generated from the design's
//! OKLCH tokens.
//!
//! GTK's own `oklch()` needs GTK 4.16, newer than the oldest release a
//! port would support, so the colors are converted here, with the same
//! arithmetic as Keyloom's `ui::theme`, and written out as sRGB, with
//! commas: GTK 4.14 does not read `rgb(1 2 3)` either. Sizes
//! inside a cap are in `em`: the deck's font size is the zoom, and
//! everything in a cap scales with it.

use std::fmt::Write as _;

/// OKLCH hue of Keyloom's green.
const HUE: f32 = 152.0;

/// The size, in pixels, of a cap's main legend at 100% zoom.
pub const LEGEND_PX: f32 = 13.0;

/// One color token: lightness, chroma, and hue as the dark design
/// gives them.
#[derive(Clone, Copy)]
struct Token(f32, f32, f32);

impl Token {
    /// The token as a CSS color for the given appearance. Light mode
    /// mirrors the lightness axis, as `ui::theme` does.
    fn css(self, dark: bool) -> String {
        let Self(l, c, h) = self;
        let l = if dark {
            l
        } else {
            (1.15 - l).clamp(0.03, 0.99)
        };
        let [r, g, b] = srgb(l, c, h);
        format!("rgb({r}, {g}, {b})")
    }
}

/// OKLCH to 8-bit sRGB (Björn Ottosson's reference conversion).
fn srgb(l: f32, c: f32, h: f32) -> [u8; 3] {
    let h = h.to_radians();
    let (a, b) = (c * h.cos(), c * h.sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_93 * s3,
        -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3,
    ]
    .map(|linear| {
        let u = linear.clamp(0.0, 1.0);
        let encoded = if u <= 0.003_130_8 {
            12.92 * u
        } else {
            1.055 * u.powf(1.0 / 2.4) - 0.055
        };
        // In 0.0..=255.0 after the clamp above, so the cast is exact.
        (encoded * 255.0).round() as u8
    })
}

/// The named colors the stylesheet below refers to.
const TOKENS: &[(&str, Token)] = &[
    ("kl_cap_top", Token(0.325, 0.007, HUE)),
    ("kl_cap_bottom", Token(0.275, 0.007, HUE)),
    ("kl_cap_border", Token(0.36, 0.007, HUE)),
    ("kl_cap_text", Token(0.9, 0.008, HUE)),
    ("kl_muted", Token(0.76, 0.01, HUE)),
    ("kl_mapped_top", Token(0.34, 0.032, HUE)),
    ("kl_mapped_bottom", Token(0.285, 0.028, HUE)),
    ("kl_mapped_border", Token(0.46, 0.075, HUE)),
    ("kl_hover_border", Token(0.5, 0.02, HUE)),
];

/// The rules, in terms of the named colors.
const RULES: &str = "
.cap {
  min-width: 0;
  min-height: 0;
  padding: 0;
  border-radius: 0.5em;
  border: 1px solid @kl_cap_border;
  background-image: linear-gradient(to bottom, @kl_cap_top, @kl_cap_bottom);
  color: @kl_cap_text;
  box-shadow: none;
  font-weight: 500;
  transition: border-color 120ms ease-out, box-shadow 120ms ease-out;
}
.cap:hover { border-color: @kl_hover_border; }
.cap .cap-main.long { font-size: 0.73em; }
.cap .cap-orig { font-size: 0.62em; color: @kl_muted; }
.cap.mapped {
  background-image: linear-gradient(to bottom, @kl_mapped_top, @kl_mapped_bottom);
  border-color: @kl_mapped_border;
}
.cap.mapped .cap-main { color: @kl_accent; font-weight: 600; }
.cap.selected {
  border-color: @kl_accent;
  box-shadow: 0 0 0 0.23em alpha(@kl_accent, 0.3);
}
";

/// The whole stylesheet for the dark or the light appearance.
pub fn theme(dark: bool) -> String {
    let mut css = String::with_capacity(RULES.len() + 64 * (TOKENS.len() + 1));
    for (name, token) in TOKENS {
        // Writing to a String cannot fail.
        let _ = writeln!(css, "@define-color {name} {};", token.css(dark));
    }
    // The accent is hand-tuned per appearance, not mirrored, as in
    // `ui::theme::keyloom_accent`.
    let [r, g, b] = if dark {
        srgb(0.78, 0.14, HUE)
    } else {
        srgb(0.50, 0.135, HUE)
    };
    let _ = writeln!(css, "@define-color kl_accent rgb({r}, {g}, {b});");
    css.push_str(RULES);
    css
}

/// The rule that zooms the deck: every size in a cap is relative to it.
pub fn zoom(scale: f32) -> String {
    format!(".deck {{ font-size: {}px; }}", LEGEND_PX * scale)
}
