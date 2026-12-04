//! Draws the pictures in the README from the real widgets, icons and themes in this repository, so
//! they never drift from what the app looks like.
//!
//! ```text
//! cargo run -p nook-core --example readme_art
//! ```
//!
//! Writes `assets/readme/*.png`. Values that change (time, CPU…) are fixed samples, so the pictures
//! only change when the artwork does.

use std::path::{Path, PathBuf};

use nook_core::config::{Config, DockSettings};
use nook_core::providers::{self, Context, ProviderSet};
use nook_core::render::SvgRenderer;
use nook_core::template::{self, escape};
use nook_core::theme::{Rgb, Theme, hex, mix, parse_hex};
use nook_core::{Values, widget};

/// Apps on the showcase dock, in order; the first three show a running dot.
const DOCK_APPS: &[&str] =
    &["explorer", "firefox", "code", "windowsterminal", "spotify", "discord", "obsidian", "figma", "steam"];
const THEMES: &[&str] = &["cozy", "midnight-cocoa", "inkwell", "matcha", "sakura", "frost"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: impl AsRef<Path>) -> String {
    let path = root().join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The inside of an SVG file, to nest it in a bigger picture.
fn inner(svg: &str) -> &str {
    let start = svg.find("<svg").and_then(|i| svg[i..].find('>').map(|j| i + j + 1)).unwrap_or(0);
    let end = svg.rfind("</svg>").unwrap_or(svg.len()).max(start);
    &svg[start..end]
}

/// A theme's colour and font values, read from this repo's `themes\<id>\theme.toml`.
struct Palette {
    name: String,
    vars: Values,
}

impl Palette {
    fn load(id: &str) -> Self {
        let doc: toml::Table = toml::from_str(&read(format!("themes/{id}/theme.toml"))).expect("theme.toml parses");
        let colors = doc.get("colors").and_then(|c| c.as_table()).cloned().unwrap_or_default();
        let get = |k: &str| colors.get(k).and_then(|v| v.as_str()).and_then(parse_hex);
        let (ink, cream, accent) = (get("ink").unwrap(), get("cream").unwrap(), get("accent").unwrap());
        let mut vars = Values::new();
        for (k, v) in &colors {
            if let Some(v) = v.as_str() {
                vars.insert(format!("color.{k}"), v.to_string());
            }
        }
        let derived: [(&str, Rgb); 3] =
            [("shade", mix(cream, ink, 0.12)), ("accent_dark", mix(accent, ink, 0.22)), ("leaf", (0x8E, 0xA4, 0x7A))];
        for (k, c) in derived {
            vars.entry(format!("color.{k}")).or_insert_with(|| hex(c));
        }
        vars.insert("font.display".into(), "Patrick Hand".into());
        vars.insert("font.ui".into(), "Nunito".into());
        let name = doc.get("name").and_then(|v| v.as_str()).unwrap_or(id).to_string();
        Self { name, vars }
    }

    fn color(&self, k: &str) -> &str {
        &self.vars[&format!("color.{k}")]
    }

    /// `path` is `<theme>/icons/<name>`; icons a theme doesn't have come from cozy, as in the app.
    fn icon(&self, path: &str) -> String {
        let inside = path.split_once('/').map_or(path, |(_, rest)| rest);
        let src = std::fs::read_to_string(root().join(format!("themes/{path}.svg")))
            .or_else(|_| std::fs::read_to_string(root().join(format!("themes/cozy/{inside}.svg"))))
            .unwrap_or_default();
        template::render(&src, &self.vars)
    }
}

/// Sample values for every provider, so the pictures don't depend on when they were drawn.
fn sample_values(theme: &Theme) -> Values {
    let config = Config::default();
    let ids = ["time", "calendar", "quote"].iter().map(|s| s.to_string()).collect();
    let mut v = theme.vars.clone();
    ProviderSet::new(&ids, &Context { config: &config, theme }).update(&mut v);
    let fixed = [
        ("time.hm", "9:41"),
        ("time.hm24", "09:41"),
        ("time.ampm", "AM"),
        ("time.seconds", "07"),
        ("time.hour_angle", "290.5"),
        ("time.minute_angle", "246"),
        ("time.greeting", "Good morning"),
        ("time.h", "9"),
        ("time.h24", "09"),
        ("time.mm", "41"),
        ("weather.ok", "true"),
        ("weather.city", "Lisbon"),
        ("weather.temp", "21°"),
        ("weather.desc", "Partly cloudy"),
        ("weather.hilo", "H 24°  L 15°"),
        ("weather.feels", "Feels like 20°"),
        ("weather.humidity", "62%"),
        ("weather.wind", "11 km/h"),
        ("media.ok", "true"),
        ("media.playing", "true"),
        ("media.title", "Rainy Window"),
        ("media.artist", "Lofi Garden"),
        ("media.app", "Spotify"),
        ("media.progress_frac", "0.420"),
        ("media.position", "1:24"),
        ("media.has_time", "true"),
        ("media.duration", "3:20"),
    ];
    for (k, val) in fixed {
        v.insert(k.to_string(), val.to_string());
    }
    for (k, p) in [("system.cpu", 23.0), ("system.memory", 58.0), ("system.battery_level", 84.0)] {
        let ring = 2.0 * std::f64::consts::PI * 30.0;
        v.insert(k.into(), format!("{p}"));
        v.insert(format!("{k}_frac"), format!("{:.3}", p / 100.0));
        v.insert(format!("{k}_ring"), format!("{:.1} {ring:.1}", ring * p / 100.0));
    }
    v.insert("system.battery".into(), "84%".into());
    v.insert("system.battery_frac".into(), "0.840".into());
    v.insert("weather.icon".into(), providers::weather_icon(2, true, &theme.style));
    for (n, (name, code, hi, lo)) in
        [("Sat", 0, 24, 15), ("Sun", 61, 19, 13), ("Mon", 3, 21, 14)].into_iter().enumerate()
    {
        let d = format!("weather.d{}", n + 1);
        v.insert(format!("{d}.name"), name.into());
        v.insert(format!("{d}.icon"), providers::weather_icon(code, true, &theme.style));
        v.insert(format!("{d}.hi"), format!("{hi}°"));
        v.insert(format!("{d}.lo"), format!("{lo}°"));
    }
    v
}

/// The frosted card a widget sits on, as SVG.
fn card(p: &Palette, x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let (ink, cream) = (p.color("ink"), p.color("cream"));
    format!(
        r#"<rect x="{x}" y="{}" width="{w}" height="{h}" rx="{r}" fill="{ink}" opacity=".16" filter="url(#soft)"/>
<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{cream}" fill-opacity=".8" stroke="{ink}" stroke-width="2.5"/>
<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{ink}" stroke-width="1.5" stroke-dasharray="5 4" opacity=".3"/>"#,
        y + 6.0,
        x + 5.0,
        y + 5.0,
        w - 10.0,
        h - 10.0,
        (r - 6.0).max(0.0)
    )
}

const DEFS: &str = r#"<defs><filter id="soft" x="-20%" y="-20%" width="140%" height="160%"><feGaussianBlur stdDeviation="9"/></filter></defs>"#;

/// A widget from `widgets\<id>` filled in with `values`, on its card, at (x, y).
fn placed_widget(p: &Palette, values: &Values, id: &str, x: f32, y: f32) -> String {
    let manifest: widget::Manifest = toml::from_str(&read(format!("widgets/{id}/widget.toml"))).expect("manifest");
    let mut v = values.clone();
    for spec in &manifest.options {
        v.insert(format!("option.{}", spec.key), escape(&spec.default_value()));
    }
    let svg = template::render(&read(format!("widgets/{id}/widget.svg")), &v);
    let [w, h] = manifest.widget.size;
    let mut out = String::new();
    if manifest.style.glass {
        out.push_str(&card(p, x, y, w, h, manifest.style.radius));
    }
    out.push_str(&format!(
        r#"<svg x="{x}" y="{y}" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
        inner(&svg)
    ));
    out
}

/// A dock of `apps` centred at `cx`, its bottom edge at `bottom`.
fn dock(p: &Palette, values: &Values, apps: &[&str], cx: f32, bottom: f32, size: f32) -> String {
    let gap = 8.0;
    let sep = 18.0;
    let n = apps.len() as f32 + 3.0;
    let w = n * (size + gap) - gap + 2.0 * sep + 36.0;
    let h = size + 30.0;
    let (x0, y0) = (cx - w / 2.0, bottom - h);
    let ink = p.color("ink").to_string();
    let mut out = card(p, x0, y0, w, h, 26.0);
    let mut x = x0 + 18.0;
    let icon = |svg: &str, running: bool, out: &mut String, x: &mut f32| {
        out.push_str(&format!(
            r#"<svg x="{x}" y="{}" width="{size}" height="{size}" viewBox="0 0 64 64">{}</svg>"#,
            y0 + 11.0,
            inner(svg)
        ));
        if running {
            out.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="3.2" fill="{ink}" opacity=".75"/>"#,
                *x + size / 2.0,
                y0 + h - 8.0
            ));
        }
        *x += size + gap;
    };
    let separator = |out: &mut String, x: &mut f32| {
        out.push_str(&format!(
            r#"<path d="M{0} {1} L{0} {2}" stroke="{ink}" stroke-width="2" stroke-dasharray="5 4" opacity=".4"/>"#,
            *x + sep / 2.0 - gap / 2.0,
            y0 + 14.0,
            y0 + h - 14.0
        ));
        *x += sep;
    };
    icon(&p.icon("cozy/icons/start"), false, &mut out, &mut x);
    separator(&mut out, &mut x);
    for (i, app) in apps.iter().enumerate() {
        icon(&p.icon(&format!("cozy/apps/{app}")), i < 3, &mut out, &mut x);
    }
    separator(&mut out, &mut x);
    icon(&p.icon("cozy/icons/quick"), false, &mut out, &mut x);
    let mut clock = p.vars.clone();
    clock.extend(
        values
            .iter()
            .filter(|(k, _)| k.starts_with("time.") || k.starts_with("date."))
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    icon(&template::render(&read("themes/cozy/icons/clock.svg"), &clock), false, &mut out, &mut x);
    out
}

