# Themes, icon packs and cursor packs

The easiest way to make a theme is **Settings → Themes → Make your own**: pick a theme to start
from, then change colours, fonts, the dock's look, and whose icons and cursors to use. Changes show
on your desktop as you make them. Or from the command line: `pips-nook new-theme "Night Garden" midnight-cocoa`.

## How themes fit together

A theme is a folder in `%APPDATA%\PipsNook\themes\`. Themes are made of parts, and each part is optional:

```text
themes\my-theme\
├─ theme.toml    name, the theme it builds on, colours, fonts, dock style, borrowed parts
├─ icons\        dock icons: start, downloads, bin_empty, bin_full, quick, clock
├─ apps\         app icons: code.svg, discord.svg, explorer.svg …
├─ cursors\      Arrow.cur, Wait.ani, Hand.cur …
└─ fonts\        .ttf / .otf files the theme uses
```

- **Build on another theme.** `extends = "matcha"` starts from Matcha; your theme only says what it
  changes. Anything nobody sets comes from `cozy`. A theme can extend a theme that extends another.
- **Borrow whole parts.** `[parts]` takes another theme's dock icons, app icons or cursors as they are,
  so someone can share just an icon pack and anyone can use it with their own colours.
- **Override single files.** An SVG in your `icons\` or `apps\` replaces just that one icon.

Lookups go: your theme's own files → borrowed parts → the themes it builds on → cozy. Every icon is
drawn in *your* theme's colours, wherever it came from.

So all of these are complete themes:

```toml
# a colour swap of Matcha
extends = "matcha"
[colors]
accent = "#C77DFF"
```

```toml
# Frost's colours with Sakura's cursors and a friend's icon pack
extends = "frost"
[parts]
cursors = "sakura"
apps = "pastel-icons"
```

## theme.toml

```toml
name = "My Theme"
author = "you"
description = "One line about it."
extends = "cozy"          # the theme to start from

[colors]
ink = "#33261E"       # outlines, text, dots
cream = "#FBF3E2"     # light fills, menu background
accent = "#D9A441"    # active app, highlights
glass = "#F6EBD6"     # tint washed over the frosted glass
leaf = "#8EA47A"      # sprouts, memory ring
# shade and accent_dark are worked out from the colours above unless you set them;
# any extra colour you add is usable as {{color.<name>}}

[fonts]
display = "Patrick Hand"   # big text, like the clock
ui = "Nunito"              # labels and menus

[dock]
icon_size = 52        # 24–128
magnify = 1.6         # 1 = no magnification
radius = 26           # corner roundness
glass_opacity = 0.18  # 0 = clear glass, 1 = solid tint
blur = 7
outline = 2.5         # 0 = no outline
stitch = true         # dashed inner edge

[parts]               # take these from another theme, by folder name
icons = "cozy"
apps = "cozy"
cursors = "cozy"
```

Every line is optional. People can still adjust size, magnify and glass in **Settings → Dock**; your
values are the starting point.

Built-in themes (cozy, midnight-cocoa, inkwell, matcha, sakura, frost) are updated with new versions of Pip's
Nook, so customise a copy (**Customise a copy** in Settings) rather than editing them.

## Icons

Dock icons: `start`, `downloads`, `bin_empty`, `bin_full`, `quick` and `clock`, plus `logo` for the settings app. Draw on a 64×64 canvas; icons stay sharp at every size and display scaling. Use the colour
placeholders (`{{color.ink}}`, `{{color.cream}}`, `{{color.accent}}`, `{{color.shade}}`, `{{color.accent_dark}}`,
`{{color.leaf}}`) instead of fixed colours, so other themes can borrow your icons. Icons may also use `{{font.ui}}` and
`{{font.display}}`. `icons\clock.svg` also gets the time placeholders
from [widgets.md](widgets.md).

## Icon packs

Name the SVG after the program's file, without `.exe`, in lower case:

| Program | File |
|---|---|
| `Code.exe` (VS Code) | `apps\code.svg` |
| `explorer.exe` (File Explorer) | `apps\explorer.svg` |
| `WindowsTerminal.exe` | `apps\windowsterminal.svg` |
| `Taskmgr.exe` (Task Manager) | `apps\taskmgr.svg` |

Not sure of the name? Task Manager → Details lists it. Apps no theme in the lineage has an icon for
keep their own. An icon pack is just a theme with an `apps\` folder; others use it with `[parts] apps = "<its folder>"`.

## Cursor packs

Files named after Windows' cursor roles (`.cur`, or `.ani` for animated):

`Arrow` `Help` `AppStarting` `Wait` `Crosshair` `IBeam` `NWPen` `No` `SizeNS` `SizeWE` `SizeNWSE` `SizeNESW` `SizeAll` `UpArrow` `Hand` `Pin` `Person`

Missing roles keep their current pointer. Include sizes 32, 48, 64, 96 and 128 px so cursors stay
sharp at larger pointer sizes; animated `.ani` files can go up to 96 px (Windows rejects bigger ones).
Users apply and undo packs in **Settings → Cursors**; their own cursors are saved first.
