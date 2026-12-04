//! Cursors: apply a theme's cursor pack, or go back to the cursors you had.

use eframe::egui::{self, RichText};
use nook_core::system::cursors;
use nook_core::theme as themes;

use crate::app::Settings;
use crate::style;

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Cursors");
    style::hint(
        ui,
        "Mouse pointers that match your theme. Your own cursors are saved the first time, so you can always go back.",
    );
    ui.add_space(12.0);

    let active = cursors::active_pack();
    let packs: Vec<_> = app.themes.iter().filter(|t| t.has_cursors).cloned().collect();
    if packs.is_empty() {
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label("None of your themes include cursors yet.");
        });
    }
    for theme in packs {
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    style::subheading(ui, &format!("{} cursors", theme.name));
                    style::hint(ui, "All 17 pointer shapes, including the animated busy ones.");
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if active.as_deref() == Some(theme.id.as_str()) {
                        ui.label(RichText::new("In use").strong());
                    } else if style::primary_button(ui, "Use these cursors").clicked() {
                        let dir = themes::cursor_dir(&theme.id).unwrap_or_default();
                        match cursors::apply(&dir, &theme.id) {
                            Ok(n) => app.notify(format!("Applied {n} cursors.")),
                            Err(e) => app.notify(format!("Couldn't apply them: {e}")),
                        }
                    }
                });
            });
        });
        ui.add_space(14.0);
    }

    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                style::subheading(ui, "Your old cursors");
                style::hint(ui, "Put back the pointers you had before Pip's Nook changed them.");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(cursors::can_restore(), egui::Button::new("Restore")).clicked() {
                    match cursors::restore() {
                        Ok(()) => app.notify("Your old cursors are back."),
                        Err(e) => app.notify(format!("Couldn't restore: {e}")),
                    }
                }
            });
        });
    });
}
