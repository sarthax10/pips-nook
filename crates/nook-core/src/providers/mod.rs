//! Data providers fill in the values widgets show: `time.*`, `system.*`, `weather.*`.
//!
//! A widget lists the providers it needs in its manifest; only those run. Adding a provider:
//! 1. write a module with a type implementing [`Provider`],
//! 2. add it to [`CATALOG`] and [`create`],
//! 3. document its values in `docs/widgets.md`.

mod calendar;
mod media;
mod quote;
mod system;
mod time;
mod weather;

use std::collections::BTreeSet;

use crate::Values;
use crate::config::Config;
use crate::theme::Theme;

pub use time::fill as time_values;
pub use weather::weather_icon;

/// A source of values. `update` is called about once a second and should be cheap;
/// slow work (like network requests) belongs on a background thread the provider owns.
pub trait Provider {
    fn update(&mut self, out: &mut Values);

    /// Run an action a widget's button asked for (`media.toggle`…). Returns whether this provider
    /// handled it. Only providers decide what actions exist, so a widget can't do anything else.
    fn action(&mut self, _name: &str) -> bool {
        false
    }
}

/// Everything a provider may read when it is created.
pub struct Context<'a> {
    pub config: &'a Config,
    pub theme: &'a Theme,
}

/// Every provider, with a one-line description for the settings app and docs.
pub const CATALOG: &[(&str, &str)] = &[
    ("time", "Clock and date"),
    ("system", "CPU, memory and battery"),
    ("weather", "Current weather for your city (needs a city on the Location page)"),
    ("calendar", "This month as a drawn grid"),
    ("quote", "A cozy line for the day"),
    ("media", "What's playing, with play/pause and skip buttons"),
];

fn create(id: &str, ctx: &Context) -> Option<Box<dyn Provider>> {
    Some(match id {
        "time" => Box::new(time::Time),
        "system" => Box::new(system::System::default()),
        "weather" => Box::new(weather::Weather::start(&ctx.config.location, &ctx.theme.style)),
        "calendar" => {
            let font = ctx.theme.vars.get("font.ui").map_or("Nunito", String::as_str);
            Box::new(calendar::Calendar::new(&ctx.theme.style, font))
        }
        "quote" => Box::new(quote::Quote),
        "media" => Box::new(media::Media::start()),
        _ => return None,
    })
}

/// The providers a set of widgets needs, created once and shared.
pub struct ProviderSet {
    providers: Vec<Box<dyn Provider>>,
}

impl ProviderSet {
    pub fn new(ids: &BTreeSet<String>, ctx: &Context) -> Self {
        Self { providers: ids.iter().filter_map(|id| create(id, ctx)).collect() }
    }

    pub fn update(&mut self, out: &mut Values) {
        for p in &mut self.providers {
            p.update(out);
        }
    }

    /// Hand an action to whichever provider knows it.
    pub fn action(&mut self, name: &str) -> bool {
        self.providers.iter_mut().any(|p| p.action(name))
    }
}
