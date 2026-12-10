# Design System

Keyloom remaps keyboards, so its interface draws one. This document
describes how that interface looks: the source of truth for the theme
(`src/shell/theme.rs`) and the widgets drawn from it, and for new
screens designed in Stitch (project `1174238301130967538`, "Keyloom
interface redesign", recorded in `.stitch/metadata.json`; the Stitch
tools read this document through `.stitch/DESIGN.md`, which points here).
[Guiding_Principles.md](Guiding_Principles.md)
says why Keyloom has a look of its own; this document says what it is.
Every color pairing below meets the contrast it claims; the theme's
tests check them.

## 1. Visual Theme & Atmosphere

**A keyboard on a desk mat at night.** The window is a calm, deep indigo
room. The keyboard sits on a raised, softly lit case at its centre. Every
control behaves like a physical object:
- Keys, buttons and dropdowns are *keycaps*. They have a darker bottom
  edge, so they look raised, and they sink when pressed.
- The keyboard case is edged with a dashed *stitch*, like the seam on a
  fabric desk mat. The stitch is Keyloom's signature detail.

The mood is **tactile, quiet and confident**. Density is moderate. The
keyboard gets generous air around it, while the chrome around it stays
compact.

**Colour is rationed.** Almost everything is indigo and lavender. Hot pink
means one thing: *this is changed / this is live*. It appears only on:
- remapped keys
- the "Remapping on" status dot
- the single primary action on a screen
- recording and focus rings
- the active state of a toggle

When pink is everywhere it means nothing, so don't spend it on decoration.

There are two themes, dark (the default) and light. They share every shape,
size and rule; only the palette changes.

## 2. Color Palette & Roles

### Dark (default)

| Role | Name | Hex | Used for |
|---|---|---|---|
| Background | Midnight Ink | `#11101D` | Window background, flat. Recessed wells such as the kbd chips inside menus. The scrim behind dialogs is this colour at 75%. |
| Surface | Deep Indigo Felt | `#1E1C30` | Every raised thing: keycap tops, keyboard case, buttons, dropdowns, dialogs, menus, toasts. |
| Edge | Shadowed Underside | `#151324` | The keycap's bottom edge (3px on keys, 2px on small controls, 4px on the case) and the hard drop under dialogs. This is what makes things look raised. |
| Hover | Lifted Indigo | `#26243D` | Hover fill on keys and controls; the selected segment in segmented controls. |
| Border | Dusk Outline | `#343052` | 1px outline on every surface; dividers. |
| Stitch | Lavender Thread | `#4A4472` | The dashed seam inside the keyboard case; hover outline on keycaps. |
| Text | Moonlit Lavender-White | `#F4F3FF` | Primary text and key legends (17:1 on background). |
| Muted | Faded Wisteria | `#9E9AC2` | Secondary text, descriptions, inactive tabs, the original name on a remapped key, placeholders (6.2:1 on surface). |
| Accent | Hot Pink | `#FF5C8D` | Remapped-key outline and new legend, status dot, primary button fill, focus and recording rings, toggle on (5.7:1 on surface). |
| Accent hover | Bright Pink | `#FF7AA3` | Hover on accent elements. |
| On accent | Midnight Ink | `#11101D` | Text on a pink button (6.4:1). Never white. |
| Remapped fill | Mulberry Wash | `#7A2340` at 35% (hover 55%) | Fill behind a remapped keycap; the remapped key's bottom edge at full strength. |
| Destructive | Soft Coral | `#FF8A8A` | Text-only destructive actions ("Delete shortcut", "Restore original key") (7.3:1). |

### Light

