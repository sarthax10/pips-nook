//! Right-click menus drawn in the theme instead of Windows' own.
//!
//! A menu is a small layered popup. Choosing an item posts [`WM_MENU_COMMAND`] with the item's id
//! to the window that opened it, so callers stay simple: open, then handle one message.
//! The menu closes when the user picks something, presses Esc, or clicks anywhere else.

use std::cell::RefCell;
use std::rc::Rc;

use nook_core::render::SvgRenderer;
use nook_core::theme::{Style, hex};
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::draw::{self, rgba, round_rect};
use crate::surface::Surface;

/// Posted to the owner window when an item is chosen; `wParam` is the item id.
pub const WM_MENU_COMMAND: u32 = WM_APP + 20;

const CLASS: PCWSTR = w!("PipsNookMenu");
const ROW_H: f32 = 30.0;
const SEP_H: f32 = 11.0;
const PAD: f32 = 8.0;
const SHADOW: f32 = 18.0;
const MIN_W: f32 = 190.0;

#[derive(Clone)]
pub enum Entry {
    Item { id: u32, label: String },
    Separator,
}

impl Entry {
    pub fn item(id: u32, label: impl Into<String>) -> Self {
        Entry::Item { id, label: label.into() }
    }
}

/// The look menus are drawn with; set by the shell whenever the theme loads.
struct Look {
    svg: Rc<SvgRenderer>,
    style: Style,
    font: String,
}

struct Open {
    owner: HWND,
    entries: Vec<Entry>,
    labels: Vec<Option<Pixmap>>,
    rows: Vec<(f32, f32)>,
    width: f32,
    hover: Option<usize>,
    s: f32,
    surface: Surface,
}

thread_local! {
    static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

pub fn register(instance: HINSTANCE) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: CLASS,
        // SAFETY: loading a stock cursor.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        ..Default::default()
    };
    // SAFETY: the class struct is fully initialised.
    unsafe { RegisterClassW(&class) };
}

pub fn set_look(svg: Rc<SvgRenderer>, style: Style, font: String) {
    LOOK.with(|l| *l.borrow_mut() = Some(Look { svg, style, font }));
}

/// Open a menu at the mouse pointer. Any menu already open is closed first.
pub fn show(owner: HWND, entries: Vec<Entry>) {
    close();
    let Some(look) = LOOK.with(|l| l.borrow().as_ref().map(|l| (l.svg.clone(), l.style.clone(), l.font.clone())))
    else {
        return;
    };
    let (svg, style, font) = look;
    let mut cursor = POINT::default();
    // SAFETY: out-pointer is valid.
    unsafe {
        let _ = GetCursorPos(&mut cursor);
    }

    // SAFETY: creating a popup window of a registered class.
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("Pip's Nook menu"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    }) else {
        return;
    };
    // SAFETY: valid window.
    let s = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;

    let ink = hex(style.ink);
    let labels: Vec<Option<Pixmap>> = entries
        .iter()
        .map(|e| match e {
            Entry::Item { label, .. } => label_pixmap(&svg, label, &font, &ink, s),
            Entry::Separator => None,
        })
        .collect();
    let width = labels.iter().flatten().map(|p| p.width() as f32 / s + 32.0).fold(MIN_W, f32::max);
    let mut y = PAD;
    let rows = entries
        .iter()
        .map(|e| {
            let h = if matches!(e, Entry::Separator) { SEP_H } else { ROW_H };
            let row = (y, h);
            y += h;
            row
        })
        .collect();
    let height = y + PAD;

    let (win_w, win_h) = (((width + SHADOW * 2.0) * s) as i32, ((height + SHADOW * 2.0) * s) as i32);
    let mut surface = Surface::new(hwnd);
    surface.resize(win_w as u32, win_h as u32);
    let (x, y) = place(cursor, win_w, win_h, (SHADOW * s) as i32);
    surface.x = x;
    surface.y = y;

    OPEN.with(|o| {
        *o.borrow_mut() = Some(Open { owner, entries, labels, rows, width, hover: None, s, surface });
    });
    paint(&style);
    // SAFETY: valid window; activating it lets us notice clicks elsewhere (WM_ACTIVATE).
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Open upwards from the pointer when there's no room below (the dock lives at the bottom).
fn place(at: POINT, w: i32, h: i32, shadow: i32) -> (i32, i32) {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: valid out-struct with cbSize set.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    let r = info.rcMonitor;
    let x = (at.x - shadow).clamp(r.left - shadow, r.right - w + shadow);
    let below = at.y - shadow;
    let y = if below + h - shadow > r.bottom { at.y - h + shadow } else { below };
    (x, y.clamp(r.top - shadow, r.bottom - h + shadow))
}

