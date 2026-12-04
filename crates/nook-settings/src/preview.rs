//! Pictures for the settings pages (widgets, mini docks for each theme), drawn with the same
//! renderer the shell uses, so what you see here is what lands on the desktop.

use std::collections::HashMap;

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use nook_core::config::{Config, DockSettings};
use nook_core::providers::{self, Context, ProviderSet};
use nook_core::render::SvgRenderer;
use nook_core::render::tiny_skia::Pixmap;
use nook_core::theme::{Theme, hex};
use nook_core::widget::Package;
use nook_core::{Values, template, template::escape};

/// Apps shown in mini dock previews (all have icons in the cozy theme).
const SAMPLE_APPS: [&str; 6] =
    ["explorer.exe", "firefox.exe", "code.exe", "spotify.exe", "discord.exe", "obsidian.exe"];

pub struct Previews {
    theme: Theme,
    svg: SvgRenderer,
    values: Values,
    live: ProviderSet,
    /// Rendered pictures, with the SVG they came from so they're only redrawn when it changes.
    textures: HashMap<String, (String, TextureHandle)>,
    /// Themes for mini docks, with the dock settings they were loaded for.
    other_themes: HashMap<String, (DockSettings, Theme)>,
    /// One renderer per theme (fonts are loaded once, not on every slider move).
    renderers: HashMap<String, SvgRenderer>,
}

