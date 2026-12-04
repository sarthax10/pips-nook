//! Themes: colours, fonts, dock style and icons, read from `themes\<id>\theme.toml`.
//!
//! Themes are layered. A theme `extends` another (cozy by default) and only says what it changes;
//! it can also borrow whole parts (dock icons, app icons, cursors) from any other theme.

use std::collections::{BTreeMap, HashMap};
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::DockSettings;
use crate::{Values, paths};

pub type Rgb = (u8, u8, u8);

/// Colours and glass settings everything on screen is drawn with.
#[derive(Clone, Debug)]
pub struct Style {
    pub ink: Rgb,
    pub cream: Rgb,
    pub accent: Rgb,
    pub glass: Rgb,
    pub glass_opacity: f32,
    pub blur: f32,
    pub outline: f32,
    pub stitch: bool,
}

#[derive(Clone, Debug)]
pub struct DockStyle {
    pub icon_size: f32,
    pub magnify: f32,
    pub radius: f32,
}

pub struct Theme {
    pub id: String,
    pub dir: PathBuf,
    pub style: Style,
    pub dock: DockStyle,
    /// `color.*` and `font.*`, available to every template.
    pub vars: Values,
    pub font_files: Vec<PathBuf>,
    app_icons: HashMap<String, String>,
    icon_dirs: Vec<PathBuf>,
}

/// What the settings app shows in the theme list.
#[derive(Clone, Debug)]
pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub swatches: [Rgb; 4],
    /// Has its own cursor pack (not just one it inherits).
    pub has_cursors: bool,
    /// Ships with Pip's Nook (updated with new versions, so customise a copy instead).
    pub built_in: bool,
    /// The theme this one builds on.
    pub extends: String,
}

/// `theme.toml`. Everything is optional: whatever a theme leaves out comes from the theme it
/// `extends` (cozy unless it says otherwise), so a theme can be as small as one colour.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Manifest {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The theme to start from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, String>,
    pub dock: DockManifest,
    /// Whole parts borrowed from other themes, by theme id.
    pub parts: Parts,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct DockManifest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magnify: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glass_opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stitch: Option<bool>,
}

/// Mix and match: take the dock icons, app icons or cursors of another theme wholesale.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Parts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icons: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apps: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursors: Option<String>,
}

/// The theme everything falls back to.
pub const FALLBACK: &str = "cozy";
/// Themes that ship with Pip's Nook.
pub const BUILT_IN: &[&str] = &["cozy", "midnight-cocoa", "inkwell", "matcha", "sakura", "frost"];
/// How deep `extends` may go (and a guard against loops).
const MAX_LINEAGE: usize = 8;

const INK: Rgb = (0x33, 0x26, 0x1E);
const CREAM: Rgb = (0xFB, 0xF3, 0xE2);
const ACCENT: Rgb = (0xD9, 0xA4, 0x41);
const GLASS: Rgb = (0xF6, 0xEB, 0xD6);
const LEAF: Rgb = (0x8E, 0xA4, 0x7A);
const DOCK_DEFAULTS: (f32, f32, f32, f32, f32, f32, bool) = (52.0, 1.6, 26.0, 0.18, 7.0, 2.5, true);

pub fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// `a` moved `t` of the way towards `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2)
}

pub fn read_manifest(id: &str) -> Option<Manifest> {
    let text = std::fs::read_to_string(paths::themes_dir().join(id).join("theme.toml")).ok()?;
    toml::from_str(&text).ok()
}

pub fn write_manifest(id: &str, manifest: &Manifest) -> io::Result<()> {
    let dir = paths::themes_dir().join(id);
    std::fs::create_dir_all(&dir)?;
    let body = toml::to_string(manifest).map_err(io::Error::other)?;
    std::fs::write(dir.join("theme.toml"), body)
}

/// This theme and the themes it builds on, nearest first, always ending with cozy.
pub fn lineage(id: &str) -> Vec<(String, Manifest)> {
    let mut out: Vec<(String, Manifest)> = Vec::new();
    let mut next = Some(id.to_string());
    while let Some(id) = next.take() {
        if out.len() >= MAX_LINEAGE || out.iter().any(|(seen, _)| *seen == id) {
            break;
        }
        let Some(manifest) = read_manifest(&id) else { break };
        next = manifest.extends.clone().filter(|e| !e.is_empty()).or_else(|| (id != FALLBACK).then(|| FALLBACK.into()));
        out.push((id, manifest));
    }
    if !out.iter().any(|(id, _)| id == FALLBACK) {
        out.push((FALLBACK.into(), read_manifest(FALLBACK).unwrap_or_default()));
    }
    out
}

