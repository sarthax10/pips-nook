//! Home: is the Nook running, start/stop it, and start it with Windows.

use eframe::egui::{self, RichText};
use nook_core::ipc;
use nook_core::system::autostart;

use crate::app::{Page, Settings};
use crate::style;

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Welcome to your nook");
    style::hint(ui, "Everything here applies straight away. No files to edit.");
    ui.add_space(12.0);

    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                style::subheading(
                    ui,
                    if app.shell_running { "Your dock and widgets are on" } else { "Your dock and widgets are off" },
                );
                style::hint(
                    ui,
                    if app.shell_running {
                        "Quitting brings the Windows taskbar back."
                    } else {
                        "Start them to replace the taskbar with your dock."
                    },
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.shell_running {
                    if ui.button("Quit").clicked() && ipc::quit() {
                        app.shell_running = false;
                        app.notify("Pip's Nook has quit. Your taskbar is back.");
                    }
                    if ui.button("Reload").clicked() {
                        ipc::reload();
                        app.notify("Reloaded.");
                    }
                } else if style::primary_button(ui, "Start Pip's Nook").clicked() {
                    start_shell(app);
                }
            });
        });
    });

    ui.add_space(14.0);
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut enabled = autostart::is_enabled();
        if ui.checkbox(&mut enabled, RichText::new("Start with Windows").strong()).changed() {
            match autostart::set(enabled) {
                Ok(()) => app.notify(if enabled {
                    "Pip's Nook will start when you sign in."
                } else {
                    "It won't start by itself any more."
                }),
                Err(e) => app.notify(format!("Couldn't change that: {e}")),
            }
        }
        style::hint(ui, "Adds Pip's Nook to the programs that start when you sign in. No admin needed.");
    });

    ui.add_space(14.0);
    ui.columns(3, |cols| {
        shortcut(&mut cols[0], app, "Pick widgets", "Clock, weather, notes and more.", Page::Widgets);
        shortcut(&mut cols[1], app, "Change the look", "Themes, colours and icons.", Page::Themes);
        shortcut(&mut cols[2], app, "Tune the dock", "Size, magnify, glass.", Page::Dock);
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
