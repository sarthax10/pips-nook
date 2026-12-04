//! The settings window: a sidebar of pages and the shared state they edit.
//!
//! Pages change `config` and call [`Settings::changed`]. Shortly after the last change the
//! settings are saved and the running shell is told to reload, so edits show up live.

use std::time::{Duration, Instant};

use eframe::egui::{self, FontId, RichText, Stroke, Vec2};
use nook_core::config::Config;
use nook_core::config::DockSettings;
use nook_core::ipc;
use nook_core::theme::{self, Theme, ThemeInfo};
use nook_core::widget::{self, Package};

use crate::pages;
use crate::preview::Previews;
use crate::style;

/// How long to wait after the last change before saving and reloading the shell.
const APPLY_DELAY: Duration = Duration::from_millis(450);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Dock,
    Widgets,
    Themes,
    Cursors,
    Location,
    About,
}

impl Page {
    const ALL: [Page; 7] =
        [Page::Home, Page::Dock, Page::Widgets, Page::Themes, Page::Cursors, Page::Location, Page::About];

    pub fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Dock => "Dock",
            Page::Widgets => "Widgets",
            Page::Themes => "Themes",
            Page::Cursors => "Cursors",
            Page::Location => "Location",
            Page::About => "About",
        }
    }

    pub fn from_arg(arg: &str) -> Option<Page> {
        Self::ALL.into_iter().find(|p| p.title().eq_ignore_ascii_case(arg))
    }
}

pub struct Settings {
    pub page: Page,
    pub config: Config,
    pub previews: Previews,
    /// The current theme without the user's dock overrides, for "use the theme's style".
    pub base_theme: Theme,
    pub widgets: Vec<Package>,
    pub broken_widgets: Vec<(String, String)>,
    pub themes: Vec<ThemeInfo>,
    pub shell_running: bool,
    pub notice: Option<(String, Instant)>,
    pub new_widget_name: String,
    /// The theme open in the theme maker, and its unsaved `theme.toml`.
    pub editing_theme: Option<(String, theme::Manifest)>,
    pub new_theme_name: String,
    pub new_theme_base: String,
    theme_file_changed: bool,
    /// Widgets put back in their corner here; every other position is the shell's to keep.
    pub reset_positions: std::collections::HashSet<String>,
    changed_at: Option<Instant>,
    theme_changed: bool,
    checked_shell_at: Instant,
}

impl Settings {
    pub fn new(cc: &eframe::CreationContext<'_>, page: Page) -> Self {
        style::set_glass(crate::window::glass_supported());
        style::install(&cc.egui_ctx);
        crate::window::apply_glass(cc);
        nook_core::bundled::install_defaults();
        let config = Config::load();
        let (widgets, broken_widgets) = widget::discover();
        let base_theme = Theme::load(&config.theme, &DockSettings::default());
        style::apply_theme(&cc.egui_ctx, &base_theme);
        Self {
            page,
            previews: Previews::new(&config),
            base_theme,
            config,
            widgets,
            broken_widgets,
            themes: theme::list(),
            shell_running: ipc::shell_running(),
            notice: None,
            new_widget_name: String::new(),
            editing_theme: None,
            new_theme_name: String::new(),
            new_theme_base: theme::FALLBACK.into(),
            theme_file_changed: false,
            reset_positions: Default::default(),
            changed_at: None,
            theme_changed: false,
            checked_shell_at: Instant::now(),
        }
    }

    /// Something in `config` changed; it will be saved and applied shortly.
    pub fn changed(&mut self) {
        self.changed_at = Some(Instant::now());
    }

    /// Like [`changed`](Self::changed), for changes that affect how everything looks.
    pub fn theme_changed(&mut self) {
        self.theme_changed = true;
        self.changed();
    }

