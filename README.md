<div align="center">

# 🪟🌱 Windowsill

**A cozy, open customization ecosystem for Windows.**
A Mac-style dock, desktop widgets, icon packs and cursor packs: all plain folders you can fork, share and apply with one small exe.

[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-D9A441?style=flat-square&labelColor=33261E)](#install)
[![Rust](https://img.shields.io/badge/made%20with-Rust-D0714A?style=flat-square&labelColor=33261E)](#build-it-yourself)
[![Memory](https://img.shields.io/badge/memory-~13%20MB-8EA47A?style=flat-square&labelColor=33261E)](#light-on-your-pc)
[![License: MIT](https://img.shields.io/badge/license-MIT-FBF3E2?style=flat-square&labelColor=33261E)](LICENSE)

</div>

---

A windowsill is the little ledge where you put a plant, a mug and the things you like looking at.
**Windowsill** is that for your desktop: a place to make Windows feel like *yours*, the way people "rice" their Linux setups.

## ✦ What's inside

| | |
|---|---|
| 🧺 **Dock** | Replaces the taskbar with a frosted-glass dock. Pinned and open apps, running dots, icons that grow under the mouse, drag to reorder, right-click menus, Downloads, Recycle Bin, quick settings and a clock. Hides itself for full-screen games and videos. |
| 🪴 **Widgets** | Little cards on your desktop: clock & weather, system stats, or anything you design. Drag them anywhere. |
| 🎨 **Themes** | Colours, fonts, glass, corner roundness and icons, all in one `theme.toml`. |
| 🖼️ **Icon packs** | Drop `code.svg` in a theme's `apps/` folder and VS Code gets your icon. Any app, any icon. |
| 🖱️ **Cursor packs** | A folder of `.cur`/`.ani` files, applied with one command and undone with another. |

Everything is **plain files** in `%APPDATA%\Windowsill`. No accounts, no store, no telemetry.

## ✦ Install

1. Download **`windowsill-<version>-windows-x64.zip`** from [Releases](../../releases) and unzip it anywhere.
2. Double-click **`windowsill.exe`**. The dock and the clock widget appear; the Windows taskbar tucks away.
3. Right-click the dock or a widget → **Settings…** to set your city for the weather, switch themes, turn widgets on or off.

No admin rights needed. To start it with Windows: `windowsill autostart on` (undo with `autostart off`).

**To quit:** right-click → *Quit Windowsill* (the taskbar comes back). **To uninstall:** quit, delete the folder and `%APPDATA%\Windowsill`.

## ✦ Commands

```text
windowsill                      start the dock and widgets
windowsill --toggle             start, or quit if it's running
windowsill quit | reload        quit or reload a running Windowsill
windowsill cursors cozy         apply the cozy theme's cursor pack
windowsill cursors <folder>     apply any folder of Arrow.cur, Wait.ani …
windowsill cursors restore      put your previous cursors back
windowsill install <folder>     add a theme or widget someone shared
windowsill new-widget <name>    make a starter widget to edit
windowsill autostart on|off     start with Windows, or stop
windowsill taskbar restore      bring the Windows taskbar back if anything went wrong
windowsill folder               open %APPDATA%\Windowsill
```

## ✦ Make your own

Windowsill is meant to be remixed. Fork the repo, make something, open a pull request so others can use it too.

- **Widgets** are an SVG with `{{placeholders}}` plus a tiny `widget.toml`: draw it in Inkscape, Figma or by hand. → [docs/widgets.md](docs/widgets.md)
- **Themes**, **icon packs** and **cursor packs** are folders. → [docs/themes.md](docs/themes.md)

```text
%APPDATA%\Windowsill
├─ config.toml               your settings
├─ pins.json                 apps pinned to the dock
├─ themes\cozy\              theme.toml, icons\, apps\, cursors\, fonts\
└─ widgets\clock-weather\    widget.toml, widget.svg
```

Widgets can't run code: they're pictures with blanks Windowsill fills in. That makes shared widgets safe to try.

## ✦ Light on your PC

Windowsill is native Rust drawing straight to the screen: no browser engine, no background services.

- about **13 MB** of memory for the dock and widgets together
- about **0.2% of one CPU core** while idle; it only redraws when something actually changes
- one exe of about 6 MB with the default theme, fonts and cursors built in

## ✦ Privacy

- Nothing is collected or sent anywhere.
- The **only** network request is the weather, and only once you type a city into `config.toml`. Then the city name goes to [Open-Meteo](https://open-meteo.com) (free, no account, no key), about every 15 minutes.
- Settings, pins and themes stay in `%APPDATA%\Windowsill` on your PC.

## ✦ Build it yourself

Install [Rust](https://rustup.rs), then:

```powershell
git clone https://github.com/<you>/windowsill
cd windowsill
cargo build --release
.\target\release\windowsill.exe
```

`dev.ps1` quits a running copy, rebuilds and restarts it. Pushing a tag like `v0.2.0` builds the release zip on GitHub automatically.

## ✦ Credits

- Fonts: [Nunito](https://github.com/googlefonts/nunito) and [Patrick Hand](https://fonts.google.com/specimen/Patrick+Hand), SIL Open Font License ([assets/fonts/OFL.txt](assets/fonts/OFL.txt)).
- Weather: [Open-Meteo](https://open-meteo.com) (CC BY 4.0).
- SVG rendering: [resvg](https://github.com/linebender/resvg).
- The cozy theme's app icons are fan-made redraws; the apps' names and logos belong to their owners.

MIT licensed. Made with 🌱 for everyone who wants their desktop to feel like home.
