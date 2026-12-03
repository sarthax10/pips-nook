//! Everything that talks to Windows: open windows, app icons, the taskbar, launching and focusing apps.

use std::collections::HashMap;
use std::ffi::c_void;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::IImageList;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub h: isize,
    pub title: String,
    pub exe: String,
    pub aumid: String,
}

pub struct Snapshot {
    pub windows: Vec<Win>,
    pub fg: isize,
    pub fullscreen: bool,
    pub bin: i64,
}

// ---------------- open windows ----------------

fn exe_of(pid: u32) -> String {
    unsafe {
        let Ok(hp) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(hp, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(hp);
        if ok { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() }
    }
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn aumid_of(h: HWND) -> String {
    unsafe {
        let Ok(ps) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) else { return String::new() };
        let Ok(v) = ps.GetValue(&PKEY_AppUserModel_ID) else { return String::new() };
        match PropVariantToStringAlloc(&v) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const c_void));
                s
            }
            Err(_) => String::new(),
        }
    }
}

struct EnumCtx<'a> {
    me: HWND,
    out: Vec<Win>,
    aumids: &'a mut HashMap<isize, String>,
}

unsafe extern "system" fn enum_cb(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let ctx = &mut *(l.0 as *mut EnumCtx);
        if h == ctx.me || !IsWindowVisible(h).as_bool() { return TRUE; }
        if GetWindow(h, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false) { return TRUE; }
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let appwin = ex & WS_EX_APPWINDOW.0 != 0;
        if ex & WS_EX_TOOLWINDOW.0 != 0 && !appwin { return TRUE; }
        if ex & WS_EX_NOACTIVATE.0 != 0 && !appwin { return TRUE; }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut c_void, 4);
        if cloaked != 0 { return TRUE; }
        let mut t = [0u16; 512];
        let n = GetWindowTextW(h, &mut t);
        if n <= 0 { return TRUE; }
        let cls = class_of(h);
        if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "WindowsillDock" | "WindowsillWidget" | "WindowsillShell") { return TRUE; }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut exe = exe_of(pid);
        if exe.to_lowercase().ends_with("applicationframehost.exe") {
            // a Store app: the real program owns one of the frame's child windows
            let mut found = (pid, String::new());
            unsafe extern "system" fn child_cb(ch: HWND, l: LPARAM) -> BOOL {
                unsafe {
                    let f = &mut *(l.0 as *mut (u32, String));
                    let mut cp = 0u32;
                    GetWindowThreadProcessId(ch, Some(&mut cp));
                    if cp != f.0 { f.1 = exe_of(cp); return FALSE; }
                    TRUE
                }
            }
            let _ = EnumChildWindows(Some(h), Some(child_cb), LPARAM(&mut found as *mut _ as isize));
            if !found.1.is_empty() { exe = found.1; }
        }
        let key = h.0 as isize;
        let aumid = ctx.aumids.entry(key).or_insert_with(|| aumid_of(h)).clone();
        ctx.out.push(Win { h: key, title: String::from_utf16_lossy(&t[..n as usize]), exe, aumid });
        TRUE
    }
}

pub fn snapshot(me: HWND, aumids: &mut HashMap<isize, String>, check_bin: bool) -> Snapshot {
    let mut ctx = EnumCtx { me, out: Vec::new(), aumids };
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    let live: std::collections::HashSet<isize> = ctx.out.iter().map(|w| w.h).collect();
    ctx.aumids.retain(|k, _| live.contains(k));
    let fg = unsafe { GetForegroundWindow() };
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    if check_bin { unsafe { let _ = SHQueryRecycleBinW(PCWSTR::null(), &mut q); } }
    Snapshot { windows: ctx.out, fg: fg.0 as isize, fullscreen: is_fullscreen(fg), bin: q.i64NumItems }
}

