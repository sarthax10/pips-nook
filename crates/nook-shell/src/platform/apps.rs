//! Open app windows: listing them, and focusing, minimising, closing and launching apps.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, FALSE, HWND, LPARAM, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_LWIN, VK_MENU, keybd_event};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SHQUERYRBINFO, SHQueryRecycleBinW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, PWSTR, w};

pub use super::WindowId;
use super::{hwnd, wide};

/// An app window the dock can show.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: WindowId,
    pub title: String,
    /// Full path of the program that owns it.
    pub exe: String,
    /// Windows' app id, if the app sets one (used to group windows and match pins).
    pub app_id: String,
}

#[derive(Default)]
pub struct Snapshot {
    pub windows: Vec<Window>,
    pub foreground: WindowId,
    pub fullscreen: bool,
    pub recycle_bin_items: i64,
}

/// Our own windows, never listed.
pub const OWN_CLASSES: [&str; 4] = ["PipsNookDock", "PipsNookWidget", "PipsNookShell", "PipsNookMenu"];
const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

fn program_of(pid: u32) -> String {
    // SAFETY: the process handle is closed before returning; the buffer length is passed in.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        if ok { String::from_utf16_lossy(&buf[..len as usize]) } else { String::new() }
    }
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 256];
    // SAFETY: buffer passed with its length.
    let len = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn app_id_of(h: HWND) -> String {
    // SAFETY: COM calls on a window handle; the string PropVariantToStringAlloc returns is freed here.
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) else { return String::new() };
        let Ok(value) = store.GetValue(&PKEY_AppUserModel_ID) else { return String::new() };
        let Ok(text) = PropVariantToStringAlloc(&value) else { return String::new() };
        let s = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const c_void));
        s
    }
}

fn is_app_window(h: HWND) -> bool {
    // SAFETY: read-only queries on a handle from EnumWindows.
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
            return false;
        }
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let forced = ex & WS_EX_APPWINDOW.0 != 0;
        if !forced && (ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0) {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        cloaked == 0
    }
}

struct Enumeration<'a> {
    own: HWND,
    found: Vec<Window>,
    app_ids: &'a mut HashMap<WindowId, String>,
}

unsafe extern "system" fn collect(h: HWND, state: LPARAM) -> BOOL {
    // SAFETY: `state` is the `Enumeration` passed by `snapshot`, alive for the whole enumeration.
    let state = unsafe { &mut *(state.0 as *mut Enumeration) };
    if h == state.own || !is_app_window(h) {
        return TRUE;
    }
    let mut title = [0u16; 512];
    // SAFETY: buffer passed with its length.
    let len = unsafe { GetWindowTextW(h, &mut title) };
    let class = class_of(h);
    if len <= 0 || OWN_CLASSES.contains(&class.as_str()) || SHELL_CLASSES.contains(&class.as_str()) {
        return TRUE;
    }
    let mut pid = 0u32;
    // SAFETY: out-pointer is valid.
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    let mut exe = program_of(pid);
    if exe.to_lowercase().ends_with("applicationframehost.exe") {
        exe = store_app_program(h, pid).unwrap_or(exe);
    }
    let id = h.0 as WindowId;
    let app_id = state.app_ids.entry(id).or_insert_with(|| app_id_of(h)).clone();
    state.found.push(Window { id, title: String::from_utf16_lossy(&title[..len as usize]), exe, app_id });
    TRUE
}

/// A Store app runs inside a frame window; the real program owns one of the frame's children.
fn store_app_program(frame: HWND, frame_pid: u32) -> Option<String> {
    unsafe extern "system" fn find_child(child: HWND, state: LPARAM) -> BOOL {
        // SAFETY: `state` points at the tuple below for the duration of the enumeration.
        let (frame_pid, found) = unsafe { &mut *(state.0 as *mut (u32, Option<String>)) };
        let mut pid = 0u32;
        // SAFETY: out-pointer is valid.
        unsafe { GetWindowThreadProcessId(child, Some(&mut pid)) };
        if pid == *frame_pid {
            return TRUE;
        }
        *found = Some(program_of(pid));
        FALSE
    }
    let mut state = (frame_pid, None::<String>);
    // SAFETY: the callback only touches `state`, which outlives the call.
    unsafe {
        let _ = EnumChildWindows(Some(frame), Some(find_child), LPARAM((&raw mut state) as isize));
    }
    state.1
}

