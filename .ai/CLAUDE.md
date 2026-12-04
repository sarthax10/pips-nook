# Working on Pip's Nook

Guide for AI coding assistants (and a quick map for humans). Read `docs/architecture.md` first.

## Layout

- `crates/nook-core`: config, themes, widget packages, the `{{template}}` language, data providers,
  SVG rendering, per-user Windows changes (cursors, autostart). No windows of its own.
- `crates/nook-shell`: the dock, widgets and themed menus. One thread, layered windows, tiny-skia.
  Only `src/platform/` talks to Windows about apps, icons, the taskbar and screen capture.
- `crates/nook-settings`: the egui settings app. Saves `config.toml`, then posts `WM_RELOAD` to the shell.
- `crates/pips-nook`: the exe and command line.
- `themes/`, `widgets/`: built-in packs, embedded in the exe by `nook-core/src/bundled.rs`
  (add new files to its `FILES` list or they won't ship).

## Commands

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p pips-nook                       # dock and widgets
cargo run -p pips-nook -- settings widgets   # settings app on a page
cargo run -p nook-core --example readme_art  # redraw assets/readme/*.png
```

A running release build locks `target\release\pips-nook.exe`; `scripts/dev.ps1` quits it, rebuilds and restarts.

## Rules

- Every `unsafe` block has a `// SAFETY:` comment; Windows handles are wrapped in types that free them on `Drop`.
- Redraw only when something changed. No timers that tick while nothing happens.
- Widget positions belong to the shell (saved when dragged). The settings app saves with
  `Config::save_keeping_positions`, never plain `save`, so it can't undo a drag.
- Widgets never run code. New interactivity goes through a provider's fixed `action` names.
- Images in widget SVGs may only be `data:` URIs (enforced in `render.rs`).
- Network only for the weather, and only with a city set. List anything new in the README's privacy section.
- Nothing user- or machine-specific in the repo: no names, paths or emails.
- User-facing text is plain and friendly. Comments explain why, not what.
- Commit messages: a short summary line, then a few lines on what and why. No co-author trailers.

## Adding things

- Provider: `nook-core/src/providers/<name>.rs` implementing `Provider`; add it to `CATALOG` and
  `create` in `providers/mod.rs`; document its values in `docs/widgets.md`.
- Widget: `widgets/<id>/widget.toml` + `widget.svg`; add both to `bundled.rs`; it's checked by
  `nook-core/tests/shipped_packs.rs`.
- Theme: prefer `extends` plus only the changes; built-in themes are listed in `theme::BUILT_IN`.
  The theme maker writes `theme.toml` through `theme::write_manifest`.
- App icon: `themes/cozy/apps/<exe name, lower case>.svg` on a 64×64 canvas, using
  `{{color.ink}}`/`{{color.cream}}` for outlines and light fills so it recolours with the theme.
