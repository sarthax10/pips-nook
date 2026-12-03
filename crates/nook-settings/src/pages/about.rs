//! About: version, where things live, credits, and an emergency taskbar button.

use eframe::egui::{self, RichText};
use nook_core::paths;

use crate::app::Settings;
use crate::style;

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

pub fn show(app: &mut Settings, ui: &mut egui::Ui) {
    style::heading(ui, "About");
    ui.label(RichText::new(format!("Pip's Nook {}", env!("CARGO_PKG_VERSION"))).strong());
    style::hint(ui, "A cozy, open customization ecosystem for Windows. Free and open source (MIT).");
    ui.add_space(12.0);

    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Your files");
        style::hint(
            ui,
            "Settings, pins, themes and widgets live in your Pip's Nook folder. Back it up to keep your setup.",
        );
        ui.horizontal(|ui| {
            if ui.button("Open the Pip's Nook folder").clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(paths::data_dir()).spawn();
            }
            if ui.button("Project page").clicked() {
                let _ = std::process::Command::new("explorer.exe").arg(REPOSITORY).spawn();
            }
        });
    });

    ui.add_space(14.0);
    style::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Something wrong?");
        style::hint(ui, "If the Windows taskbar ever stays hidden, this brings it back.");
        if ui.button("Bring back the Windows taskbar").clicked() {
            nook_core::ipc::quit();
            let exe = std::env::current_exe().ok();
            if let Some(exe) = exe {
                let _ = std::process::Command::new(exe).args(["taskbar", "restore"]).spawn();
            }
            app.notify("The taskbar is back.");
        }
    });

    ui.add_space(14.0);
    style::card().fill(style::quiet_fill()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        style::subheading(ui, "Thanks to");
        style::hint(
            ui,
            "Nunito and Patrick Hand fonts (SIL Open Font License) · Open-Meteo weather (CC BY 4.0) · resvg and egui.",
        );
        style::hint(
            ui,
            "App icons in the cozy theme are fan-made redraws; the apps' names and logos belong to their owners.",
        );
    });
}
