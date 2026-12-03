//! The dock: pinned and open apps, Downloads, Recycle Bin, quick settings and a clock, on frosted glass.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Instant;

use resvg::tiny_skia::{Pixmap, Transform};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

use crate::draw::{self, IconCache, Panel, Svg};
use crate::layered::Surface;
use crate::pins::{self, Pin};
use crate::theme::{Theme, fill};
use crate::win::{self, Snapshot, Taskbar, Win};
use crate::{data, shell};

const WIN_W: f32 = 2000.0;   // window width in DIPs: the dock plus room to grow
const RANGE: f32 = 150.0;    // how far the magnification reaches
const ITEM_MARGIN: f32 = 3.0;
const PANEL_PAD: f32 = 12.0;
const BOTTOM: f32 = 10.0;
const ROW_PAD_BOTTOM: f32 = 12.0;
const SEP_W: f32 = 20.0;

const T_POLL: usize = 1;
const T_FROST: usize = 2;
const T_ANIM: usize = 3;
const T_CLOCK: usize = 4;
const T_FROST_GRAB: usize = 5;

pub const CLASS: PCWSTR = w!("WindowsillDock");

#[derive(Clone, PartialEq)]
enum Action { Start, App, Downloads, Bin, Quick, Clock, None }

#[derive(Clone)]
enum Src { Svg(Rc<String>), File(String), Exe(String) }

#[derive(Clone)]
struct Item {
    key: String,
    name: String,
    sep: bool,
    src: Option<Src>,
    icon_key: String,
    action: Action,
    wins: Vec<Win>,
    open: String,
    exe: String,
    pin_id: Option<String>,
    scale: f32,
    bounce: Option<Instant>,
}

impl Item {
    fn sep(key: &str) -> Self {
        Item { key: key.into(), name: String::new(), sep: true, src: None, icon_key: String::new(), action: Action::None,
               wins: vec![], open: String::new(), exe: String::new(), pin_id: None, scale: 1.0, bounce: None }
    }
    fn icon(key: String, name: String, icon_key: String, src: Src, action: Action) -> Self {
        Item { key, name, sep: false, src: Some(src), icon_key, action, wins: vec![], open: String::new(), exe: String::new(), pin_id: None, scale: 1.0, bounce: None }
    }
}

struct Drag { key: String, x0: f32, active: bool }

struct ThemeIcons { start: Rc<String>, bin_empty: Rc<String>, bin_full: Rc<String>, quick: Rc<String>, clock: String }

pub struct Dock {
    hwnd: HWND,
    s: f32,
    surf: Surface,
    theme: Rc<Theme>,
    svg: Rc<Svg>,
    ti: ThemeIcons,
    icons: IconCache,
    tips: HashMap<String, Pixmap>,
    pins: Vec<Pin>,
    snap: Snapshot,
    aumids: HashMap<isize, String>,
    names: HashMap<String, String>,
    items: Vec<Item>,
    mouse: Option<(f32, f32)>,
    pressed: Option<String>,
    drag: Option<Drag>,
    shadow: Option<(String, Pixmap)>,
    taskbar: Taskbar,
    hide_taskbar: bool,
    appbar: bool,
    hidden: bool,
    downloads: String,
    anim_on: bool,
    clock: HashMap<String, String>,
    polls: u32,
}

thread_local! { static DOCK: RefCell<Option<Dock>> = const { RefCell::new(None) }; }

fn with<R>(f: impl FnOnce(&mut Dock) -> R) -> Option<R> {
    DOCK.with(|d| d.try_borrow_mut().ok().and_then(|mut b| b.as_mut().map(f)))
}

