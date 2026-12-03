//! Apps pinned to the dock, saved in `%APPDATA%\PipsNook\pins.json`.
//! The first run copies the Windows taskbar's pinned shortcuts.

use std::path::PathBuf;

use nook_core::paths;
use serde::{Deserialize, Serialize};

use crate::platform::apps::Window;
use crate::platform::icons;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pin {
    pub id: String,
    pub name: String,
    /// What to open: a shortcut or a program.
    pub open: String,
    /// The program it runs, used to match its open windows.
    #[serde(default)]
    pub exe: String,
    /// Windows' app id, for apps whose windows can't be matched by program.
    #[serde(default)]
    pub aumid: String,
}

impl Pin {
    pub fn for_program(exe: &str, name: &str) -> Self {
        Pin {
            id: format!("exe:{exe}"),
            name: name.to_string(),
            open: exe.to_string(),
            exe: exe.to_string(),
            aumid: String::new(),
        }
    }

    pub fn matches(&self, w: &Window) -> bool {
        (!self.exe.is_empty() && w.exe.eq_ignore_ascii_case(&self.exe))
            || (!self.aumid.is_empty() && w.app_id == self.aumid)
    }

    /// File Explorer's shortcut names an app id rather than a program; point it at explorer.exe.
    fn normalized(mut self) -> Self {
        if self.exe.is_empty() && self.aumid == "Microsoft.Windows.Explorer" {
            let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            self.exe = format!(r"{root}\explorer.exe");
        }
        self
    }
}

pub fn load() -> Vec<Pin> {
    if let Ok(text) = std::fs::read_to_string(paths::pins_file()) {
        if let Ok(pins) = serde_json::from_str::<Vec<Pin>>(&text) {
            return pins.into_iter().map(Pin::normalized).collect();
        }
    }
    let pins = import_taskbar_pins();
    save(&pins);
    pins
}

pub fn save(pins: &[Pin]) {
    let _ = std::fs::create_dir_all(paths::data_dir());
    if let Ok(json) = serde_json::to_string_pretty(pins) {
        let _ = std::fs::write(paths::pins_file(), json);
    }
}

/// Copy the shortcuts pinned to the Windows taskbar, so later taskbar changes don't affect the dock.
fn import_taskbar_pins() -> Vec<Pin> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let source = PathBuf::from(appdata).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let dest = paths::data_dir().join("pins");
    let _ = std::fs::create_dir_all(&dest);
    let mut pins = Vec::new();
    for entry in std::fs::read_dir(&source).into_iter().flatten().flatten() {
        let file = entry.file_name().to_string_lossy().to_string();
        if !file.to_lowercase().ends_with(".lnk") {
            continue;
        }
        let copy = dest.join(&file);
        if std::fs::copy(entry.path(), &copy).is_err() {
            continue;
        }
        let open = copy.to_string_lossy().to_string();
        let (exe, aumid) = icons::read_shortcut(&open);
        let name = file.trim_end_matches(".lnk").to_string();
        pins.push(Pin { id: file, name, open, exe, aumid }.normalized());
    }
    pins
}