| Role | Hex | Notes |
|---|---|---|
| Background | `#F4F3FA` | Pale lavender-white, flat. |
| Surface | `#FFFFFF` | Keycap tops, controls, dialogs, menus. |
| Case | `#ECEAF6` | The keyboard case is the one surface tinted darker than white, so the white keycaps stand out on it. |
| Edge | `#C4BEDE` | Bottom edge of keycaps and controls. It is deliberately darker than the border so the depth still reads on white. |
| Hover | `#EEECF7` | |
| Border | `#D9D6EA` | |
| Stitch | `#B9B4D6` | |
| Text | `#1B1930` | 15.5:1 on background. |
| Muted | `#615C84` | 5.2:1 or better on every light surface, including the remapped fill. |
| Accent | `#D6246A` (hover `#E23D7C`) | Status dot, outlines, rings, primary button fill (white text, 4.9:1). |
| Accent text | `#B81D5A` | Pink *text*, including the new legend on a remapped key (5.2:1 on the remapped fill). `#D6246A` falls short there. |
| Remapped fill | `#FCE4EE` (hover `#FAD5E5`) | Remapped-key edge `#D6246A`. |
| Destructive | `#B3261E` | 6.5:1 on white. |
| Scrim | `#1B1930` at 40% | |
| Shadows | `#1B1930` at 6–8% | Never black. |

## 3. Typography Rules

Two typefaces, each with one job. Both are built into the application
(`data/fonts`), so they are the same on every desktop:

- **Space Grotesk** is the interface: titles, labels, buttons, body text.
  It is geometric with a quirky warmth; the "y" and "g" give it character
  without being loud.
- **JetBrains Mono** is the keys: every key legend, kbd chip and recorded
  shortcut, wherever the text names a key. Monospace legends read like
  printed keycaps, and they keep "Ctrl" and "Shift" the same visual width
  everywhere.

| Use | Font | Size / weight |
|---|---|---|
| Wordmark "Keyloom" | Space Grotesk | 17px bold, tight tracking |
| Page title | Space Grotesk | 22px semibold |
| Dialog title | Space Grotesk | 18px semibold |
| Section / row title | Space Grotesk | 14px semibold |
| Body, controls | Space Grotesk | 13–14px regular or medium |
| Secondary / help text | Space Grotesk | 12–13px regular, muted |
| Key legend | JetBrains Mono | 11–12px medium. It scales with the keyboard zoom (9px minimum). |
| Remapped key, original name | JetBrains Mono | 9px, muted, above the new legend |
| Kbd chip | JetBrains Mono | 10–11px |

Use sentence case everywhere ("New shortcut", not "New Shortcut").
Weight carries the hierarchy; size steps stay small.

## 4. Component Stylings

### Shape scale

| Element | Corners |
|---|---|
| Kbd chips | 4px, small and crisp |
| Keycaps | 7px, softly rounded like real caps |
| Buttons, inputs, dropdowns, segmented controls | 8px, subtly rounded |
| Menus and popovers | 12px |
| Dialogs | 14px |
| Keyboard case | 16px, generously rounded |
| Status pill, toasts, toggles | Pill-shaped |

### The tactile rule

A raised element has three parts:
- a surface fill
- a 1px border
- a thicker bottom border in the edge colour: 3px on keycaps, 2px on
  controls, 4px on the case

Hover lifts the fill to the hover colour. Pressing shifts the element down
2px and thins the bottom edge to 1px, as if the key travelled. Transitions
take 80ms for the press and 120ms for colour. Under reduced motion there is
no movement, only the colour change.

### Keycaps
- Surface fill, border, 3px edge, and a JetBrains Mono legend centred on the
  cap.
- The base unit is 48px at 100% zoom, with a 6px gap. Widths follow real
  keyboard units (1u, 1.25u … 6.25u).
- Numpad + and Enter are two units tall.
- Backspace and Enter can use line icons sized like the legends; every other
  key uses text.
- **Remapped:** mulberry fill, pink outline, mulberry edge, and a faint pink
  glow (`0 3px 8px` accent at 18%). The original name sits small and muted
  on top; the new action sits below it in pink, semibold.
- **Pressed (Tester):** the same pink treatment, sunk.
- **Selected (being edited):** pink 2px ring.

### Keyboard case
- Surface fill, 1px border, 4px edge, 16px corners, 12–14px padding.
- Inside it, a **1.5px dashed stitch line** in the stitch colour, inset about
  8px, with 10–12px corners.
- A soft drop shadow (`0 24px 48px -12px`, black at 65% in dark mode, ink at
  8% in light mode).
- Nothing else in the app uses dashes, except the "Remap a key that isn't
  drawn…" add-row, which echoes the stitch on purpose.

### Buttons
- **Primary:** pink fill with dark text (white text in light mode), 8px
  corners, medium weight. Use one per screen or dialog at most, for the
  action that finishes the task: "Done", "Start setup", "New group". When
  disabled it falls back to the surface colour with muted text.
