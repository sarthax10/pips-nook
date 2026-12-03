//! A see-through window drawn from a pixmap (per-pixel alpha; clicks pass through clear pixels),
//! plus the frosted-glass snapshot of whatever is behind it. Used by the dock and every widget.

use std::ffi::c_void;

use resvg::tiny_skia::Pixmap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::draw;
use crate::platform::screen;

pub struct Surface {
    pub hwnd: HWND,
    pub x: i32,
    pub y: i32,
    pub pm: Pixmap,
    dib: Option<(HDC, HBITMAP, *mut u8, i32, i32)>,
    pub frost: Option<Pixmap>,
    frost_sig: u64,
}

impl Surface {
    pub fn new(hwnd: HWND) -> Self {
        Self { hwnd, x: 0, y: 0, pm: Pixmap::new(1, 1).unwrap(), dib: None, frost: None, frost_sig: 0 }
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if self.pm.width() != w || self.pm.height() != h {
            self.pm = Pixmap::new(w.max(1), h.max(1)).unwrap();
            self.frost = None;
            self.frost_sig = 0;
        }
    }

    /// Copy the pixmap to the screen.
    pub fn present(&mut self) {
        let (w, h) = (self.pm.width() as i32, self.pm.height() as i32);
        // SAFETY: GDI objects are created once, owned by `self.dib` and freed in `free_dib`; the pixel slice covers exactly the DIB.
        unsafe {
            if self.dib.map(|d| d.3 != w || d.4 != h).unwrap_or(true) {
                self.free_dib();
                let bi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: 40,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits: *mut c_void = std::ptr::null_mut();
                let dc = CreateCompatibleDC(None);
                let Ok(bmp) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                    let _ = DeleteDC(dc);
                    return;
                };
                SelectObject(dc, bmp.into());
                self.dib = Some((dc, bmp, bits as *mut u8, w, h));
            }
            let Some((dc, _, bits, _, _)) = self.dib else { return };
            let dst = std::slice::from_raw_parts_mut(bits, (w * h * 4) as usize);
            for (o, i) in dst.chunks_exact_mut(4).zip(self.pm.data().chunks_exact(4)) {
                o[0] = i[2];
                o[1] = i[1];
                o[2] = i[0];
                o[3] = i[3]; // RGBA -> BGRA (both premultiplied)
            }
            let pt_dst = POINT { x: self.x, y: self.y };
            let size = SIZE { cx: w, cy: h };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&pt_dst),
                Some(&size),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    fn free_dib(&mut self) {
        if let Some((dc, bmp, ..)) = self.dib.take() {
            // SAFETY: the DC and bitmap were created by `present` and are released exactly once here.
            unsafe {
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(dc);
            }
        }
    }

    /// Step 1 of the frosted glass: hide this window from screen captures (takes a frame to apply).
    pub fn frost_begin(&self) {
        // SAFETY: changes a display setting on our own window.
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
    }

    /// Step 2: grab what's behind, blur it. Returns true if it changed (so the caller redraws).
    pub fn frost_grab(&mut self, blur: f32, s: f32) -> bool {
        let (w, h) = (self.pm.width() as i32, self.pm.height() as i32);
        let img = screen::capture(self.x, self.y, w, h);
        // SAFETY: restores the display setting on our own window.
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, WDA_NONE);
        }
        let Some(img) = img else { return false };
        let sig = img
            .rgba
            .iter()
            .step_by(97)
            .fold(1469598103934665603u64, |h, &b| (h ^ b as u64).wrapping_mul(1099511628211));
        if sig == self.frost_sig && self.frost.is_some() {
            return false;
        }
        self.frost_sig = sig;
        self.frost = draw::frost(&img, (blur * s) as usize);
        true
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.free_dib();
    }
}
