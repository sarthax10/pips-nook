//! The settings app's look: cream paper, ink outlines and mustard accents, in the Nook's fonts.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Shadow, Stroke,
    TextStyle, Visuals,
};
use nook_core::bundled::FONTS;

pub const INK: Color32 = Color32::from_rgb(0x33, 0x26, 0x1E);
pub const INK_SOFT: Color32 = Color32::from_rgb(0x6B, 0x5A, 0x4C);
pub const PAPER: Color32 = Color32::from_rgb(0xF3, 0xE5, 0xCC);
pub const CREAM: Color32 = Color32::from_rgb(0xFB, 0xF3, 0xE2);
pub const SHADE: Color32 = Color32::from_rgb(0xE9, 0xDA, 0xBD);
pub const ACCENT: Color32 = Color32::from_rgb(0xD9, 0xA4, 0x41);
pub const TERRA: Color32 = Color32::from_rgb(0xD0, 0x71, 0x4A);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0xB9, 0x85, 0x2E);
pub const SAGE: Color32 = Color32::from_rgb(0x8E, 0xA4, 0x7A);

/// Whether the window has Windows' acrylic glass behind it. When it does, the page, sidebar and
/// cards are drawn see-through so the blur shows; otherwise they are solid.
static GLASS: AtomicBool = AtomicBool::new(false);

pub fn set_glass(on: bool) {
    GLASS.store(on, Ordering::Relaxed);
}

fn glassy(colour: Color32, alpha: u8) -> Color32 {
    if GLASS.load(Ordering::Relaxed) {
        Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), alpha)
    } else {
        colour
    }
}

/// The page background.
pub fn page_fill() -> Color32 {
    glassy(PAPER, 228)
}

/// The sidebar and title bar.
pub fn chrome_fill() -> Color32 {
    glassy(SHADE, 222)
}

/// Cards on a page.
pub fn card_fill() -> Color32 {
    glassy(CREAM, 242)
}

/// A warm highlighted card (the hello on Home).
pub fn accent_fill() -> Color32 {
    glassy(Color32::from_rgb(0xF2, 0xD2, 0x8E), 240)
}

/// Cards that sit back a little (tips, "add more").
pub fn quiet_fill() -> Color32 {
    glassy(SHADE, 232)
}

/// The hand-lettered font, for headings.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("nunito".into(), Arc::new(FontData::from_static(FONTS[0])));
    fonts.font_data.insert("patrick".into(), Arc::new(FontData::from_static(FONTS[1])));
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "nunito".into());
    }
    let mut display_fonts = vec!["patrick".to_string(), "nunito".to_string()];
    display_fonts.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(display(), display_fonts);
    ctx.set_fonts(fonts);

    let mut v = Visuals::light();
    v.override_text_color = Some(INK);
    v.panel_fill = PAPER;
    v.window_fill = CREAM;
    v.window_stroke = Stroke::new(2.0, INK);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(12);
    v.extreme_bg_color = CREAM;
    v.faint_bg_color = SHADE;
    v.hyperlink_color = TERRA;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.5, INK);
    v.popup_shadow = Shadow { offset: [0, 4], blur: 0, spread: 0, color: Color32::from_black_alpha(40) };
    v.window_shadow = v.popup_shadow;
    v.slider_trailing_fill = true;
    let radius = CornerRadius::same(10);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, CREAM),
        (&mut v.widgets.inactive, CREAM),
        (&mut v.widgets.hovered, SHADE),
        (&mut v.widgets.active, ACCENT),
        (&mut v.widgets.open, SHADE),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.corner_radius = radius;
        w.fg_stroke = Stroke::new(1.5, INK);
        w.bg_stroke = Stroke::new(1.5, INK);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.5, INK.gamma_multiply(0.25));
    ctx.set_visuals(v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        s.spacing.button_padding = egui::vec2(14.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.slider_width = 260.0;
        s.text_styles.insert(TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(15.0));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
        s.text_styles.insert(TextStyle::Heading, FontId::new(30.0, display()));
    });
}

/// A paper card with an ink outline and a little offset shadow, like a sticker.
pub fn card() -> Frame {
    Frame::new()
        .fill(card_fill())
        .stroke(Stroke::new(2.0, INK))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(16))
        .shadow(Shadow { offset: [0, 4], blur: 0, spread: 0, color: INK.gamma_multiply(0.22) })
}

pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(FontId::new(34.0, display())));
}

pub fn subheading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(FontId::new(22.0, display())));
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(INK_SOFT));
}

/// A button with a mustard fill, for the main action on a page.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(text).strong()).fill(ACCENT).stroke(Stroke::new(1.8, INK)))
}

pub fn rgb(c: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}
