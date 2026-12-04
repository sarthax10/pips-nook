//! What the dock shows: Start, pinned apps, other open apps, Downloads, Recycle Bin,
//! quick settings and the clock, rebuilt from the pins and the open windows.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use nook_core::Values;
use nook_core::template;
use nook_core::theme::Theme;

use crate::pins::Pin;
use crate::platform::apps::Window;
use crate::platform::icons;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Start,
    App,
    Downloads,
    RecycleBin,
    QuickSettings,
    Calendar,
}

/// Where an item's picture comes from.
#[derive(Clone)]
pub enum Source {
    Svg(Rc<String>),
    /// A file, shortcut or folder: Windows' own icon for it.
    File(String),
    /// A running program: Store apps get their package icon, others their file icon.
    Program(String),
}

#[derive(Clone)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub action: Action,
    pub source: Source,
    /// Cache key for the rendered icon.
    pub icon_key: String,
    pub windows: Vec<Window>,
    /// What to open when there's no window yet.
    pub target: String,
    pub exe: String,
    pub pin_id: Option<String>,
    pub scale: f32,
    pub bounce: Option<Instant>,
}

/// One place in the dock: an item, or the thin dashed line between groups.
// Items are few and rebuilt about once a second, so boxing them would only add allocations.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub enum Slot {
    Item(Item),
    Separator,
}

impl Item {
    fn new(
        key: impl Into<String>,
        name: impl Into<String>,
        action: Action,
        source: Source,
        icon_key: impl Into<String>,
    ) -> Self {
        Item {
            key: key.into(),
            name: name.into(),
            action,
            source,
            icon_key: icon_key.into(),
            windows: Vec::new(),
            target: String::new(),
            exe: String::new(),
            pin_id: None,
            scale: 1.0,
            bounce: None,
        }
    }
}

/// The theme's fixed icons, read once per theme load.
pub struct ThemeIcons {
    pub start: Rc<String>,
    pub bin_empty: Rc<String>,
    pub bin_full: Rc<String>,
    pub quick: Rc<String>,
    /// The theme's Downloads folder icon; Windows' own if the theme has none.
    pub downloads: Option<Rc<String>>,
    pub clock_template: String,
}

impl ThemeIcons {
    pub fn load(theme: &Theme) -> Self {
        let icon = |name: &str| Rc::new(theme.icon(name).unwrap_or_default());
        Self {
            start: icon("start"),
            bin_empty: icon("bin_empty"),
            bin_full: icon("bin_full"),
            quick: icon("quick"),
            downloads: theme.icon_source("downloads").map(|_| icon("downloads")),
            clock_template: theme.icon_source("clock").unwrap_or_default(),
        }
    }
}

pub struct Inputs<'a> {
    pub theme: &'a Theme,
    pub icons: &'a ThemeIcons,
    pub pins: &'a [Pin],
    pub windows: &'a [Window],
    pub recycle_bin_items: i64,
    pub downloads: &'a str,
    pub clock: &'a Values,
}

/// The theme's icon for a program if it has one, otherwise Windows' icon.
fn app_source(theme: &Theme, exe: &str, fallback: Source) -> (Source, String) {
    if let Some(svg) = theme.app_icon(exe) {
        return (Source::Svg(Rc::new(svg.clone())), format!("theme-app:{}", exe.to_lowercase()));
    }
    let key = match &fallback {
        Source::File(p) | Source::Program(p) => format!("file:{}", p.to_lowercase()),
        Source::Svg(_) => String::new(),
    };
    (fallback, key)
}

pub fn build(input: &Inputs, names: &mut std::collections::HashMap<String, String>) -> Vec<Slot> {
    let mut slots = vec![
        Slot::Item(Item::new("start", "Start", Action::Start, Source::Svg(input.icons.start.clone()), "theme:start")),
        Slot::Separator,
    ];

    let mut claimed = HashSet::new();
    for pin in input.pins {
        let windows: Vec<Window> = input.windows.iter().filter(|w| pin.matches(w)).cloned().collect();
        claimed.extend(windows.iter().map(|w| w.id));
        let (source, icon_key) = app_source(input.theme, &pin.exe, Source::File(pin.open.clone()));
        let mut item = Item::new(format!("pin:{}", pin.id), pin.name.clone(), Action::App, source, icon_key);
        item.windows = windows;
        item.target = pin.open.clone();
        item.exe = pin.exe.clone();
        item.pin_id = Some(pin.id.clone());
        slots.push(Slot::Item(item));
    }

    // open apps that aren't pinned, grouped by app
    let mut groups: Vec<(String, Vec<Window>)> = Vec::new();
    for w in input.windows.iter().filter(|w| !claimed.contains(&w.id) && !w.exe.is_empty()) {
        let key = if w.app_id.is_empty() { w.exe.to_lowercase() } else { w.app_id.clone() };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => list.push(w.clone()),
            None => groups.push((key, vec![w.clone()])),
        }
    }
    if !groups.is_empty() {
        slots.push(Slot::Separator);
    }
    if names.len() > 256 {
        names.clear();
    }
    for (key, windows) in groups {
        let exe = windows[0].exe.clone();
        let name = names.entry(exe.clone()).or_insert_with(|| icons::display_name(&exe)).clone();
        let (source, icon_key) = app_source(input.theme, &exe, Source::Program(exe.clone()));
        let mut item = Item::new(format!("run:{key}"), name, Action::App, source, icon_key);
        item.windows = windows;
        item.target = exe.clone();
        item.exe = exe;
        slots.push(Slot::Item(item));
    }

    slots.push(Slot::Separator);
    let downloads = input.downloads.to_string();
    slots.push(Slot::Item(Item::new(
        "downloads",
        "Downloads",
        Action::Downloads,
        input.icons.downloads.clone().map_or_else(|| Source::File(downloads.clone()), Source::Svg),
        if input.icons.downloads.is_some() {
            "theme:downloads".into()
        } else {
            format!("file:{}", downloads.to_lowercase())
        },
    )));
    let full = input.recycle_bin_items > 0;
    let bin = Item::new(
        "bin",
        if full { format!("Recycle Bin ({})", input.recycle_bin_items) } else { "Recycle Bin".into() },
        Action::RecycleBin,
        Source::Svg(if full { input.icons.bin_full.clone() } else { input.icons.bin_empty.clone() }),
        if full { "theme:bin_full" } else { "theme:bin_empty" },
    );
    slots.push(Slot::Item(bin));
    slots.push(Slot::Separator);
    slots.push(Slot::Item(Item::new(
        "quick",
        "Wi-Fi, sound & battery",
        Action::QuickSettings,
        Source::Svg(input.icons.quick.clone()),
        "theme:quick",
    )));

    let mut clock_values = input.theme.vars.clone();
    clock_values.extend(input.clock.iter().map(|(k, v)| (k.clone(), v.clone())));
    let get = |k: &str| input.clock.get(k).cloned().unwrap_or_default();
    let clock_svg = template::render(&input.icons.clock_template, &clock_values);
    slots.push(Slot::Item(Item::new(
        "clock",
        format!("{}, {} {}", get("date.weekday"), get("date.day"), get("date.month")),
        Action::Calendar,
        Source::Svg(Rc::new(clock_svg)),
        format!("clock:{}", get("time.hm")),
    )));
    slots
}
