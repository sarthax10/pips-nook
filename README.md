<div align="center">

<img src="assets/readme/banner.png" alt="Pip's Nook: a cozy, open customization ecosystem for Windows" width="100%">

[![CI](https://github.com/sarthax10/pips-nook/actions/workflows/ci.yml/badge.svg)](https://github.com/sarthax10/pips-nook/actions/workflows/ci.yml)
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-D9A441?style=flat-square&labelColor=33261E)](#install)
[![Rust](https://img.shields.io/badge/made%20with-Rust-D0714A?style=flat-square&labelColor=33261E)](#build-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-8EA47A?style=flat-square&labelColor=33261E)](LICENSE)

**[Install](#install)** · **[Widgets](#widgets)** · **[Themes](#themes)** · **[Make your own](#make-it-yours-and-share-it)** · **[Build](#build-from-source)**

</div>

<br>

<img src="assets/readme/showcase.png" alt="A desktop with the dock, a big centrepiece clock with the weather, a calendar, system rings, a now-playing card and a daily quote" width="100%">

A nook is the cozy corner of a room you make your own. Pip's Nook does that for your desktop, the way
people "rice" their Linux setups, without editing a single config file.

## What you get

| | |
|---|---|
| 🪟 **Dock** | Replaces the taskbar. Pinned and open apps with running dots, icons that grow under the mouse, drag to reorder, Downloads, Recycle Bin, quick settings and a clock. Steps aside for full-screen games and videos. |
| 🔎 **Start menu** | Click Start for a menu in your theme: type to search every app (desktop and Store), with settings, lock, restart and shut down. The Windows key still opens Windows' own. |
| 🧩 **Widgets** | A big centrepiece clock, Now Playing with working buttons, Clock & Weather, Calendar, Greeting, System, System Rings, Daily Quote and Sticky Note, or ones you make. Drag them anywhere; they snap into line and stay where you put them. |
| 🎛️ **Settings app** | Every option in one place, on frosted glass with Mac-style window buttons. Live previews; changes apply as you make them. |
| 🎨 **Themes** | Cozy, Midnight Cocoa, Inkwell, Matcha, Sakura and Frost: colours, fonts, glass and icons for the dock, widgets and menus. |
| 🖼️ **Icon packs** | Over 50 hand-drawn app icons that recolour with the theme. Give any app a new icon by dropping in an SVG named after it. |
| 🖱️ **Cursor packs** | Pointers to match your theme, one click to apply and one to undo. |

## Widgets

<img src="assets/readme/widgets.png" alt="All the built-in widgets" width="100%">

Switch them on in **Settings → Widgets**. Drag one and it snaps to the screen's edges and to its
neighbours (or to a grid, if you like); hold <kbd>Alt</kbd> to place it freely. Where you leave it is remembered.

## Themes

<img src="assets/readme/themes.png" alt="Cozy, Midnight Cocoa, Inkwell, Matcha, Sakura and Frost" width="100%">

Everything recolours: the dock, widgets, menus and every icon below. To make your own, open
**Settings → Themes → Make your own**: pick colours, fonts and the dock's look, and borrow icons or
cursors from any other theme. No files to edit, though a theme is still just a folder you can share.

<img src="assets/readme/icons.png" alt="The cozy icon set" width="100%">

## Install

1. Download `pips-nook-<version>-windows-x64.zip` from [Releases](https://github.com/sarthax10/pips-nook/releases) and unzip it anywhere.
2. Run `pips-nook.exe`. The dock and the clock appear, and the Windows taskbar tucks away.
3. Right-click the dock or a widget and choose **Pip's Nook settings…** for everything else.

No admin rights needed. To quit, right-click and choose **Quit Pip's Nook**; the taskbar comes back.
To uninstall, quit and delete the folder and `%APPDATA%\PipsNook`.

## Make it yours, and share it

Everything is a folder in `%APPDATA%\PipsNook`, so anything you make can be zipped, shared, forked and
added with **Settings → Widgets → Add a widget from a folder** (or **Themes**).

- [Making widgets](docs/widgets.md): an SVG with `{{placeholders}}` plus a short `widget.toml`. Draw it in any editor.
- `cargo run -p nook-core --example readme_art` redraws the pictures in this README from the real widgets and icons.
- [Themes, icon packs and cursor packs](docs/themes.md)
- [Pip's Nook Dark for VS Code](extras/vscode-theme): a near-black editor theme that matches Inkwell.
- [Adding a data provider](docs/providers.md) (music, calendar…), for Rust contributors
- [How it's built](docs/architecture.md)

Widgets can't run code: they're pictures with blanks the Nook fills in. That keeps shared widgets safe to try.

## Light on your PC

Native Rust drawing straight to the screen, with no browser engine and no background services. The dock
and widgets together use about **13 MB** of memory and about **0.2% of one CPU core** while idle,
because nothing is redrawn unless it changed. The settings app is a separate window that only runs while
it's open.

## Privacy

- Nothing is collected and there is no telemetry.
- Now Playing reads what Windows already shows in its media controls; nothing leaves your PC.
- The only network request is the weather, and only after you enter a city in **Settings → Location**.
  Then just the city name goes to [Open-Meteo](https://open-meteo.com) (free, no account), about every 15 minutes.
- Your settings, pins, themes and widgets stay in `%APPDATA%\PipsNook`.

## Command line

```text
pips-nook                      start the dock and widgets
pips-nook settings [page]      open the settings app
pips-nook --toggle             start, or quit if it's running
pips-nook quit | reload
pips-nook cursors <theme|dir>  apply a cursor pack      pips-nook cursors restore
pips-nook install <folder>     add a shared theme or widget
pips-nook new-widget <name>    make a starter widget
pips-nook new-theme <name> [base]  make a theme that builds on another
pips-nook autostart on|off
pips-nook taskbar restore      if the taskbar ever stays hidden
```

## Build from source

Install [Rust](https://rustup.rs), then:

```powershell
git clone https://github.com/sarthax10/pips-nook
cd pips-nook
cargo run -p pips-nook            # the dock and widgets
cargo run -p pips-nook -- settings
```

`scripts/dev.ps1` rebuilds and restarts a running copy. `scripts/build.ps1` makes a release build with your
local folder paths stripped from the exe. Tagging `v*` publishes a release from CI.

## Contributing

Widgets, themes, icons, cursors, fixes and ideas are all welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

- Fonts: [Nunito](https://github.com/googlefonts/nunito) and [Patrick Hand](https://fonts.google.com/specimen/Patrick+Hand), SIL Open Font License ([assets/fonts/OFL.txt](assets/fonts/OFL.txt)).
- Weather: [Open-Meteo](https://open-meteo.com) (CC BY 4.0).
- Built with [resvg](https://github.com/linebender/resvg), [egui](https://github.com/emilk/egui) and [windows-rs](https://github.com/microsoft/windows-rs).
- App icons in the cozy theme are fan-made redraws; the apps' names and logos belong to their owners.

MIT licensed.
