//! Where Windowsill keeps things, and the built-in theme and widgets it ships with.
//!
//! Everything a user can change lives in %APPDATA%\Windowsill:
//!   config.toml, pins.json, themes\<name>\, widgets\<name>\
//! On first run the built-in theme and widgets are written there so they can be edited.

use std::path::{Path, PathBuf};

pub fn user_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Windowsill")
}

pub fn themes_dir() -> PathBuf { user_dir().join("themes") }
pub fn widgets_dir() -> PathBuf { user_dir().join("widgets") }

/// Machine-local copies (cursor files Windows reads directly).
pub fn local_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(user_dir);
    base.join("Windowsill")
}

macro_rules! bundle {
    ($($path:literal),* $(,)?) => { &[$(($path, include_bytes!(concat!("../", $path)) as &[u8])),*] };
}

/// Files built into windowsill.exe, so a single download works on its own.
const BUILTIN: &[(&str, &[u8])] = bundle![
    "themes/cozy/theme.toml",
    "themes/cozy/icons/start.svg", "themes/cozy/icons/clock.svg", "themes/cozy/icons/quick.svg",
    "themes/cozy/icons/bin_empty.svg", "themes/cozy/icons/bin_full.svg",
    "themes/cozy/apps/code.svg", "themes/cozy/apps/claude.svg", "themes/cozy/apps/discord.svg",
    "themes/cozy/apps/brave.svg", "themes/cozy/apps/explorer.svg", "themes/cozy/apps/postman.svg",
    "themes/cozy/cursors/Arrow.cur", "themes/cozy/cursors/Help.cur", "themes/cozy/cursors/AppStarting.ani",
    "themes/cozy/cursors/Wait.ani", "themes/cozy/cursors/Crosshair.cur", "themes/cozy/cursors/IBeam.cur",
    "themes/cozy/cursors/NWPen.cur", "themes/cozy/cursors/No.cur", "themes/cozy/cursors/SizeNS.cur",
    "themes/cozy/cursors/SizeWE.cur", "themes/cozy/cursors/SizeNWSE.cur", "themes/cozy/cursors/SizeNESW.cur",
    "themes/cozy/cursors/SizeAll.cur", "themes/cozy/cursors/UpArrow.cur", "themes/cozy/cursors/Hand.cur",
    "themes/cozy/cursors/Pin.cur", "themes/cozy/cursors/Person.cur",
    "widgets/clock-weather/widget.toml", "widgets/clock-weather/widget.svg",
    "widgets/system/widget.toml", "widgets/system/widget.svg",
];

pub const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Nunito-ExtraBold.ttf"),
    include_bytes!("../assets/fonts/PatrickHand-Regular.ttf"),
];

/// Write the built-in theme and widgets into the user folder, without touching files the user already has.
pub fn ensure_defaults() {
    let root = user_dir();
    for (rel, bytes) in BUILTIN {
        let dest = root.join(rel);
        if dest.exists() { continue; }
        if let Some(parent) = dest.parent() { let _ = std::fs::create_dir_all(parent); }
        let _ = std::fs::write(dest, bytes);
    }
}

/// Copy a folder (a theme or widget someone shared) into the user folder. Returns where it went.
pub fn install(src: &Path) -> Result<PathBuf, String> {
    let kind = if src.join("widget.toml").exists() { "widgets" } else if src.join("theme.toml").exists() { "themes" } else {
        return Err("that folder has no widget.toml or theme.toml".into());
    };
    let name = src.file_name().ok_or("bad folder name")?;
    let dest = user_dir().join(kind).join(name);
    copy_dir(src, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

fn copy_dir(src: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let to = dest.join(e.file_name());
        if e.file_type()?.is_dir() { copy_dir(&e.path(), &to)?; } else { std::fs::copy(e.path(), to)?; }
    }
    Ok(())
}
