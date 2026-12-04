# Changelog

## Unreleased

- The settings app takes the selected theme's colours (dark glass for dark themes) and shows more of the frosted glass

- **Inkwell** theme: near-black glass, cream outlines, mustard highlights

- **Start menu** in the theme: search every app as you type, Pip's Nook settings, Windows Start, lock, restart and shut down (restart and shut down ask for a second click)
- **Themes are modular**: `extends` builds on another theme, `[parts]` borrows another theme's dock icons, app icons or cursors, and single SVGs override single icons
- **Theme maker** in Settings → Themes: colours, fonts, dock look and borrowed parts, live, with no files to edit; `pips-nook new-theme <name> [base]`
- Settings previews use the theme's card colours, so dark themes stay readable; panels are less see-through
- The settings app shows the Pip's Nook logo again (themes can restyle it as `icons\logo.svg`)
- "Back to its corner" works again from the settings app

- **Centerpiece** widget: a big clock with the date, weather and the next three days, straight on the wallpaper
- **Now Playing** widget: title, artist, cover art and progress from Windows' media controls, with working play/pause and skip buttons
- Widgets can have buttons (`[[button]]` in `widget.toml`) that run a provider's fixed actions
- Weather adds feels-like, humidity, wind and a three-day forecast
- Widgets snap to screen edges, to each other or to a grid while dragged (hold Alt to place freely)
- Widget positions are never reset by changes in the settings app
- Over 50 app icons that recolour with the theme, a themed Downloads folder, and a new Start button
- README pictures are drawn from the real widgets and icons (`cargo run -p nook-core --example readme_art`)

## 0.1.0

First release of Pip's Nook.

- **Dock** that replaces the taskbar: frosted glass, pinned and open apps, magnify, drag to reorder,
  Downloads, Recycle Bin, quick settings and a clock. Steps aside for full-screen apps.
- **Widgets** from SVG templates with live values (time, system, weather, calendar, quote) and options
  you can change in the settings app. Ships with Clock & Weather, Calendar, Greeting, System,
  System Rings, Daily Quote and Sticky Note.
- **Settings app** for the dock, widgets, themes, cursors, location and starting with Windows, on
  Windows 11 acrylic glass with Mac-style traffic lights.
- **Themes**: Cozy, Midnight Cocoa, Matcha, Sakura and Frost. Themes borrow cozy's icons, recoloured.
- Built-in files you haven't edited update themselves with new versions; edited ones are left alone.
- **Themed menus** instead of Windows' own.
- **Themes, icon packs and cursor packs** as plain folders; the cozy theme is built in.
- Commands for scripting: `cursors`, `install`, `new-widget`, `autostart`, `taskbar restore`.
