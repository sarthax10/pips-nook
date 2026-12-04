//! Desktop widgets: one see-through window per enabled widget package, sitting behind other windows.
//!
//! The shell calls [`tick`] once a second. Providers update once for all widgets, then each widget
//! whose refresh is due fills in its template and redraws, but only if the result changed.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use nook_core::Values;
use nook_core::config::{Config, Layout};
use nook_core::providers::{Context, ProviderSet};
use nook_core::render::SvgRenderer;
use nook_core::template;
use nook_core::theme::Theme;
use nook_core::widget::{Anchor, Package};
use resvg::tiny_skia::{Pixmap, Transform};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, VK_MENU};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::app::{self, CommonCommand};
use crate::draw::{self, Panel};
use crate::menu::{self, Entry, WM_MENU_COMMAND};
use crate::surface::Surface;

const CLASS: PCWSTR = w!("PipsNookWidget");
/// Room around the card for its shadow, in DIPs.
const MARGIN: f32 = 40.0;
const TIMER_FROST: usize = 1;
const TIMER_FROST_GRAB: usize = 2;
/// The wallpaper rarely changes, so the glass behind widgets refreshes slowly.
const FROST_MS: u32 = 30_000;

const CMD_EDIT: u32 = 1;
const CMD_HIDE: u32 = 2;
const CMD_RESET_POSITION: u32 = 3;

struct Widget {
    package: Package,
    hwnd: HWND,
    scale: f32,
    surface: Surface,
    shadow: Option<Pixmap>,
    options: Values,
    every_ticks: u64,
    rendered: String,
    drag: Option<(POINT, POINT)>,
}

struct Host {
    theme: Rc<Theme>,
    svg: Rc<SvgRenderer>,
    providers: ProviderSet,
    values: Values,
    ticks: u64,
    layout: Layout,
    widgets: Vec<Widget>,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

fn with_widget<R>(hwnd: HWND, f: impl FnOnce(&mut Host, usize) -> R) -> Option<R> {
    HOST.with(|h| {
        let mut host = h.try_borrow_mut().ok()?;
        let host = host.as_mut()?;
        let index = host.widgets.iter().position(|w| w.hwnd == hwnd)?;
        Some(f(host, index))
    })
}

impl Host {
    fn render(&mut self, index: usize, force: bool) {
        let w = &self.widgets[index];
        let mut values = self.values.clone();
        values.extend(w.options.iter().map(|(k, v)| (k.clone(), v.clone())));
        let svg = template::render(&w.package.template, &values);
        if !force && svg == w.rendered {
            return;
        }
        self.widgets[index].rendered = svg;
        self.paint(index);
    }

    fn paint(&mut self, index: usize) {
        let style = self.theme.style.clone();
        let svg = self.svg.clone();
        let w = &mut self.widgets[index];
        let s = w.scale;
        let [width, height] = w.package.manifest.widget.size;
        draw::clear(&mut w.surface.pm);
        if w.package.manifest.style.glass {
            let card = Panel { x: MARGIN, y: MARGIN, w: width, h: height, r: w.package.manifest.style.radius };
            if w.shadow.is_none() {
                w.shadow = draw::panel_shadow(w.surface.pm.width(), w.surface.pm.height(), &card, s, &style);
            }
            if let Some(shadow) = &w.shadow {
                w.surface.pm.draw_pixmap(0, 0, shadow.as_ref(), &Default::default(), Transform::identity(), None);
            }
            draw::draw_panel(&mut w.surface.pm, &card, s, w.surface.frost.as_ref(), &style);
        } else if let Some(card) = resvg::tiny_skia::Rect::from_xywh(MARGIN * s, MARGIN * s, width * s, height * s) {
            // nearly invisible, but enough for Windows to send clicks here, so a widget without
            // a card can still be dragged by its empty space
            let mut paint = resvg::tiny_skia::Paint::default();
            paint.set_color_rgba8(0, 0, 0, 1);
            w.surface.pm.fill_rect(card, &paint, Transform::identity(), None);
        }
        if let Some(tree) = svg.parse(&w.rendered) {
            let k = s * width / tree.size().width().max(1.0);
            resvg::render(
                &tree,
                Transform::from_row(k, 0.0, 0.0, k, MARGIN * s, MARGIN * s),
                &mut w.surface.pm.as_mut(),
            );
        }
        w.surface.present();
    }
}

fn primary_work_area() -> (RECT, f32) {
    // SAFETY: monitor queries with valid out-structs.
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        (info.rcWork, dx as f32 / 96.0)
    }
}

