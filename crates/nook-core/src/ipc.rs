//! Talking to a running shell: the settings app and the CLI ask it to reload or quit by posting
//! a message to its hidden controller window.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP, WM_CLOSE};
use windows::core::{PCWSTR, w};

/// Window class of the shell's hidden controller window.
pub const SHELL_CLASS: PCWSTR = w!("PipsNookShell");
/// Re-read settings, theme and widgets.
pub const WM_RELOAD: u32 = WM_APP + 1;

fn shell_window() -> Option<HWND> {
    // SAFETY: plain lookup by class name.
    unsafe { FindWindowW(SHELL_CLASS, PCWSTR::null()) }.ok().filter(|h| !h.is_invalid())
}

pub fn shell_running() -> bool {
    shell_window().is_some()
}

fn post(msg: u32) -> bool {
    shell_window().is_some_and(|h| {
        // SAFETY: posting to a window we just found; no pointers are passed.
        unsafe { PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0)) }.is_ok()
    })
}

/// Ask the shell to pick up new settings. Returns false if it isn't running.
pub fn reload() -> bool {
    post(WM_RELOAD)
}

/// Ask the shell to quit (it gives the taskbar back). Returns false if it isn't running.
pub fn quit() -> bool {
    post(WM_CLOSE)
}
