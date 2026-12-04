//! The theme, widgets and fonts built into the exe, so a single download works on its own.
//!
//! On first run they are copied into the data folder, where the user (and the settings app)
//! can change them. Files the user already has are never overwritten.

use std::io;
use std::path::{Path, PathBuf};

use crate::paths;

macro_rules! bundle {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../", $path)) as &[u8])),*]
    };
}

const FILES: &[(&str, &[u8])] = bundle![
    "themes/cozy/theme.toml",
    "themes/cozy/icons/start.svg",
    "themes/cozy/icons/clock.svg",
    "themes/cozy/icons/quick.svg",
    "themes/cozy/icons/bin_empty.svg",
    "themes/cozy/icons/bin_full.svg",
    "themes/cozy/icons/downloads.svg",
    "themes/cozy/icons/logo.svg",
    "themes/cozy/apps/aseprite.svg",
    "themes/cozy/apps/blender.svg",
    "themes/cozy/apps/brave.svg",
    "themes/cozy/apps/calc.svg",
    "themes/cozy/apps/calculatorapp.svg",
    "themes/cozy/apps/chatgpt.svg",
    "themes/cozy/apps/chrome.svg",
    "themes/cozy/apps/claude.svg",
    "themes/cozy/apps/cmd.svg",
    "themes/cozy/apps/code.svg",
    "themes/cozy/apps/cursor.svg",
    "themes/cozy/apps/devenv.svg",
    "themes/cozy/apps/discord.svg",
    "themes/cozy/apps/docker desktop.svg",
    "themes/cozy/apps/excel.svg",
    "themes/cozy/apps/explorer.svg",
    "themes/cozy/apps/figma.svg",
    "themes/cozy/apps/firefox.svg",
    "themes/cozy/apps/git-bash.svg",
    "themes/cozy/apps/githubdesktop.svg",
    "themes/cozy/apps/idea64.svg",
    "themes/cozy/apps/microsoft.media.player.svg",
    "themes/cozy/apps/mintty.svg",
    "themes/cozy/apps/ms-teams.svg",
    "themes/cozy/apps/msedge.svg",
    "themes/cozy/apps/mspaint.svg",
    "themes/cozy/apps/notepad++.svg",
    "themes/cozy/apps/notepad.svg",
    "themes/cozy/apps/notion.svg",
    "themes/cozy/apps/obs.svg",
    "themes/cozy/apps/obs64.svg",
    "themes/cozy/apps/obsidian.svg",
    "themes/cozy/apps/olk.svg",
    "themes/cozy/apps/opera.svg",
    "themes/cozy/apps/outlook.svg",
    "themes/cozy/apps/photos.svg",
    "themes/cozy/apps/photosapp.svg",
    "themes/cozy/apps/pips-nook.svg",
    "themes/cozy/apps/postman.svg",
    "themes/cozy/apps/powerpnt.svg",
    "themes/cozy/apps/powershell.svg",
    "themes/cozy/apps/pwsh.svg",
    "themes/cozy/apps/slack.svg",
    "themes/cozy/apps/snippingtool.svg",
    "themes/cozy/apps/spotify.svg",
    "themes/cozy/apps/steam.svg",
    "themes/cozy/apps/sublime_text.svg",
    "themes/cozy/apps/systemsettings.svg",
    "themes/cozy/apps/taskmgr.svg",
    "themes/cozy/apps/teams.svg",
    "themes/cozy/apps/telegram.svg",
    "themes/cozy/apps/vlc.svg",
    "themes/cozy/apps/whatsapp.svg",
    "themes/cozy/apps/windowsterminal.svg",
    "themes/cozy/apps/winword.svg",
    "themes/cozy/apps/zoom.svg",
    "themes/cozy/cursors/Arrow.cur",
    "themes/cozy/cursors/Help.cur",
    "themes/cozy/cursors/AppStarting.ani",
    "themes/cozy/cursors/Wait.ani",
    "themes/cozy/cursors/Crosshair.cur",
    "themes/cozy/cursors/IBeam.cur",
    "themes/cozy/cursors/NWPen.cur",
    "themes/cozy/cursors/No.cur",
    "themes/cozy/cursors/SizeNS.cur",
    "themes/cozy/cursors/SizeWE.cur",
    "themes/cozy/cursors/SizeNWSE.cur",
    "themes/cozy/cursors/SizeNESW.cur",
    "themes/cozy/cursors/SizeAll.cur",
    "themes/cozy/cursors/UpArrow.cur",
    "themes/cozy/cursors/Hand.cur",
    "themes/cozy/cursors/Pin.cur",
    "themes/cozy/cursors/Person.cur",
    "widgets/clock-weather/widget.toml",
    "widgets/clock-weather/widget.svg",
    "widgets/system/widget.toml",
    "widgets/system/widget.svg",
    "widgets/sticky-note/widget.toml",
    "widgets/sticky-note/widget.svg",
    "widgets/calendar/widget.toml",
    "widgets/calendar/widget.svg",
    "widgets/greeting/widget.toml",
    "widgets/greeting/widget.svg",
    "widgets/rings/widget.toml",
    "widgets/rings/widget.svg",
    "widgets/quote/widget.toml",
    "widgets/quote/widget.svg",
    "widgets/centerpiece/widget.toml",
    "widgets/centerpiece/widget.svg",
    "widgets/now-playing/widget.toml",
    "widgets/now-playing/widget.svg",
    "themes/midnight-cocoa/theme.toml",
    "themes/matcha/theme.toml",
    "themes/sakura/theme.toml",
    "themes/frost/theme.toml",
    "themes/inkwell/theme.toml",
];

