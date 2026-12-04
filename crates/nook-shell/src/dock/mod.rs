//! The dock: a frosted-glass bar that replaces the taskbar.
//!
//! `items` decides what's in it, `view` lays it out, animates and draws it, and this module owns
//! the window: timers, mouse input, menus and the taskbar hand-over.

mod items;
mod view;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use nook_core::Values;
use nook_core::render::SvgRenderer;
use nook_core::theme::Theme;
use resvg::tiny_skia::Pixmap;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use self::items::{Action, Item, Slot, ThemeIcons};
use crate::app::{self, CommonCommand};
use crate::menu::{self, Entry, WM_MENU_COMMAND};
use crate::pins::{self, Pin};
use crate::platform::apps::{self, Snapshot, WindowId};
use crate::platform::taskbar::{self, Taskbar};
use crate::surface::Surface;

const CLASS: PCWSTR = w!("PipsNookDock");

const TIMER_POLL: usize = 1;
const TIMER_FROST: usize = 2;
const TIMER_ANIMATE: usize = 3;
const TIMER_CLOCK: usize = 4;
const TIMER_FROST_GRAB: usize = 5;

const POLL_MS: u32 = 1000;
const FROST_MS: u32 = 4000;
/// The Recycle Bin is slow to ask about, so only every few polls.
const BIN_EVERY_POLLS: u32 = 5;

// dock menu commands (the shared ones live in `app`)
const CMD_NEW_WINDOW: u32 = 1;
const CMD_UNPIN: u32 = 2;
const CMD_PIN: u32 = 3;
const CMD_CLOSE_ALL: u32 = 4;
const CMD_TOGGLE_TASKBAR: u32 = 5;
const CMD_WINDOW_BASE: u32 = 1000;

struct Drag {
    key: String,
    start_x: f32,
    moved: bool,
}

pub struct Dock {
    hwnd: HWND,
    scale: f32,
    surface: Surface,
    theme: Rc<Theme>,
    svg: Rc<SvgRenderer>,
    theme_icons: ThemeIcons,
    icons: HashMap<String, (Pixmap, Pixmap)>,
    tooltips: HashMap<String, Pixmap>,
    shadow: Option<((i32, i32), Pixmap)>,
    pins: Vec<Pin>,
    snapshot: Snapshot,
    app_ids: HashMap<WindowId, String>,
    names: HashMap<String, String>,
    slots: Vec<Slot>,
    pointer: Option<(f32, f32)>,
    pressed: Option<String>,
    drag: Option<Drag>,
    menu_item: Option<String>,
    taskbar: Taskbar,
    appbar_registered: bool,
    hidden: bool,
    downloads: String,
    animating: bool,
    clock: Values,
    polls: u32,
}

thread_local! {
    static DOCK: RefCell<Option<Dock>> = const { RefCell::new(None) };
}

/// Run `f` on the dock, unless it's gone or already busy (re-entrant window messages).
fn with<R>(f: impl FnOnce(&mut Dock) -> R) -> Option<R> {
    DOCK.with(|d| d.try_borrow_mut().ok().and_then(|mut d| d.as_mut().map(f)))
}

impl Dock {
    fn items(&self) -> impl Iterator<Item = &Item> {
        self.slots.iter().filter_map(|s| match s {
            Slot::Item(item) => Some(item),
            Slot::Separator => None,
        })
    }

    fn item_by_key(&self, key: &str) -> Option<&Item> {
        self.items().find(|i| i.key == key)
    }

    fn item_index(&self, i: usize) -> Option<&Item> {
        match self.slots.get(i) {
            Some(Slot::Item(item)) => Some(item),
            _ => None,
        }
    }