/// Keep the card fully on screen; only its shadow margin may hang off the edge.
fn keep_on_screen(x: i32, y: i32, size: (i32, i32), margin: i32, work: RECT) -> (i32, i32) {
    let max_x = (work.right - size.0 + margin).max(work.left - margin);
    let max_y = (work.bottom - size.1 + margin).max(work.top - margin);
    (x.clamp(work.left - margin, max_x), y.clamp(work.top - margin, max_y))
}

fn default_position(package: &Package, size: (i32, i32), margin: i32, scale: f32, work: RECT) -> (i32, i32) {
    let placement = &package.manifest.placement;
    let (mx, my) = ((placement.margin[0] * scale) as i32, (placement.margin[1] * scale) as i32);
    let (left, right) = (work.left + mx - margin, work.right - mx - size.0 + margin);
    let (top, bottom) = (work.top + my - margin, work.bottom - my - size.1 + margin);
    match placement.anchor {
        Anchor::TopLeft => (left, top),
        Anchor::TopRight => (right, top),
        Anchor::BottomLeft => (left, bottom),
        Anchor::BottomRight => (right, bottom),
        Anchor::Center => {
            (work.left + (work.right - work.left - size.0) / 2, work.top + (work.bottom - work.top - size.1) / 2)
        }
    }
}

pub fn register(instance: HINSTANCE) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: CLASS,
        // SAFETY: loading a stock cursor.
        hCursor: unsafe { LoadCursorW(None, IDC_SIZEALL).unwrap_or_default() },
        ..Default::default()
    };
    // SAFETY: the class struct is fully initialised.
    unsafe { RegisterClassW(&class) };
}

