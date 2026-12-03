//! Desktop widgets. A widget is a folder with widget.toml and widget.svg; the SVG uses {{placeholders}}
//! that are filled with live values (see data.rs). No code from a widget ever runs, which keeps shared widgets safe.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use resvg::tiny_skia::{Pixmap, Transform};
use serde::Deserialize;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

use crate::data::{self, Sys, WeatherSlot};
use crate::draw::{self, Panel, Svg};
use crate::layered::Surface;
use crate::theme::{Theme, fill};
use crate::{config, paths, shell};

pub const CLASS: PCWSTR = w!("WindowsillWidget");
const PAD: f32 = 40.0; // room around the card for its shadow
const T_REFRESH: usize = 1;
const T_FROST: usize = 2;
const T_FROST_GRAB: usize = 3;

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct WidgetDef {
    pub name: String,
    pub width: f32,
    pub height: f32,
    pub refresh: f32,
    pub glass: bool,
    pub radius: f32,
    pub anchor: String,
    pub margin: [f32; 2],
}
impl Default for WidgetDef {
    fn default() -> Self { Self { name: String::new(), width: 300.0, height: 150.0, refresh: 1.0, glass: true, radius: 24.0, anchor: "top-right".into(), margin: [48.0, 48.0] } }
}

struct Widget {
    id: String,
    hwnd: HWND,
    def: WidgetDef,
    template: String,
    uses_sys: bool,
    uses_weather: bool,
    s: f32,
    surf: Surface,
    shadow: Option<Pixmap>,
    last: String,
    drag: Option<(POINT, POINT)>,
}

struct Host {
    theme: Rc<Theme>,
    svg: Rc<Svg>,
    weather_cfg: config::WeatherCfg,
    weather: WeatherSlot,
    sys: Sys,
    widgets: Vec<Widget>,
}

thread_local! { static HOST: RefCell<Option<Host>> = const { RefCell::new(None) }; }

fn with<R>(hwnd: HWND, f: impl FnOnce(&mut Host, usize) -> R) -> Option<R> {
    HOST.with(|h| {
        let mut b = h.try_borrow_mut().ok()?;
        let host = b.as_mut()?;
        let i = host.widgets.iter().position(|w| w.hwnd == hwnd)?;
        Some(f(host, i))
    })
}

impl Host {
    fn vars(&mut self, i: usize) -> HashMap<String, String> {
        let mut v = self.theme.vars.clone();
        data::time_vars(&mut v);
        let w = &self.widgets[i];
        if w.uses_sys { self.sys.vars(&mut v); }
        if w.uses_weather { data::weather_vars(&self.weather, &self.weather_cfg, &self.theme.style, &mut v); }
        v
    }

    fn refresh(&mut self, i: usize, force: bool) {
        let v = self.vars(i);
        let svg_text = fill(&self.widgets[i].template, &v);
        if !force && svg_text == self.widgets[i].last { return; } // nothing changed: no redraw
        self.widgets[i].last = svg_text;
        self.paint(i);
    }

    fn paint(&mut self, i: usize) {
        let st = self.theme.style.clone();
        let svg = self.svg.clone();
        let w = &mut self.widgets[i];
        let s = w.s;
        draw::clear(&mut w.surf.pm);
        let card = Panel { x: PAD, y: PAD, w: w.def.width, h: w.def.height, r: w.def.radius };
        if w.def.glass {
            if w.shadow.is_none() { w.shadow = draw::panel_shadow(w.surf.pm.width(), w.surf.pm.height(), &card, s, &st); }
            if let Some(sh) = &w.shadow { w.surf.pm.draw_pixmap(0, 0, sh.as_ref(), &Default::default(), Transform::identity(), None); }
            draw::draw_panel(&mut w.surf.pm, &card, s, w.surf.frost.as_ref(), &st);
        }
        if let Some(tree) = svg.tree(&w.last) {
            let k = s * (w.def.width / tree.size().width());
            resvg::render(&tree, Transform::from_row(k, 0.0, 0.0, k, PAD * s, PAD * s), &mut w.surf.pm.as_mut());
        }
        w.surf.present();
    }
}

fn primary() -> (RECT, f32) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        (mi.rcWork, dx as f32 / 96.0)
    }
}

/// Keep the card itself fully on screen (its shadow margin may hang off the edge).
fn clamp(x: i32, y: i32, ww: i32, wh: i32, pad: i32, work: RECT) -> (i32, i32) {
    (x.clamp(work.left - pad, (work.right - ww + pad).max(work.left - pad)), y.clamp(work.top - pad, (work.bottom - wh + pad).max(work.top - pad)))
}

fn load_widget(id: &str) -> Option<(WidgetDef, String)> {
    let dir = paths::widgets_dir().join(id);
    let def: WidgetDef = toml::from_str(&std::fs::read_to_string(dir.join("widget.toml")).ok()?).ok()?;
    let template = std::fs::read_to_string(dir.join("widget.svg")).ok()?;
    if template.len() > 512 * 1024 { return None; } // keep shared widgets small
    Some((def, template))
}

pub fn register(inst: HINSTANCE) {
    let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: CLASS, hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() }, ..Default::default() };
    unsafe { RegisterClassW(&wc); }
}

