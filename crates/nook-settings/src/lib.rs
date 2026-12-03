//! The Pip's Nook settings app: change the dock, widgets, theme, cursors and location without
//! touching a file. It edits `config.toml` and asks the running shell to reload.

mod app;
mod folder_picker;
mod pages;
mod preview;
mod style;
mod window;

use eframe::egui;

pub use app::Page;

/// Open the settings window and block until it is closed.
pub fn run(page: Option<Page>) -> eframe::Result {
    let icon = window_icon();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(nook_core::APP_NAME)
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([820.0, 560.0])
        // our own title bar with traffic lights; see-through so the acrylic glass shows
        .with_decorations(false)
        .with_transparent(window::glass_supported());
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        nook_core::APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(app::Settings::new(cc, page.unwrap_or(Page::Home))))),
    )
}

/// The window icon, drawn from the built-in theme's logo.
fn window_icon() -> Option<egui::IconData> {
    const LOGO: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/brand/pips-nook.svg"));
    let tree = resvg::usvg::Tree::from_str(LOGO, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(64, 64)?;
    let scale = 64.0 / tree.size().width();
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // the window icon wants straight (not premultiplied) alpha
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Some(egui::IconData { rgba: rgba.collect(), width: 64, height: 64 })
}
