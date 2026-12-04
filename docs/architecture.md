# How Pip's Nook is built

One exe, `pips-nook.exe`, built from a Cargo workspace of four crates:

```text
crates/
├─ nook-core       what to show: settings, themes, widget packages, templates, data providers,
│                  SVG rendering, and the per-user Windows changes (cursors, start with Windows)
├─ nook-shell      the desktop part: dock, widgets, themed menus, the taskbar hand-over
├─ nook-settings   the settings app (egui)
└─ pips-nook       the exe: command line, single instance, picks shell or settings
```

`nook-shell` and `nook-settings` never depend on each other. They meet in `nook-core` and talk at
runtime through `nook_core::ipc`: the settings app saves `config.toml`, then posts `WM_RELOAD` to the
shell's hidden window.

## The shell

- **One thread, one message loop.** Each surface (dock, each widget, an open menu) is a layered
  window: we draw its pixels with tiny-skia and hand them to Windows with `UpdateLayeredWindow`.
  Transparent pixels let clicks through, so there's no hit-testing to maintain.
- **Redraw only on change.** The dock polls open windows once a second and redraws only if something
  visible changed; animations run on a 16 ms timer that stops as soon as they settle. Widgets fill
  their template every refresh and skip drawing when the SVG text is identical.
- **Frosted glass** is a blurred snapshot of what's behind a surface. The surface hides itself from
  screen capture for one frame (`WDA_EXCLUDEFROMCAPTURE`), grabs the region, and blurs it at half size.
  If the snapshot didn't change, nothing is redrawn.
- **The taskbar always comes back:** on quit, sign-out, and from a panic hook.

| Module | |
|---|---|
| `app` | lifecycle, reload, the once-a-second data tick, shared menu items |
| `dock/` | `items` (what's in it), `view` (layout, animation, drawing), `mod` (window and input) |
| `widgets` | one window per enabled widget, placement, dragging |
| `menu` | themed right-click menus |
| `start_menu` | the Start menu: app search, settings and power |
| `surface`, `draw` | layered windows, glass, shadows and other drawing |
| `platform/` | the only place that calls Windows for apps, icons, taskbar and screen capture |

## Unsafe code

Win32 calls are `unsafe`. Each `unsafe` block carries a `SAFETY:` comment saying why it is sound,
handles are wrapped in types that release them on `Drop`, and the shell's state lives in
`thread_local` cells borrowed with `try_borrow_mut`, so a re-entrant window message can never alias it.
