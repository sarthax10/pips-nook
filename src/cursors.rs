//! Cursor packs: a folder of files named after Windows' cursor roles (Arrow.cur, Wait.ani, Hand.cur …).
//! `apply` copies them to %LOCALAPPDATA%\Windowsill\cursors\<pack>, saves the current cursors once, and switches.
//! `restore` puts the saved cursors back.

use std::collections::BTreeMap;
use std::path::Path;

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::{SPI_SETCURSORS, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW};
use windows::core::{PCWSTR, w};

use crate::paths;
use crate::win::wide;

/// Every cursor role Windows has, in the order the Mouse settings list them.
pub const ROLES: [&str; 17] = ["Arrow", "Help", "AppStarting", "Wait", "Crosshair", "IBeam", "NWPen", "No", "SizeNS", "SizeWE",
                               "SizeNWSE", "SizeNESW", "SizeAll", "UpArrow", "Hand", "Pin", "Person"];

struct Key(HKEY);
impl Drop for Key { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }

fn open() -> Option<Key> {
    let mut k = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\Cursors"), Some(0), KEY_READ | KEY_WRITE, &mut k) };
    (ok == ERROR_SUCCESS).then_some(Key(k))
}

fn read(k: &Key, name: &str) -> String {
    let n = wide(name);
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let ok = unsafe { RegQueryValueExW(k.0, PCWSTR(n.as_ptr()), None, None, Some(buf.as_mut_ptr() as *mut u8), Some(&mut size)) };
    if ok != ERROR_SUCCESS { return String::new(); }
    let len = (size as usize / 2).min(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim_end_matches('\0').to_string()
}

fn write(k: &Key, name: &str, value: &str, expand: bool) {
    let n = wide(name);
    let v = wide(value);
    let bytes = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2) };
    unsafe { let _ = RegSetValueExW(k.0, PCWSTR(n.as_ptr()), Some(0), if expand { REG_EXPAND_SZ } else { REG_SZ }, Some(bytes)); }
}

fn reload() {
    unsafe { let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE); }
}

fn backup_file() -> std::path::PathBuf { paths::user_dir().join("cursors-before-windowsill.json") }

pub fn apply(pack: &Path, name: &str) -> Result<usize, String> {
    let key = open().ok_or("couldn't open the cursor settings")?;
    // save what the user had, the first time only
    if !backup_file().exists() {
        let mut saved = BTreeMap::new();
        for r in ROLES.iter().chain(std::iter::once(&"")) { saved.insert(r.to_string(), read(&key, r)); }
        let _ = std::fs::create_dir_all(paths::user_dir());
        std::fs::write(backup_file(), serde_json::to_string_pretty(&saved).unwrap_or_default()).map_err(|e| e.to_string())?;
    }
    let dest = paths::local_dir().join("cursors").join(name);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let mut n = 0;
    for role in ROLES {
        let Some(file) = ["cur", "ani"].iter().map(|ext| pack.join(format!("{role}.{ext}"))).find(|p| p.exists()) else { continue };
        let to = dest.join(file.file_name().unwrap());
        std::fs::copy(&file, &to).map_err(|e| e.to_string())?;
        write(&key, role, &to.to_string_lossy(), true);
        n += 1;
    }
    if n == 0 { return Err("no cursor files found (expected names like Arrow.cur, Wait.ani)".into()); }
    write(&key, "", &format!("Windowsill {name}"), false);
    reload();
    Ok(n)
}

pub fn restore() -> Result<(), String> {
    let saved: BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(backup_file()).map_err(|_| "no saved cursors to restore")?)
        .map_err(|e| e.to_string())?;
    let key = open().ok_or("couldn't open the cursor settings")?;
    for (role, value) in &saved { write(&key, role, value, !role.is_empty()); }
    reload();
    let _ = std::fs::remove_file(backup_file());
    Ok(())
}

/// Start Windowsill when the user signs in (HKCU Run key; no admin needed).
pub fn autostart(on: bool) -> Result<(), String> {
    let mut k = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), Some(0), KEY_READ | KEY_WRITE, &mut k) };
    if ok != ERROR_SUCCESS { return Err("couldn't open the sign-in programs list".into()); }
    let key = Key(k);
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        write(&key, "Windowsill", &format!("\"{}\"", exe.display()), false);
    } else {
        unsafe { let _ = RegDeleteValueW(key.0, w!("Windowsill")); }
    }
    Ok(())
}
