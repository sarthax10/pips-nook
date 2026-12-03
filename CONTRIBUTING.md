# Contributing to Pip's Nook

Thanks for helping make Windows a little cozier.

## Share a widget, theme, icon pack or cursor pack

1. Fork the repo and add your folder under `widgets/` or `themes/`
   (guides: [widgets](docs/widgets.md), [themes, icons and cursors](docs/themes.md)).
2. Open a pull request with a screenshot.
3. Only share artwork you made or are allowed to share; include its licence if it isn't yours.
   No personal information (names, emails, paths from your PC) in shared files.

CI checks that every widget has `widget.toml` and `widget.svg` (under 512 KB) and every theme has `theme.toml`.

## Code

```powershell
cargo run -p pips-nook                # dock and widgets
cargo run -p pips-nook -- settings    # settings app
cargo test --workspace
.\scripts\dev.ps1                     # rebuild and restart a running release build
```

Read [docs/architecture.md](docs/architecture.md) first; it's short.

### Conventions

- `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings` must be clean (CI enforces both).
- Every `unsafe` block gets a `// SAFETY:` comment. Wrap Windows handles in types that release them on `Drop`.
- Only `nook-shell/src/platform` calls Windows for apps, icons, taskbar and capture. Keep Win32 out of the rest.
- Comments say *why*, not *what*. Module docs (`//!`) say what a module is for.
- User-facing text is plain and friendly: "Couldn't apply the cursors", not "Error 0x80004005".

### Ground rules

- **Stay light.** Redraw only when something changed; no timers that tick while nothing happens.
- **Stay private.** No telemetry. Network features are off until the user turns them on in the settings
  app, and are listed in the README's privacy section.
- **Stay generic.** Nothing specific to your PC in code or files.
- **Always give the taskbar back.** Anything that hides it restores it on quit, sign-out and crash.

## Releasing

Bump `version` in the root `Cargo.toml`, add a `CHANGELOG.md` entry, then tag: `git tag v0.2.0 && git push --tags`.
CI builds the zip and publishes the release.