    fn is_dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|d| d.moved)
    }

    fn rebuild(&mut self) {
        let mut slots = items::build(
            &items::Inputs {
                theme: &self.theme,
                icons: &self.theme_icons,
                pins: &self.pins,
                windows: &self.snapshot.windows,
                recycle_bin_items: self.snapshot.recycle_bin_items,
                downloads: &self.downloads,
                clock: &self.clock,
            },
            &mut self.names,
        );
        // keep the animation state of items that were already there
        for slot in &mut slots {
            if let Slot::Item(item) = slot {
                if let Some(old) = self.item_by_key(&item.key) {
                    item.scale = old.scale;
                    item.bounce = old.bounce.filter(|_| item.windows.is_empty());
                }
            }
        }
        self.slots = slots;
        self.refresh_icons();
    }

    fn start_animation(&mut self) {
        if !self.animating {
            self.animating = true;
            // SAFETY: timer on our own window.
            unsafe { SetTimer(Some(self.hwnd), TIMER_ANIMATE, 16, None) };
        }
    }

    fn place(&mut self) {
        // SAFETY: monitor queries with valid out-structs.
        let (monitor, dpi) = unsafe {
            let handle = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(handle, &mut info);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            (info.rcMonitor, dx)
        };
        let scale = dpi as f32 / 96.0;
        if (scale - self.scale).abs() > 0.01 {
            self.icons.clear();
            self.tooltips.clear();
        }
        self.scale = scale;
        let width = ((view::WINDOW_W * scale) as i32).min(monitor.right - monitor.left);
        let height = (self.window_height() * scale) as i32;
        self.surface.x = monitor.left + (monitor.right - monitor.left - width) / 2;
        self.surface.y = monitor.bottom - height;
        self.surface.resize(width as u32, height as u32);
        self.shadow = None;
        let reserve = ((self.panel_height() + view::BOTTOM_GAP + 2.0) * scale) as i32;
        taskbar::reserve_bottom(self.hwnd, reserve, &mut self.appbar_registered);
    }

    fn poll(&mut self) {
        self.polls = self.polls.wrapping_add(1);
        let check_bin = self.polls % BIN_EVERY_POLLS == 1;
        let previous_bin = self.snapshot.recycle_bin_items;
        self.snapshot = apps::snapshot(self.hwnd, &mut self.app_ids, check_bin);
        if !check_bin {
            self.snapshot.recycle_bin_items = previous_bin;
        }
        self.taskbar.keep_hidden();

        // step aside for full-screen games and videos
        if self.snapshot.fullscreen != self.hidden {
            self.hidden = self.snapshot.fullscreen;
            // SAFETY: showing/hiding our own window.
            unsafe {
                let _ = ShowWindow(self.hwnd, if self.hidden { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
        if self.is_dragging() {
            return;
        }
        let signature = |d: &Dock| -> Vec<(String, usize, bool)> {
            d.items()
                .map(|i| (i.key.clone(), i.windows.len(), i.windows.iter().any(|w| w.id == d.snapshot.foreground)))
                .collect()
        };
        let before = signature(self);
        self.rebuild();
        if signature(self) != before || self.items().any(|i| i.bounce.is_some()) {
            self.start_animation();
            self.paint();
        }
    }

    fn activate(&mut self, index: usize, middle_click: bool) {
        let Some(item) = self.item_index(index).cloned() else { return };
        match item.action {
            Action::Start => crate::start_menu::toggle(),
            Action::Downloads => apps::open(&self.downloads),
            Action::RecycleBin => apps::open_recycle_bin(),
            Action::QuickSettings => apps::open_quick_settings(),
            Action::Calendar => apps::open_calendar(),
            Action::App if middle_click || item.windows.is_empty() => {
                apps::open(&item.target);
                if item.windows.is_empty() {
                    if let Some(Slot::Item(it)) = self.slots.get_mut(index) {
                        it.bounce = Some(Instant::now());
                    }
                    self.start_animation();
                }
            }
            Action::App if item.windows.len() == 1 => apps::toggle(item.windows[0].id),
            Action::App => {
                // several windows: bring the next one forward
                let current = item.windows.iter().position(|w| w.id == self.snapshot.foreground);
                let next = current.map_or(0, |c| (c + 1) % item.windows.len());
                apps::activate(item.windows[next].id);
            }
        }
    }

    fn drag_to(&mut self, x: f32) {
        let Some(id) = self.drag.as_ref().and_then(|d| d.key.strip_prefix("pin:")).map(str::to_string) else { return };
        let Some(from) = self.pins.iter().position(|p| p.id == id) else { return };
        let mut to = self.pin_centres().iter().filter(|c| x > **c).count();
        if to > from {
            to -= 1;
        }
        let to = to.min(self.pins.len().saturating_sub(1));
        if to != from {
            let pin = self.pins.remove(from);
            self.pins.insert(to, pin);
            self.rebuild();
        }
    }

    fn open_menu(&mut self, index: Option<usize>) {
        let mut entries = Vec::new();
        let item = index.and_then(|i| self.item_index(i)).filter(|it| it.action == Action::App).cloned();
        self.menu_item = item.as_ref().map(|i| i.key.clone());
        if let Some(item) = &item {
            for (k, w) in item.windows.iter().enumerate().take(20) {
                let title: String = if w.title.chars().count() > 56 {
                    w.title.chars().take(53).collect::<String>() + "…"
                } else {
                    w.title.clone()
                };
                entries.push(Entry::item(CMD_WINDOW_BASE + k as u32, title));
            }
            if !item.windows.is_empty() {
                entries.push(Entry::Separator);
            }
            entries.push(Entry::item(CMD_NEW_WINDOW, "New window"));
            entries.push(if item.pin_id.is_some() {
                Entry::item(CMD_UNPIN, "Remove from dock")
            } else {
                Entry::item(CMD_PIN, "Keep in dock")
            });
            match item.windows.len() {
                0 => {}
                1 => entries.push(Entry::item(CMD_CLOSE_ALL, "Close window")),
                n => entries.push(Entry::item(CMD_CLOSE_ALL, format!("Close {n} windows"))),
            }
            entries.push(Entry::Separator);
        }
        let taskbar_label =
            if self.taskbar.is_hidden() { "Show the Windows taskbar" } else { "Hide the Windows taskbar" };
        entries.push(Entry::item(CMD_TOGGLE_TASKBAR, taskbar_label));
        entries.extend(app::common_menu());
        menu::show(self.hwnd, entries);
    }

    fn run_command(&mut self, command: u32) {
        if let Some(common) = CommonCommand::from_id(command) {
            app::run_common(common);
            return;
        }
        let item = self.menu_item.as_deref().and_then(|k| self.item_by_key(k)).cloned();
        match (command, item) {
            (CMD_TOGGLE_TASKBAR, _) => {
                if self.taskbar.is_hidden() {
                    self.taskbar.show();
                } else {
                    self.taskbar.hide();
                }
            }
            (CMD_NEW_WINDOW, Some(item)) => apps::open(&item.target),
            (CMD_UNPIN, Some(item)) => {
                self.pins.retain(|p| Some(&p.id) != item.pin_id.as_ref());
                pins::save(&self.pins);
            }
            (CMD_PIN, Some(item)) => {
                if !self.pins.iter().any(|p| p.exe.eq_ignore_ascii_case(&item.exe)) {
                    self.pins.push(Pin::for_program(&item.exe, &item.name));
                    pins::save(&self.pins);
                }
            }
            (CMD_CLOSE_ALL, Some(item)) => item.windows.iter().for_each(|w| apps::close(w.id)),
            (n, Some(item)) if n >= CMD_WINDOW_BASE => {
                if let Some(w) = item.windows.get((n - CMD_WINDOW_BASE) as usize) {
                    apps::activate(w.id);
                }
            }
            _ => {}
        }
        self.rebuild();
        self.paint();
    }

    fn shutdown(&mut self) {
        taskbar::release_bottom(self.hwnd, &mut self.appbar_registered);
        if self.taskbar.is_hidden() {
            self.taskbar.show();
        }
    }
}

fn pointer_dips(lparam: LPARAM, scale: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    (x / scale, y / scale)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => with(|d| on_timer(d, hwnd, wparam.0)),
        WM_MOUSEMOVE => with(|d| on_mouse_move(d, hwnd, lparam)),
        WM_MOUSELEAVE => with(|d| {
            if d.drag.is_none() {
                d.pointer = None;
                d.pressed = None;
                d.start_animation();
            }
        }),
        WM_LBUTTONDOWN => with(|d| {
            let (x, y) = pointer_dips(lparam, d.scale);
            if let Some(i) = d.item_at(x, y) {
                let key = d.item_index(i).map(|it| it.key.clone()).unwrap_or_default();
                if d.item_index(i).is_some_and(|it| it.pin_id.is_some()) {
                    d.drag = Some(Drag { key: key.clone(), start_x: x, moved: false });
                    // SAFETY: capturing the mouse for our own window.
                    unsafe { SetCapture(hwnd) };
                }
                d.pressed = Some(key);
            }
        }),
        WM_LBUTTONUP => with(|d| {
            let (x, y) = pointer_dips(lparam, d.scale);
            let dragged = d.drag.take().is_some_and(|dr| dr.moved);
            // SAFETY: releasing our own capture (harmless if we had none).
            unsafe {
                let _ = ReleaseCapture();
            }
            if dragged {
                pins::save(&d.pins);
            } else if let (Some(i), Some(pressed)) = (d.item_at(x, y), d.pressed.take()) {
                if d.item_index(i).is_some_and(|it| it.key == pressed) {
                    d.activate(i, false);
                }
            }
            d.paint();
        }),
        WM_MBUTTONUP => with(|d| {
            let (x, y) = pointer_dips(lparam, d.scale);
            if let Some(i) = d.item_at(x, y) {
                d.activate(i, true);
                d.paint();
            }
        }),
        WM_RBUTTONUP => with(|d| {
            let (x, y) = pointer_dips(lparam, d.scale);
            let index = d.item_at(x, y);
            d.open_menu(index);
        }),
        WM_MENU_COMMAND => with(|d| d.run_command(wparam.0 as u32)),
        WM_DISPLAYCHANGE | WM_DPICHANGED => with(|d| {
            d.place();
            d.rebuild();
            d.paint();
        }),
        _ => None,
    };
    if handled.is_some() {
        LRESULT(0)
    } else {
        // SAFETY: default handling for everything we don't use.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

fn on_timer(d: &mut Dock, hwnd: HWND, id: usize) {
    match id {
        TIMER_POLL => d.poll(),
        TIMER_ANIMATE => {
            let moving = d.animate();
            d.paint();
            if !moving {
                d.animating = false;
                // SAFETY: our own timer.
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_ANIMATE);
                }
            }
        }
        TIMER_FROST if !d.hidden => {
            d.surface.frost_begin();
            // SAFETY: our own timer; the grab happens a frame later, once Windows has hidden us from captures.
            unsafe { SetTimer(Some(hwnd), TIMER_FROST_GRAB, 60, None) };
        }
        TIMER_FROST_GRAB => {
            // SAFETY: our own timers.
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_FROST_GRAB);
                SetTimer(Some(hwnd), TIMER_FROST, FROST_MS, None);
            }
            if d.surface.frost_grab(d.theme.style.blur, d.scale) {
                d.paint();
            }
        }
        TIMER_CLOCK => {
            let mut now = Values::new();
            nook_core::providers::time_values(&mut now);
            if now.get("time.hm") != d.clock.get("time.hm") {
                d.clock = now;
                d.rebuild();
                d.paint();
            }
        }
        _ => {}
    }
}

