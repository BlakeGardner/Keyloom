//! What Keyloom draws that the platform's stylesheet has no widget for:
//! key caps, chips, and pills.
//!
//! Only shapes and sizes are Keyloom's own. Every color is one of
//! libadwaita's named colors, so the interface follows the desktop's
//! appearance and accent with nothing here to keep in step. Sizes
//! inside a cap are in `em`: the deck's font size is the zoom, and
//! everything in a cap scales with it.

use relm4::gtk::{self, gdk};

/// The size, in pixels, of a cap's main legend at 100% zoom.
pub const LEGEND_PX: f32 = 13.0;

/// The rules. GTK 4.14 reads neither `rgb(1 2 3)` nor CSS variables,
/// so colors are named ones (`@accent_color`) and `alpha()` of them.
pub const RULES: &str = "
.cap {
  min-width: 0;
  min-height: 0;
  padding: 0;
  border-radius: 0.5em;
  border: 1px solid transparent;
  font-weight: 500;
  transition: border-color 120ms ease-out, box-shadow 120ms ease-out;
}
.cap .cap-main.long { font-size: 0.73em; }
.cap .cap-orig, .cap .cap-sub { font-size: 0.6em; opacity: 0.6; }
.cap .cap-note { font-size: 0.58em; font-weight: 600; opacity: 0.75; }
/* In a cap's corners: how many shortcuts start from the key, and a
   dot when it is remapped differently somewhere not shown. */
.cap .cap-badge {
  margin: 0.15em 0.25em 0 0;
  font-size: 0.54em;
  font-weight: 600;
  opacity: 0.7;
}
.cap .cap-dot {
  margin: 0.3em 0 0 0.3em;
  min-width: 0.38em;
  min-height: 0.38em;
  border-radius: 0.19em;
  background-color: alpha(currentColor, 0.55);
}
.cap.mapped {
  background-color: alpha(@accent_bg_color, 0.14);
  border-color: alpha(@accent_color, 0.5);
}
.cap.mapped .cap-main { color: @accent_color; font-weight: 600; }
.cap.inherited { border-color: alpha(@accent_color, 0.25); }
.cap.inherited .cap-main { color: alpha(@accent_color, 0.6); }
.cap.selected {
  border-color: @accent_color;
  box-shadow: 0 0 0 0.23em alpha(@accent_color, 0.3);
}
/* A layer shown: the key held for it is the brightest cap, keys with a
   job are tinted, and the rest step back. */
.cap.job {
  background-color: alpha(@accent_bg_color, 0.24);
  border-color: alpha(@accent_color, 0.6);
}
.cap.job .cap-main { color: @accent_color; font-weight: 600; }
.cap.pressed, .cap.held {
  background-color: @accent_bg_color;
  border-color: @accent_bg_color;
  color: @accent_fg_color;
}
.cap.pressed .cap-main, .cap.held .cap-main { color: @accent_fg_color; }
.cap.dimmed { opacity: 0.55; }
.cap.locked { opacity: 0.35; }

.chip {
  padding: 4px 10px;
  border-radius: 6px;
  border: 1px solid alpha(currentColor, 0.15);
  background-color: alpha(currentColor, 0.08);
  font-size: 12px;
  font-weight: 600;
}
.chip.mapped {
  background-color: alpha(@accent_bg_color, 0.14);
  border-color: alpha(@accent_color, 0.5);
  color: @accent_color;
}
.chip.held {
  background-color: @accent_bg_color;
  border-color: @accent_bg_color;
  color: @accent_fg_color;
}
.chip.inherited {
  border-color: alpha(@accent_color, 0.25);
  color: alpha(@accent_color, 0.6);
}

/* An action in the key editor. */
.action {
  min-height: 46px;
  padding: 4px 12px;
  font-family: monospace;
  font-size: 13px;
}
.action.active {
  background-color: @accent_bg_color;
  color: @accent_fg_color;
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
  border: 1px solid alpha(currentColor, 0.15);
  background-color: alpha(currentColor, 0.08);
  font-size: 18px;
  font-weight: 600;
}
.tester-cap.heard {
  background-color: @accent_bg_color;
  border-color: @accent_bg_color;
  color: @accent_fg_color;
}
.tester-output.remapped { color: @accent_color; }
.modifier-chip {
  padding: 5px 11px;
  border-radius: 7px;
  border: 1px solid alpha(currentColor, 0.15);
  font-size: 11.5px;
  font-weight: 600;
  opacity: 0.6;
}
.modifier-chip.held {
  background-color: alpha(@accent_bg_color, 0.14);
  border-color: @accent_color;
  color: @accent_color;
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
.pill.mod { color: @accent_color; border-color: alpha(@accent_color, 0.5); }
.pill.any { border-style: dashed; }
.pill.empty { opacity: 0.5; }
/* A modifier that opens its side chooser: a pill that can be pressed. */
.modifier-menu > button {
  padding: 2px 8px;
  min-height: 0;
  border-radius: 6px;
  border: 1px solid alpha(@accent_color, 0.5);
  background: none;
  color: @accent_color;
  font-size: 11.5px;
  font-weight: 600;
}
.modifier-menu > button:hover { background-color: alpha(@accent_color, 0.12); }
.group { padding: 14px 16px 15px 16px; }
.rule { padding: 8px 11px; border-radius: 9px; font-weight: normal; }
.rule.editing { box-shadow: inset 0 0 0 1px @accent_color; }
.rule.paused { opacity: 0.45; }
.rule.add { opacity: 0.7; }
.chord {
  padding: 9px 11px;
  border-radius: 10px;
  border: 1px solid alpha(currentColor, 0.15);
  min-height: 24px;
}
.chord.recording {
  border-color: @accent_color;
  background-color: alpha(@accent_bg_color, 0.12);
}
.side-banner { padding: 12px 14px; }
.detail-block { padding: 10px 12px; font-size: 11.5px; }
/* Setup's progress: a dot a page, the current one a dash. */
.progress-dot {
  min-width: 6px;
  min-height: 6px;
  border-radius: 3px;
  background-color: alpha(currentColor, 0.16);
}
.progress-dot.done { background-color: alpha(@accent_bg_color, 0.45); }
.progress-dot.current { min-width: 18px; background-color: @accent_bg_color; }
.scope-chip { padding: 5px 12px; border-radius: 8px; font-weight: 600; }
.scope-bar { padding: 12px 16px; }
";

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
