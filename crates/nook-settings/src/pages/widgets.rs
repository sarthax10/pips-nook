//! Widgets: live previews, switching them on and off, their options, and adding new ones.

use eframe::egui::{self, Color32, RichText, Vec2};
use nook_core::bundled::{self, Package as Installed};
use nook_core::paths;
use nook_core::theme::parse_hex;
use nook_core::widget::{self, OptionKind, OptionSpec, Package};

use crate::app::Settings;
use crate::{folder_picker, style};

/// Previews are drawn at most this tall, so the gallery rows line up.
const PREVIEW_H: f32 = 170.0;

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Widgets");
    let on = app.widgets.iter().filter(|p| app.config.widget(&p.id).is_some_and(|e| e.enabled)).count();
    style::hint(
        ui,
        &format!("{on} of {} on your desktop. Drag them anywhere; right-click one for more.", app.widgets.len()),
    );
    ui.add_space(12.0);
    placement(app, ui);
    ui.add_space(14.0);

    let packages = app.widgets.clone();
    for pair in packages.chunks(2) {
        ui.columns(2, |cols| {
            for (col, package) in cols.iter_mut().zip(pair) {
                widget_card(app, col, package);
            }
        });
        ui.add_space(14.0);
    }

    for (id, error) in app.broken_widgets.clone() {
        style::card().fill(style::quiet_fill()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("“{id}” couldn't be loaded")).strong());
            style::hint(ui, &error);
        });
        ui.add_space(14.0);
    }

    add_more(app, ui);
}

/// Snapping while dragging. Positions themselves are remembered by the shell, not set here.
fn placement(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Lining them up");
        style::hint(ui, "Where you drag a widget is remembered, through restarts and changes here. Hold Alt while dragging to place it freely.");
        ui.add_space(6.0);
        let layout = &mut app.config.layout;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= ui.checkbox(&mut layout.snap_edges, "Snap to screen edges and other widgets").changed();
            ui.add_space(18.0);
            changed |= ui.checkbox(&mut layout.snap_grid, "Snap to a grid").changed();
        });
        egui::Grid::new("layout-sizes").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Space between widgets");
            changed |= ui.add(egui::Slider::new(&mut layout.gap, 0..=96).suffix(" px")).changed();
            ui.end_row();
            ui.add_enabled_ui(layout.snap_grid, |ui| ui.label("Grid size"));
            changed |= ui.add_enabled(layout.snap_grid, egui::Slider::new(&mut layout.grid, 8..=128).suffix(" px")).changed();
            ui.end_row();
        });
        if changed {
            app.changed();
        }
    });
}

fn widget_card(app: &mut Settings, ui: &mut egui::Ui, package: &Package) {
    let meta = &package.manifest.widget;
    let enabled = app.config.widget(&package.id).is_some_and(|e| e.enabled);
    let frame = if enabled { style::card().stroke(egui::Stroke::new(2.6, style::ACCENT_DARK)) } else { style::card() };
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| preview(app, ui, package));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            style::subheading(ui, &meta.name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut on = enabled;
                if ui.add(egui::Checkbox::new(&mut on, RichText::new("On").strong())).changed() {
                    app.config.widget_mut(&package.id).enabled = on;
                    app.changed();
                }
            });
        });
        if !meta.author.is_empty() {
            style::hint(ui, &format!("by {}  ·  v{}", meta.author, meta.version));
        }
        if !meta.description.is_empty() {
            ui.label(&meta.description);
        }
        egui::CollapsingHeader::new(RichText::new("Options").strong()).id_salt(("options", &package.id)).show(
            ui,
            |ui| {
                for spec in &package.manifest.options {
                    option_control(app, ui, &package.id, spec);
                }
                ui.horizontal_wrapped(|ui| {
                    let has_position = app.config.widget(&package.id).is_some_and(|e| e.position.is_some());
                    if ui.add_enabled(has_position, egui::Button::new("Back to its corner")).clicked() {
                        app.config.widget_mut(&package.id).position = None;
                        app.reset_positions.insert(package.id.clone());
                        app.changed();
                    }
                    if ui.button("Open its folder").clicked() {
                        open(&package.dir.to_string_lossy());
                    }
                });
            },
        );
    });
}

