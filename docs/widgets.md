# Making widgets

A widget is a folder with two files:

```text
widgets\my-widget\
├─ widget.toml    size, refresh rate, where it starts
└─ widget.svg     what it looks like, with {{placeholders}}
```

Fastest start: `windowsill new-widget "My Widget"`, then edit the files and run `windowsill reload`.

## widget.toml

```toml
name = "My Widget"
author = "you"
description = "What it shows."
width = 260          # size of the card, in px at 100% scaling (match your SVG's width/height)
height = 120
refresh = 1          # seconds between updates (0.5 to 3600)
glass = true         # draw the theme's frosted glass card behind your SVG
radius = 24          # card corner roundness
anchor = "top-left"  # top-left, top-right, bottom-left, bottom-right or center
margin = [48, 48]    # distance from that corner
```

Turn it on in `config.toml`:

```toml
[[widgets]]
id = "my-widget"     # the folder name
enabled = true
```

## widget.svg

Any SVG works. Windowsill swaps `{{name}}` for a live value every refresh, then redraws only if something changed.
Keep `width`/`height`/`viewBox` the same as in `widget.toml`.

### Time and date

| Placeholder | Example |
|---|---|
| `{{time.hm}}` | `9:41` |
| `{{time.hm24}}` | `21:41` |
| `{{time.ampm}}` | `PM` |
| `{{time.seconds}}` | `07` |
| `{{date.weekday}}` | `Thursday` |
| `{{date.day}}` / `{{date.month}}` / `{{date.year}}` | `3` / `December` / `2026` |
| `{{date.short}}` | `THU 3` |
| `{{date.long}}` | `Thursday · 3 December` |

### System

| Placeholder | Example |
|---|---|
| `{{sys.cpu}}` / `{{sys.ram}}` | `12` (percent) |
| `{{sys.cpu_frac}}` / `{{sys.ram_frac}}` | `0.120`, handy for `transform="scale({{sys.cpu_frac}} 1)"` bars |
| `{{sys.battery}}` | `84% ⚡` or `plugged in` |
| `{{sys.battery_frac}}` | `0.840` |

### Weather

Needs `city` in `config.toml`. Fetched from Open-Meteo every 15 minutes, only while a widget uses it.

| Placeholder | Example |
|---|---|
| `{{weather.city}}` | `Lisbon` |
| `{{weather.temp}}` | `21°` |
| `{{weather.desc}}` | `Partly cloudy` |
| `{{weather.hilo}}` | `H 24°  L 15°` |
| `{{weather.icon}}` | a drawn weather picture (64×64), in the theme's colours: put it inside a `<g transform="…">` |

### Theme

So one widget looks right in every theme:

| Placeholder | |
|---|---|
| `{{color.ink}}` `{{color.cream}}` `{{color.accent}}` `{{color.glass}}` | the theme's colours (plus any extra colours the theme defines) |
| `{{font.display}}` `{{font.ui}}` | the theme's fonts |

## Rules that keep widgets safe and light

- Widgets are pictures: no scripts, no network, no files. Windowsill fills in the blanks.
- `widget.svg` must be under 512 KB. Unknown placeholders become empty text instead of breaking the widget.
- Prefer fonts from the theme (`{{font.ui}}`). A font that isn't built in or in the theme makes Windowsill load the Windows font list, which costs a little memory.

## Sharing

Put your widget folder in this repo's `widgets/` and open a pull request, or share the folder: others add it with
`windowsill install path\to\my-widget`.
