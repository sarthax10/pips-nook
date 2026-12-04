//! Themes: pick one, add one someone shared, or make your own without touching a file.

use eframe::egui::{self, RichText, Stroke, Vec2};
use nook_core::bundled::{self, Package as Installed};
use nook_core::config::DockSettings;
use nook_core::paths;
use nook_core::theme::{self, Theme, ThemeInfo, hex, parse_hex};

use crate::app::Settings;
use crate::{folder_picker, style};

/// Fonts offered in the theme maker: the two built in, then some every Windows PC has.
const FONTS: &[&str] =
    &["Patrick Hand", "Nunito", "Segoe UI", "Segoe Print", "Georgia", "Consolas", "Cascadia Code", "Comic Sans MS"];

/// Colours a theme sets, with what each one paints.
const COLOURS: &[(&str, &str)] = &[
    ("ink", "Outlines and text"),
    ("cream", "Light fills and menus"),
    ("accent", "Highlights"),
    ("glass", "Tint on the glass"),
    ("leaf", "Sprouts and rings"),
];

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Themes");
    style::hint(ui, "Colours, fonts, glass and icons for the dock, widgets and menus.");
    ui.add_space(12.0);

    make_your_own(app, ui);
    ui.add_space(14.0);

    for info in app.themes.clone() {
        theme_card(app, ui, &info);
        ui.add_space(14.0);
    }

    more_themes(app, ui);
}

fn theme_card(app: &mut Settings, ui: &mut egui::Ui, info: &ThemeInfo) {
    let editing = app.editing_theme.as_ref().is_some_and(|(id, _)| *id == info.id);
    let frame = if editing { style::card().stroke(Stroke::new(2.6, style::accent_dark())) } else { style::card() };
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(preview) =
            app.previews.dock(ui.ctx(), &info.id, &DockSettings::default(), ui.ctx().pixels_per_point())
        {
            let size = preview.resolution_vec2() / ui.ctx().pixels_per_point();
            let scale = (ui.available_width() / size.x).min(0.9);
            ui.add(egui::Image::new(&preview).fit_to_exact_size(size * scale));
        }
        ui.horizontal(|ui| {
            for colour in info.swatches {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                ui.painter().circle(rect.center(), 13.0, style::rgb(colour), Stroke::new(1.8, style::ink()));
            }
            ui.add_space(10.0);
            ui.vertical(|ui| {
                style::subheading(ui, &info.name);
                let mut about = Vec::new();
                if !info.author.is_empty() {
                    about.push(format!("by {}", info.author));
                }
                if !info.built_in && !info.extends.is_empty() {
                    about.push(format!("builds on {}", theme_name(app, &info.extends)));
                }
                if info.has_cursors {
                    about.push("includes cursors".into());
                }
                if !about.is_empty() {
                    style::hint(ui, &about.join("  ·  "));
                }
                if !info.description.is_empty() {
                    ui.label(&info.description);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.config.theme == info.id {
                    ui.label(RichText::new("In use").strong());
                } else if style::primary_button(ui, "Use this theme").clicked() {
                    app.config.theme = info.id.clone();
                    app.theme_changed();
                    app.notify(format!("Switched to {}.", info.name));
                }
                if info.built_in {
                    if ui.button("Customise a copy").clicked() {
                        start_new(app, &format!("My {}", info.name), &info.id);
                    }
                } else if !editing && ui.button("Customise").clicked() {
                    open_editor(app, &info.id);
                }
            });
        });
        if editing {
            ui.add_space(8.0);
            editor(app, ui);
        }
    });
}

fn theme_name(app: &Settings, id: &str) -> String {
    app.themes.iter().find(|t| t.id == id).map_or_else(|| id.to_string(), |t| t.name.clone())
}

fn make_your_own(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().fill(style::accent_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Make your own");
        style::hint(
            ui,
            "Start from any theme and change only what you want: colours, fonts, the dock's look, or whose icons and cursors to use.",
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.new_theme_name).hint_text("Theme name").desired_width(200.0));
            ui.label("starting from");
            let base = app.new_theme_base.clone();
            egui::ComboBox::from_id_salt("new-theme-base").selected_text(theme_name(app, &base)).show_ui(ui, |ui| {
                for t in app.themes.clone() {
                    ui.selectable_value(&mut app.new_theme_base, t.id.clone(), t.name);
                }
            });
            let name = app.new_theme_name.trim().to_string();
            if ui.add_enabled(!name.is_empty(), egui::Button::new("Create")).clicked() {
                let base = app.new_theme_base.clone();
                start_new(app, &name, &base);
                app.new_theme_name.clear();
            }
        });
    });
}

fn start_new(app: &mut Settings, name: &str, base: &str) {
    match theme::create(name, base) {
        Ok(id) => {
            app.rescan();
            open_editor(app, &id);
            app.config.theme = id;
            app.theme_changed();
            app.notify("Theme made and switched on. Change anything below; it shows on your desktop as you go.");
        }
        Err(e) => app.notify(format!("Couldn't make it: {e}")),
    }
}

