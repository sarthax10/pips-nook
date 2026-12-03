//! The user's settings: %APPDATA%\Windowsill\config.toml

use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub dock: DockCfg,
    pub weather: WeatherCfg,
    pub widgets: Vec<WidgetCfg>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct DockCfg {
    pub enabled: bool,
    pub hide_taskbar: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct WeatherCfg {
    /// City name, e.g. "Lisbon". Empty = no weather (nothing is sent anywhere).
    pub city: String,
    /// "celsius" or "fahrenheit"
    pub units: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct WidgetCfg {
    pub id: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
}

fn yes() -> bool { true }

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "cozy".into(),
            dock: DockCfg::default(),
            weather: WeatherCfg::default(),
            widgets: vec![
                WidgetCfg { id: "clock-weather".into(), enabled: true, ..Default::default() },
                WidgetCfg { id: "system".into(), enabled: false, ..Default::default() },
            ],
        }
    }
}
impl Default for DockCfg { fn default() -> Self { Self { enabled: true, hide_taskbar: true } } }
impl Default for WeatherCfg { fn default() -> Self { Self { city: String::new(), units: "celsius".into() } } }

const HEADER: &str = "\
# Windowsill settings. Save the file and pick \"Reload\" from any right-click menu (or restart Windowsill).
#
# theme            folder name in %APPDATA%\\Windowsill\\themes
# [dock]           enabled, hide_taskbar
# [weather]        city = \"Lisbon\" turns the weather on (only the city name is sent, to open-meteo.com); units = celsius | fahrenheit
# [[widgets]]      id = folder name in %APPDATA%\\Windowsill\\widgets; x and y are saved when you drag a widget

";

pub fn path() -> std::path::PathBuf { paths::user_dir().join("config.toml") }

pub fn load() -> Config {
    match std::fs::read_to_string(path()) {
        Ok(text) => toml::from_str(&text).unwrap_or_default(),
        Err(_) => { let c = Config::default(); save(&c); c }
    }
}

pub fn save(c: &Config) {
    let _ = std::fs::create_dir_all(paths::user_dir());
    if let Ok(body) = toml::to_string(c) { let _ = std::fs::write(path(), format!("{HEADER}{body}")); }
}
