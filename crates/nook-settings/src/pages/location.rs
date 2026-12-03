//! Location: the city the weather is for, and the temperature unit.

use eframe::egui::{self, RichText};

use crate::app::Settings;
use crate::style;

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "Location");
    style::hint(ui, "Used only by widgets that show the weather.");
    ui.add_space(12.0);

    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("City").strong());
            let edit = egui::TextEdit::singleline(&mut app.config.location.city)
                .hint_text("e.g. Lisbon")
                .desired_width(260.0)
                .char_limit(80);
            if ui.add(edit).changed() {
                app.changed();
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Temperature").strong());
            let f = &mut app.config.location.fahrenheit;
            let mut changed = ui.selectable_value(f, false, "°C").changed();
            changed |= ui.selectable_value(f, true, "°F").changed();
            if changed {
                app.changed();
            }
        });
    });

    ui.add_space(14.0);
    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Privacy");
        style::hint(ui, "With a city set, only its name is sent to open-meteo.com (free, no account) about every 15 minutes, and only while a widget shows the weather. Leave it empty and nothing is ever sent.");
    });
}
