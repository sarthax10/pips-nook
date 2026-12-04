//! What the Start menu needs from Windows: every app it knows (desktop and Store), their icons,
//! starting them, and locking or turning off the PC.

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};

use super::Image;

/// An entry of Windows' "All apps" list.
#[derive(Clone, Debug)]
pub struct StartApp {
    pub name: String,
    /// Its id in `shell:AppsFolder`: a Store app's AUMID, or a path for desktop programs.
    pub id: String,
}

/// Leftovers installers add to the Start menu that nobody means to open from it.
const NOISE: &[&str] =
    &["uninstall", "readme", "read me", "release notes", "documentation", "help", "website", "manual", "license"];

/// Every app in Windows' "All apps" list, by name.
pub fn list_apps() -> Vec<StartApp> {
    let mut out = Vec::new();
    // SAFETY: COM calls on interfaces we own; strings from GetDisplayName are freed after copying.
    unsafe {
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else {
            return out;
        };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
        let text = |item: &IShellItem, kind| {
            item.GetDisplayName(kind).ok().map(|p| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            })
        };
        loop {
            let mut got = [None];
            if items.Next(&mut got, None).is_err() {
                break;
            }
            let Some(item) = got[0].take() else { break };
            let (Some(name), Some(id)) = (text(&item, SIGDN_NORMALDISPLAY), text(&item, SIGDN_PARENTRELATIVEPARSING))
            else {
                continue;
            };
            let lower = name.to_lowercase();
            if name.trim().is_empty() || NOISE.iter().any(|n| lower.contains(n)) || id.starts_with("http") {
                continue;
            }
            out.push(StartApp { name, id });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

pub fn app_icon(id: &str) -> Option<Image> {
    super::icons::apps_folder_icon(id)
}

pub fn launch(id: &str) {
    super::apps::open(&format!("shell:AppsFolder\\{id}"));
}

pub fn lock() {
    // SAFETY: no preconditions.
    unsafe {
        let _ = LockWorkStation();
    }
}

pub fn sign_out() {
    let _ = std::process::Command::new("shutdown.exe").arg("/l").spawn();
}

pub fn restart() {
    let _ = std::process::Command::new("shutdown.exe").args(["/r", "/t", "0"]).spawn();
}

pub fn shut_down() {
    let _ = std::process::Command::new("shutdown.exe").args(["/s", "/t", "0"]).spawn();
}

/// Names a theme might have an icon under for this app, best guess first.
pub fn icon_names(app: &StartApp) -> Vec<String> {
    let mut names = Vec::new();
    let id = app.id.to_lowercase();
    // a desktop program: its file name
    if id.ends_with(".exe") {
        let file = id.rsplit(['\\', '/']).next().unwrap_or(&id);
        names.push(file.trim_end_matches(".exe").to_string());
    }
    // a Store app: its family, then the app after the '!'
    let family = id.split(['_', '!']).next().unwrap_or(&id).to_string();
    if let Some(known) = KNOWN.iter().find(|(f, _)| *f == family).map(|(_, n)| *n) {
        names.push(known.into());
    }
    if let Some((_, app)) = id.split_once('!') {
        if app != "app" {
            names.push(app.to_string());
        }
    }
    names.push(family);
    let name = app.name.to_lowercase();
    if let Some(known) = KNOWN.iter().find(|(f, _)| *f == name).map(|(_, n)| *n) {
        names.push(known.into());
    }
    names.push(name.replace(' ', ""));
    names.push(name.split(' ').next().unwrap_or_default().to_string());
    names.push(name);
    names
}

/// App families and names whose icon file is called something else.
const KNOWN: &[(&str, &str)] = &[
    ("microsoft.windowscalculator", "calculatorapp"),
    ("microsoft.windowsterminal", "windowsterminal"),
    ("microsoft.windows.photos", "photos"),
    ("microsoft.paint", "mspaint"),
    ("microsoft.screensketch", "snippingtool"),
    ("microsoft.windowsnotepad", "notepad"),
    ("windows.immersivecontrolpanel", "systemsettings"),
    ("spotifyab.spotifymusic", "spotify"),
    ("msteams", "ms-teams"),
    ("microsoft.zunemusic", "microsoft.media.player"),
    ("5319275a.whatsappdesktop", "whatsapp"),
    ("microsoft.outlookforwindows", "olk"),
    ("microsoft.visualstudiocode", "code"),
    ("microsoft.windows.explorer", "explorer"),
    ("file explorer", "explorer"),
    ("task manager", "taskmgr"),
    ("command prompt", "cmd"),
    ("windows powershell", "powershell"),
    ("settings", "systemsettings"),
    ("google chrome", "chrome"),
    ("microsoft edge", "msedge"),
    ("visual studio code", "code"),
    ("obs studio", "obs64"),
    ("telegram desktop", "telegram"),
    ("github desktop", "githubdesktop"),
    ("intellij idea", "idea64"),
    ("snipping tool", "snippingtool"),
    ("media player", "microsoft.media.player"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, id: &str) -> StartApp {
        StartApp { name: name.into(), id: id.into() }
    }

    #[test]
    fn guesses_icon_names() {
        assert_eq!(icon_names(&app("Visual Studio Code", "{6D809377}\\Microsoft VS Code\\Code.exe"))[0], "code");
        assert!(
            icon_names(&app("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"))
                .contains(&"calculatorapp".to_string())
        );
        assert!(
            icon_names(&app("Spotify", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"))
                .contains(&"spotify".to_string())
        );
        assert!(icon_names(&app("Task Manager", "Microsoft.AutoGenerated.{X}")).contains(&"taskmgr".to_string()));
    }
}