fn is_fullscreen(h: HWND) -> bool {
    if h.is_invalid() { return false; }
    if matches!(class_of(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "WindowsillDock" | "WindowsillWidget") { return false; }
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() { return false; }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { return false; }
        r.left <= mi.rcMonitor.left && r.top <= mi.rcMonitor.top && r.right >= mi.rcMonitor.right && r.bottom >= mi.rcMonitor.bottom
    }
}

// ---------------- acting on windows ----------------

pub fn hwnd(h: isize) -> HWND { HWND(h as *mut c_void) }

pub fn activate(h: isize) {
    unsafe {
        let h = hwnd(h);
        if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); }
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        // a tap of Alt lets a background program bring another window forward
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached { let _ = AttachThreadInput(me, fg_thread, false); }
    }
}

pub fn toggle(h: isize) {
    unsafe {
        let w = hwnd(h);
        if GetForegroundWindow() == w && !IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_MINIMIZE); } else { activate(h); }
    }
}

pub fn close(h: isize) {
    unsafe { let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)); }
}

pub fn open(target: &str) {
    if target.is_empty() { return; }
    let t = wide(target);
    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}

pub fn open_recycle_bin() {
    unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), w!("shell:RecycleBinFolder"), PCWSTR::null(), SW_SHOWNORMAL); }
}

pub fn downloads_dir() -> String {
    unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            Ok(p) => { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const c_void)); s }
            Err(_) => String::new(),
        }
    }
}

/// Win (start), Win+N (notifications and calendar), Win+A (quick settings)
pub fn keys(which: &str) {
    unsafe {
        let win = VK_LWIN.0 as u8;
        let k: u8 = match which { "notif" => b'N', "quick" => b'A', _ => 0 };
        keybd_event(win, 0, KEYBD_EVENT_FLAGS(0), 0);
        if k != 0 { keybd_event(k, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(k, 0, KEYEVENTF_KEYUP, 0); }
        keybd_event(win, 0, KEYEVENTF_KEYUP, 0);
    }
}

// ---------------- taskbar and the space the dock keeps free ----------------

fn trays() -> Vec<HWND> {
    let mut v = Vec::new();
    unsafe {
        if let Ok(t) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) { v.push(t); }
        let mut after: Option<HWND> = None;
        while let Ok(s) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            if s.is_invalid() { break; }
            v.push(s);
            after = Some(s);
        }
    }
    v
}

pub struct Taskbar { prev_state: Option<usize>, pub hidden: bool }

impl Taskbar {
    pub fn new() -> Self { Self { prev_state: None, hidden: false } }

    pub fn hide(&mut self) {
        unsafe {
            let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
            d.hWnd = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default();
            if self.prev_state.is_none() { self.prev_state = Some(SHAppBarMessage(ABM_GETSTATE, &mut d)); }
            d.lParam = LPARAM(ABS_AUTOHIDE as isize);   // auto-hide frees the space the taskbar kept
            SHAppBarMessage(ABM_SETSTATE, &mut d);
        }
        self.hidden = true;
        self.keep_hidden();
    }

    /// Explorer restarts bring the taskbar back; call this now and then.
    pub fn keep_hidden(&self) {
        if !self.hidden { return; }
        for t in trays() { unsafe { if IsWindowVisible(t).as_bool() { let _ = ShowWindow(t, SW_HIDE); } } }
    }

    pub fn show(&mut self) {
        self.hidden = false;
        unsafe {
            let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() };
            d.hWnd = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).unwrap_or_default();
            if let Some(s) = self.prev_state { d.lParam = LPARAM(s as isize); SHAppBarMessage(ABM_SETSTATE, &mut d); }
            for t in trays() { let _ = ShowWindow(t, SW_SHOW); }
        }
    }
}