impl Dock {
    fn base(&self) -> f32 { self.theme.icon_size }
    fn panel_h(&self) -> f32 { self.base() + 24.0 }
    fn win_h(&self) -> f32 { self.panel_h() + BOTTOM + self.base() * (self.theme.magnify - 1.0) + 60.0 }
    fn icon_px(&self) -> u32 { (self.base() * self.theme.magnify * self.s).ceil() as u32 + 4 }
    fn width_of(&self, it: &Item) -> f32 { if it.sep { SEP_W } else { self.base() * it.scale + ITEM_MARGIN * 2.0 } }

    fn ensure_icon(&mut self, item: &Item) {
        if self.icons.map.contains_key(&item.icon_key) { return; }
        let px = self.icon_px();
        let pm = match item.src.as_ref() {
            Some(Src::Svg(svg)) => self.svg.render(svg, px),
            Some(Src::File(path)) => win::file_icon(path).and_then(|i| draw::image_to_pixmap(&i)).and_then(|p| draw::fit_square(&p, px)),
            Some(Src::Exe(exe)) => win::store_app_id(exe).and_then(|id| win::app_id_icon(&id))
                .or_else(|| win::file_icon(exe))
                .and_then(|i| draw::image_to_pixmap(&i)).and_then(|p| draw::fit_square(&p, px)),
            None => None,
        };
        if let Some(pm) = pm { self.icons.put(&item.icon_key, pm, self.theme.style.ink); }
    }

    /// The program's icon from the theme if it has one, otherwise its own Windows icon.
    fn app_src(&self, exe: &str, fallback: Src) -> (String, Src) {
        match self.theme.app_icon(exe) {
            Some(svg) => (format!("app:{}", exe.to_lowercase()), Src::Svg(Rc::new(svg.clone()))),
            None => (match &fallback { Src::File(p) | Src::Exe(p) => format!("file:{}", p.to_lowercase()), _ => String::new() }, fallback),
        }
    }

    fn rebuild(&mut self) {
        let mut list = vec![Item::icon("start".into(), "Start".into(), "t:start".into(), Src::Svg(self.ti.start.clone()), Action::Start), Item::sep("s0")];
        let mut claimed = HashSet::new();
        for p in self.pins.clone() {
            let wins: Vec<Win> = self.snap.windows.iter()
                .filter(|w| (!p.exe.is_empty() && w.exe.eq_ignore_ascii_case(&p.exe)) || (!p.aumid.is_empty() && w.aumid == p.aumid))
                .cloned().collect();
            for w in &wins { claimed.insert(w.h); }
            let (ik, src) = self.app_src(&p.exe, Src::File(p.open.clone()));
            let mut it = Item::icon(format!("pin:{}", p.id), p.name.clone(), ik, src, Action::App);
            it.wins = wins; it.open = p.open.clone(); it.exe = p.exe.clone(); it.pin_id = Some(p.id.clone());
            list.push(it);
        }
        let mut groups: Vec<(String, Vec<Win>)> = Vec::new();
        for w in &self.snap.windows {
            if claimed.contains(&w.h) || w.exe.is_empty() { continue; }
            let k = if w.aumid.is_empty() { w.exe.to_lowercase() } else { w.aumid.clone() };
            match groups.iter_mut().find(|g| g.0 == k) { Some(g) => g.1.push(w.clone()), None => groups.push((k, vec![w.clone()])) }
        }
        if !groups.is_empty() { list.push(Item::sep("s0b")); }
        if self.names.len() > 256 { self.names.clear(); }
        for (k, wins) in groups {
            let exe = wins[0].exe.clone();
            let name = self.names.entry(exe.clone()).or_insert_with(|| {
                let n = win::app_name(&exe);
                if n.is_empty() { exe.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string() } else { n }
            }).clone();
            let (ik, src) = self.app_src(&exe, Src::Exe(exe.clone()));
            let mut it = Item::icon(format!("run:{k}"), name, ik, src, Action::App);
            it.wins = wins; it.open = exe.clone(); it.exe = exe;
            list.push(it);
        }
        list.push(Item::sep("s1"));
        list.push(Item::icon("downloads".into(), "Downloads".into(), format!("file:{}", self.downloads), Src::File(self.downloads.clone()), Action::Downloads));
        let full = self.snap.bin > 0;
        let bin_name = if full { format!("Recycle Bin ({})", self.snap.bin) } else { "Recycle Bin".into() };
        list.push(Item::icon("bin".into(), bin_name, if full { "t:bin_full" } else { "t:bin_empty" }.into(),
            Src::Svg(if full { self.ti.bin_full.clone() } else { self.ti.bin_empty.clone() }), Action::Bin));
        list.push(Item::sep("s2"));
        list.push(Item::icon("quick".into(), "Wi-Fi, sound & battery".into(), "t:quick".into(), Src::Svg(self.ti.quick.clone()), Action::Quick));
        let clock_svg = fill(&self.ti.clock, &self.clock);
        let long = format!("{}, {} {}", self.clock.get("date.weekday").cloned().unwrap_or_default(),
            self.clock.get("date.day").cloned().unwrap_or_default(), self.clock.get("date.month").cloned().unwrap_or_default());
        list.push(Item::icon("clock".into(), long, format!("clock:{}", self.clock.get("time.hm").cloned().unwrap_or_default()), Src::Svg(Rc::new(clock_svg)), Action::Clock));

        for it in list.iter_mut() {
            if let Some(old) = self.items.iter().find(|o| o.key == it.key) {
                it.scale = old.scale;
                it.bounce = old.bounce.filter(|_| it.wins.is_empty());
            }
        }
        // only keep icons that are in use, so the cache can't grow forever
        let used: HashSet<String> = list.iter().map(|i| i.icon_key.clone()).collect();
        self.icons.map.retain(|k, _| used.contains(k));
        if self.tips.len() > 64 { self.tips.clear(); }
        self.items = list;
        for i in 0..self.items.len() { let it = self.items[i].clone(); if !it.sep { self.ensure_icon(&it); } }
    }