fn banner(p: &Palette) -> String {
    let (ink, cream, accent, leaf) = (p.color("ink"), p.color("cream"), p.color("accent"), p.color("leaf"));
    let logo = inner(&read("assets/brand/pips-nook.svg")).to_string();
    let mut dots = String::new();
    for (i, id) in THEMES.iter().enumerate() {
        let t = Palette::load(id);
        let x = 470.0 + i as f32 * 34.0;
        dots.push_str(&format!(
            r#"<circle cx="{x}" cy="282" r="11" fill="{}" stroke="{ink}" stroke-width="2.5"/>"#,
            t.color("accent")
        ));
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="360" viewBox="0 0 1280 360">{DEFS}
<rect x="10" y="10" width="1260" height="340" rx="40" fill="{cream}" stroke="{ink}" stroke-width="4"/>
<rect x="22" y="22" width="1236" height="316" rx="30" fill="none" stroke="{ink}" stroke-width="2" stroke-dasharray="9 7" opacity=".3"/>
<path d="M10 290 Q 240 250 470 300 T 940 286 T 1270 270 L1270 310 A40 40 0 0 1 1230 350 L50 350 A40 40 0 0 1 10 310 Z" fill="{leaf}" opacity=".22"/>
<g transform="translate(120 60) scale(3.6)">{logo}</g>
<text x="466" y="160" font-family="Patrick Hand" font-size="104" fill="{ink}">Pip's Nook</text>
<text x="470" y="238" font-family="Nunito" font-weight="800" font-size="26" fill="{ink}" opacity=".72">A cozy, open customization ecosystem for Windows</text>
{dots}
<text x="690" y="290" font-family="Nunito" font-weight="800" font-size="20" fill="{ink}" opacity=".5">dock · widgets · themes · icons · cursors</text>
<g fill="{accent}" stroke="{ink}" stroke-width="2.5" stroke-linejoin="round">
  <path d="M1130 86 l7 15 16 2 -12 11 3 16 -14 -8 -14 8 3 -16 -12 -11 16 -2 z"/>
  <path d="M1196 150 l4 9 10 1 -7 7 2 10 -9 -5 -9 5 2 -10 -7 -7 10 -1 z" transform="translate(-10 0)"/>
</g>
<circle cx="1080" cy="160" r="5" fill="{ink}" opacity=".35"/><circle cx="1215" cy="226" r="4" fill="{ink}" opacity=".3"/>
</svg>"#
    )
}

