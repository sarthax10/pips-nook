//! Shared building blocks for Pip's Nook: where things live, settings, themes, widget packages,
//! the template language and the live data providers.
//!
//! Both the shell (dock and widgets) and the settings app depend on this crate, so anything that
//! decides *what* to show lives here, while *how* it is drawn on screen lives in `nook-shell`.

pub mod bundled;
pub mod config;
pub mod ipc;
pub mod net;
pub mod paths;
pub mod providers;
pub mod render;
pub mod system;
pub mod template;
pub mod theme;
pub mod widget;

/// Values that templates can reference, e.g. `time.hm` → `"9:41"`.
pub type Values = std::collections::HashMap<String, String>;

/// Display name, used in window titles and messages.
pub const APP_NAME: &str = "Pip's Nook";
