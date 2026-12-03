//! Drawing primitives shared by the dock, widgets and menus: glass panels, shadows, dots, tooltips.

use nook_core::render::SvgRenderer;
use nook_core::template::escape;
use nook_core::theme::{Rgb, Style};
use resvg::tiny_skia::{self as sk, Color, FillRule, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

use crate::platform::Image;

pub fn rgba(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, (a * 255.0).round() as u8)
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

pub fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<sk::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.5523 * r; // circle-ish corners from cubic curves
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

pub fn image_to_pixmap(img: &Image) -> Option<Pixmap> {
    let size = sk::IntSize::from_wh(img.w, img.h)?;
    Pixmap::from_vec(img.rgba.clone(), size)
}

/// Fit any picture into a square of `px`, keeping its proportions.
pub fn fit_square(src: &Pixmap, px: u32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(px, px)?;
    let s = px as f32 / src.width().max(src.height()) as f32;
    let (dx, dy) = ((px as f32 - src.width() as f32 * s) / 2.0, (px as f32 - src.height() as f32 * s) / 2.0);
    let pp = sk::PixmapPaint { quality: sk::FilterQuality::Bicubic, ..Default::default() };
    pm.draw_pixmap(0, 0, src.as_ref(), &pp, Transform::from_row(s, 0.0, 0.0, s, dx, dy), None);
    Some(pm)
}

/// A soft drop shadow for an icon: its silhouette, blurred and tinted ink.
pub fn shadow_of(icon: &Pixmap, radius: usize, alpha: f32, ink: Rgb) -> Pixmap {
    let (w, h) = (icon.width() as usize, icon.height() as usize);
    let mut a: Vec<f32> = icon.data().chunks(4).map(|p| p[3] as f32).collect();
    box_blur_channel(&mut a, w, h, radius);
    box_blur_channel(&mut a, w, h, radius);
    let mut pm = Pixmap::new(w as u32, h as u32).unwrap();
    for (i, p) in pm.data_mut().chunks_mut(4).enumerate() {
        let al = (a[i] * alpha).clamp(0.0, 255.0);
        p[0] = (ink.0 as f32 * al / 255.0) as u8;
        p[1] = (ink.1 as f32 * al / 255.0) as u8;
        p[2] = (ink.2 as f32 * al / 255.0) as u8;
        p[3] = al as u8;
    }
    pm
}

fn box_blur_channel(v: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let mut tmp = vec![0f32; v.len()];
    let n = (2 * r + 1) as f32;
    for y in 0..h {
        let row = &v[y * w..(y + 1) * w];
        let mut acc: f32 = (0..=2 * r).map(|i| row[(i as isize - r as isize).clamp(0, w as isize - 1) as usize]).sum();
        for x in 0..w {
            tmp[y * w + x] = acc / n;
            let add = (x + r + 1).min(w - 1);
            let sub = (x as isize - r as isize).clamp(0, w as isize - 1) as usize;
            acc += row[add] - row[sub];
        }
    }
    for x in 0..w {
        let mut acc: f32 =
            (0..=2 * r).map(|i| tmp[((i as isize - r as isize).clamp(0, h as isize - 1) as usize) * w + x]).sum();
        for y in 0..h {
            v[y * w + x] = acc / n;
            let add = (y + r + 1).min(h - 1);
            let sub = (y as isize - r as isize).clamp(0, h as isize - 1) as usize;
            acc += tmp[add * w + x] - tmp[sub * w + x];
        }
    }
}

/// Blur a screenshot for the frosted glass: half size, three box passes, a little more colour and light.
pub fn frost(img: &Image, radius: usize) -> Option<Pixmap> {
    let radius = radius.max(1);
    let (w, h) = ((img.w / 2).max(1) as usize, (img.h / 2).max(1) as usize);
    let mut ch = [vec![0f32; w * h], vec![0f32; w * h], vec![0f32; w * h]];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * 2) * img.w as usize + x * 2) * 4;
            for c in 0..3 {
                ch[c][y * w + x] = img.rgba[i + c] as f32;
            }
        }
    }
    for c in ch.iter_mut() {
        for _ in 0..3 {
            box_blur_channel(c, w, h, radius);
        }
    }
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    for (i, p) in pm.data_mut().chunks_mut(4).enumerate() {
        let (r, g, b) = (ch[0][i], ch[1][i], ch[2][i]);
        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        for (c, v) in [r, g, b].into_iter().enumerate() {
            p[c] = ((l + (v - l) * 1.5) * 1.1).clamp(0.0, 255.0) as u8; // saturate 1.5, brighten 1.1
        }
        p[3] = 255;
    }
    Some(pm)
}

