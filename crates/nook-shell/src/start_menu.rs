//! The Start menu, in the theme but laid out the way people know: search on top, every app A to Z
//! on the left, the dock's pinned apps on the right, and you, settings and power at the bottom.
//! Typing searches straight away; arrows and Enter pick a result.
//!
//! Like the themed menus it is one layered popup, open while it has the focus. The app list comes
//! from Windows' own "All apps" folder, so desktop programs and Store apps are both there; apps
//! with an icon in the theme get that icon, the rest keep Windows' one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use nook_core::render::SvgRenderer;
use nook_core::template::escape;
use nook_core::theme::{Theme, hex};
use resvg::tiny_skia::{Pixmap, Transform};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::app::{self, CommonCommand};
use crate::draw::{self, Panel};
use crate::pins::{self, Pin};
use crate::platform::start::{self, StartApp};
use crate::platform::{apps, icons};
use crate::surface::Surface;

const CLASS: PCWSTR = w!("PipsNookStart");
const W: f32 = 640.0;
const H: f32 = 600.0;
const SHADOW: f32 = 26.0;
const PAD: f32 = 20.0;
const TOP: f32 = 84.0;
const FOOT_Y: f32 = H - 60.0;
/// The A–Z list on the left.
const LIST_W: f32 = 240.0;
const ROW_H: f32 = 36.0;
const LIST_ROWS: usize = 11;
/// The pinned grid on the right.
const GRID_X: f32 = PAD + LIST_W + 22.0;
const COLS: usize = 4;
const CELL_W: f32 = (W - GRID_X - PAD) / COLS as f32;
const CELL_H: f32 = 88.0;
const GRID_ROWS: usize = 4;
/// Search results under the best match.
const RESULT_ROWS: usize = 8;
const BEST_H: f32 = 56.0;
const POWER: [(Power, &str); 5] = [
    (Power::Lock, "Lock"),
    (Power::SignOut, "Sign out"),
    (Power::Restart, "Restart"),
    (Power::ShutDown, "Shut down"),
    (Power::WindowsStart, "Windows Start menu"),
];
const LIST_FRESH: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Power {
    Lock,
    SignOut,
    Restart,
    ShutDown,
    WindowsStart,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    /// Index into `apps`.
    App(usize),
    /// Index into `pins`.
    Pin(usize),
    Settings,
    PowerButton,
    Power(Power),
}

struct Look {
    theme: Rc<Theme>,
    svg: Rc<SvgRenderer>,
}

struct Open {
    surface: Surface,
    s: f32,
    query: String,
    apps: Rc<Vec<StartApp>>,
    pins: Vec<Pin>,
    /// Search results (indexes into `apps`), best first.
    results: Vec<usize>,
    /// The highlighted result, moved with the arrow keys.
    selected: usize,
    /// First visible row of the A–Z list.
    scroll: usize,
    hover: Option<Hit>,
    power_open: bool,
    user: String,
}

