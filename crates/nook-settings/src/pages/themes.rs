//! Themes: pick one, or add one someone shared.

use eframe::egui::{self, RichText, Stroke, Vec2};
use nook_core::bundled::{self, Package as Installed};
use nook_core::paths;

use crate::app::Settings;
use crate::{folder_picker, style};

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Themes");
    style::hint(ui, "Colours, fonts, glass and icons for the dock, widgets and menus.");
    ui.add_space(12.0);

    for theme in app.themes.clone() {
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(preview) =
                app.previews.dock(ui.ctx(), &theme.id, &Default::default(), ui.ctx().pixels_per_point())
            {
                let size = preview.resolution_vec2() / ui.ctx().pixels_per_point();
                let scale = (ui.available_width() / size.x).min(0.9);
                ui.add(egui::Image::new(&preview).fit_to_exact_size(size * scale));
            }
            ui.horizontal(|ui| {
                for colour in theme.swatches {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                    ui.painter().circle(rect.center(), 13.0, style::rgb(colour), Stroke::new(1.8, style::INK));
                }
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    style::subheading(ui, &theme.name);
                    let mut by = String::new();
                    if !theme.author.is_empty() {
                        by = format!("by {}", theme.author);
                    }
                    if theme.has_cursors {
                        by.push_str(if by.is_empty() { "includes cursors" } else { "  ·  includes cursors" });
                    }
                    if !by.is_empty() {
                        style::hint(ui, &by);
                    }
                    if !theme.description.is_empty() {
                        ui.label(&theme.description);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.config.theme == theme.id {
                        ui.label(RichText::new("In use").strong());
                    } else if style::primary_button(ui, "Use this theme").clicked() {
                        app.config.theme = theme.id.clone();
                        app.theme_changed();
                        app.notify(format!("Switched to {}.", theme.name));
                    }
                });
            });
        });
        ui.add_space(14.0);
    }

    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "More themes");
        style::hint(ui, "A theme is a folder with theme.toml, plus optional icons, app icons, cursors and fonts. See docs/themes.md.");
        ui.horizontal(|ui| {
            if ui.button("Add a theme from a folder…").clicked() {
                if let Some(folder) = folder_picker::pick_folder("Choose a theme folder") {
                    match bundled::install_package(&folder) {
                        Ok(Installed::Theme(_)) => {
                            app.rescan();
                            app.notify("Theme added.");
                        }
                        Ok(Installed::Widget(_)) => {
                            app.rescan();
                            app.notify("That was a widget; it's in Widgets now.");
                        }
                        Err(e) => app.notify(format!("Couldn't add it: {e}")),
                    }
                }
            }
            if ui.button("Open the themes folder").clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(paths::themes_dir()).spawn();
            }
        });
    });
}