/// Fonts every theme can use without shipping them.
pub const FONTS: &[&[u8]] = &[
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/Nunito-ExtraBold.ttf")),
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/PatrickHand-Regular.ttf")),
];

/// A stable fingerprint of a file's bytes (FNV-1a), to tell whether the user has edited it.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Remembers what each built-in file looked like when we last wrote it.
fn ledger_file() -> std::path::PathBuf {
    paths::data_dir().join(".built-in-files.json")
}

/// Copy the built-in themes and widgets into the data folder.
///
/// New files are added. A file the user hasn't changed since we wrote it is updated to the
/// version in this exe; a file they've edited is left alone.
pub fn install_defaults() {
    let root = paths::data_dir();
    let mut ledger: std::collections::BTreeMap<String, u64> =
        std::fs::read_to_string(ledger_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for (rel, bytes) in FILES {
        let dest = root.join(rel);
        let new = fingerprint(bytes);
        let write = match std::fs::read(&dest) {
            Err(_) => true,
            Ok(current) => {
                let current = fingerprint(&current);
                current != new && ledger.get(*rel) == Some(&current)
            }
        };
        if write {
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(&dest, bytes).is_err() {
                continue;
            }
        }
        // only files that match what we ship are ours to update later
        if std::fs::read(&dest).is_ok_and(|b| fingerprint(&b) == new) {
            ledger.insert(rel.to_string(), new);
        }
    }
    if let Ok(json) = serde_json::to_string_pretty(&ledger) {
        let _ = std::fs::write(ledger_file(), json);
    }
}

/// What a shared folder turned out to be.
pub enum Package {
    Theme(PathBuf),
    Widget(PathBuf),
}

/// Add a theme or widget folder someone shared. It is copied, so the original can be deleted.
pub fn install_package(src: &Path) -> io::Result<Package> {
    let name = src.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a folder"))?;
    if src.join("widget.toml").is_file() {
        let dest = paths::widgets_dir().join(name);
        copy_dir(src, &dest)?;
        Ok(Package::Widget(dest))
    } else if src.join("theme.toml").is_file() {
        let dest = paths::themes_dir().join(name);
        copy_dir(src, &dest)?;
        Ok(Package::Theme(dest))
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, "the folder has no widget.toml or theme.toml"))
    }
}

fn copy_dir(src: &Path, dest: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}