fn on_mouse_move(d: &mut Dock, hwnd: HWND, lparam: LPARAM) {
    let pointer = pointer_dips(lparam, d.scale);
    // Windows sends a "move" whenever a window under the pointer redraws; ignoring those
    // keeps the animation from feeding itself forever.
    if d.pointer == Some(pointer) {
        return;
    }
    if d.pointer.is_none() {
        let mut track = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        // SAFETY: valid struct for our own window.
        unsafe {
            let _ = TrackMouseEvent(&mut track);
        }
    }
    d.pointer = Some(pointer);
    if let Some(drag) = &mut d.drag {
        if !drag.moved && (pointer.0 - drag.start_x).abs() > 6.0 {
            drag.moved = true;
        }
        if drag.moved {
            d.drag_to(pointer.0);
        }
    }
    d.start_animation();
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

pub fn start(instance: HINSTANCE, theme: Rc<Theme>, svg: Rc<SvgRenderer>, hide_taskbar: bool) {
    let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    // SAFETY: creating a popup of a registered class.
    let Ok(hwnd) = (unsafe {
        CreateWindowExW(style, CLASS, w!("Pip's Nook dock"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance), None)
    }) else {
        return;
    };
    let mut clock = Values::new();
    nook_core::providers::time_values(&mut clock);
    let mut dock = Dock {
        hwnd,
        scale: 1.0,
        surface: Surface::new(hwnd),
        theme_icons: ThemeIcons::load(&theme),
        theme,
        svg,
        icons: HashMap::new(),
        tooltips: HashMap::new(),
        shadow: None,
        pins: pins::load(),
        snapshot: Snapshot::default(),
        app_ids: HashMap::new(),
        names: HashMap::new(),
        slots: Vec::new(),
        pointer: None,
        pressed: None,
        drag: None,
        menu_item: None,
        taskbar: Taskbar::default(),
        appbar_registered: false,
        hidden: false,
        downloads: apps::downloads_folder(),
        animating: false,
        clock,
        polls: 0,
    };
    dock.place();
    if hide_taskbar {
        dock.taskbar.hide();
    }
    dock.snapshot = apps::snapshot(hwnd, &mut dock.app_ids, true);
    dock.rebuild();
    dock.paint();
    // SAFETY: showing our window and starting its timers.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), TIMER_POLL, POLL_MS, None);
        SetTimer(Some(hwnd), TIMER_CLOCK, 10_000, None);
        // first glass once the Windows taskbar has gone
        SetTimer(Some(hwnd), TIMER_FROST, 700, None);
    }
    DOCK.with(|d| *d.borrow_mut() = Some(dock));
}

/// Close the dock and give the taskbar back.
pub fn stop() {
    if let Some(mut dock) = DOCK.with(|d| d.borrow_mut().take()) {
        dock.shutdown();
        // SAFETY: destroying our own window.
        unsafe {
            let _ = DestroyWindow(dock.hwnd);
        }
    }
}
