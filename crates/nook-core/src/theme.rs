//! Themes: colours, fonts, dock style and icons, read from `themes\<id>\theme.toml`.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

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
}

/// What the settings app shows in the theme list.
#[derive(Clone, Debug)]
pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub swatches: [Rgb; 4],
    pub has_cursors: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Manifest {
    name: String,
    author: String,
    description: String,
    colors: HashMap<String, String>,
    fonts: HashMap<String, String>,
    dock: DockManifest,
}

#[derive(Deserialize)]
#[serde(default)]
struct DockManifest {
    icon_size: f32,
    magnify: f32,
    radius: f32,
    glass_opacity: f32,
    blur: f32,
    outline: f32,
    stitch: bool,
}

impl Default for DockManifest {
    fn default() -> Self {
        Self { icon_size: 52.0, magnify: 1.6, radius: 26.0, glass_opacity: 0.18, blur: 7.0, outline: 2.5, stitch: true }
    }
}

/// The built-in theme other themes borrow icons from.
const FALLBACK: &str = "cozy";

const INK: Rgb = (0x33, 0x26, 0x1E);
const CREAM: Rgb = (0xFB, 0xF3, 0xE2);
const ACCENT: Rgb = (0xD9, 0xA4, 0x41);
const GLASS: Rgb = (0xF6, 0xEB, 0xD6);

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

fn read_manifest(id: &str) -> Option<Manifest> {
    let text = std::fs::read_to_string(paths::themes_dir().join(id).join("theme.toml")).ok()?;
    toml::from_str(&text).ok()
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
            let c = |k: &str, d: Rgb| m.colors.get(k).and_then(|s| parse_hex(s)).unwrap_or(d);
            Some(ThemeInfo {
                name: if m.name.is_empty() { id.clone() } else { m.name.clone() },
                author: m.author.clone(),
                description: m.description.clone(),
                swatches: [c("ink", INK), c("cream", CREAM), c("accent", ACCENT), c("glass", GLASS)],
                has_cursors: e.path().join("cursors").join("Arrow.cur").is_file(),
                id,
            })
        })
        .collect();
    out.sort_by_key(|t| t.name.to_lowercase());
    out
}

impl Theme {
    /// Load a theme, falling back to the built-in "cozy", and apply the user's dock overrides.
    pub fn load(id: &str, overrides: &DockSettings) -> Theme {
        let (id, manifest) = match read_manifest(id) {
            Some(m) => (id.to_string(), m),
            None => (FALLBACK.to_string(), read_manifest(FALLBACK).unwrap_or_default()),
        };
        let dir = paths::themes_dir().join(&id);
        let c = |k: &str, d: Rgb| manifest.colors.get(k).and_then(|s| parse_hex(s)).unwrap_or(d);
        let d = &manifest.dock;
        let style = Style {
            ink: c("ink", INK),
            cream: c("cream", CREAM),
            accent: c("accent", ACCENT),
            glass: c("glass", GLASS),
            glass_opacity: overrides.glass_opacity.unwrap_or(d.glass_opacity).clamp(0.0, 1.0),
            blur: overrides.blur.unwrap_or(d.blur).clamp(0.0, 30.0),
            outline: d.outline.clamp(0.0, 8.0),
            stitch: d.stitch,
        };
        let dock = DockStyle {
            icon_size: overrides.icon_size.unwrap_or(d.icon_size).clamp(24.0, 128.0),
            magnify: overrides.magnify.unwrap_or(d.magnify).clamp(1.0, 2.5),
            radius: d.radius.clamp(0.0, 60.0),
        };

        let mut vars = Values::new();
        for (k, v) in &manifest.colors {
            vars.insert(format!("color.{k}"), v.clone());
        }
        for (k, v) in [("ink", style.ink), ("cream", style.cream), ("accent", style.accent), ("glass", style.glass)] {
            vars.insert(format!("color.{k}"), hex(v));
        }
        // colours every theme gets, derived when the theme doesn't set them
        let derived = [
            ("shade", mix(style.cream, style.ink, 0.12)),
            ("accent_dark", mix(style.accent, style.ink, 0.22)),
            ("leaf", (0x8E, 0xA4, 0x7A)),
        ];
        for (name, colour) in derived {
            vars.entry(format!("color.{name}")).or_insert_with(|| hex(colour));
        }
        vars.insert(
            "font.display".into(),
            manifest.fonts.get("display").cloned().unwrap_or_else(|| "Patrick Hand".into()),
        );
        vars.insert("font.ui".into(), manifest.fonts.get("ui").cloned().unwrap_or_else(|| "Nunito".into()));

        Theme {
            font_files: files_with_ext(&dir.join("fonts"), &["ttf", "otf"]),
            app_icons: {
                // a theme only needs the app icons it wants to change; the rest come from cozy
                let mut icons = load_app_icons(&paths::themes_dir().join(FALLBACK).join("apps"));
                icons.extend(load_app_icons(&dir.join("apps")));
                // app icons may use the theme's colours too
                icons.values_mut().for_each(|svg| *svg = crate::template::render(svg, &vars));
                icons
            },
            id,
            dir,
            style,
            dock,
            vars,
        }
    }

    /// A raw icon file from `icons\` (not filled in, for templates like the clock).
    /// Icons the theme doesn't have come from cozy, drawn in this theme's colours.
    pub fn icon_source(&self, name: &str) -> Option<String> {
        let file = format!("{name}.svg");
        std::fs::read_to_string(self.dir.join("icons").join(&file))
            .or_else(|_| std::fs::read_to_string(paths::themes_dir().join(FALLBACK).join("icons").join(&file)))
            .ok()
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