/// A wallpaper-ish backdrop of soft hills.
fn hills(w: f32, h: f32, p: &Palette) -> String {
    let (ink, accent, leaf) = (p.color("ink"), p.color("accent"), p.color("leaf"));
    format!(
        r##"<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#F4D8B4"/><stop offset=".7" stop-color="#F9E9D2"/></linearGradient>
<rect width="{w}" height="{h}" fill="url(#sky)"/>
<circle cx="{}" cy="{}" r="110" fill="{accent}" opacity=".5"/>
<path d="M0 {} Q {} {} {} {} T {w} {} L{w} {h} L0 {h} Z" fill="{leaf}" opacity=".55"/>
<path d="M0 {} Q {} {} {} {} T {w} {} L{w} {h} L0 {h} Z" fill="{leaf}" opacity=".85"/>
<path d="M0 {} Q {} {} {} {} T {w} {} L{w} {h} L0 {h} Z" fill="{ink}" opacity=".18"/>"##,
        w * 0.8,
        h * 0.52,
        h * 0.62,
        w * 0.2,
        h * 0.5,
        w * 0.45,
        h * 0.6,
        h * 0.55,
        h * 0.72,
        w * 0.3,
        h * 0.64,
        w * 0.6,
        h * 0.74,
        h * 0.7,
        h * 0.86,
        w * 0.25,
        h * 0.8,
        w * 0.5,
        h * 0.88,
        h * 0.84,
    )
}

