//! Gives pips-nook.exe its icon and version info. The icon is drawn from the built-in theme's logo
//! at build time, so the repository doesn't carry a separate binary .ico file.

use std::path::{Path, PathBuf};

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

const LOGO: &str = "../../assets/brand/pips-nook.svg";
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

fn main() {
    println!("cargo::rerun-if-changed={LOGO}");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let icon = out.join("pips-nook.ico");
    write_icon(Path::new(LOGO), &icon);

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(icon.to_str().expect("OUT_DIR is valid UTF-8"))
        .set("ProductName", "Pip's Nook")
        .set("FileDescription", "Pip's Nook")
        .set("LegalCopyright", "Pip's Nook contributors, MIT licence");
    resource.compile().expect("compiling the Windows resources (needs the Windows SDK's rc.exe)");
}

/// An .ico made of PNG images, one per size (supported since Windows Vista).
fn write_icon(svg: &Path, dest: &Path) {
    let text = std::fs::read_to_string(svg).expect("logo SVG exists");
    let tree = usvg::Tree::from_str(&text, &usvg::Options::default()).expect("logo SVG parses");
    let pngs: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&px| {
            let mut pixmap = Pixmap::new(px, px).expect("non-zero size");
            let scale = px as f32 / tree.size().width();
            resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
            pixmap.encode_png().expect("PNG encoding")
        })
        .collect();

    let mut ico = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len() as u32;
    for (&px, png) in SIZES.iter().zip(&pngs) {
        let dim = if px >= 256 { 0 } else { px as u8 };
        ico.extend_from_slice(&[dim, dim, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        ico.extend_from_slice(png);
    }
    std::fs::write(dest, ico).expect("writing the icon");
}