/// Keep `height` pixels free at the bottom of the screen so maximised windows stop above the dock.
pub fn appbar_set(h: HWND, height: i32, registered: &mut bool) {
    unsafe {
        let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() };
        if !*registered { d.uCallbackMessage = WM_APP + 77; SHAppBarMessage(ABM_NEW, &mut d); *registered = true; }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY), &mut mi);
        d.uEdge = ABE_BOTTOM;
        d.rc = RECT { left: mi.rcMonitor.left, right: mi.rcMonitor.right, top: mi.rcMonitor.bottom - height, bottom: mi.rcMonitor.bottom };
        SHAppBarMessage(ABM_QUERYPOS, &mut d);
        d.rc.top = d.rc.bottom - height;
        SHAppBarMessage(ABM_SETPOS, &mut d);
    }
}

pub fn appbar_remove(h: HWND, registered: &mut bool) {
    if !*registered { return; }
    unsafe {
        let mut d = APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() };
        SHAppBarMessage(ABM_REMOVE, &mut d);
    }
    *registered = false;
}

// ---------------- app icons and names ----------------

/// RGBA pixels, premultiplied.
pub struct Image { pub w: u32, pub h: u32, pub rgba: Vec<u8> }

fn bitmap_pixels(hbm: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(hbm.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut c_void)) == 0 { return None; }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        GetDIBits(dc, hbm, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        Some((w as u32, h as u32, px))
    }
}

fn icon_to_image(hicon: HICON) -> Option<Image> {
    unsafe {
        let mut ii = ICONINFO::default();
        GetIconInfo(hicon, &mut ii).ok()?;
        let color = bitmap_pixels(ii.hbmColor);
        let mask = bitmap_pixels(ii.hbmMask);
        let _ = DeleteObject(ii.hbmColor.into());
        let _ = DeleteObject(ii.hbmMask.into());
        let (w, h, mut px) = color?;
        let has_alpha = px.chunks(4).any(|p| p[3] != 0);
        for (i, p) in px.chunks_mut(4).enumerate() {
            p.swap(0, 2); // BGRA -> RGBA
            if !has_alpha {
                // old-style icon: transparency comes from the mask
                let a = match &mask { Some((_, _, m)) if m[i * 4] == 0 => 255, _ => 0 };
                p[3] = a;
            }
            let a = p[3] as u32;
            for c in 0..3 { p[c] = ((p[c] as u32 * a + 127) / 255) as u8; }
        }
        Some(Image { w, h, rgba: px })
    }
}

fn content_size(img: &Image) -> u32 {
    let (mut l, mut t, mut r, mut b) = (img.w, img.h, 0, 0);
    for y in (0..img.h).step_by(2) {
        for x in (0..img.w).step_by(2) {
            if img.rgba[((y * img.w + x) * 4 + 3) as usize] > 16 { l = l.min(x); r = r.max(x); t = t.min(y); b = b.max(y); }
        }
    }
    if r < l { 0 } else { (r - l).max(b - t) + 1 }
}

/// The biggest good-looking icon Windows has for a file, shortcut or folder.
pub fn file_icon(path: &str) -> Option<Image> {
    let p = wide(path);
    unsafe {
        let mut fi = SHFILEINFOW::default();
        SHGetFileInfoW(PCWSTR(p.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut fi), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX);
        for list in [SHIL_JUMBO, SHIL_EXTRALARGE] {
            let Ok(il) = SHGetImageList::<IImageList>(list as i32) else { continue };
            let Ok(hi) = il.GetIcon(fi.iIcon, 0x20) else { continue }; // ILD_TRANSPARENT
            let img = icon_to_image(hi);
            let _ = DestroyIcon(hi);
            let Some(img) = img else { continue };
            // apps without a big icon come back as a small icon in the corner of a 256 canvas
            if list == SHIL_JUMBO && content_size(&img) <= 64 { continue; }
            return Some(img);
        }
    }
    None
}

/// Icon of a Store app (Photos, Notepad…) through its app ID.
pub fn app_id_icon(app_id: &str) -> Option<Image> {
    let p = wide(&format!("shell:AppsFolder\\{app_id}"));
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(p.as_ptr()), None).ok()?;
        let hbm = f.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY).ok()?;
        let px = bitmap_pixels(hbm);
        let _ = DeleteObject(hbm.into());
        let (w, h, mut px) = px?;
        for p in px.chunks_mut(4) {
            p.swap(0, 2);
            let a = p[3];
            for c in 0..3 { p[c] = p[c].min(a); } // already premultiplied
        }
        Some(Image { w, h, rgba: px })
    }
}