/// Open the theme maker, filling in every value the theme inherits so each can be changed.
fn open_editor(app: &mut Settings, id: &str) {
    let mut manifest = theme::read_manifest(id).unwrap_or_default();
    let resolved = Theme::load(id, &DockSettings::default());
    for (key, _) in COLOURS {
        if !manifest.colors.contains_key(*key) {
            if let Some(v) = resolved.vars.get(&format!("color.{key}")) {
                manifest.colors.insert((*key).into(), v.clone());
            }
        }
    }
    for key in ["display", "ui"] {
        if !manifest.fonts.contains_key(key) {
            if let Some(v) = resolved.vars.get(&format!("font.{key}")) {
                manifest.fonts.insert(key.into(), v.clone());
            }
        }
    }
    let d = &mut manifest.dock;
    let (st, dk) = (&resolved.style, &resolved.dock);
    d.radius.get_or_insert(dk.radius);
    d.outline.get_or_insert(st.outline);
    d.stitch.get_or_insert(st.stitch);
    d.glass_opacity.get_or_insert(st.glass_opacity);
    d.blur.get_or_insert(st.blur);
    d.icon_size.get_or_insert(dk.icon_size);
    d.magnify.get_or_insert(dk.magnify);
    app.editing_theme = Some((id.to_string(), manifest));
}

fn editor(app: &mut Settings, ui: &mut egui::Ui) {
    let Some((id, mut m)) = app.editing_theme.clone() else { return };
    let themes = app.themes.clone();
    let mut changed = false;
    let mut done = false;

    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            ui.label(RichText::new("Colours").strong());
            egui::Grid::new("theme-colours").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (key, what) in COLOURS {
                    let current = m.colors.get(*key).and_then(|c| parse_hex(c)).unwrap_or((128, 128, 128));
                    let mut rgb = [current.0, current.1, current.2];
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        m.colors.insert((*key).into(), hex((rgb[0], rgb[1], rgb[2])));
                        changed = true;
                    }
                    ui.label(*what);
                    ui.end_row();
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Fonts").strong());
            egui::Grid::new("theme-fonts").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for (key, what) in [("display", "Big text"), ("ui", "Labels")] {
                    ui.label(what);
                    let current = m.fonts.get(key).cloned().unwrap_or_default();
                    egui::ComboBox::from_id_salt(("theme-font", key)).selected_text(&current).show_ui(ui, |ui| {
                        for font in FONTS {
                            if ui.selectable_label(current == *font, *font).clicked() {
                                m.fonts.insert(key.into(), (*font).into());
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                }
            });

            let ui = &mut cols[1];
            ui.label(RichText::new("Dock and cards").strong());
            let d = &mut m.dock;
            egui::Grid::new("theme-dock").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                let mut slider = |ui: &mut egui::Ui, label: &str, v: &mut Option<f32>, range, decimals| {
                    ui.label(label);
                    let mut x = v.unwrap_or_default();
                    if ui.add(egui::Slider::new(&mut x, range).fixed_decimals(decimals)).changed() {
                        *v = Some(x);
                        changed = true;
                    }
                    ui.end_row();
                };
                slider(ui, "Corner roundness", &mut d.radius, 0.0..=40.0, 0);
                slider(ui, "Outline", &mut d.outline, 0.0..=6.0, 1);
                slider(ui, "Glass tint", &mut d.glass_opacity, 0.0..=1.0, 2);
                slider(ui, "Blur", &mut d.blur, 0.0..=20.0, 0);
                slider(ui, "Icon size", &mut d.icon_size, 32.0..=96.0, 0);
                slider(ui, "Magnify", &mut d.magnify, 1.0..=2.2, 2);
            });
            let mut stitch = d.stitch.unwrap_or(true);
            if ui.checkbox(&mut stitch, "Stitched inner edge").changed() {
                d.stitch = Some(stitch);
                changed = true;
            }

            ui.add_space(8.0);
            ui.label(RichText::new("Borrow from other themes").strong());
            egui::Grid::new("theme-parts").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                let p = &mut m.parts;
                for (label, part) in
                    [("Dock icons", &mut p.icons), ("App icons", &mut p.apps), ("Cursors", &mut p.cursors)]
                {
                    ui.label(label);
                    let shown = part.as_ref().map_or_else(|| "Its own".to_string(), |t| name_in(&themes, t));
                    egui::ComboBox::from_id_salt(("theme-part", label)).selected_text(shown).show_ui(ui, |ui| {
                        if ui.selectable_label(part.is_none(), "Its own").clicked() {
                            *part = None;
                            changed = true;
                        }
                        for t in themes.iter().filter(|t| t.id != id) {
                            if ui.selectable_label(part.as_deref() == Some(t.id.as_str()), &t.name).clicked() {
                                *part = Some(t.id.clone());
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });

        ui.add_space(8.0);
        egui::Grid::new("theme-about").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            ui.label("Name");
            changed |= ui.text_edit_singleline(&mut m.name).changed();
            ui.end_row();
            ui.label("Description");
            changed |= ui.text_edit_singleline(&mut m.description).changed();
            ui.end_row();
        });
        style::hint(
            ui,
            "To change single icons, put SVGs in its folder: icons\\start.svg for the Start button, apps\\code.svg for VS Code. Fonts go in fonts\\.",
        );
        ui.horizontal(|ui| {
            if ui.button("Open its folder").clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(paths::themes_dir().join(&id)).spawn();
            }
            if style::primary_button(ui, "Done").clicked() {
                done = true;
            }
        });
    });

    app.editing_theme = Some((id, m));
    if changed {
        app.theme_file_changed();
    }
    if done {
        app.editing_theme = None;
    }
}

fn name_in(themes: &[ThemeInfo], id: &str) -> String {
    themes.iter().find(|t| t.id == id).map_or_else(|| id.to_string(), |t| t.name.clone())
}

fn more_themes(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "More themes");
        style::hint(ui, "A theme is a folder with a theme.toml, plus any icons, app icons, cursors and fonts it changes. See docs/themes.md.");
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