fn to_texture(ctx: &egui::Context, name: &str, pixmap: &Pixmap) -> TextureHandle {
    let image = ColorImage::from_rgba_premultiplied([pixmap.width() as usize, pixmap.height() as usize], pixmap.data());
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

/// The inside of an SVG file, so it can be placed in a bigger picture with a nested `<svg>`.
fn inner_svg(svg: &str) -> &str {
    let start = svg.find("<svg").and_then(|i| svg[i..].find('>').map(|j| i + j + 1)).unwrap_or(0);
    let end = svg.rfind("</svg>").unwrap_or(svg.len()).max(start);
    &svg[start..end]
}

impl Previews {
    pub fn new(config: &Config) -> Self {
        let theme = Theme::load(&config.theme, &config.dock);
        let svg = SvgRenderer::new(&theme);
        // live values for everything that works offline; the weather is a sample, so opening
        // the settings never goes online
        let ids = ["time", "system", "calendar", "quote"].iter().map(|s| s.to_string()).collect();
        let live = ProviderSet::new(&ids, &Context { config, theme: &theme });
        let mut previews = Self {
            values: Values::new(),
            theme,
            svg,
            live,
            textures: HashMap::new(),
            other_themes: HashMap::new(),
            renderers: HashMap::new(),
        };
        previews.refresh_values(config);
        previews
    }

    /// A widget card's fill and outline in the current theme, so previews of dark themes stay
    /// readable (light text on a dark card, as on the desktop).
    pub fn card_colours(&self) -> (egui::Color32, egui::Color32) {
        let st = &self.theme.style;
        let fill = nook_core::theme::mix(st.cream, st.glass, 0.35);
        (crate::style::rgb(fill), crate::style::rgb(st.ink))
    }

    /// The live values previews are drawn with (time, system, calendar, quote, sample weather).
    pub fn values(&self) -> &Values {
        &self.values
    }

    pub fn refresh_values(&mut self, config: &Config) {
        let mut v = self.theme.vars.clone();
        self.live.update(&mut v);
        let city = config.location.city.trim();
        let f = config.location.fahrenheit;
        let samples = [
            ("ok", "true".to_string()),
            ("city", escape(if city.is_empty() { "Your city" } else { city })),
            ("temp", if f { "70°" } else { "21°" }.to_string()),
            ("desc", "Partly cloudy".to_string()),
            ("hilo", if f { "H 75°  L 59°" } else { "H 24°  L 15°" }.to_string()),
            ("icon", providers::weather_icon(2, true, &self.theme.style)),
        ];
        for (k, val) in samples {
            v.insert(format!("weather.{k}"), val);
        }
        self.values = v;
    }

    /// Return the cached texture for `key` if `source` hasn't changed, otherwise render it again.
    fn cached(
        &mut self,
        ctx: &egui::Context,
        key: String,
        source: String,
        render: impl FnOnce(&SvgRenderer, &str) -> Option<Pixmap>,
    ) -> Option<TextureHandle> {
        if let Some((rendered, texture)) = self.textures.get(&key) {
            if *rendered == source {
                return Some(texture.clone());
            }
        }
        let pixmap = render(&self.svg, &source)?;
        let texture = to_texture(ctx, &key, &pixmap);
        self.textures.insert(key, (source, texture.clone()));
        Some(texture)
    }

    /// A widget as it would look now.
    pub fn widget(
        &mut self,
        ctx: &egui::Context,
        package: &Package,
        config: &Config,
        scale: f32,
    ) -> Option<TextureHandle> {
        let mut values = self.values.clone();
        package.option_values(config.widget(&package.id), &mut values);
        let svg = template::render(&package.template, &values);
        self.cached(ctx, format!("widget-{}-{scale}", package.id), svg, |r, s| r.scaled(s, scale))
    }

    /// One of the current theme's icons, e.g. "start".
    pub fn theme_icon(&mut self, ctx: &egui::Context, name: &str, px: u32) -> Option<TextureHandle> {
        let svg = self.theme.icon(name)?;
        self.cached(ctx, format!("icon-{name}-{px}"), svg, |r, s| r.square(s, px))
    }

    /// A mini dock in `theme_id` with `dock` overrides (the Dock page passes its live sliders).
    pub fn dock(
        &mut self,
        ctx: &egui::Context,
        theme_id: &str,
        dock: &DockSettings,
        scale: f32,
    ) -> Option<TextureHandle> {
        let stale = self.other_themes.get(theme_id).is_none_or(|(loaded_for, ..)| loaded_for != dock);
        if stale {
            self.other_themes.insert(theme_id.to_string(), (dock.clone(), Theme::load(theme_id, dock)));
        }
        let (_, theme) = self.other_themes.get(theme_id)?;
        let doc = dock_svg(theme, &self.values);
        let renderer = self.renderers.entry(theme_id.to_string()).or_insert_with(|| SvgRenderer::new(theme));
        let key = format!("dock-{theme_id}-{scale}");
        if let Some((rendered, texture)) = self.textures.get(&key) {
            if *rendered == doc {
                return Some(texture.clone());
            }
        }
        let pixmap = renderer.scaled(&doc, scale)?;
        let texture = to_texture(ctx, &key, &pixmap);
        self.textures.insert(key, (doc, texture.clone()));
        Some(texture)
    }
}

/// A dock on a soft, blurred backdrop, as one SVG.
fn dock_svg(theme: &Theme, values: &Values) -> String {
    let st = &theme.style;
    let size = theme.dock.icon_size;
    let gap = 6.0;
    let separator_w = 14.0;
    let slots = SAMPLE_APPS.len() as f32 + 4.0;
    let width = slots * (size + gap) + 3.0 * separator_w + 22.0;
    let height = size + 26.0;
    let (canvas_w, canvas_h) = (width + 60.0, height + 70.0);
    let (x0, y0) = (30.0, canvas_h - height - 24.0);
    let ink = hex(st.ink);

    let mut body = String::new();
    let mut x = x0 + 14.0;
    let icon = |svg: &str, x: &mut f32, running: bool, body: &mut String| {
        body.push_str(&format!(
            r#"<svg x="{x}" y="{}" width="{size}" height="{size}" viewBox="0 0 64 64">{}</svg>"#,
            y0 + 10.0,
            inner_svg(svg)
        ));
        if running {
            body.push_str(&format!(
                r#"<rect x="{}" y="{}" width="6" height="6" rx="3" fill="{ink}" opacity=".75"/>"#,
                *x + size / 2.0 - 3.0,
                y0 + height - 9.0
            ));
        }
        *x += size + gap;
    };
    let separator = |x: &mut f32, body: &mut String| {
        body.push_str(&format!(
            r#"<path d="M{0} {1} L{0} {2}" stroke="{ink}" stroke-width="2" stroke-dasharray="5 4" opacity=".45"/>"#,
            *x + 4.0,
            y0 + 12.0,
            y0 + height - 12.0
        ));
        *x += separator_w;
    };
    let theme_icon = |name: &str| theme.icon(name).unwrap_or_default();

    icon(&theme_icon("start"), &mut x, false, &mut body);
    separator(&mut x, &mut body);
    for (i, app) in SAMPLE_APPS.iter().enumerate() {
        icon(&theme.app_icon(app).cloned().unwrap_or_default(), &mut x, i < 3, &mut body);
    }
    separator(&mut x, &mut body);
    icon(&theme_icon("bin_full"), &mut x, false, &mut body);
    separator(&mut x, &mut body);
    icon(&theme_icon("quick"), &mut x, false, &mut body);
    let mut clock_values = theme.vars.clone();
    clock_values.extend(
        values
            .iter()
            .filter(|(k, _)| k.starts_with("time.") || k.starts_with("date."))
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    let clock = template::render(&theme.icon_source("clock").unwrap_or_default(), &clock_values);
    icon(&clock, &mut x, false, &mut body);

    let accent = hex(st.accent);
    let leaf = theme.vars.get("color.leaf").cloned().unwrap_or_else(|| accent.clone());
    let glass = hex(st.glass);
    let r = theme.dock.radius;
    let stitch = if st.stitch {
        format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="{ink}" stroke-width="1.5" stroke-dasharray="5 4" opacity=".3"/>"#,
            x0 + 5.0,
            y0 + 5.0,
            width - 10.0,
            height - 10.0,
            (r - 6.0).max(0.0)
        )
    } else {
        String::new()
    };
    let tint = (0.55 + st.glass_opacity).min(1.0);
    let outline = st.outline.max(1.0);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_w}" height="{canvas_h}" viewBox="0 0 {canvas_w} {canvas_h}">
  <defs><filter id="soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="18"/></filter></defs>
  <g filter="url(#soft)" opacity=".8">
    <circle cx="{c1x}" cy="{c1y}" r="50" fill="{accent}"/>
    <circle cx="{c2x}" cy="{c2y}" r="44" fill="{leaf}"/>
    <circle cx="{c3x}" cy="{c3y}" r="48" fill="{accent}" opacity=".7"/>
  </g>
  <rect x="{x0}" y="{shadow_y}" width="{width}" height="{height}" rx="{r}" fill="{ink}" opacity=".22"/>
  <rect x="{x0}" y="{y0}" width="{width}" height="{height}" rx="{r}" fill="{glass}" fill-opacity="{tint}"/>
  <rect x="{x0}" y="{y0}" width="{width}" height="{height}" rx="{r}" fill="#fff" fill-opacity=".16"/>
  {stitch}
  <rect x="{x0}" y="{y0}" width="{width}" height="{height}" rx="{r}" fill="none" stroke="{ink}" stroke-width="{outline}"/>
  {body}
</svg>"##,
        c1x = canvas_w * 0.18,
        c1y = canvas_h * 0.55,
        c2x = canvas_w * 0.52,
        c2y = canvas_h * 0.35,
        c3x = canvas_w * 0.84,
        c3y = canvas_h * 0.6,
        shadow_y = y0 + 5.0,
    )
}