pub struct Panel {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
}

/// Shadows under the panel (drawn outside it only, like CSS box-shadow).
pub fn panel_shadow(width: u32, height: u32, p: &Panel, s: f32, st: &Style) -> Option<Pixmap> {
    let mut layer = Pixmap::new(width, height)?;
    let t = Transform::from_scale(s, s);
    // soft shadow: 0 14px 32px rgba(20,12,6,.32)
    let mut soft = Pixmap::new(width, height)?;
    let path = round_rect(p.x, p.y + 14.0, p.w, p.h, p.r)?;
    soft.fill_path(&path, &paint(Color::from_rgba8(20, 12, 6, 255)), FillRule::Winding, t, None);
    let (w, h) = (width as usize, height as usize);
    let mut a: Vec<f32> = soft.data().chunks(4).map(|q| q[3] as f32).collect();
    for _ in 0..3 {
        box_blur_channel(&mut a, w, h, (9.0 * s) as usize);
    }
    for (i, q) in layer.data_mut().chunks_mut(4).enumerate() {
        let al = a[i] * 0.32;
        q[0] = (20.0 * al / 255.0) as u8;
        q[1] = (12.0 * al / 255.0) as u8;
        q[2] = (6.0 * al / 255.0) as u8;
        q[3] = al as u8;
    }
    // sticker shadow: 0 5px 0 rgba(51,38,30,.28)
    let hard = round_rect(p.x, p.y + 5.0, p.w, p.h, p.r)?;
    layer.fill_path(&hard, &paint(rgba(st.ink, 0.28)), FillRule::Winding, t, None);
    // cut the panel's own area out
    let panel = round_rect(p.x, p.y, p.w, p.h, p.r)?;
    let mut clear = paint(Color::BLACK);
    clear.blend_mode = sk::BlendMode::Clear;
    layer.fill_path(&panel, &clear, FillRule::Winding, t, None);
    Some(layer)
}

fn shaded(shader: sk::Shader<'_>) -> Paint<'_> {
    Paint { shader, anti_alias: true, ..Default::default() }
}

/// A glass panel: the blurred view behind it (`frost`, a half-size capture of the whole window),
/// the theme's tint, a sheen, the stitched inner edge and the ink outline.
pub fn draw_panel(pm: &mut Pixmap, p: &Panel, s: f32, frost: Option<&Pixmap>, st: &Style) {
    let t = Transform::from_scale(s, s);
    let Some(path) = round_rect(p.x, p.y, p.w, p.h, p.r) else { return };

    if let Some(frost) = frost {
        // the pattern lives in DIP space like the path, so undo the scale and the half-size capture
        let k = 2.0 / s;
        let pattern = sk::Pattern::new(
            frost.as_ref(),
            sk::SpreadMode::Pad,
            sk::FilterQuality::Bilinear,
            1.0,
            Transform::from_scale(k, k),
        );
        pm.fill_path(&path, &shaded(pattern), FillRule::Winding, t, None);
    }

    let vertical = |stops: Vec<sk::GradientStop>, height: f32| {
        sk::LinearGradient::new(
            sk::Point::from_xy(0.0, p.y),
            sk::Point::from_xy(0.0, p.y + height),
            stops,
            sk::SpreadMode::Pad,
            Transform::identity(),
        )
    };
    let tint = st.glass_opacity;
    let washes = [
        vertical(
            vec![
                sk::GradientStop::new(0.0, rgba(st.glass, tint * 0.8)),
                sk::GradientStop::new(1.0, rgba(st.glass, (tint * 1.3).min(1.0))),
            ],
            p.h,
        ),
        vertical(
            vec![
                sk::GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 66)),
                sk::GradientStop::new(0.38, Color::from_rgba8(255, 255, 255, 13)),
                sk::GradientStop::new(0.6, Color::from_rgba8(255, 255, 255, 0)),
            ],
            p.h,
        ),
    ];
    for wash in washes.into_iter().flatten() {
        pm.fill_path(&path, &shaded(wash), FillRule::Winding, t, None);
    }

    if st.stitch {
        if let Some(inner) = round_rect(p.x + 5.0, p.y + 5.0, p.w - 10.0, p.h - 10.0, (p.r - 6.0).max(0.0)) {
            let dash = Stroke { width: 1.5, dash: StrokeDash::new(vec![5.0, 4.0], 0.0), ..Default::default() };
            pm.stroke_path(&inner, &paint(rgba(st.ink, 0.30)), &dash, t, None);
        }
    }
    let highlight = vertical(
        vec![
            sk::GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 150)),
            sk::GradientStop::new(1.0, Color::from_rgba8(255, 255, 255, 0)),
        ],
        12.0,
    );
    if let (Some(edge), Some(highlight)) =
        (round_rect(p.x + 2.0, p.y + 2.0, p.w - 4.0, p.h - 4.0, p.r - 2.0), highlight)
    {
        pm.stroke_path(&edge, &shaded(highlight), &Stroke { width: 1.5, ..Default::default() }, t, None);
    }
    if st.outline > 0.0 {
        pm.stroke_path(&path, &paint(rgba(st.ink, 1.0)), &Stroke { width: st.outline, ..Default::default() }, t, None);
    }
}