/// Store apps live in WindowsApps; build their app ID from the package manifest.
pub fn store_app_id(exe: &str) -> Option<String> {
    let lower = exe.to_lowercase();
    let i = lower.find("\\windowsapps\\")?;
    let rest = &exe[i + 13..];
    let (full, rel) = rest.split_once('\\')?;
    let family = format!("{}_{}", full.split('_').next()?, full.rsplit("__").next()?);
    let xml = std::fs::read_to_string(format!("{}\\WindowsApps\\{}\\AppxManifest.xml", &exe[..i], full)).ok()?;
    for tag in xml.split("<Application").skip(1) {
        let tag = &tag[..tag.find('>')?];
        let attr = |name: &str| -> Option<String> {
            let k = format!(" {name}=\"");
            let s = tag.find(&k)? + k.len();
            Some(tag[s..s + tag[s..].find('"')?].to_string())
        };
        if let (Some(id), Some(ex)) = (attr("Id"), attr("Executable")) {
            if ex.replace('/', "\\").eq_ignore_ascii_case(rel) { return Some(format!("{family}!{id}")); }
        }
    }
    None
}

/// "Visual Studio Code" for Code.exe: the program's own description.
pub fn app_name(exe: &str) -> String {
    let p = wide(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(p.as_ptr()), None);
        if size == 0 { return String::new(); }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(PCWSTR(p.as_ptr()), Some(0), size, data.as_mut_ptr() as *mut c_void).is_err() { return String::new(); }
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let mut langs = vec![(0x0409u16, 0x04B0u16)];
        if VerQueryValueW(data.as_ptr() as *const c_void, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() && len >= 4 {
            let t = std::slice::from_raw_parts(ptr as *const u16, (len / 2) as usize);
            langs.insert(0, (t[0], t[1]));
        }
        for (l, c) in langs {
            let q = wide(&format!("\\StringFileInfo\\{l:04x}{c:04x}\\FileDescription"));
            if VerQueryValueW(data.as_ptr() as *const c_void, PCWSTR(q.as_ptr()), &mut ptr, &mut len).as_bool() && len > 1 {
                let s = from_wide(std::slice::from_raw_parts(ptr as *const u16, len as usize));
                if !s.trim().is_empty() { return s.trim().to_string(); }
            }
        }
    }
    String::new()
}

/// Target program and app ID of a .lnk shortcut.
pub fn read_shortcut(lnk: &str) -> (String, String) {
    unsafe {
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { return Default::default() };
        let Ok(pf) = link.cast::<IPersistFile>() else { return Default::default() };
        let p = wide(lnk);
        if pf.Load(PCWSTR(p.as_ptr()), STGM_READ).is_err() { return Default::default(); }
        let mut buf = [0u16; 1024];
        let _ = link.GetPath(&mut buf, std::ptr::null_mut(), 0);
        let aumid = link.cast::<IPropertyStore>().ok()
            .and_then(|ps| ps.GetValue(&PKEY_AppUserModel_ID).ok())
            .and_then(|v| PropVariantToStringAlloc(&v).ok())
            .map(|s| { let r = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as *const c_void)); r })
            .unwrap_or_default();
        (from_wide(&buf), aumid)
    }
}

// ---------------- what's behind the dock (for the frosted glass) ----------------

/// Grab a screen region as RGBA. Layered windows (the dock itself) are not included.
pub fn capture(x: i32, y: i32, w: i32, h: i32) -> Option<Image> {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok();
        SelectObject(mem, old);
        let px = if ok { bitmap_pixels(bmp) } else { None };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        let (w, h, mut px) = px?;
        for p in px.chunks_mut(4) { p.swap(0, 2); p[3] = 255; }
        Some(Image { w, h, rgba: px })
    }
}