pub fn start(instance: HINSTANCE, config: &Config, theme: Rc<Theme>, svg: Rc<SvgRenderer>) {
    let (work, scale) = primary_work_area();
    let margin = (MARGIN * scale) as i32;
    let mut widgets = Vec::new();
    let mut needed = BTreeSet::new();

    for entry in config.widgets.iter().filter(|e| e.enabled) {
        let Ok(package) = Package::load(&entry.id) else { continue };
        let [w, h] = package.manifest.widget.size;
        let size = (((w + MARGIN * 2.0) * scale) as i32, ((h + MARGIN * 2.0) * scale) as i32);
        let start =
            entry.position.map_or_else(|| default_position(&package, size, margin, scale, work), |[x, y]| (x, y));
        let (x, y) = keep_on_screen(start.0, start.1, size, margin, work);

        let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        // SAFETY: creating a popup of a registered class.
        let Ok(hwnd) = (unsafe {
            CreateWindowExW(
                style,
                CLASS,
                w!("Pip's Nook widget"),
                WS_POPUP,
                x,
                y,
                size.0,
                size.1,
                None,
                None,
                Some(instance),
                None,
            )
        }) else {
            continue;
        };
        let mut surface = Surface::new(hwnd);
        surface.x = x;
        surface.y = y;
        surface.resize(size.0 as u32, size.1 as u32);
        needed.extend(package.manifest.widget.providers.iter().cloned());
        let mut options = Values::new();
        package.option_values(Some(entry), &mut options);
        widgets.push(Widget {
            every_ticks: package.manifest.widget.refresh.round().max(1.0) as u64,
            package,
            hwnd,
            scale,
            surface,
            shadow: None,
            options,
            rendered: String::new(),
            drag: None,
        });
    }

    let providers = ProviderSet::new(&needed, &Context { config, theme: &theme });
    let mut host =
        Host { values: theme.vars.clone(), theme, svg, providers, ticks: 0, layout: config.layout.clone(), widgets };
    host.providers.update(&mut host.values);
    for (i, widget) in host.widgets.iter().enumerate() {
        // SAFETY: placing our own windows at the bottom of the stack and starting their timers.
        unsafe {
            let _ = SetWindowPos(
                widget.hwnd,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            SetTimer(Some(widget.hwnd), TIMER_FROST, 900 + i as u32 * 150, None);
        }
    }
    for i in 0..host.widgets.len() {
        host.render(i, true);
    }
    HOST.with(|h| *h.borrow_mut() = Some(host));
}

/// Called once a second by the shell.
pub fn tick() {
    HOST.with(|h| {
        let Ok(mut host) = h.try_borrow_mut() else { return };
        let Some(host) = host.as_mut() else { return };
        if host.widgets.is_empty() {
            return;
        }
        host.ticks += 1;
        let mut values = std::mem::take(&mut host.values);
        host.providers.update(&mut values);
        host.values = values;
        for i in 0..host.widgets.len() {
            if host.ticks % host.widgets[i].every_ticks == 0 {
                host.render(i, false);
            }
        }
    });
}

pub fn stop() {
    if let Some(host) = HOST.with(|h| h.borrow_mut().take()) {
        for widget in &host.widgets {
            // SAFETY: destroying our own windows.
            unsafe {
                let _ = DestroyWindow(widget.hwnd);
            }
        }
    }
}

fn run_command(hwnd: HWND, command: u32) {
    if let Some(common) = CommonCommand::from_id(command) {
        app::run_common(common);
        return;
    }
    let Some(id) = with_widget(hwnd, |host, i| host.widgets[i].package.id.clone()) else { return };
    match command {
        CMD_EDIT => app::open_settings(Some("widgets")),
        CMD_HIDE => {
            app::edit_config(|c| c.widget_mut(&id).enabled = false);
            app::reload();
        }
        CMD_RESET_POSITION => {
            app::edit_config(|c| c.widget_mut(&id).position = None);
            app::reload();
        }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING => {
            // widgets live on the desktop, under every other window
            // SAFETY: for this message lParam points at a WINDOWPOS we may edit.
            let pos = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
            pos.hwndInsertAfter = HWND_BOTTOM;
            pos.flags &= !SWP_NOZORDER;
            return LRESULT(0);
        }
        WM_TIMER => {
            with_widget(hwnd, |host, i| on_timer(host, i, hwnd, wparam.0));
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            with_widget(hwnd, |host, i| {
                let mut cursor = POINT::default();
                // SAFETY: out-pointer is valid; capturing the mouse for our own window.
                unsafe {
                    let _ = GetCursorPos(&mut cursor);
                    SetCapture(hwnd);
                }
                let w = &mut host.widgets[i];
                w.drag = Some((cursor, POINT { x: w.surface.x, y: w.surface.y }));
            });
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            with_widget(hwnd, drag_to);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let moved = with_widget(hwnd, |host, i| {
                let w = &mut host.widgets[i];
                // SAFETY: releasing our own capture.
                unsafe {
                    let _ = ReleaseCapture();
                }
                let start = w.drag.take()?.1;
                let moved = start.x != w.surface.x || start.y != w.surface.y;
                if !moved {
                    press_button(host, i);
                }
                moved.then(|| {
                    (host.widgets[i].package.id.clone(), [host.widgets[i].surface.x, host.widgets[i].surface.y])
                })
            });
            if let Some(Some((id, position))) = moved {
                app::edit_config(|c| c.widget_mut(&id).position = Some(position));
                // refresh the glass for the new spot
                // SAFETY: our own timer.
                unsafe { SetTimer(Some(hwnd), TIMER_FROST, 50, None) };
            }
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            // a hand over buttons; elsewhere the class's move cursor
            if with_widget(hwnd, |host, i| button_under_cursor(&host.widgets[i]).is_some()) == Some(true) {
                // SAFETY: loading and setting a stock cursor.
                unsafe {
                    if let Ok(hand) = LoadCursorW(None, IDC_HAND) {
                        SetCursor(Some(hand));
                    }
                }
                return LRESULT(1);
            }
        }
        WM_RBUTTONUP => {
            let mut entries = vec![
                Entry::item(CMD_EDIT, "Edit this widget…"),
                Entry::item(CMD_HIDE, "Hide this widget"),
                Entry::item(CMD_RESET_POSITION, "Put it back in its corner"),
            ];
            entries.extend(app::common_menu());
            menu::show(hwnd, entries);
            return LRESULT(0);
        }
        WM_MENU_COMMAND => {
            run_command(hwnd, wparam.0 as u32);
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn on_timer(host: &mut Host, index: usize, hwnd: HWND, id: usize) {
    match id {
        TIMER_FROST => {
            // SAFETY: our own timers; the grab waits a frame so Windows has hidden us from captures.
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_FROST);
                if host.widgets[index].package.manifest.style.glass {
                    host.widgets[index].surface.frost_begin();
                    SetTimer(Some(hwnd), TIMER_FROST_GRAB, 60, None);
                }
            }
        }
        TIMER_FROST_GRAB => {
            // SAFETY: our own timers.
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_FROST_GRAB);
                SetTimer(Some(hwnd), TIMER_FROST, FROST_MS, None);
            }
            let (blur, scale) = (host.theme.style.blur, host.widgets[index].scale);
            if host.widgets[index].surface.frost_grab(blur, scale) {
                host.paint(index);
            }
        }
        _ => {}
    }
}