pub fn start(inst: HINSTANCE, theme: Rc<Theme>, svg: Rc<Svg>, cfg: &config::Config, weather: WeatherSlot) {
    let (work, s) = primary();
    let mut host = Host { theme, svg, weather_cfg: cfg.weather.clone(), weather, sys: Sys::default(), widgets: vec![] };
    for wc in cfg.widgets.iter().filter(|w| w.enabled) {
        let Some((mut def, template)) = load_widget(&wc.id) else { continue };
        def.width = def.width.clamp(40.0, 2000.0);
        def.height = def.height.clamp(40.0, 2000.0);
        def.refresh = def.refresh.clamp(0.5, 3600.0);
        let (ww, wh) = (((def.width + PAD * 2.0) * s) as i32, ((def.height + PAD * 2.0) * s) as i32);
        let (mx, my) = ((def.margin[0] * s) as i32, (def.margin[1] * s) as i32);
        let pad = (PAD * s) as i32;
        let (ax, ay) = match def.anchor.as_str() {
            "top-left" => (work.left + mx - pad, work.top + my - pad),
            "bottom-left" => (work.left + mx - pad, work.bottom - my - wh + pad),
            "bottom-right" => (work.right - mx - ww + pad, work.bottom - my - wh + pad),
            "center" => (work.left + (work.right - work.left - ww) / 2, work.top + (work.bottom - work.top - wh) / 2),
            _ => (work.right - mx - ww + pad, work.top + my - pad),
        };
        let (x, y) = clamp(wc.x.unwrap_or(ax), wc.y.unwrap_or(ay), ww, wh, pad, work);
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let Ok(hwnd) = (unsafe { CreateWindowExW(ex, CLASS, w!("Windowsill widget"), WS_POPUP, x, y, ww, wh, None, None, Some(inst), None) }) else { continue };
        let mut surf = Surface::new(hwnd);
        surf.x = x; surf.y = y;
        surf.resize(ww as u32, wh as u32);
        host.widgets.push(Widget {
            id: wc.id.clone(), hwnd, uses_sys: template.contains("{{sys."), uses_weather: template.contains("{{weather."),
            def, template, s, surf, shadow: None, last: String::new(), drag: None,
        });
    }
    for i in 0..host.widgets.len() {
        host.refresh(i, true);
        let (hwnd, refresh) = (host.widgets[i].hwnd, host.widgets[i].def.refresh);
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetTimer(Some(hwnd), T_REFRESH, (refresh * 1000.0) as u32, None);
            SetTimer(Some(hwnd), T_FROST, 900 + i as u32 * 150, None);
        }
    }
    HOST.with(|h| *h.borrow_mut() = Some(host));
}

pub fn stop() {
    let host = HOST.with(|h| h.borrow_mut().take());
    if let Some(host) = host { for w in host.widgets { unsafe { let _ = DestroyWindow(w.hwnd); } } }
}

fn save_position(id: &str, x: i32, y: i32) {
    shell::edit_config(|c| if let Some(w) = c.widgets.iter_mut().find(|w| w.id == id) { w.x = Some(x); w.y = Some(y); });
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING => {
            // stay on the desktop, under every window
            let p = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
            p.hwndInsertAfter = HWND_BOTTOM;
            p.flags &= !SWP_NOZORDER;
            return LRESULT(0);
        }
        WM_TIMER => {
            with(hwnd, |h, i| match w.0 {
                T_REFRESH => h.refresh(i, false),
                T_FROST => { unsafe { let _ = KillTimer(Some(hwnd), T_FROST); } if h.widgets[i].def.glass { h.widgets[i].surf.frost_begin(); unsafe { SetTimer(Some(hwnd), T_FROST_GRAB, 60, None); } } }
                T_FROST_GRAB => {
                    unsafe { let _ = KillTimer(Some(hwnd), T_FROST_GRAB); }
                    let (blur, s) = (h.theme.style.blur, h.widgets[i].s);
                    if h.widgets[i].surf.frost_grab(blur, s) { h.paint(i); }
                    unsafe { SetTimer(Some(hwnd), T_FROST, 30_000, None); } // the wallpaper rarely changes
                }
                _ => {}
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            with(hwnd, |h, i| {
                let mut c = POINT::default();
                unsafe { let _ = GetCursorPos(&mut c); SetCapture(hwnd); }
                let wd = &mut h.widgets[i];
                wd.drag = Some((c, POINT { x: wd.surf.x, y: wd.surf.y }));
            });
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            with(hwnd, |h, i| {
                let wd = &mut h.widgets[i];
                if let Some((c0, p0)) = wd.drag {
                    let mut c = POINT::default();
                    unsafe { let _ = GetCursorPos(&mut c); }
                    let (work, s) = primary();
                    let pad = (PAD * s) as i32;
                    let (ww, wh) = (wd.surf.pm.width() as i32, wd.surf.pm.height() as i32);
                    (wd.surf.x, wd.surf.y) = clamp(p0.x + c.x - c0.x, p0.y + c.y - c0.y, ww, wh, pad, work);
                    wd.surf.present();
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let moved = with(hwnd, |h, i| {
                let wd = &mut h.widgets[i];
                unsafe { let _ = ReleaseCapture(); }
                let moved = wd.drag.take().map(|(_, p0)| p0.x != wd.surf.x || p0.y != wd.surf.y).unwrap_or(false);
                if moved { unsafe { SetTimer(Some(hwnd), T_FROST, 50, None); } }
                (wd.id.clone(), wd.surf.x, wd.surf.y, moved)
            });
            if let Some((id, x, y, true)) = moved { save_position(&id, x, y); }
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            let id = with(hwnd, |h, i| h.widgets[i].id.clone());
            let mut spec = vec![(1, "Hide this widget".to_string()), (2, "Put back in its corner".to_string()), (0, String::new())];
            spec.extend(shell::common_menu());
            let cmd = shell::show_menu(hwnd, &spec);
            if cmd != 0 && !shell::handle_common(cmd) {
                if let Some(id) = id {
                    shell::edit_config(|c| if let Some(wc) = c.widgets.iter_mut().find(|w| w.id == id) {
                        if cmd == 1 { wc.enabled = false; }
                        if cmd == 2 { wc.x = None; wc.y = None; }
                    });
                    shell::reload();
                }
            }
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