fn showcase(p: &Palette, values: &Values) -> String {
    let (w, h) = (1600.0, 900.0);
    let mut body = hills(w, h, p);
    for (id, x, y) in [
        ("centerpiece", 470.0, 150.0),
        ("calendar", 48.0, 48.0),
        ("rings", 48.0, 340.0),
        ("now-playing", 1192.0, 48.0),
        ("quote", 1192.0, 240.0),
    ] {
        if root().join(format!("widgets/{id}")).is_dir() {
            body.push_str(&placed_widget(p, values, id, x, y));
        }
    }
    body.push_str(&dock(p, values, DOCK_APPS, w / 2.0, h - 22.0, 56.0));
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{DEFS}{body}</svg>"#
    )
}

fn themes_strip() -> String {
    let (cw, ch, gap) = (236.0, 210.0, 20.0);
    let w = THEMES.len() as f32 * (cw + gap) - gap + 20.0;
    let mut body = String::new();
    for (i, id) in THEMES.iter().enumerate() {
        let p = Palette::load(id);
        let (x, y) = (10.0 + i as f32 * (cw + gap), 10.0);
        let (ink, cream) = (p.color("ink").to_string(), p.color("cream").to_string());
        body.push_str(&format!(
            r#"<rect x="{x}" y="{y}" width="{cw}" height="{ch}" rx="28" fill="{cream}" stroke="{ink}" stroke-width="3"/>
<rect x="{}" y="{}" width="{}" height="{}" rx="22" fill="none" stroke="{ink}" stroke-width="1.5" stroke-dasharray="5 4" opacity=".3"/>
<text x="{}" y="{}" text-anchor="middle" font-family="Patrick Hand" font-size="34" fill="{ink}">{}</text>"#,
            x + 6.0,
            y + 6.0,
            cw - 12.0,
            ch - 12.0,
            x + cw / 2.0,
            y + 52.0,
            escape(&p.name)
        ));
        for (j, icon) in ["icons/start", "apps/explorer", "apps/code", "apps/spotify"].iter().enumerate() {
            body.push_str(&format!(
                r#"<svg x="{}" y="{}" width="46" height="46" viewBox="0 0 64 64">{}</svg>"#,
                x + 18.0 + j as f32 * 51.0,
                y + 76.0,
                inner(&p.icon(&format!("{id}/{icon}")))
            ));
        }
        for (j, k) in ["ink", "accent", "leaf", "glass"].iter().enumerate() {
            body.push_str(&format!(
                r#"<circle cx="{}" cy="{}" r="11" fill="{}" stroke="{ink}" stroke-width="2"/>"#,
                x + cw / 2.0 - 54.0 + j as f32 * 36.0,
                y + 166.0,
                p.color(k)
            ));
        }
    }
    let h = ch + 20.0;
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>"#)
}

