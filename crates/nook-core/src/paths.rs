//! Where Pip's Nook keeps things.
//!
//! Everything the user can change lives in `%APPDATA%\PipsNook`:
//! `config.toml`, `pins.json`, `themes\<id>\` and `widgets\<id>\`.
//! Files Windows itself must read (cursors) go to `%LOCALAPPDATA%\PipsNook`.

use std::path::PathBuf;

const FOLDER: &str = "PipsNook";

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// `%APPDATA%\PipsNook`
pub fn data_dir() -> PathBuf {
    env_dir("APPDATA").unwrap_or_else(|| PathBuf::from(".")).join(FOLDER)
}

/// `%LOCALAPPDATA%\PipsNook`
pub fn local_dir() -> PathBuf {
    env_dir("LOCALAPPDATA").map(|d| d.join(FOLDER)).unwrap_or_else(data_dir)
}

pub fn config_file() -> PathBuf {
    data_dir().join("config.toml")
}

pub fn pins_file() -> PathBuf {
    data_dir().join("pins.json")
}

pub fn themes_dir() -> PathBuf {
    data_dir().join("themes")
}

pub fn widgets_dir() -> PathBuf {
    data_dir().join("widgets")
}