/// The action of the widget button under the mouse, if any.
fn button_under_cursor(w: &Widget) -> Option<String> {
    if w.package.manifest.buttons.is_empty() {
        return None;
    }
    let mut cursor = POINT::default();
    // SAFETY: out-pointer is valid.
    unsafe {
        let _ = GetCursorPos(&mut cursor);
    }
    let x = (cursor.x - w.surface.x) as f32 / w.scale - MARGIN;
    let y = (cursor.y - w.surface.y) as f32 / w.scale - MARGIN;
    w.package.manifest.button_at(x, y).map(|b| b.action.clone())
}

/// A click that wasn't a drag: run the button under it, then redraw with the result.
fn press_button(host: &mut Host, index: usize) {
    let Some(action) = button_under_cursor(&host.widgets[index]) else { return };
    if host.providers.action(&action) {
        let mut values = std::mem::take(&mut host.values);
        host.providers.update(&mut values);
        host.values = values;
        host.render(index, false);
    }
}

fn drag_to(host: &mut Host, index: usize) {
    let Some((cursor_start, window_start)) = host.widgets[index].drag else { return };
    let mut cursor = POINT::default();
    // SAFETY: out-pointer is valid; reading a key's state has no preconditions.
    let alt_held = unsafe {
        let _ = GetCursorPos(&mut cursor);
        GetKeyState(VK_MENU.0.into()) < 0
    };
    let (work, scale) = primary_work_area();
    let margin = (MARGIN * scale) as i32;
    let w = &host.widgets[index];
    let size = (w.surface.pm.width() as i32, w.surface.pm.height() as i32);
    let mut target = (window_start.x + cursor.x - cursor_start.x, window_start.y + cursor.y - cursor_start.y);
    if !alt_held {
        let others: Vec<Rect> = host
            .widgets
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != index)
            .map(|(_, o)| {
                Rect::card(
                    o.surface.x,
                    o.surface.y,
                    (o.surface.pm.width() as i32, o.surface.pm.height() as i32),
                    margin,
                )
            })
            .collect();
        let card = Rect::card(target.0, target.1, size, margin);
        let snapped = snap(card, &others, work, &host.layout, scale);
        target = (snapped.left - margin, snapped.top - margin);
    }
    let w = &mut host.widgets[index];
    (w.surface.x, w.surface.y) = keep_on_screen(target.0, target.1, size, margin, work);
    w.surface.present();
}