fn label_pixmap(svg: &SvgRenderer, text: &str, font: &str, ink: &str, s: f32) -> Option<Pixmap> {
    let w = svg.text_width(text, font, 800, 13.0).ceil() + 4.0;
    let doc = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="20"><text x="0" y="15" font-family="{}" font-weight="800" font-size="13" fill="{ink}">{}</text></svg>"#,
        nook_core::template::escape(font),
        nook_core::template::escape(text)
    );
    svg.scaled(&doc, s)
}

fn paint(style: &Style) {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let Some(m) = o.as_mut() else { return };
        let s = m.s;
        let t = Transform::from_scale(s, s);
        let pm = &mut m.surface.pm;
        draw::clear(pm);
        let (x0, y0) = (SHADOW, SHADOW);
        let h = m.rows.last().map_or(0.0, |(y, h)| y + h) + PAD;
        let panel = draw::Panel { x: x0, y: y0, w: m.width, h, r: 14.0 };
        if let Some(shadow) = draw::panel_shadow(pm.width(), pm.height(), &panel, s, style) {
            pm.draw_pixmap(0, 0, shadow.as_ref(), &Default::default(), Transform::identity(), None);
        }
        let Some(path) = round_rect(panel.x, panel.y, panel.w, panel.h, panel.r) else { return };
        let mut fill = Paint::default();
        fill.set_color(rgba(style.cream, 0.97));
        fill.anti_alias = true;
        pm.fill_path(&path, &fill, FillRule::Winding, t, None);

        for (i, entry) in m.entries.iter().enumerate() {
            let (ry, rh) = m.rows[i];
            match entry {
                Entry::Separator => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(x0 + 14.0, y0 + ry + rh / 2.0);
                    pb.line_to(x0 + m.width - 14.0, y0 + ry + rh / 2.0);
                    if let Some(line) = pb.finish() {
                        let stroke =
                            Stroke { width: 1.6, dash: StrokeDash::new(vec![5.0, 4.0], 0.0), ..Default::default() };
                        let mut p = Paint::default();
                        p.set_color(rgba(style.ink, 0.35));
                        pm.stroke_path(&line, &p, &stroke, t, None);
                    }
                }
                Entry::Item { .. } => {
                    if m.hover == Some(i) {
                        if let Some(row) = round_rect(x0 + 6.0, y0 + ry + 1.0, m.width - 12.0, rh - 2.0, 9.0) {
                            let mut p = Paint::default();
                            p.set_color(rgba(style.accent, 0.55));
                            p.anti_alias = true;
                            pm.fill_path(&row, &p, FillRule::Winding, t, None);
                        }
                    }
                    if let Some(label) = &m.labels[i] {
                        let (lx, ly) = (((x0 + 16.0) * s) as i32, ((y0 + ry + (rh - 20.0) / 2.0) * s) as i32);
                        pm.draw_pixmap(lx, ly, label.as_ref(), &Default::default(), Transform::identity(), None);
                    }
                }
            }
        }
        let mut ink = Paint::default();
        ink.set_color(rgba(style.ink, 1.0));
        ink.anti_alias = true;
        pm.stroke_path(&path, &ink, &Stroke { width: 2.2, ..Default::default() }, t, None);
        m.surface.present();
    });
}

fn row_at(m: &Open, y_px: i32) -> Option<usize> {
    let y = y_px as f32 / m.s - SHADOW;
    m.rows.iter().position(|(ry, rh)| y >= *ry && y < ry + rh).filter(|&i| matches!(m.entries[i], Entry::Item { .. }))
}

/// Close the open menu, if any.
pub fn close() {
    if let Some(m) = OPEN.with(|o| o.borrow_mut().take()) {
        // SAFETY: destroying our own popup.
        unsafe {
            let _ = DestroyWindow(m.surface.hwnd);
        }
    }
}

fn choose(index: usize) {
    let picked = OPEN.with(|o| {
        o.borrow().as_ref().and_then(|m| match &m.entries[index] {
            Entry::Item { id, .. } => Some((m.owner, *id)),
            Entry::Separator => None,
        })
    });
    close();
    if let Some((owner, id)) = picked {
        // SAFETY: posting a plain message to the window that opened the menu.
        unsafe {
            let _ = PostMessageW(Some(owner), WM_MENU_COMMAND, WPARAM(id as usize), LPARAM(0));
        }
    }
}

fn current_style() -> Option<Style> {
    LOOK.with(|l| l.borrow().as_ref().map(|l| l.style.clone()))
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let changed = OPEN.with(|o| {
                let mut o = o.borrow_mut();
                let m = o.as_mut()?;
                let hover = row_at(m, y);
                (hover != m.hover).then(|| m.hover = hover)
            });
            if changed.is_some() {
                if let Some(style) = current_style() {
                    paint(&style);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(i) = OPEN.with(|o| o.borrow().as_ref().and_then(|m| row_at(m, y))) {
                choose(i);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => {
            close();
            LRESULT(0)
        }
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => {
            close();
            LRESULT(0)
        }
        // SAFETY: default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
