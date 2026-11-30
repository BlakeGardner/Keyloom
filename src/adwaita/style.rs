//! Keyloom's own look, as a GTK stylesheet generated from the design's
//! OKLCH tokens.
//!
//! GTK's own `oklch()` needs GTK 4.16, newer than the oldest release
//! Keyloom is packaged for (GTK 4.14), so the colors are converted
//! here, with the same arithmetic as `ui::theme`, and written out as
//! sRGB, with
//! commas: GTK 4.14 does not read `rgb(1 2 3)` either. Sizes
//! inside a cap are in `em`: the deck's font size is the zoom, and
//! everything in a cap scales with it.

use std::fmt::Write as _;

use relm4::gtk::{self, gdk};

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
    ("kl_inherited_top", Token(0.31, 0.018, HUE)),
    ("kl_inherited_bottom", Token(0.27, 0.016, HUE)),
    ("kl_inherited_border", Token(0.4, 0.04, HUE)),
    ("kl_pressed_top", Token(0.5, 0.1, HUE)),
    ("kl_pressed_bottom", Token(0.42, 0.09, HUE)),
    ("kl_pressed_text", Token(0.99, 0.01, HUE)),
    ("kl_job_top", Token(0.37, 0.05, HUE)),
    ("kl_job_bottom", Token(0.31, 0.045, HUE)),
    ("kl_job_border", Token(0.5, 0.085, HUE)),
    // What a held key does: the design's rose, hue 16.
    ("kl_note", Token(0.72, 0.13, 16.0)),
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
.cap.inherited {
  background-image: linear-gradient(to bottom, @kl_inherited_top, @kl_inherited_bottom);
  border-color: @kl_inherited_border;
}
.cap.inherited .cap-main { color: alpha(@kl_accent, 0.6); }
.cap.selected {
  border-color: @kl_accent;
  box-shadow: 0 0 0 0.23em alpha(@kl_accent, 0.3);
}
.cap.pressed {
  background-image: linear-gradient(to bottom, @kl_pressed_top, @kl_pressed_bottom);
  border-color: @kl_accent;
}
.cap.pressed .cap-main { color: @kl_pressed_text; }
.cap .cap-note { font-size: 0.58em; font-weight: 600; color: @kl_note; }
/* A layer shown: the key held for it is the brightest cap, keys with a
   job are tinted, and the rest step back. */
.cap.job {
  background-image: linear-gradient(to bottom, @kl_job_top, @kl_job_bottom);
  border-color: @kl_job_border;
}
.cap.job .cap-main { color: @kl_accent; font-weight: 600; }
.cap.held {
  background-image: linear-gradient(to bottom, @kl_pressed_top, @kl_pressed_bottom);
  border-color: @kl_accent;
}
.cap.held .cap-main, .cap.held .cap-note { color: @kl_pressed_text; }
.cap.dimmed { opacity: 0.55; }
.cap.locked { opacity: 0.35; }

.chip {
  padding: 4px 10px;
  border-radius: 6px;
  border: 1px solid @kl_cap_border;
  background-image: linear-gradient(to bottom, @kl_cap_top, @kl_cap_bottom);
  color: @kl_cap_text;
  font-size: 12px;
  font-weight: 600;
}
.chip.mapped {
  background-image: linear-gradient(to bottom, @kl_mapped_top, @kl_mapped_bottom);
  border-color: @kl_mapped_border;
  color: @kl_accent;
}
.chip.held {
  background-image: linear-gradient(to bottom, @kl_pressed_top, @kl_pressed_bottom);
  border-color: @kl_accent;
  color: @kl_pressed_text;
}
.chip.inherited {
  background-image: linear-gradient(to bottom, @kl_inherited_top, @kl_inherited_bottom);
  border-color: @kl_inherited_border;
  color: alpha(@kl_accent, 0.6);
}

/* An action in the key editor: a keycap with its front face showing
   under it, the way a keycap's side does. */