    fn panel(&self) -> Panel {
        let total: f32 = self.items.iter().map(|i| self.width_of(i)).sum::<f32>() + PANEL_PAD * 2.0;
        let wh = self.win_h();
        Panel { x: (WIN_W - total) / 2.0, y: wh - BOTTOM - self.panel_h(), w: total, h: self.panel_h(), r: self.theme.radius }
    }

    fn slots(&self) -> Vec<f32> {
        let mut x = self.panel().x + PANEL_PAD;
        self.items.iter().map(|i| { let at = x; x += self.width_of(i); at }).collect()
    }

    fn item_at(&self, mx: f32, my: f32) -> Option<usize> {
        let p = self.panel();
        let slots = self.slots();
        for (i, it) in self.items.iter().enumerate() {
            if it.sep { continue; }
            let top = p.y + p.h - ROW_PAD_BOTTOM - self.base() * it.scale - 4.0;
            if mx >= slots[i] && mx < slots[i] + self.width_of(it) && my >= top && my <= p.y + p.h { return Some(i); }
        }
        None
    }

    fn step_anim(&mut self) -> bool {
        let slots = self.slots();
        let widths: Vec<f32> = self.items.iter().map(|i| self.width_of(i)).collect();
        let (base, mag) = (self.base(), self.theme.magnify);
        let _ = base;
        let mut moving = false;
        let hovering = self.mouse.filter(|_| self.drag.as_ref().map(|d| !d.active).unwrap_or(true));
        for (i, it) in self.items.iter_mut().enumerate() {
            if it.sep { continue; }
            let target = match hovering {
                Some((mx, _)) => {
                    let d = (mx - (slots[i] + widths[i] / 2.0)).abs();
                    if d < RANGE { 1.0 + (mag - 1.0) * (d / RANGE * std::f32::consts::FRAC_PI_2).cos() } else { 1.0 }
                }
                None => 1.0,
            };
            let diff = target - it.scale;
            if diff.abs() > 0.002 { it.scale += diff * 0.35; moving = true; } else { it.scale = target; }
            if let Some(b) = it.bounce { if b.elapsed().as_secs_f32() > 5.0 { it.bounce = None; } else { moving = true; } }
        }
        moving
    }

