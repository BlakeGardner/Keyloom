# Bundled fonts

Keyloom draws its interface in Space Grotesk and its key legends in
JetBrains Mono. Both are built into the application
(`src/shell/theme.rs`), so it looks the same on every desktop whether
or not the fonts are installed.

Both are licensed under the SIL Open Font License 1.1; the licence of
each sits beside its files.

| Files | Source |
|---|---|
| `SpaceGrotesk-{Regular,Medium,Bold}.ttf`, `SpaceGrotesk-OFL.txt` | [floriankarsten/space-grotesk](https://github.com/floriankarsten/space-grotesk) at commit `03507d024a01282884232081fc6011c09ff4e849`, `fonts/ttf/static/` |
| `JetBrainsMono-{Regular,Medium,SemiBold}.ttf`, `JetBrainsMono-OFL.txt` | [JetBrains/JetBrainsMono](https://github.com/JetBrains/JetBrainsMono) release `v2.304`, `fonts/ttf/` |

Only the weights the interface uses are included. Space Grotesk has no
SemiBold; text asking for it is drawn in the nearest weight.