/// Every app window, plus what's in front and whether it's full screen.
/// `app_ids` caches each window's app id between calls (it never changes for a window).
pub fn snapshot(own: HWND, app_ids: &mut HashMap<WindowId, String>, check_recycle_bin: bool) -> Snapshot {
    let mut state = Enumeration { own, found: Vec::new(), app_ids };
    // SAFETY: the callback only touches `state`, which outlives the call.
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM((&raw mut state) as isize));
    }
    let alive: HashSet<WindowId> = state.found.iter().map(|w| w.id).collect();
    state.app_ids.retain(|id, _| alive.contains(id));

    // SAFETY: plain query.
    let foreground = unsafe { GetForegroundWindow() };
    let mut bin = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    if check_recycle_bin {
        // SAFETY: valid struct with its size set.
        unsafe {
            let _ = SHQueryRecycleBinW(PCWSTR::null(), &mut bin);
        }
    }
    Snapshot {
        windows: state.found,
        foreground: foreground.0 as WindowId,
        fullscreen: covers_monitor(foreground),
        recycle_bin_items: bin.i64NumItems,
    }
}

fn covers_monitor(h: HWND) -> bool {
    let class = class_of(h);
    if h.is_invalid() || SHELL_CLASSES.contains(&class.as_str()) || OWN_CLASSES.contains(&class.as_str()) {
        return false;
    }
    // SAFETY: read-only queries with valid out-structs.
    unsafe {
        let mut r = RECT::default();
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(h, &mut r).is_err()
            || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info).as_bool()
        {
            return false;
        }
        let m = info.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

fn tap(keys: &[u8]) {
    // SAFETY: synthesising key presses; every key pressed is released again.
    unsafe {
        for &k in keys {
            keybd_event(k, 0, KEYBD_EVENT_FLAGS(0), 0);
        }
        for &k in keys.iter().rev() {
            keybd_event(k, 0, KEYEVENTF_KEYUP, 0);
        }
    }
}

/// Bring a window to the front, restoring it if minimised.
pub fn activate(id: WindowId) {
    let h = hwnd(id);
    // SAFETY: window calls on a handle from our snapshot; thread input is detached again.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let foreground_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let this_thread = GetCurrentThreadId();
        // A tap of Alt is what lets a background program bring another window forward.
        tap(&[VK_MENU.0 as u8]);
        let attached = foreground_thread != 0
            && foreground_thread != this_thread
            && AttachThreadInput(this_thread, foreground_thread, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(this_thread, foreground_thread, false);
        }
    }
}

/// Minimise the window if it's in front, otherwise bring it forward.
pub fn toggle(id: WindowId) {
    let h = hwnd(id);
    // SAFETY: plain window queries.
    let in_front = unsafe { GetForegroundWindow() == h && !IsIconic(h).as_bool() };
    if in_front {
        // SAFETY: minimising a window from our snapshot.
        unsafe {
            let _ = ShowWindow(h, SW_MINIMIZE);
        }
    } else {
        activate(id);
    }
}

/// Ask a window to close; the app may still ask to save.
pub fn close(id: WindowId) {
    // SAFETY: WM_CLOSE carries no pointers.
    unsafe {
        let _ = PostMessageW(Some(hwnd(id)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

fn shell_execute(file: &str, params: Option<&str>) {
    let file = wide(file);
    let params = params.map(wide);
    let params_ptr = params.as_ref().map_or(PCWSTR::null(), |p| PCWSTR(p.as_ptr()));
    // SAFETY: both strings outlive the call.
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(file.as_ptr()), params_ptr, PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// Open a program, shortcut, folder or file the way Explorer would.
pub fn open(target: &str) {
    if !target.is_empty() {
        shell_execute(target, None);
    }
}

pub fn open_recycle_bin() {
    shell_execute("explorer.exe", Some("shell:RecycleBinFolder"));
}

pub fn press_start() {
    tap(&[VK_LWIN.0 as u8]);
}

/// Wi-Fi, sound and battery (Win+A).
pub fn open_quick_settings() {
    tap(&[VK_LWIN.0 as u8, b'A']);
}

/// Notifications and the calendar (Win+N).
pub fn open_calendar() {
    tap(&[VK_LWIN.0 as u8, b'N']);
}

pub fn downloads_folder() -> String {
    // SAFETY: the returned string is freed after copying.
    unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const c_void));
                s
            }
            Err(_) => String::new(),
        }
    }
}