    fn start_anim(&mut self) {
        if !self.anim_on { self.anim_on = true; unsafe { SetTimer(Some(self.hwnd), T_ANIM, 16, None); } }
    }

    fn paint(&mut self) {
        if self.hidden { return; }
        let s = self.s;
        let st = self.theme.style.clone();
        draw::clear(&mut self.surf.pm);
        let p = self.panel();
        let key = format!("{:.1},{:.1}", p.x, p.w);
        if self.shadow.as_ref().map(|(k, _)| k != &key).unwrap_or(true) {
            if let Some(sh) = draw::panel_shadow(self.surf.pm.width(), self.surf.pm.height(), &p, s, &st) { self.shadow = Some((key, sh)); }
        }
        if let Some((_, sh)) = &self.shadow { self.surf.pm.draw_pixmap(0, 0, sh.as_ref(), &Default::default(), Transform::identity(), None); }
        draw::draw_panel(&mut self.surf.pm, &p, s, self.surf.frost.as_ref(), &st);

        let slots = self.slots();
        let bottom = p.y + p.h - ROW_PAD_BOTTOM;
        let mut tip: Option<(String, f32, f32)> = None;
        let hover = self.mouse.and_then(|(mx, my)| self.item_at(mx, my));
        for (i, it) in self.items.iter().enumerate() {
            if it.sep { draw::draw_sep(&mut self.surf.pm, slots[i] + SEP_W / 2.0, p.y + 12.0, p.y + p.h - 14.0, s, st.ink); continue; }
            let size = self.base() * it.scale;
            let x = slots[i] + ITEM_MARGIN;
            let mut y = bottom - size;
            if let Some(b) = it.bounce { y -= 22.0 * ((b.elapsed().as_secs_f32() / 0.62).fract() * std::f32::consts::PI).sin(); }
            if let Some((icon, shadow)) = self.icons.map.get(&it.icon_key) { draw::draw_icon(&mut self.surf.pm, icon, shadow, x, y, size, s); }
            let active = it.wins.iter().any(|w| w.h == self.snap.fg);
            draw::draw_dots(&mut self.surf.pm, x + size / 2.0, bottom + 3.0, it.wins.len().min(3), active, s, &st);
            if hover == Some(i) && self.drag.as_ref().map(|d| !d.active).unwrap_or(true) { tip = Some((it.name.clone(), x + size / 2.0, y)); }
        }
        if let Some((name, cx, top)) = tip {
            if !self.tips.contains_key(&name) {
                let font = self.theme.vars.get("font.ui").cloned().unwrap_or_default();
                if let Some(t) = draw::tooltip(&self.svg, &name, s, &st, &font) { self.tips.insert(name.clone(), t); }
            }
            if let Some(t) = self.tips.get(&name) {
                let x = (cx * s - t.width() as f32 / 2.0).round() as i32;
                let y = ((top - 16.0) * s - t.height() as f32).round() as i32;
                self.surf.pm.draw_pixmap(x, y, t.as_ref(), &Default::default(), Transform::identity(), None);
            }
        }
        self.surf.present();
    }

    fn place(&mut self) {
        unsafe {
            let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let s = dx as f32 / 96.0;
            if (s - self.s).abs() > 0.01 { self.icons.map.clear(); self.tips.clear(); }
            self.s = s;
            let r = mi.rcMonitor;
            let w = ((WIN_W * s) as i32).min(r.right - r.left);
            let h = (self.win_h() * s) as i32;
            self.surf.x = r.left + (r.right - r.left - w) / 2;
            self.surf.y = r.bottom - h;
            self.surf.resize(w as u32, h as u32);
            self.shadow = None;
            win::appbar_set(self.hwnd, ((self.panel_h() + BOTTOM + 2.0) * s) as i32, &mut self.appbar);
        }
    }

