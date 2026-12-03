//! Windowsill: a cozy, open customization ecosystem for Windows.
#![windows_subsystem = "windows"]

mod config;
mod cursors;
mod data;
mod dock;
mod draw;
mod http;
mod layered;
mod paths;
mod pins;
mod shell;
mod theme;
mod widgets;
mod win;

use std::io::Write;
use std::path::PathBuf;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::WM_CLOSE;
use windows::core::w;

const HELP: &str = "\
Windowsill: a cozy, open customization ecosystem for Windows.

  windowsill                      start the dock and widgets
  windowsill --toggle             start, or quit if it's running
  windowsill quit | reload        quit or reload a running Windowsill
  windowsill cursors <pack>       apply a cursor pack (a theme name, or a folder of Arrow.cur, Wait.ani ...)
  windowsill cursors restore      put your previous cursors back
  windowsill install <folder>     add a theme or widget someone shared
  windowsill new-widget <name>    make a starter widget to edit
  windowsill autostart on|off     start Windowsill when you sign in (or stop doing that)
  windowsill taskbar restore      bring the Windows taskbar back (if anything went wrong)
  windowsill folder               open %APPDATA%\\Windowsill

Settings: %APPDATA%\\Windowsill\\config.toml";

/// Print to the terminal we were started from (we are a windowed app, so this needs attaching).
fn say(msg: &str) {
    unsafe { let _ = AttachConsole(ATTACH_PARENT_PROCESS); }
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("CONOUT$") { let _ = writeln!(f, "\n{msg}"); }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    match a.as_slice() {
        [] | ["--toggle"] => run(a.first() == Some(&"--toggle")),
        ["quit"] => { if !shell::send(WM_CLOSE) { say("Windowsill isn't running."); } }
        ["reload"] => { if !shell::send(shell::WM_RELOAD) { say("Windowsill isn't running."); } }
        ["cursors", "restore"] => say(&match cursors::restore() { Ok(()) => "Your previous cursors are back.".into(), Err(e) => format!("Couldn't restore: {e}") }),
        ["cursors", pack] => {
            paths::ensure_defaults();
            let p = PathBuf::from(pack);
            let (dir, name) = if p.is_dir() {
                (p.clone(), p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("custom".into()))
            } else {
                (paths::themes_dir().join(pack).join("cursors"), pack.to_string())
            };
            say(&match cursors::apply(&dir, &name) {
                Ok(n) => format!("Applied {n} cursors from \"{name}\". Undo with: windowsill cursors restore"),
                Err(e) => format!("Couldn't apply cursors: {e}"),
            });
        }
        ["install", folder] => say(&match paths::install(&PathBuf::from(folder)) {
            Ok(dest) => format!("Installed to {}. Turn it on in config.toml, then: windowsill reload", dest.display()),
            Err(e) => format!("Couldn't install: {e}"),
        }),
        ["new-widget", name] => say(&new_widget(name)),
        ["autostart", v @ ("on" | "off")] => say(&match cursors::autostart(*v == "on") {
            Ok(()) if *v == "on" => "Windowsill will start when you sign in.".into(),
            Ok(()) => "Windowsill won't start by itself any more.".into(),
            Err(e) => format!("Couldn't change that: {e}"),
        }),
        ["taskbar", "restore"] => { win::Taskbar::new().show(); say("The Windows taskbar is back."); }
        ["folder"] => { paths::ensure_defaults(); shell::shell_open(&paths::user_dir().to_string_lossy()); }
        _ => say(HELP),
    }
}

fn run(toggle: bool) {
    unsafe {
        let _ = CreateMutexW(None, true, w!("Windowsill.SingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if toggle { shell::send(WM_CLOSE); }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // if anything goes badly wrong, give the user their taskbar back
        std::panic::set_hook(Box::new(|_| win::Taskbar::new().show()));
        let inst = GetModuleHandleW(None).unwrap_or_default();
        shell::run(inst.into());
    }
}

fn new_widget(name: &str) -> String {
    let id: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '-' }).collect();
    let dir = paths::widgets_dir().join(&id);
    if dir.exists() { return format!("{} already exists.", dir.display()); }
    if std::fs::create_dir_all(&dir).is_err() { return "Couldn't create the folder.".into(); }
    let toml = format!("name = \"{}\"\nauthor = \"you\"\nwidth = 260\nheight = 120\nrefresh = 1\nglass = true\nradius = 24\nanchor = \"top-left\"\nmargin = [48, 48]\n", name.replace('"', "'"));
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="260" height="120" viewBox="0 0 260 120">
  <!-- Edit me! Placeholders: {{time.hm}} {{date.long}} {{sys.cpu}} {{weather.temp}} {{color.ink}} {{font.ui}} ... (see docs/widgets.md) -->
  <text x="24" y="66" font-family="{{font.display}}" font-size="44" fill="{{color.ink}}">{{time.hm}}</text>
  <text x="26" y="94" font-family="{{font.ui}}" font-weight="800" font-size="13" fill="{{color.ink}}">{{date.long}}</text>
</svg>
"#;
    let _ = std::fs::write(dir.join("widget.toml"), toml);
    let _ = std::fs::write(dir.join("widget.svg"), svg);
    let mut cfg = config::load();
    if !cfg.widgets.iter().any(|w| w.id == id) { cfg.widgets.push(config::WidgetCfg { id: id.clone(), enabled: true, ..Default::default() }); config::save(&cfg); }
    format!("Made {}. It's switched on; run: windowsill reload", dir.display())
}
