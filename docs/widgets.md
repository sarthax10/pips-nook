# Making widgets

A widget is a folder with two files:

```text
widgets\my-widget\
├─ widget.toml    what it is, its size, the data it needs, the options it offers
└─ widget.svg     what it looks like, with {{placeholders}}
```

The quickest start is **Settings → Widgets → Make your own**, which creates the folder, switches the
widget on and opens it. Edit `widget.svg` and save; the Nook picks up the change when it reloads
(Settings applies it straight away, or right-click → Reload).

## widget.toml

```toml
[widget]
name = "My Widget"
author = "you"
version = "1.0.0"
description = "What it shows."
size = [260, 120]        # card size in px at 100% scaling; match the SVG's viewBox
refresh = 1              # seconds between redraws (0.5 to 3600)
providers = ["time"]     # data it uses: time, system, weather, calendar, quote, media (see below)

[style]
glass = true             # draw the theme's frosted-glass card; false = text straight on the wallpaper
radius = 24

[placement]
anchor = "top-left"      # top-left, top-right, bottom-left, bottom-right, center
margin = [48, 48]        # distance from that corner

[[option]]               # settings people can change, shown in Settings → Widgets
key = "show_date"
label = "Show the date"
type = "toggle"          # toggle, text, choice or color
default = true
help = "Optional hint shown under the control."
```

[[button]]               # optional clickable areas (see "Buttons" below)
area = [200, 120, 36, 36]  # x, y, width, height in the SVG's coordinates
action = "media.toggle"

Option types:

| `type` | Control | Value in the template |
|---|---|---|
| `toggle` | checkbox | `true` / `false` |
| `text` | text box (60 characters max) | what was typed, safely escaped |
| `choice` | drop-down of `choices = ["a", "b"]` | the chosen string |
| `color` | colour picker | `#RRGGBB` |

## widget.svg

Any SVG works. Every refresh the Nook fills in the placeholders and redraws, but only if the picture changed.

```xml
<text font-family="{{font.display}}" fill="{{color.ink}}">{{time.hm}}</text>
{{#if option.show_date}}
  <text font-family="{{font.ui}}">{{date.long}}</text>
{{else}}
  <text>…</text>
{{/if}}
{{#unless weather.ok}}<text>No weather yet</text>{{/unless}}
```

`{{#if name}}` shows its contents when the value is set (not empty, `false` or `0`). Blocks can be nested.
Unknown names render as nothing, so a typo can't break the widget.

### Always available

| Placeholder | |
|---|---|
| `{{color.ink}}` `{{color.cream}}` `{{color.accent}}` `{{color.glass}}` | the theme's colours, plus any extra colours the theme defines |
| `{{font.display}}` `{{font.ui}}` | the theme's fonts |
| `{{option.<key>}}` | your options' values |

### `time`

| Placeholder | Example |
|---|---|
| `{{time.hm}}` / `{{time.hm24}}` | `9:41` / `21:41` |
| `{{time.ampm}}` / `{{time.seconds}}` | `PM` / `07` |
| `{{date.weekday}}` `{{date.day}}` `{{date.month}}` `{{date.year}}` | `Thursday` `3` `December` `2026` |
| `{{date.short}}` / `{{date.long}}` | `THU 3` / `Thursday · 3 December` |
| `{{time.h}}` / `{{time.h24}}` / `{{time.mm}}` | `9` / `21` / `41`, to style hours and minutes apart |
| `{{date.weekday_caps}}` / `{{date.month_caps}}` | `THURSDAY` / `DECEMBER` |
| `{{time.greeting}}` | `Good morning`, `Good afternoon`, `Good evening`, `Good night` |

### `system`

| Placeholder | Example |
|---|---|
| `{{system.cpu}}` / `{{system.memory}}` | `12` (percent) |
| `{{system.cpu_frac}}` / `{{system.memory_frac}}` | `0.120`, for bars: `transform="scale({{system.cpu_frac}} 1)"` |
| `{{system.battery}}` / `{{system.battery_frac}}` | `84% ⚡` or `plugged in` / `0.840` |
| `{{system.battery_level}}` | `84` (always a number; 100 without a battery) |
| `{{system.cpu_ring}}` `{{system.memory_ring}}` `{{system.battery_level_ring}}` | a ready-made `stroke-dasharray` for a ring with **radius 30**: `<circle r="30" stroke-dasharray="{{system.cpu_ring}}" transform="rotate(-90 cx cy)"/>` |

### `weather`

Uses the city from **Settings → Location**; nothing is fetched without one.

| Placeholder | Example |
|---|---|
| `{{weather.ok}}` | `true` once a reading has arrived |
| `{{weather.city}}` `{{weather.temp}}` `{{weather.desc}}` `{{weather.hilo}}` | `Lisbon` `21°` `Partly cloudy` `H 24°  L 15°` |
| `{{weather.icon}}` | a drawn 64×64 weather picture in the theme's colours; place it with `<g transform="…">` |
| `{{weather.feels}}` `{{weather.humidity}}` `{{weather.wind}}` | `Feels like 20°` `62%` `11 km/h` |
| `{{weather.d1.name}}` `{{weather.d1.icon}}` `{{weather.d1.hi}}` `{{weather.d1.lo}}` | the next three days, `d1` to `d3`: `Sat`, a picture, `24°`, `15°` |

### `calendar`

| Placeholder | Example |
|---|---|
| `{{calendar.title}}` / `{{calendar.month}}` | `December 2026` / `December` |
| `{{calendar.grid}}` | this month drawn as a 196×196 grid (weekdays, Monday first, today circled) in the theme's colours; place it with `<g transform="translate(x y)">` |

### `quote`

A short, kind line that changes every day. Works offline.

| Placeholder | Example |
|---|---|
| `{{quote.text}}` | `Water the plants, water yourself.` |
| `{{quote.line1}}` / `{{quote.line2}}` | the same, split over two lines of about 30 characters |

### `media`

What's playing in any app that shows up in Windows' media controls (Spotify, browsers, Media Player…).
Read locally; nothing goes online.

| Placeholder | Example |
|---|---|
| `{{media.ok}}` / `{{media.playing}}` | `true` when something is loaded / playing |
| `{{media.title}}` `{{media.artist}}` `{{media.app}}` | `Rainy Window` `Lofi Garden` `Spotify` |
| `{{media.art}}` | the cover as a `data:` image: `<image href="{{media.art}}" …/>` (empty if the app has none) |
| `{{media.position}}` / `{{media.duration}}` / `{{media.has_time}}` | `1:24` / `3:20` / `true` when the app reports a length |
| `{{media.progress_frac}}` | `0.420`, for bars |

## Buttons

A widget can have clickable areas that ask a provider to do something. Only these actions exist,
so a shared widget still can't run anything:

| `action` | |
|---|---|
| `media.toggle` | play / pause |
| `media.next` / `media.previous` | skip |

The pointer turns into a hand over a button. A click that turns into a drag moves the widget instead.

## Rules for shared widgets

- SVG and TOML only. No scripts and no links to files or the web (the Nook won't load them anyway;
  pictures can only come from `data:` URIs).
- `widget.svg` under 512 KB.
- Prefer the theme's fonts and colours so the widget suits every theme.

## Sharing

Open a pull request adding your folder under `widgets/`, with a screenshot. Others can also add your
folder directly with **Settings → Widgets → Add a widget from a folder**.