    fn poll(&mut self) {
        let bin = self.snap.bin;
        self.polls = self.polls.wrapping_add(1);
        let check_bin = self.polls % 5 == 1;
        self.snap = win::snapshot(self.hwnd, &mut self.aumids, check_bin);
        if !check_bin { self.snap.bin = bin; }
        self.taskbar.keep_hidden();
        let full = self.snap.fullscreen;
        if full != self.hidden {
            self.hidden = full;
            unsafe { let _ = ShowWindow(self.hwnd, if full { SW_HIDE } else { SW_SHOWNOACTIVATE }); }
        }
        if self.drag.as_ref().map(|d| d.active).unwrap_or(false) { return; }
        let sig = |d: &Dock| -> Vec<(String, usize, bool)> { d.items.iter().map(|i| (i.key.clone(), i.wins.len(), i.wins.iter().any(|w| w.h == d.snap.fg))).collect() };
        let before = sig(self);
        self.rebuild();
        if sig(self) != before || self.items.iter().any(|i| i.bounce.is_some()) { self.start_anim(); self.paint(); }
    }

    fn click(&mut self, i: usize, middle: bool) {
        let it = self.items[i].clone();
        match it.action {
            Action::Start => win::keys("start"),
            Action::Downloads => win::open(&self.downloads),
            Action::Bin => win::open_recycle_bin(),
            Action::Quick => win::keys("quick"),
            Action::Clock => win::keys("notif"),
            Action::App => {
                if middle || it.wins.is_empty() {
                    win::open(&it.open);
                    if it.wins.is_empty() { self.items[i].bounce = Some(Instant::now()); self.start_anim(); }
                } else if it.wins.len() == 1 {
                    win::toggle(it.wins[0].h);
                } else {
                    let cur = it.wins.iter().position(|w| w.h == self.snap.fg);
                    win::activate(it.wins[cur.map(|c| (c + 1) % it.wins.len()).unwrap_or(0)].h);
                }
            }
            Action::None => {}
        }
    }

    fn drag_to(&mut self, mx: f32) {
        let Some(d) = &self.drag else { return };
        let Some(id) = d.key.strip_prefix("pin:").map(str::to_string) else { return };
        let slots = self.slots();
        let centers: Vec<f32> = self.items.iter().enumerate().filter(|(_, it)| it.pin_id.is_some()).map(|(i, it)| slots[i] + self.width_of(it) / 2.0).collect();
        let Some(from) = self.pins.iter().position(|p| p.id == id) else { return };
        let mut to = centers.iter().filter(|c| mx > **c).count();
        if to > from { to -= 1; }
        let to = to.min(self.pins.len().saturating_sub(1));
        if to != from { let p = self.pins.remove(from); self.pins.insert(to, p); self.rebuild(); }
    }

    fn menu_spec(&self, i: Option<usize>) -> Vec<(u32, String)> {
        let mut v = Vec::new();
        if let Some(it) = i.map(|i| &self.items[i]).filter(|it| it.action == Action::App) {
            for (k, w) in it.wins.iter().enumerate().take(30) {
                let t: String = if w.title.chars().count() > 60 { w.title.chars().take(57).collect::<String>() + "…" } else { w.title.clone() };
                v.push((1000 + k as u32, t));
            }
            if !it.wins.is_empty() { v.push((0, String::new())); }
            v.push((1, "New window".into()));
            v.push(if it.pin_id.is_some() { (2, "Remove from dock".into()) } else { (3, "Keep in dock".into()) });
            if !it.wins.is_empty() { v.push((4, if it.wins.len() > 1 { format!("Close {} windows", it.wins.len()) } else { "Close window".into() })); }
            v.push((0, String::new()));
        }
        v.push((5, if self.taskbar.hidden { "Show Windows taskbar".into() } else { "Hide Windows taskbar".into() }));
        v.extend(shell::common_menu());
        v
    }

