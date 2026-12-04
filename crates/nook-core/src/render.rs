//! Turning SVG (icons, widget templates) into pixels. Shared by the shell and the settings app's
//! previews, so a widget looks the same in both.

use std::sync::Arc;

pub use resvg::tiny_skia;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

use crate::bundled;
use crate::theme::Theme;

pub struct SvgRenderer {
    options: usvg::Options<'static>,
}

impl SvgRenderer {
    /// Built-in fonts plus the theme's own. Windows' installed fonts are only scanned when the
    /// theme asks for a family we don't have, which saves memory and start-up time.
    pub fn new(theme: &Theme) -> Self {
        let mut db = usvg::fontdb::Database::new();
        for font in bundled::FONTS {
            db.load_font_data(font.to_vec());
        }
        for file in &theme.font_files {
            let _ = db.load_font_file(file);
        }
        let have = |db: &usvg::fontdb::Database, name: &str| {
            db.faces().any(|f| f.families.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)))
        };
        if theme.font_families().iter().any(|f| !have(&db, f)) {
            db.load_system_fonts();
        }
        db.set_sans_serif_family("Nunito");
        // pictures inside widgets may only be `data:` URIs (like the cover art providers hand
        // over), never files or web addresses
        let image_href_resolver = usvg::ImageHrefResolver {
            resolve_data: usvg::ImageHrefResolver::default_data_resolver(),
            resolve_string: Box::new(|_, _| None),
        };
        let options = usvg::Options { fontdb: Arc::new(db), image_href_resolver, ..usvg::Options::default() };
        Self { options }
    }

    pub fn parse(&self, svg: &str) -> Option<usvg::Tree> {
        usvg::Tree::from_str(svg, &self.options).ok()
    }

    /// Render into a square of `px` pixels, keeping the drawing's proportions.
    pub fn square(&self, svg: &str, px: u32) -> Option<Pixmap> {
        let tree = self.parse(svg)?;
        let mut pm = Pixmap::new(px, px)?;
        let s = px as f32 / tree.size().width().max(tree.size().height());
        resvg::render(&tree, Transform::from_scale(s, s), &mut pm.as_mut());
        Some(pm)
    }

    /// Render at `scale` times the SVG's own size.
    pub fn scaled(&self, svg: &str, scale: f32) -> Option<Pixmap> {
        let tree = self.parse(svg)?;
        let size = tree.size();
        let mut pm = Pixmap::new((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32)?;
        resvg::render(&tree, Transform::from_scale(scale, scale), &mut pm.as_mut());
        Some(pm)
    }

    /// Width of one line of text at scale 1.
    pub fn text_width(&self, text: &str, family: &str, weight: u32, size: f32) -> f32 {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4000" height="80"><text x="0" y="50" font-family="{}" font-weight="{weight}" font-size="{size}">{}</text></svg>"#,
            crate::template::escape(family),
            crate::template::escape(text)
        );
        self.parse(&svg).map_or(text.chars().count() as f32 * size * 0.55, |t| t.root().abs_bounding_box().width())
    }
}
