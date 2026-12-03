//! The user's settings, stored in `%APPDATA%\PipsNook\config.toml`.
//!
//! The settings app edits this file; the shell reads it on start and on reload.
//! Every field has a default, so a missing or partial file is always valid.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::paths;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Folder name in `themes\`.
    pub theme: String,
    pub dock: DockSettings,
    pub location: Location,
    pub widgets: Vec<WidgetEntry>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DockSettings {
    pub enabled: bool,
    pub hide_taskbar: bool,
    /// Overrides for the theme's dock style. `None` keeps the theme's value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magnify: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glass_opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<f32>,
}

/// Used by the weather. Empty city = weather off, and nothing is ever sent.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Location {
    pub city: String,
    pub fahrenheit: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct WidgetEntry {
    /// Folder name in `widgets\`.
    pub id: String,
    pub enabled: bool,
    /// Top-left corner of the widget window on screen, saved when it is dragged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<[i32; 2]>,
    /// Values for the options the widget declares in its manifest.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "cozy".into(),
            dock: DockSettings::default(),
            location: Location::default(),
            widgets: vec![WidgetEntry { id: "clock-weather".into(), enabled: true, ..Default::default() }],
        }
    }
}

impl Default for DockSettings {
    fn default() -> Self {
        Self { enabled: true, hide_taskbar: true, icon_size: None, magnify: None, glass_opacity: None, blur: None }
    }
}

impl Config {
    /// Read the settings; writes the defaults if there is no file yet.
    pub fn load() -> Self {
        match std::fs::read_to_string(paths::config_file()) {
            Ok(text) => toml::from_str(&text).unwrap_or_default(),
            Err(_) => {
                let config = Self::default();
                let _ = config.save();
                config
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(paths::data_dir())?;
        let body = toml::to_string(self).map_err(std::io::Error::other)?;
        std::fs::write(
            paths::config_file(),
            format!("# Pip's Nook settings. Easiest to change in the Settings app.\n\n{body}"),
        )
    }

    pub fn widget(&self, id: &str) -> Option<&WidgetEntry> {
        self.widgets.iter().find(|w| w.id == id)
    }

    /// The entry for a widget, created (switched off) if it isn't listed yet.
    pub fn widget_mut(&mut self, id: &str) -> &mut WidgetEntry {
        if let Some(i) = self.widgets.iter().position(|w| w.id == id) {
            &mut self.widgets[i]
        } else {
            self.widgets.push(WidgetEntry { id: id.to_string(), ..Default::default() });
            self.widgets.last_mut().expect("just pushed")
        }
    }
}