/// A widget's card on screen (its window minus the shadow margin), in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Rect {
    fn card(x: i32, y: i32, window: (i32, i32), margin: i32) -> Self {
        Self { left: x + margin, top: y + margin, right: x + window.0 - margin, bottom: y + window.1 - margin }
    }

    fn moved_to(self, left: i32, top: i32) -> Self {
        Self { left, top, right: left + self.right - self.left, bottom: top + self.bottom - self.top }
    }
}

/// Where a card being dragged to `card` should land: lined up with the screen's edges and other
/// cards when close to them, or else on the grid, as the layout settings ask.
fn snap(card: Rect, others: &[Rect], work: RECT, layout: &Layout, scale: f32) -> Rect {
    let reach = (14.0 * scale) as i32;
    let gap = (layout.gap as f32 * scale) as i32;
    let (w, h) = (card.right - card.left, card.bottom - card.top);
    let mut left = None;
    let mut top = None;
    if layout.snap_edges {
        // candidate positions for the card's left edge, and for its top edge
        let mut xs = vec![work.left + gap, work.right - gap - w, (work.left + work.right - w) / 2];
        let mut ys = vec![work.top + gap, work.bottom - gap - h, (work.top + work.bottom - h) / 2];
        for o in others {
            // side by side, or aligned with an edge, when the two are near each other
            let near_x = card.bottom + reach >= o.top - gap && card.top - reach <= o.bottom + gap;
            let near_y = card.right + reach >= o.left - gap && card.left - reach <= o.right + gap;
            if near_x {
                xs.extend([o.right + gap, o.left - gap - w]);
            }
            if near_y {
                ys.extend([o.bottom + gap, o.top - gap - h]);
            }
            xs.extend([o.left, o.right - w]);
            ys.extend([o.top, o.bottom - h]);
        }
        let nearest = |from: i32, options: &[i32]| {
            options.iter().copied().filter(|v| (v - from).abs() <= reach).min_by_key(|v| (v - from).abs())
        };
        left = nearest(card.left, &xs);
        top = nearest(card.top, &ys);
    }
    if layout.snap_grid {
        let step = ((layout.grid.clamp(4, 400) as f32) * scale).round().max(1.0) as i32;
        let on_grid = |v: i32, origin: i32| origin + ((v - origin) as f32 / step as f32).round() as i32 * step;
        left = left.or(Some(on_grid(card.left, work.left + gap)));
        top = top.or(Some(on_grid(card.top, work.top + gap)));
    }
    card.moved_to(left.unwrap_or(card.left), top.unwrap_or(card.top))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: RECT = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };

    fn card(left: i32, top: i32) -> Rect {
        Rect { left, top, right: left + 300, bottom: top + 150 }
    }

    #[test]
    fn snaps_to_screen_edges() {
        let snapped = snap(card(30, 18), &[], WORK, &Layout::default(), 1.0);
        assert_eq!((snapped.left, snapped.top), (24, 24));
    }

    #[test]
    fn stacks_under_another_widget() {
        let other = card(24, 24);
        let snapped = snap(card(31, 205), &[other], WORK, &Layout::default(), 1.0);
        assert_eq!((snapped.left, snapped.top), (24, 24 + 150 + 24));
    }

    #[test]
    fn far_from_everything_stays_put_unless_grid() {
        let free = snap(card(500, 400), &[], WORK, &Layout::default(), 1.0);
        assert_eq!((free.left, free.top), (500, 400));
        let grid = Layout { snap_grid: true, ..Layout::default() };
        let snapped = snap(card(500, 400), &[], WORK, &grid, 1.0);
        assert_eq!((snapped.left, snapped.top), (504, 408));
    }

    #[test]
    fn off_means_off() {
        let off = Layout { snap_edges: false, snap_grid: false, ..Layout::default() };
        assert_eq!(snap(card(30, 18), &[], WORK, &off, 1.0), card(30, 18));
    }
}
