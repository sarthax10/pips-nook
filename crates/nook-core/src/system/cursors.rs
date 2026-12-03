//! Cursor packs: a folder of files named after Windows' cursor roles (`Arrow.cur`, `Wait.ani` …).
//!
//! Applying copies the files to `%LOCALAPPDATA%\PipsNook\cursors\<pack>` (Windows reads them from
//! there), saves the user's current cursors the first time, and switches. Restoring puts the saved
//! cursors back.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use windows::Win32::UI::WindowsAndMessaging::{
    SPI_SETCURSORS, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
};

use super::registry::UserKey;
use crate::paths;

/// Every cursor role, in the order Windows' mouse settings list them.
pub const ROLES: [&str; 17] = [
    "Arrow",
    "Help",
    "AppStarting",
    "Wait",
    "Crosshair",
    "IBeam",
    "NWPen",
    "No",
    "SizeNS",
    "SizeWE",
    "SizeNWSE",
    "SizeNESW",
    "SizeAll",
    "UpArrow",
    "Hand",
    "Pin",
    "Person",
];

const KEY: &str = r"Control Panel\Cursors";

fn backup_file() -> PathBuf {
    paths::data_dir().join("cursors-before-pips-nook.json")
}

fn reload() {
    // SAFETY: SPI_SETCURSORS takes no buffer.
    unsafe {
        let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE);
    }
}

/// Is a pack of ours active right now?
pub fn active_pack() -> Option<String> {
    let name = UserKey::open(KEY)?.get("");
    name.strip_prefix("Pip's Nook: ").map(str::to_string)
}

pub fn can_restore() -> bool {
    backup_file().is_file()
}

/// Apply the pack in `dir`. Returns how many cursors were set.
pub fn apply(dir: &Path, name: &str) -> Result<usize, String> {
    let key = UserKey::open(KEY).ok_or("couldn't open the cursor settings")?;
    if !can_restore() {
        let saved: BTreeMap<String, String> =
            ROLES.iter().chain(std::iter::once(&"")).map(|r| (r.to_string(), key.get(r))).collect();
        std::fs::create_dir_all(paths::data_dir()).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
        std::fs::write(backup_file(), json).map_err(|e| e.to_string())?;
    }
    let dest = paths::local_dir().join("cursors").join(name);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let mut applied = 0;
    for role in ROLES {
        let Some(file) = ["cur", "ani"].iter().map(|ext| dir.join(format!("{role}.{ext}"))).find(|p| p.is_file())
        else {
            continue;
        };
        let to = dest.join(file.file_name().unwrap_or_default());
        std::fs::copy(&file, &to).map_err(|e| e.to_string())?;
        key.set(role, &to.to_string_lossy(), true);
        applied += 1;
    }
    if applied == 0 {
        return Err("no cursor files found (expected names like Arrow.cur, Wait.ani)".into());
    }
    key.set("", &format!("Pip's Nook: {name}"), false);
    reload();
    Ok(applied)
}

/// Put back the cursors the user had before the first pack was applied.
pub fn restore() -> Result<(), String> {
    let text = std::fs::read_to_string(backup_file()).map_err(|_| "there are no saved cursors to restore")?;
    let saved: BTreeMap<String, String> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let key = UserKey::open(KEY).ok_or("couldn't open the cursor settings")?;
    for (role, value) in &saved {
        key.set(role, value, !role.is_empty());
    }
    reload();
    let _ = std::fs::remove_file(backup_file());
    Ok(())
}
