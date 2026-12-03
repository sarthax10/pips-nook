# Themes, icon packs and cursor packs

A theme is a folder in `%APPDATA%\PipsNook\themes\`. Pick one in **Settings → Themes**.

```text
themes\my-theme\
├─ theme.toml    colours, fonts, dock style
├─ icons\        start.svg, bin_empty.svg, bin_full.svg, quick.svg, clock.svg
├─ apps\         icons for programs: code.svg, discord.svg, explorer.svg …
├─ cursors\      Arrow.cur, Wait.ani, Hand.cur … (optional)
└─ fonts\        .ttf / .otf files the theme uses (optional)
```

The easiest start is to copy `cozy` and change it.

## theme.toml

```toml
name = "My Theme"
author = "you"
description = "One line about it."

[colors]
ink = "#33261E"       # outlines, text, dots
cream = "#FBF3E2"     # light fills, menu background
accent = "#D9A441"    # active app, highlights
glass = "#F6EBD6"     # tint washed over the frosted glass
# extra colours are allowed, e.g. leaf = "#8EA47A", and usable as {{color.leaf}}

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
```

People can still adjust size, magnify and glass in **Settings → Dock**; your values are the starting point.

## Icons

Draw on a 64×64 canvas; icons stay sharp at every size and display scaling. Icons may use the theme
placeholders (`{{color.ink}}`, `{{font.ui}}` …). `icons\clock.svg` also gets the time placeholders
from [widgets.md](widgets.md).

## Icon packs

Name the SVG after the program's file, without `.exe`, in lower case:

| Program | File |
|---|---|
| `Code.exe` (VS Code) | `apps\code.svg` |
| `explorer.exe` (File Explorer) | `apps\explorer.svg` |
| `WindowsTerminal.exe` | `apps\windowsterminal.svg` |
| `Taskmgr.exe` (Task Manager) | `apps\taskmgr.svg` |

Not sure of the name? Task Manager → Details lists it. Apps without an icon in the theme keep their own.

## Cursor packs

Files named after Windows' cursor roles (`.cur`, or `.ani` for animated):

`Arrow` `Help` `AppStarting` `Wait` `Crosshair` `IBeam` `NWPen` `No` `SizeNS` `SizeWE` `SizeNWSE` `SizeNESW` `SizeAll` `UpArrow` `Hand` `Pin` `Person`

Missing roles keep their current pointer. Include sizes 32, 48, 64, 96 and 128 px so cursors stay
sharp at larger pointer sizes; animated `.ani` files can go up to 96 px (Windows rejects bigger ones).
Users apply and undo packs in **Settings → Cursors**; their own cursors are saved first.