thread_local! {
    static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    static LIST: RefCell<Option<(Instant, Rc<Vec<StartApp>>)>> = const { RefCell::new(None) };
    static ICONS: RefCell<HashMap<String, Option<Pixmap>>> = RefCell::new(HashMap::new());
    static CLOSED_AT: RefCell<Option<Instant>> = const { RefCell::new(None) };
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

/// Called whenever the theme loads.
pub fn set_look(theme: Rc<Theme>, svg: Rc<SvgRenderer>) {
    close();
    ICONS.with(|i| i.borrow_mut().clear());
    LOOK.with(|l| *l.borrow_mut() = Some(Look { theme, svg }));
}

/// Open the menu, or close it if it's open.
pub fn toggle() {
    if OPEN.with(|o| o.borrow().is_some()) {
        close();
        return;
    }
    // the click on Start that took the focus away has already closed it
    if CLOSED_AT.with(|c| c.borrow().is_some_and(|t| t.elapsed() < Duration::from_millis(250))) {
        return;
    }
    show();
}

pub fn close() {
    if let Some(m) = OPEN.with(|o| o.borrow_mut().take()) {
        CLOSED_AT.with(|c| *c.borrow_mut() = Some(Instant::now()));
        // SAFETY: destroying our own popup.
        unsafe {
            let _ = DestroyWindow(m.surface.hwnd);
        }
    }
}

fn app_list() -> Rc<Vec<StartApp>> {
    LIST.with(|l| {
        let mut l = l.borrow_mut();
        if let Some((at, list)) = l.as_ref() {
            if at.elapsed() < LIST_FRESH {
                return list.clone();
            }
        }
        let list = Rc::new(start::list_apps());
        *l = Some((Instant::now(), list.clone()));
        list
    })
}

fn show() {
    if LOOK.with(|l| l.borrow().is_none()) {
        return;
    }
    let mut cursor = POINT::default();
    // SAFETY: out-pointer is valid; creating a popup of a registered class.
    let created = unsafe {
        let _ = GetCursorPos(&mut cursor);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("Pip's Nook Start"),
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
    };
    let Ok(hwnd) = created else { return };
    // SAFETY: valid window.
    let s = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
    let (win_w, win_h) = (((W + SHADOW * 2.0) * s) as i32, ((H + SHADOW * 2.0) * s) as i32);
    let mut surface = Surface::new(hwnd);
    surface.resize(win_w as u32, win_h as u32);
    (surface.x, surface.y) = place(cursor, win_w, win_h, s);

    let open = Open {
        surface,
        s,
        query: String::new(),
        apps: app_list(),
        pins: pins::load(),
        results: Vec::new(),
        selected: 0,
        scroll: 0,
        hover: None,
        power_open: false,
        user: std::env::var("USERNAME").unwrap_or_default(),
    };
    OPEN.with(|o| *o.borrow_mut() = Some(open));
    paint();
    // SAFETY: valid window; the focus brings typing here and lets us notice clicks elsewhere.
    // Re-asserting the topmost spot puts it above other always-on-top windows too.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Above the pointer (the Start button sits on the dock), kept on the screen.
fn place(at: POINT, w: i32, h: i32, s: f32) -> (i32, i32) {
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: valid out-struct with cbSize set.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    let r = info.rcMonitor;
    let shadow = (SHADOW * s) as i32;
    let x = (at.x - (40.0 * s) as i32 - shadow).clamp(r.left - shadow, r.right - w + shadow);
    let y = (at.y - (50.0 * s) as i32 - h + shadow).clamp(r.top - shadow, r.bottom - h + shadow);
    (x, y)
}

/// Apps matching `query`, best first: names that start with it, then words that do, then the rest.
fn search(apps: &[StartApp], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u8, usize)> = apps
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let name = a.name.to_lowercase();
            if name.starts_with(&q) {
                Some((0, i))
            } else if name.split([' ', '-', '.']).any(|w| w.starts_with(&q)) {
                Some((1, i))
            } else {
                name.contains(&q).then_some((2, i))
            }
        })
        .collect();
    found.sort_by_key(|&(rank, i)| (rank, i));
    found.into_iter().map(|(_, i)| i).collect()
}

fn max_scroll(m: &Open) -> usize {
    m.apps.len().saturating_sub(LIST_ROWS)
}

fn searching(m: &Open) -> bool {
    !m.query.trim().is_empty()
}

fn cached_icon(key: String, make: impl FnOnce() -> Option<Pixmap>) -> Option<Pixmap> {
    if let Some(cached) = ICONS.with(|i| i.borrow().get(&key).cloned()) {
        return cached;
    }
    let pixmap = make();
    ICONS.with(|i| i.borrow_mut().insert(key, pixmap.clone()));
    pixmap
}

/// The theme's drawing if it has one, otherwise Windows' icon.
fn app_icon(look: &Look, app: &StartApp, px: u32) -> Option<Pixmap> {
    cached_icon(format!("app:{}@{px}", app.id), || {
        start::icon_names(app)
            .iter()
            .find_map(|name| look.theme.app_icon(&format!("{name}.exe")).cloned())
            .and_then(|svg| look.svg.square(&svg, px))
            .or_else(|| draw::fit_square(&draw::image_to_pixmap(&start::app_icon(&app.id)?)?, px))
    })
}

