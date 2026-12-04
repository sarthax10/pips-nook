//! Home: a hello, a look at your dock and widgets, and starting/stopping the Nook.

use eframe::egui::{self, FontId, RichText, Vec2};
use nook_core::ipc;
use nook_core::system::autostart;

use crate::app::{Page, Settings};
use crate::style;

/// Widget previews on Home are drawn at most this tall.
const THUMB_H: f32 = 120.0;

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    hero(app, ui);
    ui.add_space(14.0);
    dock_preview(app, ui);
    ui.add_space(14.0);
    ui.columns(2, |cols| {
        running_card(app, &mut cols[0]);
        autostart_card(app, &mut cols[1]);
    });
    ui.add_space(14.0);
    desktop_widgets(app, ui);
    ui.add_space(14.0);
    ui.columns(3, |cols| {
        shortcut(&mut cols[0], app, "Pick widgets", "Clock, calendar, notes and more.", Page::Widgets);
        shortcut(&mut cols[1], app, "Change the look", "Five themes, or make your own.", Page::Themes);
        shortcut(&mut cols[2], app, "Tune the dock", "Size, magnify and glass.", Page::Dock);
    });
}

fn value(app: &Settings, key: &str) -> String {
    app.previews.values().get(key).cloned().unwrap_or_default()
}

fn hero(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().fill(style::accent_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!("{}!", value(app, "time.greeting")))
                        .font(FontId::new(44.0, style::display())),
                );
                ui.label(RichText::new(value(app, "date.long")).strong().size(16.0));
                ui.add_space(10.0);
                let quote = value(app, "quote.text").replace("&amp;", "&").replace("&quot;", "\"");
                ui.label(
                    RichText::new(format!("“{quote}”"))
                        .font(FontId::new(20.0, style::display()))
                        .color(style::ink_soft()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(logo) = app.previews.theme_icon(ui.ctx(), "logo", 192) {
                    ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(96.0)));
                }
            });
        });
    });
}

fn dock_preview(app: &mut Settings, ui: &mut egui::Ui) {
    let (theme, dock) = (app.config.theme.clone(), app.config.dock.clone());
    let ppp = ui.ctx().pixels_per_point();
    if let Some(preview) = app.previews.dock(ui.ctx(), &theme, &dock, ppp) {
        let size = preview.resolution_vec2() / ppp;
        let scale = (ui.available_width() / size.x).min(1.0);
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new(&preview).fit_to_exact_size(size * scale));
        });
    }
}

fn running_card(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let title = if app.shell_running { "Your nook is on" } else { "Your nook is off" };
        style::subheading(ui, title);
        style::hint(
            ui,
            if app.shell_running {
                "Quitting brings the Windows taskbar back."
            } else {
                "Start it to swap the taskbar for your dock."
            },
        );
        ui.horizontal(|ui| {
            if app.shell_running {
                if ui.button("Reload").clicked() {
                    ipc::reload();
                    app.notify("Reloaded.");
                }
                if ui.button("Quit").clicked() && ipc::quit() {
                    app.shell_running = false;
                    app.notify("Pip's Nook has quit. Your taskbar is back.");
                }
            } else if style::primary_button(ui, "Start Pip's Nook").clicked() {
                start_shell(app);
            }
        });
    });
}

fn autostart_card(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Start with Windows");
        style::hint(ui, "Open your nook when you sign in. No admin needed.");
        let mut enabled = autostart::is_enabled();
        if ui.checkbox(&mut enabled, RichText::new("Start when I sign in").strong()).changed() {
            match autostart::set(enabled) {
                Ok(()) => app.notify(if enabled {
                    "Pip's Nook will start when you sign in."
                } else {
                    "It won't start by itself any more."
                }),
                Err(e) => app.notify(format!("Couldn't change that: {e}")),
            }
        }
    });
}

fn desktop_widgets(app: &mut Settings, ui: &mut egui::Ui) {
    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            style::subheading(ui, "On your desktop");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Manage widgets").clicked() {
                    app.page = Page::Widgets;
                }
            });
        });
        let enabled: Vec<_> =
            app.widgets.iter().filter(|p| app.config.widget(&p.id).is_some_and(|e| e.enabled)).cloned().collect();
        if enabled.is_empty() {
            style::hint(ui, "No widgets yet. Pick a few on the Widgets page.");
            return;
        }
        let ppp = ui.ctx().pixels_per_point();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(16.0, 12.0);
            for package in &enabled {
                let [w, h] = package.manifest.widget.size;
                let scale = (THUMB_H / h).min(1.0);
                let size = Vec2::new(w * scale, h * scale);
                let texture = app.previews.widget(ui.ctx(), package, &app.config, ppp * scale);
                ui.vertical(|ui| {
                    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    if package.manifest.style.glass {
                        let radius = (package.manifest.style.radius * scale).round() as u8;
                        let (fill, outline) = app.previews.card_colours();
                        ui.painter().rect(
                            rect,
                            radius,
                            fill,
                            egui::Stroke::new(1.6, outline),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if let Some(texture) = texture {
                        egui::Image::new(&texture).fit_to_exact_size(size).paint_at(ui, rect);
                    }
                    ui.label(RichText::new(&package.manifest.widget.name).small().strong());
                });
            }
        });
    });
}

fn shortcut(ui: &mut egui::Ui, app: &mut Settings, title: &str, text: &str, page: Page) {
    let response = style::card()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            style::subheading(ui, title);
            style::hint(ui, text);
        })
        .response
        .interact(egui::Sense::click());
    if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        app.page = page;
    }
}

fn start_shell(app: &mut Settings) {
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()) {
        Ok(_) => {
            app.shell_running = true;
            app.notify("Starting your dock and widgets…");
        }
        Err(e) => app.notify(format!("Couldn't start: {e}")),
    }
}
