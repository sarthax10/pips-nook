//! Starts, reloads and quits everything. A hidden window receives "quit" and "reload" (also from the CLI).

use std::cell::RefCell;
use std::rc::Rc;

use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

use crate::config::{self, Config};
use crate::draw::Svg;
use crate::theme::Theme;
use crate::{data, dock, paths, widgets, win};

pub const CLASS: PCWSTR = w!("WindowsillShell");
pub const WM_RELOAD: u32 = WM_APP + 1;

struct State { inst: HINSTANCE, hwnd: HWND, cfg: Config }
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

/// Change the settings and save them (used for widget positions and toggles).
pub fn edit_config(f: impl FnOnce(&mut Config)) {
    STATE.with(|s| if let Ok(mut b) = s.try_borrow_mut() { if let Some(st) = b.as_mut() { f(&mut st.cfg); config::save(&st.cfg); } });
}

fn master() -> Option<HWND> { STATE.with(|s| s.borrow().as_ref().map(|st| st.hwnd)) }

pub fn reload() { if let Some(h) = master() { unsafe { let _ = PostMessageW(Some(h), WM_RELOAD, WPARAM(0), LPARAM(0)); } } }
pub fn quit() { if let Some(h) = master() { unsafe { let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)); } } }

/// Menu items every right-click menu ends with.
pub fn common_menu() -> Vec<(u32, String)> {
    vec![(900, "Settings…".into()), (901, "Open Windowsill folder".into()), (902, "Reload".into()), (0, String::new()), (903, "Quit Windowsill".into())]
}

pub fn handle_common(cmd: u32) -> bool {
    match cmd {
        900 => win::open(&config::path().to_string_lossy()),
        901 => win::open(&paths::user_dir().to_string_lossy()),
        902 => reload(),
        903 => quit(),
        _ => return false,
    }
    true
}

pub fn show_menu(hwnd: HWND, spec: &[(u32, String)]) -> u32 {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (id, label) in spec {
            if *id == 0 { let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null()); }
            else { let w = win::wide(label); let _ = AppendMenuW(m, MF_STRING, *id as usize, PCWSTR(w.as_ptr())); }
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, Some(0), hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        cmd.0 as u32
    }
}

fn start_all() {
    let Some((inst, cfg)) = STATE.with(|s| s.borrow_mut().as_mut().map(|st| { st.cfg = config::load(); (st.inst, st.cfg.clone()) })) else { return };
    let theme = Rc::new(Theme::load(&cfg.theme));
    let families: Vec<String> = ["font.ui", "font.display"].iter().filter_map(|k| theme.vars.get(*k).cloned()).collect();
    let svg = Rc::new(Svg::new(&theme.font_files, &families));
    let needs_weather = cfg.widgets.iter().any(|w| w.enabled
        && std::fs::read_to_string(paths::widgets_dir().join(&w.id).join("widget.svg")).map(|t| t.contains("{{weather.")).unwrap_or(false));
    let weather = if needs_weather { data::start_weather(&cfg.weather) } else { Default::default() };
    if cfg.dock.enabled { dock::start(inst, theme.clone(), svg.clone(), cfg.dock.hide_taskbar); }
    widgets::start(inst, theme, svg, &cfg, weather);
}

fn stop_all() {
    widgets::stop();
    dock::stop();
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_RELOAD => { stop_all(); start_all(); return LRESULT(0); }
        WM_CLOSE | WM_ENDSESSION => { stop_all(); unsafe { let _ = DestroyWindow(hwnd); } return LRESULT(0); }
        WM_DESTROY => { unsafe { PostQuitMessage(0); } return LRESULT(0); }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

/// Run until quit.
pub fn run(inst: HINSTANCE) {
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: CLASS, ..Default::default() };
        RegisterClassW(&wc);
        dock::register(inst);
        widgets::register(inst);
        // a top-level hidden window (not message-only) so it also hears about sign-out
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, CLASS, w!("Windowsill"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None) else { return };
        STATE.with(|s| *s.borrow_mut() = Some(State { inst, hwnd, cfg: Config::default() }));
        paths::ensure_defaults();
        start_all();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        stop_all();
    }
}

/// Ask a running Windowsill to quit or reload. Returns false if none is running.
pub fn send(msg: u32) -> bool {
    unsafe {
        match FindWindowW(CLASS, PCWSTR::null()) {
            Ok(h) if !h.is_invalid() => { let _ = PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0)); true }
            _ => false,
        }
    }
}

pub fn shell_open(path: &str) {
    let p = win::wide(path);
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(p.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}