fn preview(app: &mut Settings, ui: &mut egui::Ui, package: &Package) {
    let [w, h] = package.manifest.widget.size;
    let scale = (PREVIEW_H / h).min((ui.available_width() - 8.0) / w).min(1.0);
    let size = Vec2::new(w * scale, h * scale);
    let pixels = ui.ctx().pixels_per_point() * scale;
    let texture = app.previews.widget(ui.ctx(), package, &app.config, pixels);
    // a fixed-height stage so cards in a row line up
    let (stage, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), PREVIEW_H), egui::Sense::hover());
    let rect = egui::Rect::from_center_size(stage.center(), size);
    if package.manifest.style.glass {
        let radius = (package.manifest.style.radius * scale).round() as u8;
        let (fill, outline) = app.previews.card_colours();
        ui.painter().rect(rect, radius, fill, egui::Stroke::new(1.8, outline), egui::StrokeKind::Inside);
    }
    if let Some(texture) = texture {
        egui::Image::new(&texture).fit_to_exact_size(size).paint_at(ui, rect);
    }
}

fn option_control(app: &mut Settings, ui: &mut egui::Ui, widget_id: &str, spec: &OptionSpec) {
    let entry = app.config.widget_mut(widget_id);
    let mut value = entry.options.get(&spec.key).cloned().unwrap_or_else(|| spec.default_value());
    let changed = match spec.kind {
        OptionKind::Toggle => {
            let mut on = value == "true";
            let r = ui.checkbox(&mut on, &spec.label);
            value = on.to_string();
            r.changed()
        }
        OptionKind::Text => {
            ui.horizontal(|ui| {
                ui.label(&spec.label);
                ui.add(egui::TextEdit::singleline(&mut value).desired_width(220.0).char_limit(60)).changed()
            })
            .inner
        }
        OptionKind::Choice => {
            ui.horizontal(|ui| {
                ui.label(&spec.label);
                let mut changed = false;
                egui::ComboBox::from_id_salt((widget_id, &spec.key)).selected_text(value.clone()).show_ui(ui, |ui| {
                    for choice in &spec.choices {
                        changed |= ui.selectable_value(&mut value, choice.clone(), choice).changed();
                    }
                });
                changed
            })
            .inner
        }
        OptionKind::Color => {
            ui.horizontal(|ui| {
                ui.label(&spec.label);
                let (r, g, b) = parse_hex(&value).unwrap_or((0xF7, 0xE0, 0x8B));
                let mut rgb = [r, g, b];
                let changed = ui.color_edit_button_srgb(&mut rgb).changed();
                if changed {
                    value = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
                }
                changed
            })
            .inner
        }
    };
    if !spec.help.is_empty() {
        style::hint(ui, &spec.help);
    }
    if changed {
        app.config.widget_mut(widget_id).options.insert(spec.key.clone(), value);
        app.changed();
    }
}

fn add_more(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "More widgets");
        style::hint(ui, "A widget is a folder with a picture (widget.svg) and a short description (widget.toml). No code runs, so shared widgets are safe.");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Add a widget from a folder…").clicked() {
                if let Some(folder) = folder_picker::pick_folder("Choose a widget folder") {
                    match bundled::install_package(&folder) {
                        Ok(Installed::Widget(dest)) => {
                            let id = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            app.config.widget_mut(&id).enabled = true;
                            app.rescan();
                            app.changed();
                            app.notify("Widget added and switched on.");
                        }
                        Ok(Installed::Theme(_)) => {
                            app.rescan();
                            app.notify("That was a theme; it's in Themes now.");
                        }
                        Err(e) => app.notify(format!("Couldn't add it: {e}")),
                    }
                }
            }
            if ui.button("Open the widgets folder").clicked() {
                open(&paths::widgets_dir().to_string_lossy());
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Make your own:");
            ui.add(egui::TextEdit::singleline(&mut app.new_widget_name).hint_text("Widget name").desired_width(200.0));
            let name = app.new_widget_name.trim().to_string();
            if ui.add_enabled(!name.is_empty(), egui::Button::new("Create")).clicked() {
                match widget::scaffold(&name) {
                    Ok(dir) => {
                        let id = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        app.config.widget_mut(&id).enabled = true;
                        app.new_widget_name.clear();
                        app.rescan();
                        app.changed();
                        open(&dir.to_string_lossy());
                        app.notify("Created. Edit widget.svg, save, and it updates on your desktop.");
                    }
                    Err(e) => app.notify(format!("Couldn't create it: {e}")),
                }
            }
        });
        ui.label(RichText::new("How to make widgets: docs/widgets.md in the Pip's Nook repository.").small().color(Color32::from_rgb(0x6B, 0x5A, 0x4C)));
    });
}

fn open(path: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
}
