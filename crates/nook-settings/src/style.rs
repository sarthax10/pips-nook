//! The settings app's look: the selected theme's colours (paper, ink outlines, accent) on frosted
//! glass, in the Nook's fonts.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Shadow, Stroke,
    TextStyle, Visuals,
};
use nook_core::bundled::FONTS;
use nook_core::theme::{Rgb, Theme, mix, parse_hex};

/// The colours the settings app is drawn in, taken from the selected theme.
#[derive(Clone, Copy)]
struct Palette {
    ink: Color32,
    ink_soft: Color32,
    paper: Color32,
    cream: Color32,
    shade: Color32,
    accent: Color32,
    accent_dark: Color32,
    accent_tint: Color32,
    terra: Color32,
    leaf: Color32,
    dark: bool,
}

impl Palette {
    /// Cozy, used until the theme is known.
    const COZY: Palette = Palette {
        ink: Color32::from_rgb(0x33, 0x26, 0x1E),
        ink_soft: Color32::from_rgb(0x6B, 0x5A, 0x4C),
        paper: Color32::from_rgb(0xF3, 0xE5, 0xCC),
        cream: Color32::from_rgb(0xFB, 0xF3, 0xE2),
        shade: Color32::from_rgb(0xE9, 0xDA, 0xBD),
        accent: Color32::from_rgb(0xD9, 0xA4, 0x41),
        accent_dark: Color32::from_rgb(0xB9, 0x85, 0x2E),
        accent_tint: Color32::from_rgb(0xF2, 0xD2, 0x8E),
        terra: Color32::from_rgb(0xD0, 0x71, 0x4A),
        leaf: Color32::from_rgb(0x8E, 0xA4, 0x7A),
        dark: false,
    };

    fn from_theme(theme: &Theme) -> Palette {
        let st = &theme.style;
        let var = |k: &str, fallback: Rgb| {
            theme.vars.get(&format!("color.{k}")).and_then(|v| parse_hex(v)).unwrap_or(fallback)
        };
        let shade = var("shade", mix(st.cream, st.ink, 0.12));
        let luminance = |c: Rgb| 0.2126 * f32::from(c.0) + 0.7152 * f32::from(c.1) + 0.0722 * f32::from(c.2);
        let dark = luminance(st.cream) < luminance(st.ink);
        Palette {
            ink: rgb(st.ink),
            ink_soft: rgb(mix(st.ink, st.cream, 0.38)),
            paper: rgb(mix(st.cream, shade, 0.55)),
            cream: rgb(st.cream),
            shade: rgb(shade),
            accent: rgb(st.accent),
            accent_dark: rgb(var("accent_dark", mix(st.accent, st.ink, 0.22))),
            // on dark themes a strong accent wash turns muddy, so it stays a hint
            accent_tint: rgb(mix(st.cream, st.accent, if dark { 0.16 } else { 0.42 })),
            terra: rgb(mix((0xD0, 0x71, 0x4A), st.ink, 0.1)),
            leaf: rgb(var("leaf", (0x8E, 0xA4, 0x7A))),
            dark,
        }
    }
}

static PALETTE: RwLock<Palette> = RwLock::new(Palette::COZY);

fn palette() -> Palette {
    PALETTE.read().map_or(Palette::COZY, |p| *p)
}

pub fn ink() -> Color32 {
    palette().ink
}
pub fn ink_soft() -> Color32 {
    palette().ink_soft
}
pub fn shade() -> Color32 {
    palette().shade
}
pub fn accent() -> Color32 {
    palette().accent
}
pub fn accent_dark() -> Color32 {
    palette().accent_dark
}
pub fn terra() -> Color32 {
    palette().terra
}
pub fn leaf() -> Color32 {
    palette().leaf
}
/// Text colour on an accent fill: the theme's dark colour, so it reads on light and dark themes.
pub fn on_accent() -> Color32 {
    let p = palette();
    if p.dark { p.cream } else { p.ink }
}
/// Whether the selected theme is a dark one.
pub fn is_dark() -> bool {
    palette().dark
}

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

/// The page background: the most see-through, so the glass shows.
pub fn page_fill() -> Color32 {
    glassy(palette().paper, 175)
}

/// The sidebar and title bar.
pub fn chrome_fill() -> Color32 {
    glassy(palette().shade, 165)
}

/// Cards on a page: solid enough to read on any wallpaper.
pub fn card_fill() -> Color32 {
    glassy(palette().cream, 214)
}

/// A highlighted card (the hello on Home).
pub fn accent_fill() -> Color32 {
    glassy(palette().accent_tint, 214)
}

/// Cards that sit back a little (tips, "add more").
pub fn quiet_fill() -> Color32 {
    glassy(palette().shade, 196)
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
    apply_visuals(ctx);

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

/// Use `theme`'s colours from now on.
pub fn apply_theme(ctx: &egui::Context, theme: &Theme) {
    if let Ok(mut p) = PALETTE.write() {
        *p = Palette::from_theme(theme);
    }
    apply_visuals(ctx);
    crate::window::set_dark(is_dark());
}

fn apply_visuals(ctx: &egui::Context) {
    let Palette { ink, paper, cream, shade, accent, terra, dark, .. } = palette();
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.override_text_color = Some(ink);
    v.panel_fill = paper;
    v.window_fill = cream;
    v.window_stroke = Stroke::new(2.0, ink);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(12);
    v.extreme_bg_color = cream;
    v.faint_bg_color = shade;
    v.hyperlink_color = terra;
    v.selection.bg_fill = accent;
    v.selection.stroke = Stroke::new(1.5, ink);
    v.popup_shadow = Shadow { offset: [0, 4], blur: 0, spread: 0, color: Color32::from_black_alpha(40) };
    v.window_shadow = v.popup_shadow;
    v.slider_trailing_fill = true;
    let radius = CornerRadius::same(10);
    for (w, fill) in [
        (&mut v.widgets.noninteractive, cream),
        (&mut v.widgets.inactive, cream),
        (&mut v.widgets.hovered, shade),
        (&mut v.widgets.active, accent),
        (&mut v.widgets.open, shade),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.corner_radius = radius;
        w.fg_stroke = Stroke::new(1.5, ink);
        w.bg_stroke = Stroke::new(1.5, ink);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.5, ink.gamma_multiply(0.25));
    ctx.set_visuals(v);
}

/// A paper card with an ink outline and a little offset shadow, like a sticker.
pub fn card() -> Frame {
    Frame::new()
        .fill(card_fill())
        .stroke(Stroke::new(2.0, ink()))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(16))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 0,
            spread: 0,
            color: ink().gamma_multiply(if is_dark() { 0.12 } else { 0.22 }),
        })
}

pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(FontId::new(34.0, display())));
}

pub fn subheading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(FontId::new(22.0, display())));
}

pub fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(ink_soft()));
}

/// A button with a mustard fill, for the main action on a page.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    // text on the accent is the theme's dark colour, so it reads on light and dark themes
    ui.add(
        egui::Button::new(egui::RichText::new(text).strong().color(on_accent()))
            .fill(accent())
            .stroke(Stroke::new(1.8, if is_dark() { accent_dark() } else { ink() })),
    )
}

pub fn rgb(c: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}