fn pin_icon(look: &Look, pin: &Pin, px: u32) -> Option<Pixmap> {
    cached_icon(format!("pin:{}@{px}", pin.id), || {
        look.theme
            .app_icon(&pin.exe)
            .and_then(|svg| look.svg.square(svg, px))
            .or_else(|| draw::fit_square(&draw::image_to_pixmap(&icons::file_icon(&pin.open)?)?, px))
    })
}

fn shorten(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        name.to_string()
    } else {
        format!("{}…", name.chars().take(max - 1).collect::<String>().trim_end())
    }
}

/// Row `i` of the power list, which opens upwards from the power button: (x, y, w, h).
fn power_row(i: usize) -> (f32, f32, f32, f32) {
    let (w, h) = (200.0, 34.0);
    (W - PAD - w, FOOT_Y - 16.0 - (POWER.len() - i) as f32 * h, w, h)
}

fn result_row_y(row: usize) -> f32 {
    TOP + 30.0 + BEST_H + 30.0 + row as f32 * ROW_H
}

fn hit_at(m: &Open, x_px: i32, y_px: i32) -> Option<Hit> {
    let (x, y) = (x_px as f32 / m.s - SHADOW, y_px as f32 / m.s - SHADOW);
    if m.power_open {
        for (i, (power, _)) in POWER.iter().enumerate() {
            let (px, py, pw, ph) = power_row(i);
            if (px..px + pw).contains(&x) && (py..py + ph).contains(&y) {
                return Some(Hit::Power(*power));
            }
        }
    }
    if (FOOT_Y..FOOT_Y + 40.0).contains(&y) {
        if (W - PAD - 40.0..W - PAD).contains(&x) {
            return Some(Hit::PowerButton);
        }
        if (W - PAD - 88.0..W - PAD - 48.0).contains(&x) {
            return Some(Hit::Settings);
        }
        return None;
    }
    if searching(m) {
        if !(PAD..W - PAD).contains(&x) {
            return None;
        }
        let best_y = TOP + 30.0;
        if (best_y..best_y + BEST_H).contains(&y) {
            return m.results.first().map(|&i| Hit::App(i));
        }
        let top = result_row_y(0);
        if y < top {
            return None;
        }
        let row = ((y - top) / ROW_H) as usize;
        return (row < RESULT_ROWS).then(|| m.results.get(row + 1).map(|&i| Hit::App(i))).flatten();
    }
    let list_top = TOP + 26.0;
    if (PAD..PAD + LIST_W).contains(&x) && y >= list_top {
        let row = ((y - list_top) / ROW_H) as usize;
        let index = m.scroll + row;
        return (row < LIST_ROWS && index < m.apps.len()).then_some(Hit::App(index));
    }
    if x >= GRID_X && y >= list_top {
        let (col, row) = (((x - GRID_X) / CELL_W) as usize, ((y - list_top) / CELL_H) as usize);
        let index = row * COLS + col;
        return (col < COLS && row < GRID_ROWS && index < m.pins.len()).then_some(Hit::Pin(index));
    }
    None
}

fn power_glyph(ink: &str) -> String {
    format!(
        r#"<path d="M0 -8 L0 -1" fill="none" stroke="{ink}" stroke-width="2.3" stroke-linecap="round"/><path d="M-5.2 -5.2 A7.5 7.5 0 1 0 5.2 -5.2" fill="none" stroke="{ink}" stroke-width="2.3" stroke-linecap="round"/>"#
    )
}

fn gear_glyph(ink: &str) -> String {
    format!(
        r#"<circle r="7.5" fill="none" stroke="{ink}" stroke-width="4" stroke-dasharray="3.4 2.5"/><circle r="5.6" fill="none" stroke="{ink}" stroke-width="2.2"/><circle r="2" fill="{ink}"/>"#
    )
}

fn text(ui: &str, ink: &str, x: f32, y: f32, size: f32, body: &str) -> String {
    format!(
        r#"<text x="{x}" y="{y}" font-family="{ui}" font-weight="800" font-size="{size}" fill="{ink}">{body}</text>"#
    )
}

