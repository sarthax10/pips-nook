# Contributing to Windowsill

Thanks for making Windows a little cozier! 🌱

## Share a widget, theme, icon pack or cursor pack

1. Fork this repo.
2. Add your folder under `widgets/` or `themes/` (see [docs/widgets.md](docs/widgets.md) and [docs/themes.md](docs/themes.md)).
3. Include a screenshot in your pull request.
4. Only share artwork you made or are allowed to share, and include its licence if it isn't yours.

Content rules:
- Widgets are SVG + TOML only. No scripts or embedded web content.
- Keep files small: SVGs under 512 KB, cursor files under 1 MB.
- No personal information (names, emails, paths from your PC) in shared files.

## Code

```powershell
cargo build --release
.\dev.ps1          # quit the running copy, rebuild, restart
```

| File | What it does |
|---|---|
| `src/main.rs` | command line, single instance |
| `src/shell.rs` | starts, reloads, quits everything; shared menus |
| `src/dock.rs` | the dock |
| `src/widgets.rs` | the desktop widgets |
| `src/layered.rs` | see-through windows and the frosted glass |
| `src/draw.rs` | drawing (tiny-skia + resvg) |
| `src/data.rs` | time, system and weather values |
| `src/theme.rs`, `src/config.rs`, `src/paths.rs` | themes, settings, folders |
| `src/win.rs` | Windows: open windows, icons, taskbar |
| `src/cursors.rs` | cursor packs |
| `src/http.rs` | tiny HTTPS GET (WinHTTP) |

Ground rules:
- **Stay light.** Redraw only when something changed; no timers that run when nothing happens; free every Windows handle you open.
- **Stay private.** No telemetry. New network features must be off until the user turns them on, and documented in the README.
- **Stay generic.** No paths, names or settings from your own PC in code or files.
- **Always give the taskbar back.** Anything that hides it must restore it on quit or crash.

## Releasing (maintainers)

Bump `version` in `Cargo.toml`, then tag and push: `git tag v0.2.0 && git push --tags`.
The release workflow builds the zip and attaches it to a GitHub release.
