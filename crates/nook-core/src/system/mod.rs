//! Changes to Windows itself that the CLI and the settings app both offer: cursor packs and
//! starting with Windows. Everything here is per-user and reversible; nothing needs admin rights.

pub mod autostart;
pub mod cursors;
mod registry;

/// Windows' build number (e.g. 22631 for Windows 11 23H2), or 0 if it can't be read.
pub fn windows_build() -> u32 {
    registry::machine_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").parse().unwrap_or(0)
}

/// A Rust string as a null-terminated UTF-16 buffer for Win32 calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
