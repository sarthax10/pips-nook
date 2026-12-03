//! Hiding the Windows taskbar while the dock runs, and keeping screen space free for the dock.
//!
//! The taskbar is switched to auto-hide (which frees the space it reserves) and its windows are
//! hidden. The previous auto-hide setting is remembered and put back by [`Taskbar::show`].

use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABM_GETSTATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, ABM_SETSTATE, ABS_ALWAYSONTOP,
    ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, IsWindowVisible, SW_HIDE, SW_SHOW, ShowWindow, WM_APP,
};
use windows::core::{PCWSTR, w};

fn appbar_data(h: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() }
}

/// The main taskbar and the ones on other monitors.
fn taskbar_windows() -> Vec<HWND> {
    let mut found = Vec::new();
    // SAFETY: lookups by class name.
    unsafe {
        if let Ok(main) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) {
            found.push(main);
        }
        let mut after = None;
        while let Ok(next) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            if next.is_invalid() {
                break;
            }
            found.push(next);
            after = Some(next);
        }
    }
    found
}

fn main_taskbar() -> HWND {
    // SAFETY: lookup by class name.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.unwrap_or_default()
}

#[derive(Default)]
pub struct Taskbar {
    saved_state: Option<usize>,
    hidden: bool,
}

impl Taskbar {
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn hide(&mut self) {
        let mut data = appbar_data(main_taskbar());
        // SAFETY: valid APPBARDATA with its size set.
        unsafe {
            if self.saved_state.is_none() {
                self.saved_state = Some(SHAppBarMessage(ABM_GETSTATE, &mut data));
            }
            data.lParam = LPARAM(ABS_AUTOHIDE as isize);
            SHAppBarMessage(ABM_SETSTATE, &mut data);
        }
        self.hidden = true;
        self.keep_hidden();
    }

    /// Explorer brings the taskbar back when it restarts; this is called on every poll.
    pub fn keep_hidden(&self) {
        if !self.hidden {
            return;
        }
        for bar in taskbar_windows() {
            // SAFETY: showing/hiding Explorer's taskbar windows.
            unsafe {
                if IsWindowVisible(bar).as_bool() {
                    let _ = ShowWindow(bar, SW_HIDE);
                }
            }
        }
    }

    pub fn show(&mut self) {
        self.hidden = false;
        restore(self.saved_state);
    }
}

/// Bring the taskbar back. Without a saved state it goes back to always visible.
pub fn restore(saved_state: Option<usize>) {
    let mut data = appbar_data(main_taskbar());
    data.lParam = LPARAM(saved_state.unwrap_or(ABS_ALWAYSONTOP as usize) as isize);
    // SAFETY: valid APPBARDATA; showing Explorer's taskbar windows.
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut data);
        for bar in taskbar_windows() {
            let _ = ShowWindow(bar, SW_SHOW);
        }
    }
}

/// Keep `height` pixels at the bottom of the primary screen free, so maximised windows stop above the dock.
pub fn reserve_bottom(owner: HWND, height: i32, registered: &mut bool) {
    let mut data = appbar_data(owner);
    // SAFETY: appbar messages with a valid struct; monitor query with a valid out-struct.
    unsafe {
        if !*registered {
            data.uCallbackMessage = WM_APP + 77;
            SHAppBarMessage(ABM_NEW, &mut data);
            *registered = true;
        }
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let m = info.rcMonitor;
        data.uEdge = ABE_BOTTOM;
        data.rc = RECT { left: m.left, right: m.right, top: m.bottom - height, bottom: m.bottom };
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
        data.rc.top = data.rc.bottom - height;
        SHAppBarMessage(ABM_SETPOS, &mut data);
    }
}

pub fn release_bottom(owner: HWND, registered: &mut bool) {
    if *registered {
        let mut data = appbar_data(owner);
        // SAFETY: valid APPBARDATA.
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut data) };
        *registered = false;
    }
}