/// The nearest value along a lineage.
fn nearest<T: Clone>(lineage: &[(String, Manifest)], get: impl Fn(&Manifest) -> Option<T>) -> Option<T> {
    lineage.iter().find_map(|(_, m)| get(m))
}

fn colour(lineage: &[(String, Manifest)], key: &str, default: Rgb) -> Rgb {
    nearest(lineage, |m| m.colors.get(key).and_then(|c| parse_hex(c))).unwrap_or(default)
}

/// Where a theme's cursors come from: its own, a theme it borrows them from, or one it extends.
pub fn cursor_dir(id: &str) -> Option<PathBuf> {
    let lineage = lineage(id);
    let has = |id: &str| {
        let dir = paths::themes_dir().join(id).join("cursors");
        dir.join("Arrow.cur").is_file().then_some(dir)
    };
    has(id)
        .or_else(|| nearest(&lineage, |m| m.parts.cursors.clone()).and_then(|t| has(&t)))
        .or_else(|| lineage.iter().skip(1).find_map(|(t, _)| has(t)))
}

/// Make a new theme that builds on `base`, starting with its colours so they can be changed.
/// Returns the new theme's folder name.
pub fn create(name: &str, base: &str) -> io::Result<String> {
    let slug: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        return Err(io::Error::other("give it a name"));
    }
    let mut id = slug.clone();
    let mut n = 2;
    while paths::themes_dir().join(&id).exists() {
        id = format!("{slug}-{n}");
        n += 1;
    }
    let base_lineage = lineage(base);
    let mut colors = BTreeMap::new();
    for key in ["ink", "cream", "accent", "glass", "leaf"] {
        let default = match key {
            "ink" => INK,
            "cream" => CREAM,
            "accent" => ACCENT,
            "glass" => GLASS,
            _ => LEAF,
        };
        colors.insert(key.to_string(), hex(colour(&base_lineage, key, default)));
    }
    let manifest = Manifest {
        name: name.trim().to_string(),
        author: "you".into(),
        description: String::new(),
        extends: Some(base.to_string()),
        colors,
        ..Manifest::default()
    };
    for sub in ["icons", "apps"] {
        std::fs::create_dir_all(paths::themes_dir().join(&id).join(sub))?;
    }
    write_manifest(&id, &manifest)?;
    Ok(id)
}

/// Every installed theme, by name.
pub fn list() -> Vec<ThemeInfo> {
    let mut out: Vec<ThemeInfo> = std::fs::read_dir(paths::themes_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().to_string();
            let m = read_manifest(&id)?;
            let lineage = lineage(&id);
            let c = |k: &str, d: Rgb| colour(&lineage, k, d);
            Some(ThemeInfo {
                name: if m.name.is_empty() { id.clone() } else { m.name.clone() },
                author: m.author.clone(),
                description: m.description.clone(),
                swatches: [c("ink", INK), c("cream", CREAM), c("accent", ACCENT), c("glass", GLASS)],
                has_cursors: e.path().join("cursors").join("Arrow.cur").is_file(),
                built_in: BUILT_IN.contains(&id.as_str()),
                extends: lineage.get(1).map(|(t, _)| t.clone()).unwrap_or_default(),
                id,
            })
        })
        .collect();
    out.sort_by_key(|t| (!t.built_in, t.name.to_lowercase()));
    out
}

