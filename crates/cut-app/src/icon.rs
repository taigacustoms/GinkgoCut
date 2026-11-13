//! The logo of the program: the ginkgo leaf of `data/icon/logo.png`
//! (1200 × 1200), made smaller for each icon size.

use eframe::egui;

/// The logo, built into the program.
pub const LOGO_PNG: &[u8] = include_bytes!("../../../data/icon/logo.png");

fn logo() -> image::RgbaImage {
    image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png)
        .expect("the logo of the program is a PNG")
        .into_rgba8()
}

/// The logo at `size` × `size` pixels (RGBA), made smaller with a
/// high-quality filter.
pub fn pixels(size: u32) -> Vec<u8> {
    image::imageops::resize(&logo(), size, size, image::imageops::FilterType::Lanczos3).into_raw()
}

/// A Windows icon file with the leaf at the usual sizes (PNG images in an
/// ICO container, as Windows Vista and later read them).
pub fn ico() -> Vec<u8> {
    const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&s| {
            let mut out = std::io::Cursor::new(Vec::new());
            let img = image::RgbaImage::from_raw(s, s, pixels(s)).expect("the size is right");
            img.write_to(&mut out, image::ImageFormat::Png).expect("PNG in memory");
            out.into_inner()
        })
        .collect();
    let mut f = Vec::new();
    f.extend_from_slice(&[0, 0, 1, 0]);
    f.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len() as u32;
    for (s, png) in SIZES.iter().zip(&pngs) {
        let b = if *s >= 256 { 0 } else { *s as u8 };
        f.extend_from_slice(&[b, b, 0, 0]);
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&32u16.to_le_bytes());
        f.extend_from_slice(&(png.len() as u32).to_le_bytes());
        f.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        f.extend_from_slice(png);
    }
    f
}

pub fn window_icon() -> egui::IconData {
    let size = 64;
    egui::IconData {
        width: size,
        height: size,
        rgba: pixels(size),
    }
}
