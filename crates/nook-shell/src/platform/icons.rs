//! App icons and names: the best icon Windows has for a program, shortcut, folder or Store app.

use std::ffi::c_void;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::FileSystem::{
    FILE_FLAGS_AND_ATTRIBUTES, GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile, STGM_READ};
use windows::Win32::UI::Controls::IImageList;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, IShellLinkW, SHCreateItemFromParsingName, SHFILEINFOW, SHGFI_SYSICONINDEX, SHGetFileInfoW,
    SHGetImageList, SHIL_EXTRALARGE, SHIL_JUMBO, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::{Interface, PCWSTR, w};

use super::{Image, bitmap_pixels, from_wide, wide};

fn icon_to_image(hicon: HICON) -> Option<Image> {
    // SAFETY: the icon's bitmaps come from GetIconInfo and are deleted here after copying their pixels.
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
                let a = match &mask {
                    Some((_, _, m)) if m[i * 4] == 0 => 255,
                    _ => 0,
                };
                p[3] = a;
            }
            let a = u32::from(p[3]);
            for channel in &mut p[..3] {
                *channel = ((u32::from(*channel) * a + 127) / 255) as u8;
            }
        }
        Some(Image { w, h, rgba: px })
    }
}

fn content_size(img: &Image) -> u32 {
    let (mut l, mut t, mut r, mut b) = (img.w, img.h, 0, 0);
    for y in (0..img.h).step_by(2) {
        for x in (0..img.w).step_by(2) {
            if img.rgba[((y * img.w + x) * 4 + 3) as usize] > 16 {
                l = l.min(x);
                r = r.max(x);
                t = t.min(y);
                b = b.max(y);
            }
        }
    }
    if r < l { 0 } else { (r - l).max(b - t) + 1 }
}

/// The biggest good-looking icon Windows has for a file, shortcut or folder.
pub fn file_icon(path: &str) -> Option<Image> {
    let p = wide(path);
    // SAFETY: `p` outlives the calls; every icon handle we get is destroyed after copying.
    unsafe {
        let mut fi = SHFILEINFOW::default();
        SHGetFileInfoW(
            PCWSTR(p.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut fi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );
        for list in [SHIL_JUMBO, SHIL_EXTRALARGE] {
            let Ok(il) = SHGetImageList::<IImageList>(list as i32) else { continue };
            let Ok(hi) = il.GetIcon(fi.iIcon, 0x20) else { continue }; // ILD_TRANSPARENT
            let img = icon_to_image(hi);
            let _ = DestroyIcon(hi);
            let Some(img) = img else { continue };
            // apps without a big icon come back as a small icon in the corner of a 256 canvas
            if list == SHIL_JUMBO && content_size(&img) <= 64 {
                continue;
            }
            return Some(img);
        }
    }
    None
}

/// Icon of a Store app (Photos, Notepad…) through its app ID.
pub(crate) fn apps_folder_icon(app_id: &str) -> Option<Image> {
    let p = wide(&format!("shell:AppsFolder\\{app_id}"));
    // SAFETY: `p` outlives the call; the bitmap from GetImage is deleted after copying.
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(p.as_ptr()), None).ok()?;
        let hbm = f.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_BIGGERSIZEOK | SIIGBF_ICONONLY).ok()?;
        let px = bitmap_pixels(hbm);
        let _ = DeleteObject(hbm.into());
        let (w, h, mut px) = px?;
        for p in px.chunks_mut(4) {
            p.swap(0, 2);
            // already premultiplied; just keep colour within alpha
            let a = p[3];
            for channel in &mut p[..3] {
                *channel = (*channel).min(a);
            }
        }
        Some(Image { w, h, rgba: px })
    }
}

/// Store apps live in WindowsApps; build their app ID from the package manifest.
fn store_app_id(exe: &str) -> Option<String> {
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
            if ex.replace('/', "\\").eq_ignore_ascii_case(rel) {
                return Some(format!("{family}!{id}"));
            }
        }
    }
    None
}

/// "Visual Studio Code" for Code.exe: the program's own description.
/// What to call a program in the dock: its own description ("Visual Studio Code"), else its file name.
pub fn display_name(exe: &str) -> String {
    let described = description(exe);
    if !described.is_empty() {
        return described;
    }
    let file = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_string()
}

/// Icon for a running program: Store apps get their package icon, others their file icon.
pub fn program_icon(exe: &str) -> Option<Image> {
    store_app_id(exe).and_then(|id| apps_folder_icon(&id)).or_else(|| file_icon(exe))
}

fn description(exe: &str) -> String {
    let p = wide(exe);
    // SAFETY: the version buffer is allocated at the size Windows asks for, and every pointer VerQueryValueW returns points into it.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(p.as_ptr()), None);
        if size == 0 {
            return String::new();
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(PCWSTR(p.as_ptr()), Some(0), size, data.as_mut_ptr() as *mut c_void).is_err() {
            return String::new();
        }
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let mut langs = vec![(0x0409u16, 0x04B0u16)];
        if VerQueryValueW(data.as_ptr() as *const c_void, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len)
            .as_bool()
            && len >= 4
        {
            let t = std::slice::from_raw_parts(ptr as *const u16, (len / 2) as usize);
            langs.insert(0, (t[0], t[1]));
        }
        for (l, c) in langs {
            let q = wide(&format!("\\StringFileInfo\\{l:04x}{c:04x}\\FileDescription"));
            if VerQueryValueW(data.as_ptr() as *const c_void, PCWSTR(q.as_ptr()), &mut ptr, &mut len).as_bool()
                && len > 1
            {
                let s = from_wide(std::slice::from_raw_parts(ptr as *const u16, len as usize));
                if !s.trim().is_empty() {
                    return s.trim().to_string();
                }
            }
        }
    }
    String::new()
}

/// Target program and app ID of a .lnk shortcut.
pub fn read_shortcut(lnk: &str) -> (String, String) {
    // SAFETY: COM objects are released when dropped; the strings we pass outlive the calls; the app-id string is freed after copying.
    unsafe {
        let Ok(link) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else {
            return Default::default();
        };
        let Ok(pf) = link.cast::<IPersistFile>() else { return Default::default() };
        let p = wide(lnk);
        if pf.Load(PCWSTR(p.as_ptr()), STGM_READ).is_err() {
            return Default::default();
        }
        let mut buf = [0u16; 1024];
        let _ = link.GetPath(&mut buf, std::ptr::null_mut(), 0);
        let aumid = link
            .cast::<IPropertyStore>()
            .ok()
            .and_then(|ps| ps.GetValue(&PKEY_AppUserModel_ID).ok())
            .and_then(|v| PropVariantToStringAlloc(&v).ok())
            .map(|s| {
                let r = s.to_string().unwrap_or_default();
                CoTaskMemFree(Some(s.0 as *const c_void));
                r
            })
            .unwrap_or_default();
        (from_wide(&buf), aumid)
    }
}
