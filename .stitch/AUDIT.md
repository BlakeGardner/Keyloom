# Interface audit — GPUI port (2026-12-08)

Pictures: rendered by `src/shell/screenshots.rs` (33 screens × light/dark).
Measured against general usability, consistency and accessibility, and the
simplicity and polish principles in `docs/Guiding_Principles.md`. Keyloom's
GPUI interface has its own design language; GNOME HIG is not a target.
Ranked by impact. **S** = systemic (fix once, every screen improves).

## Systemic

1. **Controls don't look like controls. (S)** "Layers", "Applications",
   "View remaps · 2", "Advanced options", "Restore original key", the main
   menu items and the "Set up later" / "Record a key" buttons are plain text
   with little or no button chrome. Users can't tell what is clickable.
   Every control needs a visible resting style and hover/pressed states.

2. **No type scale. (S)** At least eight text sizes across the app, mixed
   bold/regular inside one label ("Applies to **All keyboards**"), ALL-CAPS
   section labels ("MODIFIERS", "WHEN I PRESS", "GROUP BEHAVIOUR"), and
   monospace used for ordinary text ("Caps Lock" in Remaps, "Listening to
   All keyboards" in the tester). Define a small set of named styles
   (e.g. title, heading, body, caption, key legend) and use only those.

3. **No spacing grid. (S)** Left edges sit at 32 px (header), 64 px
   (toolbar), 111 px (keyboard) and 48 px (tester cards). Dialog padding
   varies by dialog. Pick one inset and a 6/12/18/24 rhythm.

4. **The accent is everywhere, so nothing is primary. (S)** Green is used
   for primary buttons, *selected* chips ("Normal keys", "All
   applications"), secondary actions ("+ New layer", "+ Add application"),
   links, the status dot and "Listening…". Layers and Applications show two
   filled green buttons side by side. Principle: *one clear next step* — one
   suggested-action button per view/dialog; selection uses a neutral
   highlight.

5. **Neutrals are tinted green. (S)** `theme.rs` gives every grey chroma at
   hue 152, so light mode reads as mint and dark mode as green-black. A
   design choice to confirm: a faint brand tint can work, but at this
   strength it muddies the surfaces and weakens the accent.

6. **Emoji and text glyphs instead of icons. (S)** 🗑️ (colour emoji) in
   Remaps, "☰", "+", "⌫", "⏎" typed as text. Use symbolic icons
   (`user-trash-symbolic`, `open-menu-symbolic`, `list-add-symbolic`) at
   16 px, tinted with the foreground.

7. **Dialogs are sized to the window, not the content. (S)** The welcome
   page is ~60 % empty, Remaps ~50 % empty, the key editor fills the window
   and still clips. Size dialogs to content, with a max width (~600 px for
   simple dialogs) and scroll inside when needed.

## Header and toolbar

8. **"Default ▾" next to the wordmark doesn't say it's a profile
   switcher**, and the wordmark, view switcher and status pill each use a
   different control style.
9. **"Remapping Enabled"** is Title Case while the rest of the app uses
   sentence case ("Remapping on").
10. **Two stacked bars.** The header plus the "Applies to / Size / Layers /
    Applications" bar take 190 px before any content. Consider merging the
    scope controls into one toolbar row with consistent control styling.

## Keyboard view

11. **Keyboard is pinned to the top**, leaving ~30 % empty below; centre it
    vertically in the remaining space.
12. **"View remaps · 2" is an orphan** floating bottom-right with no button
    chrome; it is the only way to the list of remaps.
13. **Remapped legends truncate** ("Vol…" on Scroll Lock). Mapped keys need
    a short label table ("Vol+") or a smaller second line.
14. **Legend sizes are inconsistent**: F1–F9 large, F10–F12 small; letters
    large, Esc/Tab small. One size per legend line, shrink only to fit.
15. **Opening Layers/Applications shifts the keyboard down** and puts a
    right-aligned sentence above two right-aligned green buttons. The
    layer/app selector reads better as a left-aligned segmented row
    directly above the keyboard.

## Key editor ("Make J act as…")

16. **Category tabs wrap**, leaving "Other" alone on a second line. Use a
    scrolling tab row, or a sidebar list of categories.
17. **Letter tiles are nearly invisible in dark mode** (tile ≈ dialog
    background, hairline border). Contrast fails at a glance.
18. **Advanced section is clipped behind the footer**: "Normal press /
    When held / With other keys" is cut through the glyphs.
19. **"Now: [J] default"** is awkward. e.g. "J — not remapped".
20. **"Restore original key"** is a destructive action styled as plain text
    (unlike "Delete shortcut", which is red). Pick one destructive style.
21. **"Advanced options"** has no disclosure chevron; centered text.
22. Long helper line joined with "·" — split into a caption under the
    grid.

## Remaps list

23. **Raw identifiers leak**: "VolumeUp". Use display names ("Volume Up").
24. Rows have no grouping or row styling; mono "Caps Lock" vs bold proportional
    "Escape" mismatch; emoji trash.
25. Footer packs a button and two lines of helper text side by side.

## Tester

26. Three cards of unequal width/height; "BECOMES — output appears here"
    placeholder duplicates the dash + caption pattern. Card styles differ
    from dialogs.

## Shortcuts

27. **Two "+ New group" primary buttons** on the empty page (header and
    empty state). Keep the empty-state one; the header one appears once
    there are groups.
28. Rule editor: "Listening…" uses the primary green fill, competing with
    "Done"; disabled "Done" looks like a dim green button rather than
    disabled.
29. Toast sits under the dialog's footer edge.

## Menus and dialogs

30. **Main menu items are centered**, which makes them hard to scan;
    "Troubleshooting" in muted grey reads as disabled.
31. **About** lacks an app icon; the links float as green text.
32. **Welcome page** repeats itself: title "First-run setup" plus heading
    "Your keyboard, the way you want it", then empty space. Add the app
    icon or a small keyboard illustration and tighten the height.

## What already works

- Light and dark both render from one palette; contrast is mostly fine
  outside the issues above.
- Remapped keys are clearly marked on the keyboard and in the tester.
- Copy is plain-language and mostly sentence case.
- Empty states explain themselves; toasts offer Undo.
- The always-visible remapping status is good feedback.
