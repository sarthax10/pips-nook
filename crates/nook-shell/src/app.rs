//! The shell's controller: a hidden window that owns the lifecycle. It starts the dock and widgets,
//! reloads them when the settings change (the settings app posts [`ipc::WM_RELOAD`]), drives the
//! once-a-second data tick, and gives the taskbar back on quit or sign-out.

use std::cell::RefCell;
use std::rc::Rc;

use nook_core::config::Config;
use nook_core::render::SvgRenderer;
use nook_core::theme::Theme;
use nook_core::{bundled, ipc};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::menu::{self, Entry};
use crate::{dock, widgets};

const TIMER_TICK: usize = 1;

struct State {
    instance: HINSTANCE,
    hwnd: HWND,
    config: Config,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Menu items every right-click menu ends with.
#[derive(Clone, Copy)]
pub enum CommonCommand {
    Settings = 900,
    Reload = 901,
    Quit = 902,
}

impl CommonCommand {
    pub fn from_id(id: u32) -> Option<Self> {
        [Self::Settings, Self::Reload, Self::Quit].into_iter().find(|c| *c as u32 == id)
    }
}

pub fn common_menu() -> Vec<Entry> {
    vec![
        Entry::item(CommonCommand::Settings as u32, "Pip's Nook settings…"),
        Entry::item(CommonCommand::Reload as u32, "Reload"),
        Entry::Separator,
        Entry::item(CommonCommand::Quit as u32, "Quit Pip's Nook"),
    ]
}

pub fn run_common(command: CommonCommand) {
    match command {
        CommonCommand::Settings => open_settings(None),
        CommonCommand::Reload => reload(),
        CommonCommand::Quit => quit(),
    }
}

fn post(msg: u32) {
    if let Some(hwnd) = STATE.with(|s| s.borrow().as_ref().map(|s| s.hwnd)) {
        // SAFETY: posting a plain message to our own window.
        unsafe {
            let _ = PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn reload() {
    post(ipc::WM_RELOAD);
}

pub fn quit() {
    post(WM_CLOSE);
}

/// Open the settings app (the same exe, run with `settings`), optionally on a given page.
pub fn open_settings(page: Option<&str>) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut command = std::process::Command::new(exe);
    command.arg("settings");
    if let Some(page) = page {
        command.arg(page);
    }
    // the settings app runs on its own; we don't wait for it
    let _ = command.spawn();
}

/// Change the settings and save them, without a reload (widget positions, toggles from menus).
/// Change the saved settings. Starts from the file, not our copy, so changes the settings app
/// saved moments ago (and hasn't asked us to reload for yet) aren't undone.
pub fn edit_config(change: impl FnOnce(&mut Config)) {
    let mut config = Config::load();
    change(&mut config);
    let _ = config.save();
    STATE.with(|s| {
        if let Some(state) = s.borrow_mut().as_mut() {
            state.config = config;
        }
    });
}

fn start_all() {
    let Some((instance, config)) = STATE.with(|s| {
        s.borrow_mut().as_mut().map(|state| {
            state.config = Config::load();
            (state.instance, state.config.clone())
        })
    }) else {
        return;
    };
    let theme = Rc::new(Theme::load(&config.theme, &config.dock));
    let svg = Rc::new(SvgRenderer::new(&theme));
    let font = theme.vars.get("font.ui").cloned().unwrap_or_default();
    menu::set_look(svg.clone(), theme.style.clone(), font);
    crate::start_menu::set_look(theme.clone(), svg.clone());
    if config.dock.enabled {
        dock::start(instance, theme.clone(), svg.clone(), config.dock.hide_taskbar);
    }
    widgets::start(instance, &config, theme, svg);
}

fn stop_all() {
    menu::close();
    crate::start_menu::close();
    widgets::stop();
    dock::stop();
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_TICK => widgets::tick(),
        ipc::WM_RELOAD => {
            stop_all();
            start_all();
        }
        WM_CLOSE | WM_ENDSESSION => {
            stop_all();
            // SAFETY: destroying our own window.
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
        // SAFETY: ending our own message loop.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: default handling for everything else.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
    LRESULT(0)
}

/// Run the dock and widgets until the user quits.
pub fn run(instance: HINSTANCE) {
    let class = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: ipc::SHELL_CLASS,
        ..Default::default()
    };
    // SAFETY: registering classes and creating a hidden top-level window (so it also hears about sign-out).
    let Ok(hwnd) = (unsafe {
        RegisterClassW(&class);
        dock::register(instance);
        widgets::register(instance);
        menu::register(instance);
        crate::start_menu::register(instance);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            ipc::SHELL_CLASS,
            w!("Pip's Nook"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }) else {
        return;
    };
    STATE.with(|s| *s.borrow_mut() = Some(State { instance, hwnd, config: Config::default() }));
    bundled::install_defaults();
    start_all();
    // SAFETY: a timer on our own window; then the standard message loop.
    unsafe {
        SetTimer(Some(hwnd), TIMER_TICK, 1000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    stop_all();
}
