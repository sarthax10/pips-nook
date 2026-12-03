# Themes, icon packs and cursor packs

A theme is a folder in `%APPDATA%\Windowsill\themes\`. Pick it with `theme = "folder-name"` in `config.toml`.

```text
themes\my-theme\
├─ theme.toml        colours, fonts, dock style
├─ icons\            start.svg, bin_empty.svg, bin_full.svg, quick.svg, clock.svg
├─ apps\             icons for programs: code.svg, discord.svg, explorer.svg …
├─ cursors\          Arrow.cur, Wait.ani, Hand.cur … (optional)
└─ fonts\            .ttf / .otf files the theme uses (optional)
```

Start by copying `cozy` and changing things.

## theme.toml

```toml
name = "My Theme"
author = "you"

[colors]
ink = "#33261E"       # outlines, text, dots
cream = "#FBF3E2"     # light fills
accent = "#D9A441"    # active app, highlights
glass = "#F6EBD6"     # tint washed over the frosted glass
# add your own, e.g. leaf = "#8EA47A", and use {{color.leaf}} in icons and widgets

[fonts]
display = "Patrick Hand"   # big text (clock)
ui = "Nunito"              # labels

[dock]
icon_size = 52        # 24–128
magnify = 1.6         # 1 = no magnification
radius = 26           # dock corner roundness
glass_opacity = 0.18  # 0 = clear, 1 = solid tint
blur = 7              # frosted glass blur
outline = 2.5         # outline width, 0 = none
stitch = true         # dashed inner edge
```

## Icons

- `icons\*.svg` are the dock's own icons. They may use `{{color.ink}}`, `{{font.ui}}` and the other theme placeholders.
- `icons\clock.svg` is a template: it also gets the time and date placeholders from [widgets.md](widgets.md).
- Draw icons on a 64×64 canvas. They're rendered sharp at any size and screen scaling.

## Icon packs (apps)

Name the SVG after the program's file, without `.exe`, in lower case:

| Program | File |
|---|---|
| `Code.exe` (VS Code) | `apps\code.svg` |
| `explorer.exe` (File Explorer) | `apps\explorer.svg` |
| `Discord.exe` | `apps\discord.svg` |
| `WindowsTerminal.exe` | `apps\windowsterminal.svg` |

Not sure of the name? Open the app, then look it up in Task Manager → Details. Apps without an icon in the theme keep their own.

An icon pack can also be shared on its own: a folder with just `theme.toml` and `apps\`.

## Cursor packs

A folder of cursor files named after Windows' cursor roles (`.cur`, or `.ani` for animated):

`Arrow` `Help` `AppStarting` `Wait` `Crosshair` `IBeam` `NWPen` `No` `SizeNS` `SizeWE` `SizeNWSE` `SizeNESW` `SizeAll` `UpArrow` `Hand` `Pin` `Person`

```powershell
windowsill cursors my-theme          # the cursors\ folder of a theme
windowsill cursors D:\my-cursors     # any folder
windowsill cursors restore           # back to what you had before
```

Missing roles keep their current cursor. Your previous cursors are saved the first time you apply a pack.
Tip: include sizes 32, 48, 64, 96 and 128 px in each file so cursors stay sharp at bigger pointer sizes
(animated `.ani` files: up to 96 px; Windows rejects larger ones).
