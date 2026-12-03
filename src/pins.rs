//! Pinned apps, saved as JSON in %APPDATA%\Windowsill\pins.json. First run copies the Windows taskbar pins.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::win;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pin {
    pub id: String,
    pub name: String,
    pub open: String,
    #[serde(default)]
    pub exe: String,
    #[serde(default)]
    pub aumid: String,
}

fn dir() -> PathBuf { crate::paths::user_dir() }
fn file() -> PathBuf { dir().join("pins.json") }

fn fix(mut p: Pin) -> Pin {
    // File Explorer's shortcut points at an app ID, not a program
    if p.exe.is_empty() && p.aumid == "Microsoft.Windows.Explorer" {
        p.exe = format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()));
    }
    p
}

pub fn load() -> Vec<Pin> {
    if let Ok(text) = std::fs::read_to_string(file()) {
        if let Ok(pins) = serde_json::from_str::<Vec<Pin>>(&text) { return pins.into_iter().map(fix).collect(); }
    }
    // first run: copy the Windows taskbar's pinned shortcuts
    let src = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let dest = dir().join("pins");  // copies of the shortcuts, so later taskbar changes don't break the dock
    let _ = std::fs::create_dir_all(&dest);
    let mut pins = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&src) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !name.to_lowercase().ends_with(".lnk") { continue; }
            let to = dest.join(&name);
            if std::fs::copy(e.path(), &to).is_err() { continue; }
            let lnk = to.to_string_lossy().to_string();
            let (exe, aumid) = win::read_shortcut(&lnk);
            pins.push(fix(Pin { id: name.clone(), name: name.trim_end_matches(".lnk").to_string(), open: lnk, exe, aumid }));
        }
    }
    save(&pins);
    pins
}

pub fn save(pins: &[Pin]) {
    let _ = std::fs::create_dir_all(dir());
    if let Ok(s) = serde_json::to_string_pretty(pins) { let _ = std::fs::write(file(), s); }
}
