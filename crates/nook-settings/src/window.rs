//! The settings window's frame: Windows 11 acrylic glass behind the whole app, rounded corners,
//! and our own title bar with Mac-style traffic lights (as in Pip's Rust Sprint).

use std::sync::atomic::{AtomicIsize, Ordering};

use eframe::egui::{self, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2, ViewportCommand};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::core::BOOL;

use crate::style;

pub const TITLE_BAR_H: f32 = 46.0;

/// Windows' acrylic backdrop needs Windows 11 22H2 (build 22621) or newer.
pub fn glass_supported() -> bool {
    nook_core::system::windows_build() >= 22621
}

/// The settings window, once known, so the glass can follow light and dark themes.
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// Dark glass for dark themes, light glass for light ones.
pub fn set_dark(dark: bool) {
    let hwnd = WINDOW.load(Ordering::Relaxed);
    if hwnd == 0 {
        return;
    }
    let value = BOOL::from(dark);
    // SAFETY: a documented DWM attribute on our own window, with a correctly sized value.
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut _),
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const value).cast(),
            std::mem::size_of::<BOOL>() as u32,
        );
    }
}

/// Turn on acrylic glass and rounded corners for the window behind `cc`.
pub fn apply_glass(cc: &eframe::CreationContext<'_>) {
    let Ok(handle) = cc.window_handle() else { return };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else { return };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    WINDOW.store(hwnd.0 as isize, Ordering::Relaxed);
    // SAFETY: setting documented DWM attributes on our own window, with correctly sized values.
    unsafe {
        let corners = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        if glass_supported() {
            let backdrop = DWMSBT_TRANSIENTWINDOW;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&raw const backdrop).cast(),
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );
        }
    }
}

#[derive(Clone, Copy)]
enum Light {
    Close,
    Minimise,
    Maximise,
}

impl Light {
    fn colour(self) -> Color32 {
        match self {
            Light::Close => Color32::from_rgb(0xFF, 0x5F, 0x57),
            Light::Minimise => Color32::from_rgb(0xFE, 0xBC, 0x2E),
            Light::Maximise => Color32::from_rgb(0x28, 0xC8, 0x40),
        }
    }

    fn glyph_colour(self) -> Color32 {
        match self {
            Light::Close => Color32::from_rgb(0x4D, 0x00, 0x00),
            Light::Minimise => Color32::from_rgb(0x99, 0x57, 0x00),
            Light::Maximise => Color32::from_rgb(0x00, 0x65, 0x00),
        }
    }
}

/// The title bar: traffic lights, the logo and name, and the page you're on. Drag it to move the
/// window; double-click to maximise.
pub fn title_bar(ui: &mut egui::Ui, logo: Option<&egui::TextureHandle>, page: &str) {
    let ctx = ui.ctx().clone();
    let bar = ui.max_rect();
    let background = ui.interact(bar, ui.scope_id().with("title-bar"), Sense::click_and_drag());
    if background.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let maximised = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if background.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximised));
    }

    ui.horizontal_centered(|ui| {
        ui.add_space(16.0);
        traffic_lights(ui, maximised);
        ui.add_space(14.0);
        if let Some(logo) = logo {
            ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(24.0)));
        }
        ui.label(egui::RichText::new("Pip's Nook").font(FontId::new(22.0, style::display())));
        ui.add_space(6.0);
        ui.label(egui::RichText::new(page).small().color(style::ink_soft()));
    });
}

fn traffic_lights(ui: &mut egui::Ui, maximised: bool) {
    let focused = ui.ctx().input(|i| i.viewport().focused.unwrap_or(true));
    let size = Vec2::new(15.0 * 3.0 + 8.0 * 2.0, 15.0);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let group_hovered = ui.rect_contains_pointer(area.expand(4.0));
    for (i, light) in [Light::Close, Light::Minimise, Light::Maximise].into_iter().enumerate() {
        let centre = Pos2::new(area.left() + 7.5 + i as f32 * 23.0, area.center().y);
        let rect = Rect::from_center_size(centre, Vec2::splat(15.0));
        let response = ui
            .interact(rect, ui.scope_id().with(("light", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let painter = ui.painter();
        // greyed out when the window isn't focused, like on a Mac, unless you point at them
        let fill = if focused || group_hovered { light.colour() } else { style::shade() };
        let fill = if response.is_pointer_button_down_on() { fill.gamma_multiply(0.82) } else { fill };
        painter.circle(centre, 7.5, fill, Stroke::new(2.0, style::ink()));
        // the inner shadow at the bottom edge
        painter.circle_stroke(centre + Vec2::new(0.0, 0.8), 5.2, Stroke::new(1.0, Color32::from_black_alpha(28)));
        if group_hovered {
            let g = Stroke::new(1.6, light.glyph_colour());
            match light {
                Light::Close => {
                    painter.line_segment([centre + Vec2::new(-2.6, -2.6), centre + Vec2::new(2.6, 2.6)], g);
                    painter.line_segment([centre + Vec2::new(2.6, -2.6), centre + Vec2::new(-2.6, 2.6)], g);
                }
                Light::Minimise => {
                    painter.line_segment([centre + Vec2::new(-3.0, 0.0), centre + Vec2::new(3.0, 0.0)], g);
                }
                Light::Maximise => {
                    let c = light.glyph_colour();
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            centre + Vec2::new(-2.6, 2.0),
                            centre + Vec2::new(-2.6, -2.6),
                            centre + Vec2::new(2.0, -2.6),
                        ],
                        c,
                        Stroke::NONE,
                    ));
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            centre + Vec2::new(2.6, -2.0),
                            centre + Vec2::new(2.6, 2.6),
                            centre + Vec2::new(-2.0, 2.6),
                        ],
                        c,
                        Stroke::NONE,
                    ));
                }
            };
        }
        if response.clicked() {
            let command = match light {
                Light::Close => ViewportCommand::Close,
                Light::Minimise => ViewportCommand::Minimized(true),
                Light::Maximise => ViewportCommand::Maximized(!maximised),
            };
            ui.ctx().send_viewport_cmd(command);
        }
    }
}

/// A grip in the bottom-right corner, since a frameless window has no border to drag.
pub fn resize_grip(ctx: &egui::Context) {
    let screen = ctx.content_rect();
    let rect = Rect::from_min_size(screen.max - Vec2::splat(18.0), Vec2::splat(18.0));
    egui::Area::new(egui::Id::unique("resize-grip")).fixed_pos(rect.min).order(egui::Order::Foreground).show(
        ctx,
        |ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::drag());
            let response = response.on_hover_cursor(CursorIcon::ResizeNwSe);
            if response.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
            }
            let p = ui.painter();
            for i in 0..3 {
                let o = 4.0 + i as f32 * 4.0;
                p.line_segment(
                    [rect.max - Vec2::new(o, 3.0), rect.max - Vec2::new(3.0, o)],
                    Stroke::new(1.5, style::ink_soft()),
                );
            }
        },
    );
}
