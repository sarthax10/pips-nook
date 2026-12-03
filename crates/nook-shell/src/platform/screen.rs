//! Grabbing what is on screen behind our windows, for the frosted glass.

use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
};

use super::{Image, bitmap_pixels};

/// Grab a screen region as RGBA. Layered windows (the dock itself) are not included.
pub fn capture(x: i32, y: i32, w: i32, h: i32) -> Option<Image> {
    // SAFETY: every DC and bitmap created here is released before returning.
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
        for p in px.chunks_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        Some(Image { w, h, rgba: px })
    }
}