fn paint() {
    LOOK.with(|l| {
        let look = l.borrow();
        let Some(look) = look.as_ref() else { return };
        OPEN.with(|o| {
            if let Some(m) = o.borrow_mut().as_mut() {
                paint_open(look, m);
            }
        });
    });
}

/// An icon to draw once the SVG is down: (pixmap, x, y) in DIPs.
type IconSpot = (Option<Pixmap>, f32, f32);

fn paint_open(look: &Look, m: &mut Open) {
    let st = &look.theme.style;
    let vars = &look.theme.vars;
    let (ink, cream, accent, glass) = (hex(st.ink), hex(st.cream), hex(st.accent), hex(st.glass));
    let display = escape(vars.get("font.display").map_or("Patrick Hand", String::as_str));
    let ui = escape(vars.get("font.ui").map_or("Nunito", String::as_str));
    let s = m.s;
    let px = |dip: f32| (dip * s).round() as u32;
    let highlight = |x: f32, y: f32, w: f32, h: f32| {
        format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="{accent}" opacity=".4"/>"#)
    };
    let mut svg = String::new();
    let mut spots: Vec<IconSpot> = Vec::new();

    svg.push_str(&format!(
        r#"<rect x="0" y="0" width="{W}" height="{H}" rx="22" fill="{cream}" fill-opacity=".97" stroke="{ink}" stroke-width="2.2"/>"#
    ));
    if st.stitch {
        svg.push_str(&format!(
            r#"<rect x="6" y="6" width="{}" height="{}" rx="17" fill="none" stroke="{ink}" stroke-width="1.3" stroke-dasharray="5 4" opacity=".22"/>"#,
            W - 12.0,
            H - 12.0
        ));
    }

    // search box
    let typed = searching(m);
    let caret_x = 54.0 + if typed { look.svg.text_width(&m.query, &ui, 800, 14.0) + 2.0 } else { 0.0 };
    svg.push_str(&format!(
        r#"<rect x="{PAD}" y="22" width="{}" height="42" rx="21" fill="{glass}" stroke="{ink}" stroke-width="2"/>
<circle cx="38" cy="42" r="6" fill="none" stroke="{ink}" stroke-width="2.2"/><path d="M42.5 46.5 L47 51" stroke="{ink}" stroke-width="2.4" stroke-linecap="round"/>
<path d="M{caret_x} 33 L{caret_x} 51" stroke="{ink}" stroke-width="1.8" stroke-linecap="round" opacity=".8"/>"#,
        W - PAD * 2.0
    ));
    svg.push_str(&format!(
        r#"<text x="54" y="48" font-family="{ui}" font-weight="800" font-size="14" fill="{ink}" opacity="{}">{}</text>"#,
        if typed { "1" } else { ".5" },
        if typed { escape(&m.query) } else { "Search for apps".into() }
    ));

    if typed {
        svg.push_str(&text(&ui, &ink, PAD + 4.0, TOP + 12.0, 13.0, "Best match"));
        match m.results.first() {
            Some(&best) => {
                let by = TOP + 30.0;
                if m.selected == 0 || m.hover == Some(Hit::App(best)) {
                    svg.push_str(&highlight(PAD, by, W - PAD * 2.0, BEST_H));
                }
                svg.push_str(&format!(
                    r#"<text x="{}" y="{}" font-family="{display}" font-size="22" fill="{ink}">{}</text>"#,
                    PAD + 62.0,
                    by + 27.0,
                    escape(&shorten(&m.apps[best].name, 40))
                ));
                svg.push_str(&format!(
                    r#"<text x="{}" y="{}" font-family="{ui}" font-weight="800" font-size="11.5" fill="{ink}" opacity=".55">App  ·  Enter to open</text>"#,
                    PAD + 63.0,
                    by + 45.0
                ));
                spots.push((app_icon(look, &m.apps[best], px(40.0)), PAD + 10.0, by + 8.0));
                if m.results.len() > 1 {
                    svg.push_str(&text(&ui, &ink, PAD + 4.0, result_row_y(0) - 8.0, 13.0, "Apps"));
                }
                for (row, &index) in m.results.iter().skip(1).take(RESULT_ROWS).enumerate() {
                    let y = result_row_y(row);
                    if m.selected == row + 1 || m.hover == Some(Hit::App(index)) {
                        svg.push_str(&highlight(PAD, y, W - PAD * 2.0, ROW_H - 2.0));
                    }
                    svg.push_str(&text(
                        &ui,
                        &ink,
                        PAD + 44.0,
                        y + 22.0,
                        13.0,
                        &escape(&shorten(&m.apps[index].name, 60)),
                    ));
                    spots.push((app_icon(look, &m.apps[index], px(24.0)), PAD + 10.0, y + 5.0));
                }
            }
            None => {
                let msg = format!("No apps called “{}”", escape(&m.query));
                svg.push_str(&text(&ui, &ink, PAD + 4.0, TOP + 56.0, 14.0, &msg));
            }
        }
    } else {
        // all apps, A to Z
        svg.push_str(&text(&ui, &ink, PAD + 4.0, TOP + 12.0, 13.0, "All apps"));
        let list_top = TOP + 26.0;
        for (row, index) in (m.scroll..(m.scroll + LIST_ROWS).min(m.apps.len())).enumerate() {
            let y = list_top + row as f32 * ROW_H;
            if m.hover == Some(Hit::App(index)) {
                svg.push_str(&highlight(PAD, y, LIST_W, ROW_H - 2.0));
            }
            svg.push_str(&text(&ui, &ink, PAD + 42.0, y + 22.0, 13.0, &escape(&shorten(&m.apps[index].name, 22))));
            spots.push((app_icon(look, &m.apps[index], px(24.0)), PAD + 9.0, y + 5.0));
        }
        if m.apps.len() > LIST_ROWS {
            let track = LIST_ROWS as f32 * ROW_H;
            let thumb = (track * LIST_ROWS as f32 / m.apps.len() as f32).max(24.0);
            let top = list_top + (track - thumb) * m.scroll as f32 / max_scroll(m).max(1) as f32;
            svg.push_str(&format!(
                r#"<rect x="{}" y="{top}" width="4" height="{thumb}" rx="2" fill="{ink}" opacity=".35"/>"#,
                PAD + LIST_W + 5.0
            ));
        }
        svg.push_str(&format!(
            r#"<path d="M{0} {1} L{0} {2}" stroke="{ink}" stroke-width="1.4" stroke-dasharray="4 4" opacity=".25"/>"#,
            GRID_X - 10.0,
            TOP + 2.0,
            FOOT_Y - 18.0
        ));

        // pinned: the dock's pins
        svg.push_str(&text(&ui, &ink, GRID_X + 6.0, TOP + 12.0, 13.0, "Pinned"));
        if m.pins.is_empty() {
            svg.push_str(&format!(
                r#"<text x="{}" y="{}" font-family="{ui}" font-weight="800" font-size="12.5" fill="{ink}" opacity=".55">Right-click an app on the dock to pin it.</text>"#,
                GRID_X + 6.0,
                TOP + 52.0
            ));
        }
        for (i, pin) in m.pins.iter().take(COLS * GRID_ROWS).enumerate() {
            let (x, y) = (GRID_X + (i % COLS) as f32 * CELL_W, list_top + (i / COLS) as f32 * CELL_H);
            if m.hover == Some(Hit::Pin(i)) {
                svg.push_str(&highlight(x + 2.0, y, CELL_W - 4.0, CELL_H - 6.0));
            }
            svg.push_str(&format!(
                r#"<text x="{}" y="{}" text-anchor="middle" font-family="{ui}" font-weight="800" font-size="11.5" fill="{ink}">{}</text>"#,
                x + CELL_W / 2.0,
                y + 66.0,
                escape(&shorten(&pin.name, 12))
            ));
            spots.push((pin_icon(look, pin, px(36.0)), x + (CELL_W - 36.0) / 2.0, y + 10.0));
        }
    }

    // footer: you, settings, power
    svg.push_str(&format!(
        r#"<path d="M{PAD} {0} L{1} {0}" stroke="{ink}" stroke-width="1.4" opacity=".18"/>"#,
        FOOT_Y - 10.0,
        W - PAD
    ));
    let initial = m.user.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    svg.push_str(&format!(
        r#"<circle cx="{}" cy="{}" r="16" fill="{accent}" stroke="{ink}" stroke-width="2"/>
<text x="{}" y="{}" text-anchor="middle" font-family="{ui}" font-weight="800" font-size="14" fill="{ink}">{}</text>"#,
        PAD + 18.0,
        FOOT_Y + 20.0,
        PAD + 18.0,
        FOOT_Y + 25.0,
        escape(&initial)
    ));
    svg.push_str(&text(&ui, &ink, PAD + 44.0, FOOT_Y + 25.0, 13.5, &escape(&shorten(&m.user, 28))));
    for (hit, x, glyph) in
        [(Hit::Settings, W - PAD - 68.0, gear_glyph(&ink)), (Hit::PowerButton, W - PAD - 20.0, power_glyph(&ink))]
    {
        if m.hover == Some(hit) || (hit == Hit::PowerButton && m.power_open) {
            svg.push_str(&format!(r#"<circle cx="{x}" cy="{}" r="19" fill="{accent}" opacity=".45"/>"#, FOOT_Y + 20.0));
        }
        svg.push_str(&format!(r#"<g transform="translate({x} {})">{glyph}</g>"#, FOOT_Y + 21.0));
    }

    // the power list, over everything else
    if m.power_open {
        let (x, y0, w, _) = power_row(0);
        let h = POWER.len() as f32 * 34.0 + 8.0;
        svg.push_str(&format!(
            r#"<rect x="{x}" y="{}" width="{w}" height="{h}" rx="14" fill="{cream}" stroke="{ink}" stroke-width="2"/>"#,
            y0 - 4.0
        ));
        for (i, (power, label)) in POWER.iter().enumerate() {
            let (rx, ry, rw, rh) = power_row(i);
            if m.hover == Some(Hit::Power(*power)) {
                svg.push_str(&highlight(rx + 4.0, ry, rw - 8.0, rh - 2.0));
            }
            if *power == Power::WindowsStart {
                svg.push_str(&format!(
                    r#"<path d="M{} {ry} L{} {ry}" stroke="{ink}" stroke-width="1.2" opacity=".2"/>"#,
                    rx + 12.0,
                    rx + rw - 12.0
                ));
            }
            svg.push_str(&text(&ui, &ink, rx + 16.0, ry + 22.0, 13.0, label));
        }
    }

    let doc = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}">{svg}</svg>"#
    );
    let pm = &mut m.surface.pm;
    draw::clear(pm);
    let panel = Panel { x: SHADOW, y: SHADOW, w: W, h: H, r: 22.0 };
    if let Some(shadow) = draw::panel_shadow(pm.width(), pm.height(), &panel, s, st) {
        pm.draw_pixmap(0, 0, shadow.as_ref(), &Default::default(), Transform::identity(), None);
    }
    if let Some(tree) = look.svg.parse(&doc) {
        resvg::render(&tree, Transform::from_row(s, 0.0, 0.0, s, SHADOW * s, SHADOW * s), &mut pm.as_mut());
    }
    // icons under the open power list stay hidden
    let (px0, py0, pw, _) = power_row(0);
    let covered = |x: f32, y: f32| m.power_open && x + 40.0 > px0 && x < px0 + pw && y + 40.0 > py0 - 4.0;
    for (icon, x, y) in spots {
        if let Some(icon) = icon.filter(|_| !covered(x, y)) {
            let (ix, iy) = (((SHADOW + x) * s) as i32, ((SHADOW + y) * s) as i32);
            pm.draw_pixmap(ix, iy, icon.as_ref(), &Default::default(), Transform::identity(), None);
        }
    }
    m.surface.present();
}

fn press(hit: Hit) {
    match hit {
        Hit::App(index) => {
            let id = OPEN.with(|o| o.borrow().as_ref().map(|m| m.apps[index].id.clone()));
            close();
            if let Some(id) = id {
                start::launch(&id);
            }
        }
        Hit::Pin(index) => {
            let target = OPEN.with(|o| o.borrow().as_ref().and_then(|m| m.pins.get(index).map(|p| p.open.clone())));
            close();
            if let Some(target) = target {
                apps::open(&target);
            }
        }
        Hit::Settings => {
            close();
            app::run_common(CommonCommand::Settings);
        }
        Hit::PowerButton => edit(|m| m.power_open = !m.power_open),
        Hit::Power(power) => {
            close();
            match power {
                Power::Lock => start::lock(),
                Power::SignOut => start::sign_out(),
                Power::Restart => start::restart(),
                Power::ShutDown => start::shut_down(),
                Power::WindowsStart => apps::press_start(),
            }
        }
    }
}

fn edit(change: impl FnOnce(&mut Open)) {
    OPEN.with(|o| {
        if let Some(m) = o.borrow_mut().as_mut() {
            change(m);
        }
    });
    paint();
}

fn set_query(m: &mut Open, query: String) {
    m.results = search(&m.apps, &query);
    m.query = query;
    m.selected = 0;
    m.power_open = false;
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let (x, y) = ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32);
    match msg {
        WM_MOUSEMOVE => {
            let changed = OPEN.with(|o| {
                let mut o = o.borrow_mut();
                let m = o.as_mut()?;
                let hover = hit_at(m, x, y);
                (hover != m.hover).then(|| m.hover = hover)
            });
            if changed.is_some() {
                paint();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            match OPEN.with(|o| o.borrow().as_ref().map(|m| hit_at(m, x, y))) {
                Some(Some(hit)) => press(hit),
                // a click on empty space closes the power list
                Some(None) => edit(|m| m.power_open = false),
                None => {}
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let up = ((wparam.0 >> 16) & 0xFFFF) as i16 > 0;
            edit(|m| m.scroll = if up { m.scroll.saturating_sub(3) } else { (m.scroll + 3).min(max_scroll(m)) });
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == usize::from(VK_ESCAPE.0) => {
            close();
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 == usize::from(VK_DOWN.0) || wparam.0 == usize::from(VK_UP.0) => {
            let down = wparam.0 == usize::from(VK_DOWN.0);
            edit(|m| {
                if searching(m) {
                    let last = m.results.len().min(RESULT_ROWS + 1).saturating_sub(1);
                    m.selected = if down { (m.selected + 1).min(last) } else { m.selected.saturating_sub(1) };
                } else {
                    m.scroll = if down { (m.scroll + 1).min(max_scroll(m)) } else { m.scroll.saturating_sub(1) };
                }
            });
            LRESULT(0)
        }
        WM_CHAR => {
            match char::from_u32(wparam.0 as u32) {
                Some('\r') => {
                    let pick = OPEN.with(|o| o.borrow().as_ref().and_then(|m| m.results.get(m.selected).copied()));
                    if let Some(index) = pick {
                        press(Hit::App(index));
                    }
                }
                Some('\u{8}') => edit(|m| {
                    let mut q = m.query.clone();
                    q.pop();
                    set_query(m, q);
                }),
                Some(c) if !c.is_control() => edit(|m| {
                    if m.query.chars().count() < 40 {
                        let q = format!("{}{c}", m.query);
                        set_query(m, q);
                    }
                }),
                _ => {}
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(names: &[&str]) -> Vec<StartApp> {
        names.iter().map(|n| StartApp { name: (*n).into(), id: (*n).into() }).collect()
    }

    #[test]
    fn search_ranks_prefixes_first() {
        let list = apps(&["Visual Studio Code", "Command Prompt", "Discord", "Codex"]);
        let found: Vec<&str> = search(&list, "co").iter().map(|&i| list[i].name.as_str()).collect();
        assert_eq!(found, ["Command Prompt", "Codex", "Visual Studio Code", "Discord"]);
        assert!(search(&list, "  ").is_empty());
    }
}