    fn menu_do(&mut self, i: Option<usize>, cmd: u32) {
        let it = i.map(|i| self.items[i].clone());
        match cmd {
            1000..=1999 => if let Some(w) = it.as_ref().and_then(|it| it.wins.get((cmd - 1000) as usize)) { win::activate(w.h); },
            1 => if let Some(it) = it { win::open(&it.open); },
            2 => if let Some(id) = it.and_then(|i| i.pin_id) { self.pins.retain(|p| p.id != id); pins::save(&self.pins); },
            3 => if let Some(it) = it {
                if !self.pins.iter().any(|p| p.exe.eq_ignore_ascii_case(&it.exe)) {
                    self.pins.push(Pin { id: format!("exe:{}", it.exe), name: it.name.clone(), open: it.exe.clone(), exe: it.exe.clone(), aumid: String::new() });
                    pins::save(&self.pins);
                }
            },
            4 => if let Some(it) = it { for w in &it.wins { win::close(w.h); } },
            5 => if self.taskbar.hidden { self.taskbar.show(); } else { self.taskbar.hide(); },
            _ => {}
        }
        self.rebuild();
        self.paint();
    }

    fn shutdown(&mut self) {
        win::appbar_remove(self.hwnd, &mut self.appbar);
        if self.taskbar.hidden { self.taskbar.show(); }
    }
}