pub fn draw_sep(pm: &mut Pixmap, x: f32, y0: f32, y1: f32, s: f32, ink: Rgb) {
    let mut pb = PathBuilder::new();
    pb.move_to(x, y0);
    pb.line_to(x, y1);
    if let Some(path) = pb.finish() {
        let st = Stroke { width: 2.0, dash: StrokeDash::new(vec![5.0, 4.0], 0.0), ..Default::default() };
        pm.stroke_path(&path, &paint(rgba(ink, 0.45)), &st, Transform::from_scale(s, s), None);
    }
}

pub fn draw_icon(pm: &mut Pixmap, icon: &Pixmap, shadow: &Pixmap, x: f32, y: f32, size: f32, s: f32) {
    let k = size * s / icon.width() as f32;
    let pp = sk::PixmapPaint { quality: sk::FilterQuality::Bicubic, ..Default::default() };
    pm.draw_pixmap(0, 0, shadow.as_ref(), &pp, Transform::from_row(k, 0.0, 0.0, k, x * s, (y + 3.0) * s), None);
    pm.draw_pixmap(0, 0, icon.as_ref(), &pp, Transform::from_row(k, 0.0, 0.0, k, x * s, y * s), None);
}

pub fn draw_dots(pm: &mut Pixmap, cx: f32, y: f32, n: usize, active: bool, s: f32, st: &Style) {
    if n == 0 {
        return;
    }
    let t = Transform::from_scale(s, s);
    let widths: Vec<f32> = (0..n).map(|i| if i == 0 && active { 14.0 } else { 6.0 }).collect();
    let total: f32 = widths.iter().sum::<f32>() + 3.0 * (n as f32 - 1.0);
    let mut x = cx - total / 2.0;
    for (i, w) in widths.iter().enumerate() {
        if let Some(path) = round_rect(x, y, *w, 6.0, 3.0) {
            if i == 0 && active {
                pm.fill_path(&path, &paint(rgba(st.accent, 1.0)), FillRule::Winding, t, None);
                pm.stroke_path(&path, &paint(rgba(st.ink, 1.0)), &Stroke { width: 1.5, ..Default::default() }, t, None);
            } else {
                pm.fill_path(&path, &paint(rgba(st.ink, 0.75)), FillRule::Winding, t, None);
            }
        }
        x += w + 3.0;
    }
}

/// Ink speech-bubble label above an icon.
pub fn tooltip(svg: &SvgRenderer, text: &str, s: f32, st: &Style, font: &str) -> Option<Pixmap> {
    let tw = svg.text_width(text, font, 800, 13.0);
    let (w, h) = (tw + 22.0, 28.0);
    let ink = format!("#{:02X}{:02X}{:02X}", st.ink.0, st.ink.1, st.ink.2);
    let cream = format!("#{:02X}{:02X}{:02X}", st.cream.0, st.cream.1, st.cream.2);
    let doc = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">
        <rect x="0" y="0" width="{w}" height="{h}" rx="10" fill="{ink}"/>
        <path d="M{a} {h} L{b} {c} L{d} {h} Z" fill="{ink}"/>
        <text x="11" y="19" font-family="{font}" font-weight="800" font-size="13" fill="{cream}">{t}</text></svg>"##,
        W = w,
        H = h + 7.0,
        w = w,
        h = h,
        a = w / 2.0 - 6.0,
        b = w / 2.0,
        c = h + 6.0,
        d = w / 2.0 + 6.0,
        ink = ink,
        cream = cream,
        font = escape(font),
        t = escape(text)
    );
    let tree = svg.parse(&doc)?;
    let mut pm = Pixmap::new(((w) * s).ceil() as u32, ((h + 7.0) * s).ceil() as u32)?;
    resvg::render(&tree, Transform::from_scale(s, s), &mut pm.as_mut());
    Some(pm)
}

pub fn clear(pm: &mut Pixmap) {
    pm.fill(Color::TRANSPARENT);
}
