//! Dock: on/off, the Windows taskbar, and size, magnify and glass (overriding the theme).

use eframe::egui::{self, RichText};

use crate::app::Settings;
use crate::style;

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Dock");
    style::hint(ui, "Your apps, Downloads, the Recycle Bin and a clock, on frosted glass.");
    ui.add_space(12.0);
    // a live preview that follows the sliders below
    let width = ui.available_width().min(760.0);
    if let Some(preview) =
        app.previews.dock(ui.ctx(), &app.config.theme.clone(), &app.config.dock.clone(), ui.ctx().pixels_per_point())
    {
        let size = preview.resolution_vec2() / ui.ctx().pixels_per_point();
        let scale = (width / size.x).min(1.0);
        ui.add(egui::Image::new(&preview).fit_to_exact_size(size * scale));
    }
    ui.add_space(8.0);

    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if ui.checkbox(&mut app.config.dock.enabled, RichText::new("Show the dock").strong()).changed() {
            app.changed();
        }
        ui.add_enabled_ui(app.config.dock.enabled, |ui| {
            if ui.checkbox(&mut app.config.dock.hide_taskbar, "Hide the Windows taskbar while the dock is on").changed()
            {
                app.changed();
            }
        });
        style::hint(ui, "The taskbar always comes back when Pip's Nook quits.");
    });

    ui.add_space(14.0);
    let (theme_dock, theme_style) = (app.base_theme.dock.clone(), app.base_theme.style.clone());
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Look and feel");
        style::hint(ui, "Starts from your theme's style. Changes show on the dock as you go.");
        ui.add_space(6.0);
        egui::Grid::new("dock-style").num_columns(2).spacing([24.0, 14.0]).show(ui, |ui| {
            let dock = &mut app.config.dock;
            let mut changed = false;
            changed |= slider(ui, "Icon size", &mut dock.icon_size, theme_dock.icon_size, 32.0..=96.0, " px", 0);
            changed |= slider(ui, "Magnify under the mouse", &mut dock.magnify, theme_dock.magnify, 1.0..=2.2, "×", 1);
            changed |= slider(ui, "Glass tint", &mut dock.glass_opacity, theme_style.glass_opacity, 0.0..=0.8, "", 2);
            changed |= slider(ui, "Glass blur", &mut dock.blur, theme_style.blur, 0.0..=20.0, "", 0);
            if changed {
                app.changed();
            }
        });
        ui.add_space(8.0);
        if ui.button("Use the theme's style").clicked() {
            let dock = &mut app.config.dock;
            (dock.icon_size, dock.magnify, dock.glass_opacity, dock.blur) = (None, None, None, None);
            app.changed();
        }
    });

    ui.add_space(14.0);
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Tips");
        style::hint(
            ui,
            "Drag pinned apps to reorder them. Right-click an app to pin or unpin it, or to see its windows.",
        );
        style::hint(
            ui,
            "Middle-click an app to open another window. The dock hides itself for full-screen games and videos.",
        );
    });
}

/// A slider over an optional override: `None` shows (and means) the theme's value.
fn slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut Option<f32>,
    theme_value: f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    decimals: usize,
) -> bool {
    ui.label(label);
    let mut v = value.unwrap_or(theme_value);
    let response = ui.add(egui::Slider::new(&mut v, range).suffix(suffix).fixed_decimals(decimals));
    ui.end_row();
    if response.changed() {
        *value = Some(v);
        return true;
    }
    false
}