fn mouse_pos(l: LPARAM, s: f32) -> (f32, f32) {
    ((l.0 & 0xFFFF) as i16 as f32 / s, ((l.0 >> 16) & 0xFFFF) as i16 as f32 / s)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            with(|d| match w.0 {
                T_POLL => d.poll(),
                T_FROST => if !d.hidden { d.surf.frost_begin(); unsafe { SetTimer(Some(hwnd), T_FROST_GRAB, 60, None); } },
                T_FROST_GRAB => {
                    unsafe { let _ = KillTimer(Some(hwnd), T_FROST_GRAB); }
                    if d.surf.frost_grab(d.theme.style.blur, d.s) { d.paint(); }
                    unsafe { SetTimer(Some(hwnd), T_FROST, 4000, None); }
                }
                T_ANIM => {
                    let moving = d.step_anim();
                    d.paint();
                    if !moving { d.anim_on = false; unsafe { let _ = KillTimer(Some(hwnd), T_ANIM); } }
                }
                T_CLOCK => {
                    let mut c = d.theme.vars.clone();
                    data::time_vars(&mut c);
                    if c.get("time.hm") != d.clock.get("time.hm") { d.clock = c; d.rebuild(); d.paint(); }
                }
                _ => {}
            });
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            with(|d| {
                let (mx, my) = mouse_pos(l, d.s);
                // Windows sends a "move" whenever a window under the cursor redraws; ignore those or we'd loop forever
                if d.mouse == Some((mx, my)) { return; }
                if d.mouse.is_none() {
                    let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    unsafe { let _ = TrackMouseEvent(&mut tme); }
                }
                d.mouse = Some((mx, my));
                if let Some(dr) = &mut d.drag {
                    if !dr.active && (mx - dr.x0).abs() > 6.0 { dr.active = true; }
                    if dr.active { d.drag_to(mx); }
                }
                d.start_anim();
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => { with(|d| if d.drag.is_none() { d.mouse = None; d.pressed = None; d.start_anim(); }); return LRESULT(0); }
        WM_LBUTTONDOWN => {
            with(|d| {
                let (mx, my) = mouse_pos(l, d.s);
                if let Some(i) = d.item_at(mx, my) {
                    d.pressed = Some(d.items[i].key.clone());
                    if d.items[i].pin_id.is_some() {
                        d.drag = Some(Drag { key: d.items[i].key.clone(), x0: mx, active: false });
                        unsafe { SetCapture(hwnd); }
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            with(|d| {
                let (mx, my) = mouse_pos(l, d.s);
                let dragged = d.drag.take().map(|dr| dr.active).unwrap_or(false);
                unsafe { let _ = ReleaseCapture(); }
                if dragged { pins::save(&d.pins); d.paint(); return; }
                if let (Some(i), Some(p)) = (d.item_at(mx, my), d.pressed.take()) { if d.items[i].key == p { d.click(i, false); d.paint(); } }
            });
            return LRESULT(0);
        }
        WM_MBUTTONUP => { with(|d| { let (mx, my) = mouse_pos(l, d.s); if let Some(i) = d.item_at(mx, my) { d.click(i, true); d.paint(); } }); return LRESULT(0); }
        WM_RBUTTONUP => {
            // the menu runs its own message loop, so let go of the dock while it's open
            if let Some((i, spec)) = with(|d| { let (mx, my) = mouse_pos(l, d.s); let i = d.item_at(mx, my); (i, d.menu_spec(i)) }) {
                let cmd = shell::show_menu(hwnd, &spec);
                if cmd != 0 && !shell::handle_common(cmd) { with(|d| d.menu_do(i, cmd)); }
            }
            return LRESULT(0);
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => { with(|d| { d.place(); d.rebuild(); d.paint(); }); return LRESULT(0); }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

pub fn register(inst: HINSTANCE) {
    let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: CLASS, hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() }, ..Default::default() };
    unsafe { RegisterClassW(&wc); }
}

pub fn start(inst: HINSTANCE, theme: Rc<Theme>, svg: Rc<Svg>, hide_taskbar: bool) {
    let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
    let Ok(hwnd) = (unsafe { CreateWindowExW(ex, CLASS, w!("Windowsill dock"), WS_POPUP, 0, 0, 10, 10, None, None, Some(inst), None) }) else { return };
    let icon = |name: &str| Rc::new(theme.icon(name).unwrap_or_default());
    let ti = ThemeIcons {
        start: icon("start"), bin_empty: icon("bin_empty"), bin_full: icon("bin_full"), quick: icon("quick"),
        clock: std::fs::read_to_string(theme.dir.join("icons").join("clock.svg")).unwrap_or_default(),
    };
    let mut clock = theme.vars.clone();
    data::time_vars(&mut clock);
    let mut d = Dock {
        hwnd, s: 1.0, surf: Surface::new(hwnd), theme, svg, ti, icons: IconCache::default(), tips: HashMap::new(), pins: pins::load(),
        snap: Snapshot { windows: vec![], fg: 0, fullscreen: false, bin: 0 }, aumids: HashMap::new(), names: HashMap::new(),
        items: vec![], mouse: None, pressed: None, drag: None, shadow: None, taskbar: Taskbar::new(), hide_taskbar, appbar: false,
        hidden: false, downloads: win::downloads_dir(), anim_on: false, clock, polls: 0,
    };
    d.place();
    if d.hide_taskbar { d.taskbar.hide(); }
    d.snap = win::snapshot(hwnd, &mut d.aumids, true);
    d.rebuild();
    d.paint();
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), T_POLL, 1000, None);
        SetTimer(Some(hwnd), T_CLOCK, 10_000, None);
        SetTimer(Some(hwnd), T_FROST, 700, None); // first glass once the Windows taskbar has gone, then every 4 s
    }
    DOCK.with(|slot| *slot.borrow_mut() = Some(d));
}

/// Close the dock and give back the taskbar.
pub fn stop() {
    let d = DOCK.with(|slot| slot.borrow_mut().take());
    if let Some(mut d) = d {
        d.shutdown();
        unsafe { let _ = DestroyWindow(d.hwnd); }
    }
}
