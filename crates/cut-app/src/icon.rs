//! The icon of the program: a ginkgo leaf, drawn by code (no image file).

use eframe::egui;

/// The ginkgo leaf at `size` pixels: a fan from the stem, with the notch in
/// the middle of its edge, in gold on a dark round square.
pub fn pixels(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let stem = (s * 0.5, s * 0.86);
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * size + x) * 4) as usize;
            // The round square.
            let r = s * 0.2;
            let dx = (px - s / 2.0).abs() - (s / 2.0 - r);
            let dy = (py - s / 2.0).abs() - (s / 2.0 - r);
            let outside = dx.max(0.0).hypot(dy.max(0.0)) > r;
            if outside {
                continue;
            }
            let mut c = [28u8, 34, 30, 255];
            // The fan: angles from the stem, up, ±58°, between two radii.
            let (vx, vy) = (px - stem.0, stem.1 - py);
            let dist = vx.hypot(vy);
            let ang = vx.atan2(vy).to_degrees();
            let outer = s * 0.66 - (ang.abs() / 58.0).powi(2) * s * 0.08;
            let notch = ang.abs() < 7.0 && dist > outer - s * 0.16 * (1.0 - ang.abs() / 7.0);
            let leaf = ang.abs() < 58.0 && dist > s * 0.1 && dist < outer && !notch;
            // The stem.
            let stem_part = (px - stem.0).abs() < s * 0.025 && py > stem.1 - s * 0.12 && py < s * 0.94;
            if leaf || stem_part {
                // Veins: lighter lines from the stem.
                let vein = ((ang + 60.0) / 7.5).fract() < 0.12 && leaf && dist > s * 0.16;
                c = if vein {
                    [255, 214, 110, 255]
                } else {
                    [232, 176, 32, 255]
                };
            }
            rgba[i..i + 4].copy_from_slice(&c);
        }
    }
    rgba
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
