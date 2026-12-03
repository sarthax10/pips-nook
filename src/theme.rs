//! Themes: colours, fonts, dock style and icons, read from %APPDATA%\Windowsill\themes\<name>\theme.toml

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::paths;

pub type Rgb = (u8, u8, u8);

#[derive(Deserialize, Default)]
#[serde(default)]
struct Raw {
    colors: HashMap<String, String>,
    fonts: HashMap<String, String>,
    dock: DockStyleRaw,
}

#[derive(Deserialize)]
#[serde(default)]
struct DockStyleRaw { icon_size: f32, magnify: f32, radius: f32, glass_opacity: f32, blur: f32, outline: f32, stitch: bool }
impl Default for DockStyleRaw {
    fn default() -> Self { Self { icon_size: 52.0, magnify: 1.6, radius: 26.0, glass_opacity: 0.18, blur: 7.0, outline: 2.5, stitch: true } }
}

#[derive(Clone)]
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

pub struct Theme {
    pub dir: PathBuf,
    pub style: Style,
    pub icon_size: f32,
    pub magnify: f32,
    pub radius: f32,
    /// placeholders every template can use: color.ink, font.ui, ...
    pub vars: HashMap<String, String>,
    pub font_files: Vec<PathBuf>,
    app_icons: HashMap<String, String>,
}

fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 { return None; }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

impl Theme {
    /// Load a theme by folder name, falling back to the built-in "cozy".
    pub fn load(name: &str) -> Theme {
        let try_load = |n: &str| -> Option<Theme> {
            let dir = paths::themes_dir().join(n);
            let raw: Raw = toml::from_str(&std::fs::read_to_string(dir.join("theme.toml")).ok()?).ok()?;
            Some(Theme::from_raw(raw, dir))
        };
        try_load(name).or_else(|| try_load("cozy")).unwrap_or_else(|| Theme::from_raw(Raw::default(), paths::themes_dir().join("cozy")))
    }

    fn from_raw(raw: Raw, dir: PathBuf) -> Theme {
        let c = |k: &str, d: Rgb| raw.colors.get(k).and_then(|s| hex(s)).unwrap_or(d);
        let style = Style {
            ink: c("ink", (0x33, 0x26, 0x1E)),
            cream: c("cream", (0xFB, 0xF3, 0xE2)),
            accent: c("accent", (0xD9, 0xA4, 0x41)),
            glass: c("glass", (0xF6, 0xEB, 0xD6)),
            glass_opacity: raw.dock.glass_opacity.clamp(0.0, 1.0),
            blur: raw.dock.blur.clamp(0.0, 30.0),
            outline: raw.dock.outline.clamp(0.0, 8.0),
            stitch: raw.dock.stitch,
        };
        let mut vars = HashMap::new();
        for (k, v) in [("ink", style.ink), ("cream", style.cream), ("accent", style.accent), ("glass", style.glass)] {
            vars.insert(format!("color.{k}"), format!("#{:02X}{:02X}{:02X}", v.0, v.1, v.2));
        }
        for (k, v) in &raw.colors { vars.entry(format!("color.{k}")).or_insert_with(|| v.clone()); }
        vars.insert("font.display".into(), raw.fonts.get("display").cloned().unwrap_or("Patrick Hand".into()));
        vars.insert("font.ui".into(), raw.fonts.get("ui").cloned().unwrap_or("Nunito".into()));

        let font_files = std::fs::read_dir(dir.join("fonts")).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(), Some("ttf" | "otf"))).collect();

        // app icons: apps/<program>.svg, keyed by lower-case program name without .exe
        let mut app_icons = HashMap::new();
        for e in std::fs::read_dir(dir.join("apps")).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("svg")).unwrap_or(false) {
                if let (Some(stem), Ok(svg)) = (p.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&p)) {
                    app_icons.insert(stem.to_lowercase(), svg);
                }
            }
        }

        Theme {
            dir, style,
            icon_size: raw.dock.icon_size.clamp(24.0, 128.0),
            magnify: raw.dock.magnify.clamp(1.0, 2.5),
            radius: raw.dock.radius.clamp(0.0, 60.0),
            vars, font_files, app_icons,
        }
    }

    /// One of the theme's own icons (start, bin_empty, ...), with theme placeholders filled in.
    pub fn icon(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join("icons").join(format!("{name}.svg"))).ok().map(|s| fill(&s, &self.vars))
    }

    /// The theme's icon for a program, by its file name (Code.exe -> apps/code.svg).
    pub fn app_icon(&self, exe: &str) -> Option<&String> {
        let file = exe.rsplit(['\\', '/']).next().unwrap_or("");
        let stem = file.rsplit_once('.').map(|(s, _)| s).unwrap_or(file).to_lowercase();
        self.app_icons.get(&stem)
    }

}

/// Replace {{name}} placeholders. Unknown names become empty, so a typo can't break the SVG.
pub fn fill(template: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len() + 64);
    let mut rest = template;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        match after.find("}}") {
            Some(j) => {
                if let Some(v) = vars.get(after[..j].trim()) { out.push_str(v); }
                rest = &after[j + 2..];
            }
            None => { out.push_str(&rest[i..]); rest = ""; }
        }
    }
    out.push_str(rest);
    out
}
