//! Widget packages: a folder with `widget.toml` (the manifest) and `widget.svg` (the template).
//!
//! The manifest says how big the widget is, which data it needs (`providers`) and which options
//! the user can change in the settings app. The template is SVG with `{{placeholders}}`.
//! Widgets never contain code, so a shared widget is safe to install.

use std::path::PathBuf;

use serde::Deserialize;

use crate::config::WidgetEntry;
use crate::{Values, paths};

/// Shared widgets are pictures; anything bigger than this is refused.
pub const MAX_TEMPLATE_BYTES: u64 = 512 * 1024;

#[derive(Deserialize, Clone, Debug)]
pub struct Manifest {
    pub widget: Meta,
    #[serde(default)]
    pub style: WidgetStyle,
    #[serde(default)]
    pub placement: Placement,
    #[serde(default, rename = "option")]
    pub options: Vec<OptionSpec>,
    #[serde(default, rename = "button")]
    pub buttons: Vec<Button>,
}

/// A clickable area on the widget that asks a provider to do something, like `media.toggle`.
/// Providers only accept their own fixed actions, so a shared widget can't run anything else.
#[derive(Deserialize, Clone, Debug)]
pub struct Button {
    /// `[x, y, width, height]` in the SVG's coordinates.
    pub area: [f32; 4],
    pub action: String,
}

impl Manifest {
    /// The button under a point given in the SVG's coordinates.
    pub fn button_at(&self, x: f32, y: f32) -> Option<&Button> {
        self.buttons.iter().find(|b| {
            let [bx, by, w, h] = b.area;
            x >= bx && x <= bx + w && y >= by && y <= by + h
        })
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Meta {
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    /// Card size in px at 100% display scaling. Match the SVG's `viewBox`.
    pub size: [f32; 2],
    /// Seconds between redraws. The data behind it may update less often.
    pub refresh: f32,
    /// Data the widget uses: `time`, `system`, `weather` (see `providers`).
    pub providers: Vec<String>,
}

impl Default for Meta {
    fn default() -> Self {
        Self {
            name: String::new(),
            author: String::new(),
            version: "1.0.0".into(),
            description: String::new(),
            size: [300.0, 150.0],
            refresh: 1.0,
            providers: vec!["time".into()],
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct WidgetStyle {
    /// Draw the theme's frosted-glass card behind the template.
    pub glass: bool,
    pub radius: f32,
}

impl Default for WidgetStyle {
    fn default() -> Self {
        Self { glass: true, radius: 24.0 }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Placement {
    pub anchor: Anchor,
    /// Distance from the anchor corner, in px.
    pub margin: [f32; 2],
}

impl Default for Placement {
    fn default() -> Self {
        Self { anchor: Anchor::TopRight, margin: [48.0, 48.0] }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OptionKind {
    Text,
    Toggle,
    Choice,
    Color,
}

/// A setting the widget offers. The settings app draws the right control for each kind,
/// and the template reads the value as `{{option.<key>}}`.
#[derive(Deserialize, Clone, Debug)]
pub struct OptionSpec {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: OptionKind,
    #[serde(default)]
    pub default: Option<toml::Value>,
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub help: String,
}

impl OptionSpec {
    pub fn default_value(&self) -> String {
        match &self.default {
            Some(toml::Value::String(s)) => s.clone(),
            Some(toml::Value::Boolean(b)) => b.to_string(),
            Some(other) => other.to_string(),
            None => match self.kind {
                OptionKind::Toggle => "false".into(),
                OptionKind::Choice => self.choices.first().cloned().unwrap_or_default(),
                _ => String::new(),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Package {
    /// The folder name; how the settings file refers to it.
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub template: String,
}

impl Package {
    pub fn load(id: &str) -> Result<Package, String> {
        let dir = paths::widgets_dir().join(id);
        let manifest_text =
            std::fs::read_to_string(dir.join("widget.toml")).map_err(|e| format!("widget.toml: {e}"))?;
        let mut manifest: Manifest =
            toml::from_str(&manifest_text).map_err(|e| format!("widget.toml: {}", e.message()))?;
        let svg_path = dir.join("widget.svg");
        let size = std::fs::metadata(&svg_path).map_err(|e| format!("widget.svg: {e}"))?.len();
        if size > MAX_TEMPLATE_BYTES {
            return Err(format!("widget.svg is {} KB; the limit is {} KB", size / 1024, MAX_TEMPLATE_BYTES / 1024));
        }
        let template = std::fs::read_to_string(&svg_path).map_err(|e| format!("widget.svg: {e}"))?;
        let m = &mut manifest.widget;
        if m.name.is_empty() {
            m.name = id.to_string();
        }
        m.size = [m.size[0].clamp(40.0, 2000.0), m.size[1].clamp(40.0, 2000.0)];
        m.refresh = m.refresh.clamp(0.5, 3600.0);
        Ok(Package { id: id.to_string(), dir, manifest, template })
    }

    /// `option.<key>` values: the user's choices over the manifest's defaults.
    pub fn option_values(&self, entry: Option<&WidgetEntry>, out: &mut Values) {
        for spec in &self.manifest.options {
            let value = entry.and_then(|e| e.options.get(&spec.key)).cloned().unwrap_or_else(|| spec.default_value());
            out.insert(format!("option.{}", spec.key), crate::template::escape(&value));
        }
    }
}

/// Every installed widget that loads, by name. Broken ones are returned separately with the reason.
pub fn discover() -> (Vec<Package>, Vec<(String, String)>) {
    let mut ok = Vec::new();
    let mut broken = Vec::new();
    for entry in std::fs::read_dir(paths::widgets_dir()).into_iter().flatten().flatten() {
        if !entry.path().join("widget.toml").is_file() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        match Package::load(&id) {
            Ok(p) => ok.push(p),
            Err(e) => broken.push((id, e)),
        }
    }
    ok.sort_by_key(|p| p.manifest.widget.name.to_lowercase());
    (ok, broken)
}

/// Make a starter widget the user can edit, and return its folder.
pub fn scaffold(name: &str) -> std::io::Result<PathBuf> {
    let id: String = name
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let id = if id.is_empty() { "my-widget".to_string() } else { id };
    let dir = paths::widgets_dir().join(&id);
    if dir.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("{} already exists", dir.display()),
        ));
    }
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("widget.toml"), STARTER_MANIFEST.replace("{name}", &name.replace('"', "'")))?;
    std::fs::write(dir.join("widget.svg"), STARTER_TEMPLATE)?;
    Ok(dir)
}

const STARTER_MANIFEST: &str = r#"[widget]
name = "{name}"
author = "you"
version = "1.0.0"
description = "What it shows."
size = [260, 120]
refresh = 1
providers = ["time"]

[style]
glass = true
radius = 24

[placement]
anchor = "top-left"
margin = [48, 48]

[[option]]
key = "show_date"
label = "Show the date"
type = "toggle"
default = true
"#;

const STARTER_TEMPLATE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="260" height="120" viewBox="0 0 260 120">
  <!-- Edit me! Every placeholder is listed in docs/widgets.md -->
  <text x="24" y="66" font-family="{{font.display}}" font-size="44" fill="{{color.ink}}">{{time.hm}}</text>
  {{#if option.show_date}}
  <text x="26" y="94" font-family="{{font.ui}}" font-weight="800" font-size="13" fill="{{color.ink}}">{{date.long}}</text>
  {{/if}}
</svg>
"#;
