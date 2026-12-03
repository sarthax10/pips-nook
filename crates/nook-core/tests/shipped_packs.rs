//! Every widget and theme in the repository must load and render, so a broken contribution fails CI
//! instead of failing on someone's desktop.

use std::path::{Path, PathBuf};

use nook_core::Values;
use nook_core::template;
use nook_core::widget::Manifest;
use resvg::usvg;

fn repo_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> =
        std::fs::read_dir(dir).expect("folder exists").flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    out.sort();
    out
}

/// Plausible values for every placeholder the built-in providers offer.
fn sample_values() -> Values {
    let mut v = Values::new();
    for (k, val) in [
        ("color.ink", "#33261E"),
        ("color.cream", "#FBF3E2"),
        ("color.accent", "#D9A441"),
        ("color.glass", "#F6EBD6"),
        ("color.shade", "#E9DABD"),
        ("color.accent_dark", "#B9852E"),
        ("color.leaf", "#8EA47A"),
        ("system.cpu_ring", "90 188"),
        ("system.memory_ring", "90 188"),
        ("system.battery_level_ring", "90 188"),
        ("calendar.grid", "<text>1</text>"),
        ("calendar.title", "December 2026"),
        ("quote.line1", "Small steps"),
        ("quote.line2", "still get you there."),
        ("font.display", "Patrick Hand"),
        ("font.ui", "Nunito"),
        ("system.cpu_frac", "0.5"),
        ("system.memory_frac", "0.5"),
        ("system.battery_frac", "0.5"),
        ("weather.ok", "true"),
        ("weather.icon", "<circle cx=\"32\" cy=\"32\" r=\"10\"/>"),
    ] {
        v.insert(k.into(), val.into());
    }
    nook_core::providers::time_values(&mut v);
    v
}

#[test]
fn every_shipped_widget_loads_and_renders() {
    for dir in folders(&repo_dir("widgets")) {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let manifest_text = std::fs::read_to_string(dir.join("widget.toml")).unwrap_or_else(|e| panic!("{name}: {e}"));
        let manifest: Manifest = toml::from_str(&manifest_text).unwrap_or_else(|e| panic!("{name}/widget.toml: {e}"));
        let template = std::fs::read_to_string(dir.join("widget.svg")).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(template.len() as u64 <= nook_core::widget::MAX_TEMPLATE_BYTES, "{name}: widget.svg is too big");

        let mut values = sample_values();
        for option in &manifest.options {
            values.insert(format!("option.{}", option.key), option.default_value());
        }
        let svg = template::render(&template, &values);
        usvg::Tree::from_str(&svg, &usvg::Options::default())
            .unwrap_or_else(|e| panic!("{name}: rendered SVG is invalid: {e}"));
    }
}

#[test]
fn every_shipped_theme_parses_and_its_icons_render() {
    for dir in folders(&repo_dir("themes")) {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(dir.join("theme.toml")).unwrap_or_else(|e| panic!("{name}: {e}"));
        let table: toml::Table = toml::from_str(&text).unwrap_or_else(|e| panic!("{name}/theme.toml: {e}"));
        let colors =
            table.get("colors").and_then(toml::Value::as_table).unwrap_or_else(|| panic!("{name}: no [colors]"));
        for key in ["ink", "cream", "accent"] {
            let value =
                colors.get(key).and_then(toml::Value::as_str).unwrap_or_else(|| panic!("{name}: colors.{key} missing"));
            assert!(nook_core::theme::parse_hex(value).is_some(), "{name}: colors.{key} isn't a #RRGGBB colour");
        }
        // icons are optional (missing ones come from cozy), but the ones a theme has must render
        for icon in std::fs::read_dir(dir.join("icons")).into_iter().flatten().flatten() {
            let svg = std::fs::read_to_string(icon.path()).unwrap();
            let svg = template::render(&svg, &sample_values());
            usvg::Tree::from_str(&svg, &usvg::Options::default())
                .unwrap_or_else(|e| panic!("{name}/{}: {e}", icon.file_name().to_string_lossy()));
        }
    }
}