    /// The theme being made was changed; it is written and shown shortly.
    pub fn theme_file_changed(&mut self) {
        self.theme_file_changed = true;
        self.theme_changed();
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// Re-read installed widgets and themes (after installing or creating one).
    pub fn rescan(&mut self) {
        (self.widgets, self.broken_widgets) = widget::discover();
        self.themes = theme::list();
    }

    fn apply_pending(&mut self, ctx: &egui::Context) {
        let Some(at) = self.changed_at else { return };
        if at.elapsed() < APPLY_DELAY {
            ctx.request_repaint_after(APPLY_DELAY);
            return;
        }
        self.changed_at = None;
        if std::mem::take(&mut self.theme_file_changed) {
            if let Some((id, manifest)) = &self.editing_theme {
                if let Err(e) = theme::write_manifest(id, manifest) {
                    self.notify(format!("Couldn't save the theme: {e}"));
                }
            }
            self.themes = theme::list();
        }
        let reset: Vec<String> = self.reset_positions.drain().collect();
        if let Err(e) = self.config.save_keeping_positions(&reset) {
            self.notify(format!("Couldn't save the settings: {e}"));
            return;
        }
        ipc::reload();
        if std::mem::take(&mut self.theme_changed) {
            self.previews = Previews::new(&self.config);
            self.base_theme = Theme::load(&self.config.theme, &DockSettings::default());
            style::apply_theme(ctx, &self.base_theme);
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            if let Some(logo) = self.previews.theme_icon(ui.ctx(), "logo", 88) {
                ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(44.0)));
            }
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.label(RichText::new("Pip's Nook").font(FontId::new(28.0, style::display())));
                style::hint(ui, "make Windows feel like home");
            });
        });
        ui.add_space(22.0);
        for page in Page::ALL {
            let selected = self.page == page;
            let text = RichText::new(page.title()).size(16.0);
            let text = if selected { text.color(style::on_accent()) } else { text };
            let button = egui::Button::new(text)
                .fill(if selected { style::accent() } else { egui::Color32::TRANSPARENT })
                .stroke(if selected { Stroke::new(1.8, style::ink()) } else { Stroke::NONE })
                .min_size(Vec2::new(ui.available_width() - 12.0, 36.0));
            if ui.add(button).clicked() {
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(16.0);
            let (dot, text) =
                if self.shell_running { (style::leaf(), "Running") } else { (style::terra(), "Not running") };
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                ui.painter().circle(rect.center(), 5.5, dot, Stroke::new(1.5, style::ink()));
                ui.label(RichText::new(text).strong());
            });
        });
    }
}

impl eframe::App for Settings {
    /// Fully transparent behind everything, so Windows' acrylic glass shows through.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_pending(&ctx);
        if self.checked_shell_at.elapsed() > Duration::from_secs(2) {
            self.checked_shell_at = Instant::now();
            self.shell_running = ipc::shell_running();
            self.previews.refresh_values(&self.config);
        }
        // keep the clock previews and the "running" light honest without spinning
        ctx.request_repaint_after(Duration::from_secs(2));

        let logo = self.previews.theme_icon(&ctx, "logo", 64);
        egui::Panel::top("title-bar")
            .exact_size(crate::window::TITLE_BAR_H)
            .frame(egui::Frame::new().fill(style::chrome_fill()).stroke(Stroke::new(2.0, style::ink())))
            .show(ui, |ui| crate::window::title_bar(ui, logo.as_ref(), self.page.title()));

        egui::Panel::left("nav")
            .exact_size(220.0)
            .frame(
                egui::Frame::new()
                    .fill(style::chrome_fill())
                    .inner_margin(egui::Margin::symmetric(10, 0))
                    .stroke(Stroke::new(2.0, style::ink())),
            )
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(style::page_fill()).inner_margin(egui::Margin::same(28)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(820.0);
                    match self.page {
                        Page::Home => pages::home::show(self, ui),
                        Page::Dock => pages::dock::show(self, ui),
                        Page::Widgets => pages::widgets::show(self, ui),
                        Page::Themes => pages::themes::show(self, ui),
                        Page::Cursors => pages::cursors::show(self, ui),
                        Page::Location => pages::location::show(self, ui),
                        Page::About => pages::about::show(self, ui),
                    }
                });
            });

        crate::window::resize_grip(&ctx);

        if let Some((text, at)) = &self.notice {
            if at.elapsed() > Duration::from_secs(5) {
                self.notice = None;
            } else {
                egui::Area::new(egui::Id::unique("notice")).anchor(egui::Align2::CENTER_BOTTOM, [110.0, -24.0]).show(
                    &ctx,
                    |ui| {
                        style::card().fill(style::accent()).show(ui, |ui| {
                            ui.label(RichText::new(text.as_str()).strong().color(style::on_accent()));
                        });
                    },
                );
            }
        }
    }
}
