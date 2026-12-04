//! `pips-nook.exe`: runs the dock and widgets, opens the settings app, or does one-off jobs.
#![windows_subsystem = "windows"]

use std::io::Write;
use std::path::PathBuf;

use nook_core::bundled::{self, Package};
use nook_core::system::{autostart, cursors};
use nook_core::{ipc, paths, widget};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow};
use windows::core::{HSTRING, PCWSTR, w};

const HELP: &str = "\
Pip's Nook: a cozy, open customization ecosystem for Windows.

  pips-nook                      start the dock and widgets
  pips-nook settings [page]      open the settings app (home, dock, widgets, themes, cursors, location, about)
  pips-nook --toggle             start, or quit if it's running
  pips-nook quit | reload        quit or reload a running Pip's Nook
  pips-nook cursors <theme|dir>  apply a cursor pack;  pips-nook cursors restore  to undo
  pips-nook install <folder>     add a theme or widget someone shared
  pips-nook new-widget <name>    make a starter widget to edit
  pips-nook new-theme <name> [base]  make a theme that builds on another (cozy by default)
  pips-nook autostart on|off     start with Windows, or stop
  pips-nook taskbar restore      bring the Windows taskbar back if anything went wrong
  pips-nook folder               open your Pip's Nook folder";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] => run_shell(false),
        ["--toggle"] => run_shell(true),
        ["settings", rest @ ..] => open_settings(rest.first().copied()),
        ["quit"] => report(ipc::quit(), "Pip's Nook isn't running."),
        ["reload"] => report(ipc::reload(), "Pip's Nook isn't running."),
        ["cursors", "restore"] => say(&match cursors::restore() {
            Ok(()) => "Your previous cursors are back.".into(),
            Err(e) => format!("Couldn't restore them: {e}"),
        }),
        ["cursors", pack] => apply_cursors(pack),
        ["install", folder] => say(&match bundled::install_package(&PathBuf::from(folder)) {
            Ok(Package::Widget(dir)) => {
                format!("Added the widget to {}. Switch it on in Settings → Widgets.", dir.display())
            }
            Ok(Package::Theme(dir)) => format!("Added the theme to {}. Pick it in Settings → Themes.", dir.display()),
            Err(e) => format!("Couldn't add it: {e}"),
        }),
        ["new-widget", name] => say(&match widget::scaffold(name) {
            Ok(dir) => format!("Created {}. Switch it on in Settings → Widgets, then edit widget.svg.", dir.display()),
            Err(e) => format!("Couldn't create it: {e}"),
        }),
        ["new-theme", name, rest @ ..] if rest.len() <= 1 => {
            bundled::install_defaults();
            let base = rest.first().copied().unwrap_or(nook_core::theme::FALLBACK);
            say(&match nook_core::theme::create(name, base) {
                Ok(id) => format!(
                    "Created {}. Pick it in Settings → Themes and press Customise, or edit theme.toml.",
                    paths::themes_dir().join(id).display()
                ),
                Err(e) => format!("Couldn't create it: {e}"),
            })
        }
        ["autostart", state @ ("on" | "off")] => say(&match autostart::set(*state == "on") {
            Ok(()) if *state == "on" => "Pip's Nook will start when you sign in.".into(),
            Ok(()) => "Pip's Nook won't start by itself any more.".into(),
            Err(e) => format!("Couldn't change that: {e}"),
        }),
        ["taskbar", "restore"] => {
            nook_shell::restore_taskbar(None);
            say("The Windows taskbar is back.");
        }
        ["folder"] => {
            bundled::install_defaults();
            let _ = std::process::Command::new("explorer.exe").arg(paths::data_dir()).spawn();
        }
        _ => say(HELP),
    }
}

/// Print to the terminal we were started from. We're a windowed app, so this attaches to it first.
fn say(message: &str) {
    // SAFETY: attaching to the parent console has no preconditions; it fails harmlessly if there is none.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
    if let Ok(mut console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
        let _ = writeln!(console, "\n{message}");
    }
}

fn report(done: bool, otherwise: &str) {
    if !done {
        say(otherwise);
    }
}

/// Take a named mutex for the life of the process. `false` if another process already holds it.
fn first_instance(name: &str) -> bool {
    // SAFETY: creating a named mutex. The handle is intentionally never closed: Windows releases it
    // when the process exits, which is exactly how long it must be held.
    unsafe {
        let _held = CreateMutexW(None, true, &HSTRING::from(name));
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn run_shell(toggle: bool) {
    if !first_instance("PipsNook.Shell") {
        if toggle {
            ipc::quit();
        }
        return;
    }
    // SAFETY: process-wide setup before any window exists.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    // whatever happens, give the user their taskbar back
    std::panic::set_hook(Box::new(|_| nook_shell::restore_taskbar(None)));
    // SAFETY: the module handle of our own exe.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.unwrap_or_default();
    nook_shell::run(instance.into());
}

fn open_settings(page: Option<&str>) {
    if !first_instance("PipsNook.Settings") {
        // already open: bring it forward instead of opening a second window
        // SAFETY: lookup by window title, then showing that window.
        unsafe {
            if let Ok(window) = FindWindowW(PCWSTR::null(), w!("Pip's Nook")) {
                let _ = ShowWindow(window, SW_RESTORE);
                let _ = SetForegroundWindow(window);
            }
        }
        return;
    }
    let page = page.and_then(nook_settings::Page::from_arg);
    if let Err(e) = nook_settings::run(page) {
        say(&format!("Couldn't open the settings: {e}"));
    }
}

fn apply_cursors(pack: &str) {
    bundled::install_defaults();
    let path = PathBuf::from(pack);
    let (dir, name) = if path.is_dir() {
        let name = path.file_name().map_or_else(|| "custom".to_string(), |n| n.to_string_lossy().to_string());
        (path, name)
    } else {
        (nook_core::theme::cursor_dir(pack).unwrap_or_default(), pack.to_string())
    };
    say(&match cursors::apply(&dir, &name) {
        Ok(n) => format!("Applied {n} cursors from \"{name}\". Undo with: pips-nook cursors restore"),
        Err(e) => format!("Couldn't apply them: {e}"),
    });
}