- **Secondary:** a tactile surface button (fill, border, 2px edge).
- **Quiet:** text only, for "Set up later", "Cancel" and "Undo".
- **Destructive:** text only in the destructive colour, placed at the far
  left of a dialog footer, never next to the primary action.
- **Icon buttons:** square, 36px, tactile.

### Header
A 56px bar on the background with a 1px border underneath. It holds:
- the wordmark, a vertical divider, and the profile dropdown
- a centred segmented switcher (Keyboard / Tester / Shortcuts)
- on the right, the **status pill** (surface fill, pink 8px dot,
  "Remapping on") and the menu button

The dot pulses gently while a check is running ("Checking remapping…").

### Segmented control
A surface track with 4px padding. The selected segment uses the hover fill
and primary text; the other segments use muted text.

### Inputs and recorders
- Surface fill, 1px border, 8px corners, 48px tall. Placeholders use the
  muted colour.
- Focus: a 2px pink border plus a 3px pink halo at 14%.
- Shortcut recorders show a pink dot and "Press a shortcut…" while
  listening, with a quiet "Cancel" inside the field.

### Toggles
A pill switch: a pink track when on, the border colour when off, with a
white knob. Settings rows are surface cards with a 1px border; the title is
14px semibold and the description sits below it, muted.

### Dialogs
- Surface fill, 14px corners, 1px border.
- A hard 6px edge-colour drop plus a deep soft shadow
  (`0 24px 48px rgba(10,9,18,.72)`).
- 32px padding. A close × sits top right.
- Footer: destructive action on the left, primary on the right, divided from
  the content by a 1px border.
- Behind a dialog, the window stays visible under the 75% scrim, so you keep
  your place.

### Menus
- Surface fill, 12px corners, 1px border, soft layered shadow.
- Rows are 40px tall, with a line icon (muted), a label, and an optional kbd
  chip or chevron on the right.
- Groups are separated by 1px dividers.

### Kbd chips
Small inline keycaps: a background-colour well, 1px border, 2px edge, 4px
corners, JetBrains Mono. Used for shortcut hints ("Ctrl + scroll") and in
remap lists ("Caps Lock → Escape"). A remapped target chip takes the pink
outline and text.

### Icons
Line icons from Lucide, as GPUI Kit ships them, at 16px in the muted
colour beside a label, or in the text colour on their own. They lead a
control's label (Layers, Applications, Record a key), mark menu rows,
and stand alone only in square icon buttons with a tooltip (the menu,
a dialog's close ×). On keycaps only Backspace and Enter use them.
The kit embeds the icons its components need; `src/shell/icons.rs`
embeds the rest by name, so a new icon is added there.

### Toasts
A pill-shaped surface toast, centred near the bottom, with an optional quiet
action ("Group added · Undo").

### Empty states
Centred. A small illustration made of kbd chips (for example
`Ctrl C → Ctrl Shift C`, with a pink arrow), a 16px semibold title, one
muted sentence, and the primary action.

## 5. Layout Principles

- **The keyboard is the hero.** On the Keyboard and Tester views it is
  centred, keeps its true proportions, and gets the most space. Chrome stays
  in thin bands above it: the header, then a scope row with "Applies to",
  the layout, "Layers" and "Applications".
- **Spacing scale:** 4, 6, 8, 12, 16, 24, 32, 40px.
  - The window's side margins are 40px.
  - Spacing between controls in a row is 8–12px.
  - Spacing between sections is 24–32px.
- **Alignment:** the scope row, the live strip (Tester) and the keyboard
  case share the same left and right edges. Supporting buttons such as
  "2 remaps" align to the case's right edge, just below it.
- **Dialogs** are centred and between 640 and 1280px wide. Long content
  scrolls inside the dialog body; the header and footer stay put.
- **Flat background, no gradients or glows.** Depth comes only from the
  tactile edges and shadows.
- **Progressive disclosure:** advanced options sit behind a chevron row
  ("Advanced — a different action when held, or with modifiers"), never
  open by default.
- **Consistent vocabulary:** "Super" (never "Win"), "Remapping on",
  "Remaps", "Shortcuts", "Layers".