impl Theme {
    /// Load a theme with everything it inherits, and apply the user's dock overrides.
    pub fn load(id: &str, overrides: &DockSettings) -> Theme {
        let id = if read_manifest(id).is_some() { id.to_string() } else { FALLBACK.to_string() };
        let lineage = lineage(&id);
        let dir = paths::themes_dir().join(&id);
        let c = |k: &str, d: Rgb| colour(&lineage, k, d);
        let (icon_size, magnify, radius, glass_opacity, blur, outline, stitch) = DOCK_DEFAULTS;
        let d = |get: fn(&DockManifest) -> Option<f32>, default: f32| {
            nearest(&lineage, |m| get(&m.dock)).unwrap_or(default)
        };
        let style = Style {
            ink: c("ink", INK),
            cream: c("cream", CREAM),
            accent: c("accent", ACCENT),
            glass: c("glass", GLASS),
            glass_opacity: overrides.glass_opacity.unwrap_or(d(|m| m.glass_opacity, glass_opacity)).clamp(0.0, 1.0),
            blur: overrides.blur.unwrap_or(d(|m| m.blur, blur)).clamp(0.0, 30.0),
            outline: d(|m| m.outline, outline).clamp(0.0, 8.0),
            stitch: nearest(&lineage, |m| m.dock.stitch).unwrap_or(stitch),
        };
        let dock = DockStyle {
            icon_size: overrides.icon_size.unwrap_or(d(|m| m.icon_size, icon_size)).clamp(24.0, 128.0),
            magnify: overrides.magnify.unwrap_or(d(|m| m.magnify, magnify)).clamp(1.0, 2.5),
            radius: d(|m| m.radius, radius).clamp(0.0, 60.0),
        };

        let mut vars = Values::new();
        // extra colours, nearest theme winning
        for (_, m) in lineage.iter().rev() {
            for (k, v) in &m.colors {
                vars.insert(format!("color.{k}"), v.clone());
            }
        }
        for (k, v) in [("ink", style.ink), ("cream", style.cream), ("accent", style.accent), ("glass", style.glass)] {
            vars.insert(format!("color.{k}"), hex(v));
        }
        // colours every theme gets, derived when no theme in the lineage sets them
        let derived = [
            ("shade", mix(style.cream, style.ink, 0.12)),
            ("accent_dark", mix(style.accent, style.ink, 0.22)),
            ("leaf", LEAF),
        ];
        for (name, colour) in derived {
            vars.entry(format!("color.{name}")).or_insert_with(|| hex(colour));
        }
        let font =
            |k: &str, default: &str| nearest(&lineage, |m| m.fonts.get(k).cloned()).unwrap_or_else(|| default.into());
        vars.insert("font.display".into(), font("display", "Patrick Hand"));
        vars.insert("font.ui".into(), font("ui", "Nunito"));

        let parts = Parts {
            icons: nearest(&lineage, |m| m.parts.icons.clone()),
            apps: nearest(&lineage, |m| m.parts.apps.clone()),
            cursors: None,
        };
        let theme_dir = |t: &str| paths::themes_dir().join(t);
        // where dock icons are looked for, most important first
        let mut icon_dirs = vec![dir.join("icons")];
        icon_dirs.extend(parts.icons.as_deref().map(|t| theme_dir(t).join("icons")));
        icon_dirs.extend(lineage.iter().skip(1).map(|(t, _)| theme_dir(t).join("icons")));

        let mut app_icons = HashMap::new();
        for (t, _) in lineage.iter().skip(1).rev() {
            app_icons.extend(load_app_icons(&theme_dir(t).join("apps")));
        }
        if let Some(t) = &parts.apps {
            app_icons.extend(load_app_icons(&theme_dir(t).join("apps")));
        }
        app_icons.extend(load_app_icons(&dir.join("apps")));
        // app icons may use the theme's colours too
        app_icons.values_mut().for_each(|svg| *svg = crate::template::render(svg, &vars));

        Theme {
            font_files: lineage
                .iter()
                .flat_map(|(t, _)| files_with_ext(&theme_dir(t).join("fonts"), &["ttf", "otf"]))
                .collect(),
            app_icons,
            icon_dirs,
            id,
            dir,
            style,
            dock,
            vars,
        }
    }

    /// A raw icon file (not filled in, for templates like the clock), from this theme, a theme it
    /// borrows icons from, or one it builds on, drawn in this theme's colours either way.
    pub fn icon_source(&self, name: &str) -> Option<String> {
        let file = format!("{name}.svg");
        self.icon_dirs.iter().find_map(|d| std::fs::read_to_string(d.join(&file)).ok())
    }

    /// An icon from `icons\` with the theme's colours and fonts filled in.
    pub fn icon(&self, name: &str) -> Option<String> {
        self.icon_source(name).map(|s| crate::template::render(&s, &self.vars))
    }

    /// The theme's icon for a program, by its file name (`Code.exe` → `apps\code.svg`).
    pub fn app_icon(&self, exe: &str) -> Option<&String> {
        let file = exe.rsplit(['\\', '/']).next().unwrap_or("");
        let stem = file.rsplit_once('.').map_or(file, |(s, _)| s).to_lowercase();
        self.app_icons.get(&stem)
    }

    /// Font families the theme asks for (to know whether Windows' fonts must be loaded).
    pub fn font_families(&self) -> Vec<String> {
        ["font.ui", "font.display"].iter().filter_map(|k| self.vars.get(*k).cloned()).collect()
    }
}

fn files_with_ext(dir: &std::path::Path, exts: &[&str]) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x)))
        })
        .collect()
}

fn load_app_icons(dir: &std::path::Path) -> HashMap<String, String> {
    files_with_ext(dir, &["svg"])
        .into_iter()
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?.to_lowercase();
            Some((stem, std::fs::read_to_string(&p).ok()?))
        })
        .collect()
}
