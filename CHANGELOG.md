# Changelog

## 0.1.0 — 2026-12-05

First release of Pip's Nook.

**Desktop**
- **Dock** that replaces the taskbar: frosted glass, pinned and open apps, magnify, drag to reorder,
  Downloads, Recycle Bin, quick settings and a clock. Steps aside for full-screen apps.
- **Start menu** in the theme: search every app as you type, all apps A to Z, the dock's pins, and
  settings, lock, sign out, restart and shut down.
- **Themed menus** instead of Windows' own.

**Widgets**
- SVG templates with live values (time, system, weather with a three-day forecast, calendar, quote,
  what's playing) and options you change in the settings app.
- Ships with Centerpiece, Now Playing (cover art, play/pause and skip), Clock & Weather, Calendar,
  Greeting, System, System Rings, Daily Quote and Sticky Note.
- Widgets snap to screen edges, each other or a grid (hold Alt to place freely), and stay where you put them.
- Widget buttons can only run a provider's fixed actions; pictures only come from `data:` URIs.

**Themes**
- Cozy, Midnight Cocoa, Inkwell, Matcha, Sakura and Frost.
- Modular: a theme `extends` another and borrows its dock icons, app icons or cursors; single SVGs
  override single icons.
- Theme maker in the settings app, and `pips-nook new-theme <name> [base]`.
- Over 50 hand-drawn app icons that recolour with the theme, and cursor packs.

**Settings app**
- Dock, widgets, themes, cursors, location and starting with Windows, on frosted glass with
  Mac-style window buttons, in the selected theme's colours.

**Also**
- Built-in files you haven't edited update themselves with new versions; edited ones are left alone.
- Commands for scripting: `cursors`, `install`, `new-widget`, `new-theme`, `autostart`, `taskbar restore`.
- Pip's Nook Dark, a matching VS Code theme, in `extras/vscode-theme`.
