<div align="center">

# Pip's Nook

**A cozy, open customization ecosystem for Windows.**

A frosted-glass dock, desktop widgets, themes, icon packs and cursor packs, all set up from one
small settings app and all made of plain folders anyone can share.

[![CI](https://github.com/sarthax10/pips-nook/actions/workflows/ci.yml/badge.svg)](https://github.com/sarthax10/pips-nook/actions/workflows/ci.yml)
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-D9A441?style=flat-square&labelColor=33261E)](#install)
[![Rust](https://img.shields.io/badge/made%20with-Rust-D0714A?style=flat-square&labelColor=33261E)](#build-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-8EA47A?style=flat-square&labelColor=33261E)](LICENSE)

</div>

---

A nook is the cozy corner of a room you make your own. Pip's Nook does that for your desktop, the way
people "rice" their Linux setups, without editing a single config file.

## What you get

| | |
|---|---|
| **Dock** | Replaces the taskbar. Pinned and open apps with running dots, icons that grow under the mouse, drag to reorder, Downloads, Recycle Bin, quick settings and a clock. Steps aside for full-screen games and videos. |
| **Widgets** | Clock & Weather, Calendar, Greeting, System, System Rings, Daily Quote and Sticky Note, or ones you make. Drag them anywhere. |
| **Settings app** | Every option in one place, on frosted glass with Mac-style window buttons. Live previews; changes apply as you make them. |
| **Themes** | Cozy, Midnight Cocoa, Matcha, Sakura and Frost: colours, fonts, glass and icons for the dock, widgets and menus. |
| **Icon packs** | Give any app a new dock icon by dropping in an SVG named after it. |
| **Cursor packs** | Pointers to match your theme, one click to apply and one to undo. |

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
- [Themes, icon packs and cursor packs](docs/themes.md)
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