fn widget_gallery(p: &Palette, values: &Values) -> String {
    let ids = [
        "centerpiece",
        "now-playing",
        "clock-weather",
        "calendar",
        "rings",
        "system",
        "greeting",
        "quote",
        "sticky-note",
    ];
    let mut x = 10.0;
    let mut y = 10.0;
    let mut row_h: f32 = 0.0;
    let max_w = 1500.0;
    let mut body = String::new();
    for id in ids {
        if !root().join(format!("widgets/{id}")).is_dir() {
            continue;
        }
        let manifest: widget::Manifest = toml::from_str(&read(format!("widgets/{id}/widget.toml"))).expect("manifest");
        let [w, h] = manifest.widget.size;
        if x + w > max_w {
            x = 10.0;
            y += row_h + 28.0;
            row_h = 0.0;
        }
        body.push_str(&placed_widget(p, values, id, x, y));
        x += w + 28.0;
        row_h = row_h.max(h);
    }
    let h = y + row_h + 20.0;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{max_w}" height="{h}" viewBox="0 0 {max_w} {h}">{DEFS}{body}</svg>"#
    )
}

/// Every app icon in the cozy theme, in a grid.
fn icon_sheet(p: &Palette) -> String {
    let mut names: Vec<String> = std::fs::read_dir(root().join("themes/cozy/apps"))
        .expect("apps folder")
        .flatten()
        .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()))
        .collect();
    names.sort();
    // aliases share a drawing; show each drawing once
    let mut seen = std::collections::HashSet::new();
    let icons: Vec<String> = ["icons/start", "icons/downloads", "icons/bin_full", "icons/quick"]
        .iter()
        .map(|i| p.icon(&format!("cozy/{i}")))
        .chain(names.iter().map(|n| p.icon(&format!("cozy/apps/{n}"))))
        .filter(|svg| seen.insert(svg.clone()))
        .collect();
    let (cell, cols) = (76.0, 12);
    let rows = icons.len().div_ceil(cols);
    let (w, h) = (cols as f32 * cell + 16.0, rows as f32 * cell + 16.0);
    let mut body = String::new();
    for (i, svg) in icons.iter().enumerate() {
        let (x, y) = (8.0 + (i % cols) as f32 * cell + 6.0, 8.0 + (i / cols) as f32 * cell + 6.0);
        body.push_str(&format!(
            r#"<svg x="{x}" y="{y}" width="64" height="64" viewBox="0 0 64 64">{}</svg>"#,
            inner(svg)
        ));
    }
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>"#)
}

fn main() {
    let theme = Theme::load("cozy", &DockSettings::default());
    let renderer = SvgRenderer::new(&theme);
    let cozy = Palette::load("cozy");
    let values = {
        let mut v = sample_values(&theme);
        v.extend(cozy.vars.clone());
        v
    };
    let out = root().join("assets/readme");
    std::fs::create_dir_all(&out).expect("create assets/readme");
    let pictures = [
        ("banner", banner(&cozy), 1.5),
        ("showcase", showcase(&cozy, &values), 1.0),
        ("themes", themes_strip(), 1.0),
        ("widgets", widget_gallery(&cozy, &values), 1.0),
        ("icons", icon_sheet(&cozy), 1.0),
    ];
    for (name, svg, scale) in pictures {
        let pixmap = renderer.scaled(&svg, scale).unwrap_or_else(|| panic!("{name}.svg doesn't parse"));
        let path = out.join(format!("{name}.png"));
        std::fs::write(&path, pixmap.encode_png().expect("PNG encoding")).expect("write PNG");
        println!("{}", path.display());
    }
}