.action {
  min-height: 46px;
  padding: 4px 12px;
  border-radius: 6px;
  border: 1px solid @kl_cap_border;
  border-bottom-width: 4px;
  background-image: linear-gradient(to bottom, @kl_cap_top, @kl_cap_bottom);
  color: @kl_cap_text;
  box-shadow: none;
  font-family: monospace;
  font-size: 13px;
}
.action:hover { border-color: @kl_hover_border; }
.action.active {
  background-image: linear-gradient(to bottom, @kl_pressed_top, @kl_pressed_bottom);
  border-color: @kl_accent;
  color: @kl_pressed_text;
}
.category:checked {
  background: none;
  box-shadow: inset 0 -2px 0 0 currentColor;
  border-radius: 0;
  font-weight: 700;
}
.combo { padding: 9px 12px; }

/* The remapping status: traffic-light colors, never the accent. */
.status-dot { font-size: 9px; }
.status-dot.running { color: @success_color; }
.status-dot.holding { color: @warning_color; }
.status-dot.failed { color: @error_color; }
.status-dot.idle { opacity: 0.5; }
.menu-item { padding: 8px 10px; font-weight: normal; }
.zoom-row { padding: 6px 10px 0 10px; }
/* The tester: the last key as a big cap, lit once one is heard. */
.tester-panel { padding: 14px 18px; }
.tester-cap {
  border-radius: 11px;
  border: 1px solid @kl_cap_border;
  background-image: linear-gradient(to bottom, @kl_cap_top, @kl_cap_bottom);
  font-size: 18px;
  font-weight: 600;
}
.tester-cap.heard {
  background-image: linear-gradient(to bottom, @kl_pressed_top, @kl_pressed_bottom);
  border-color: @kl_accent;
  color: @kl_pressed_text;
  box-shadow: 0 0 22px alpha(@kl_accent, 0.5);
}
.tester-output.remapped { color: @kl_accent; }
.modifier-chip {
  padding: 5px 11px;
  border-radius: 7px;
  border: 1px solid alpha(currentColor, 0.15);
  font-size: 11.5px;
  font-weight: 600;
  opacity: 0.6;
}
.modifier-chip.held {
  background-color: @kl_mapped_top;
  border-color: @kl_accent;
  color: @kl_accent;
  opacity: 1;
}

/* Shortcuts: a chord's parts as pills. */
.pill {
  padding: 2px 8px;
  min-height: 0;
  border-radius: 6px;
  border: 1px solid alpha(currentColor, 0.18);
  font-size: 11.5px;
  font-weight: 600;
}
.pill.key { background-color: alpha(currentColor, 0.08); }
.pill.mod { color: @kl_accent; border-color: @kl_mapped_border; }
.pill.any { color: @kl_note; border-color: @kl_note; }
.pill.empty { opacity: 0.5; }
/* A modifier that opens its side chooser: a pill that can be pressed. */
.modifier-menu > button {
  padding: 2px 8px;
  min-height: 0;
  border-radius: 6px;
  border: 1px solid @kl_mapped_border;
  background: none;
  color: @kl_accent;
  font-size: 11.5px;
  font-weight: 600;
}
.modifier-menu > button:hover { background-color: alpha(@kl_accent, 0.12); }
.group { padding: 14px 16px 15px 16px; }
.rule { padding: 8px 11px; border-radius: 9px; font-weight: normal; }
.rule.editing { box-shadow: inset 0 0 0 1px @kl_accent; }
.rule.paused { opacity: 0.45; }
.rule.add { opacity: 0.7; }
.chord {
  padding: 9px 11px;
  border-radius: 10px;
  border: 1px solid alpha(currentColor, 0.15);
  min-height: 24px;
}
.chord.recording { border-color: @kl_accent; background-color: @kl_mapped_bottom; }
.side-banner { padding: 12px 14px; }
.detail-block { padding: 10px 12px; font-size: 11.5px; }
/* Setup's progress: a dot a page, the current one a dash. */
.progress-dot {
  min-width: 6px;
  min-height: 6px;
  border-radius: 3px;
  background-color: alpha(currentColor, 0.16);
}
.progress-dot.done { background-color: alpha(@kl_accent, 0.45); }
.progress-dot.current { min-width: 18px; background-color: @kl_accent; }
.scope-chip { padding: 5px 12px; border-radius: 8px; font-weight: 600; }
.scope-bar { padding: 12px 16px; }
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

/// Install a stylesheet for the whole display, above the theme's.
pub fn install(provider: &gtk::CssProvider) {
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Take a stylesheet off the display again.
pub fn uninstall(provider: &gtk::CssProvider) {
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_remove_provider_for_display(&display, provider);
    }
}
