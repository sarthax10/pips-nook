//! The part of Pip's Nook that lives on the desktop: the dock, the widgets, their menus and the Start menu.
//!
//! Everything runs on one thread with a normal Win32 message loop. Windows are "layered" (drawn
//! from our own pixels with per-pixel transparency) and only redraw when something changes.

mod app;
mod dock;
mod draw;
mod menu;
mod pins;
mod platform;
mod start_menu;
mod surface;
mod widgets;

use windows::Win32::Foundation::HINSTANCE;

pub use platform::taskbar::restore as restore_taskbar;

/// Run the shell until the user quits. Returns immediately if it is already running.
pub fn run(instance: HINSTANCE) {
    app::run(instance);
}
