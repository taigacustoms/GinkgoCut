//! Picture trace for GinkgoCut: a logo picture (PNG, JPG, BMP, GIF, TIFF)
//! to vinyl shapes, one shape for each color.
//!
//! 1. The picture is made smaller if it is very large (trace time).
//! 2. Its colors are reduced (`reduce`), optionally to the nearest vinyl
//!    colors.
//! 3. Each color area is traced to smooth curves (`autotrace`); the areas
//!    of one color become one shape (the holes stay holes).
//! 4. The background (the most common color at the edge) can be left out.
//!
//! `reduce`, `autotrace` and `lab` come from ShokujoDX `emb-art`.
#![forbid(unsafe_code)]

pub mod autotrace;
pub mod lab;
pub mod reduce;

use cut_geom::{Path, Transform};
use cut_model::Rgb;
use image::RgbaImage;

/// The longest side of the picture that is traced, pixels.
pub const MAX_SIDE_PX: u32 = 1600;

/// Reads a picture and makes it at most [`MAX_SIDE_PX`] on its longest side.
pub fn decode(data: &[u8]) -> Result<RgbaImage, String> {
    let img = image::load_from_memory(data).map_err(|e| e.to_string())?;
    let (w, h) = (img.width(), img.height());
    let img = if w.max(h) > MAX_SIDE_PX {
        img.resize(MAX_SIDE_PX, MAX_SIDE_PX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    Ok(img.into_rgba8())
}

/// Settings of [`trace`].
#[derive(Debug, Clone, PartialEq)]
pub struct TraceOptions {
    /// The number of colors, 2 to 16.
    pub colors: usize,
    /// Use the nearest of these colors (the vinyl palette) for each color.
    pub snap_to: Option<Vec<Rgb>>,
    /// The smoothness: the largest distance of the curves from the pixel
    /// edges, pixels (0.3 sharp to 3 very smooth).
    pub smooth_px: f64,
    /// Areas smaller than this are left out, pixels.
    pub min_area_px: usize,
    /// Leave out the background (the most common color at the edge).
    pub drop_background: bool,
    /// The width of the result, mm.
    pub width_mm: f64,
}

impl Default for TraceOptions {
    fn default() -> Self {
        TraceOptions {
            colors: 4,
            snap_to: None,
            smooth_px: 1.0,
            min_area_px: 24,
            drop_background: true,
            width_mm: 200.0,
        }
    }
}

/// The result of [`trace`].
#[derive(Debug, Clone)]
pub struct Traced {
    /// One shape for each color, in mm with the top left of the picture at
    /// (0, 0); the most common color first.
    pub shapes: Vec<(Rgb, Path)>,
    /// The picture in its reduced colors (for a preview).
    pub preview: RgbaImage,
    pub size_mm: (f64, f64),
}

pub fn trace(img: &RgbaImage, o: &TraceOptions) -> Traced {
    let spec = reduce::ReduceSpec {
        colors: o.colors.clamp(2, 16),
        min_speck_px: o.min_area_px.max(1),
        clean_edges: true,
    };
    let reduced = reduce::reduce_with(img, &spec, o.snap_to.as_deref());
    let background = if o.drop_background {
        autotrace::background(&reduced)
    } else {
        None
    };
    let settings = autotrace::TraceSettings {
        tolerance_px: o.smooth_px.clamp(0.2, 5.0),
        corner_deg: 60.0,
        min_area_px: o.min_area_px.max(1),
    };
    let areas = autotrace::trace(&reduced, &settings);
    let k = o.width_mm.max(1.0) / f64::from(reduced.width.max(1));
    let to_mm = Transform::scale(k, k);
    let mut shapes: Vec<(Rgb, Path)> = Vec::new();
    for a in areas {
        if Some(a.color) == background {
            continue;
        }
        let color = reduced.palette[a.color as usize];
        let p = a.path().transformed(&to_mm);
        match shapes.iter_mut().find(|(c, _)| *c == color) {
            Some((_, path)) => path.cmds.extend(p.cmds),
            None => shapes.push((color, p)),
        }
    }
    Traced {
        shapes,
        preview: reduced.to_image(),
        size_mm: (o.width_mm, f64::from(reduced.height) * k),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    /// A red ring with a blue dot in its hole, on white.
    fn logo() -> RgbaImage {
        RgbaImage::from_fn(120, 120, |x, y| {
            let d = ((f64::from(x) - 60.0).powi(2) + (f64::from(y) - 60.0).powi(2)).sqrt();
            if d < 15.0 {
                Rgba([20, 40, 200, 255])
            } else if (30.0..50.0).contains(&d) {
                Rgba([210, 20, 40, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        })
    }

    #[test]
    fn a_logo_traces_to_one_shape_for_each_color() {
        let t = trace(
            &logo(),
            &TraceOptions {
                colors: 3,
                width_mm: 120.0,
                ..Default::default()
            },
        );
        assert_eq!(t.shapes.len(), 2, "the white background goes");
        let red = t.shapes.iter().find(|(c, _)| c.0 > 150).unwrap();
        let regions = cut_model::shaping::regions_of(&red.1);
        let area: f64 = regions.iter().map(cut_geom::Region::area).sum();
        let expected = std::f64::consts::PI * (50.0f64.powi(2) - 30.0f64.powi(2));
        assert!((area - expected).abs() / expected < 0.05, "{area} {expected}");
        assert!((t.size_mm.1 - 120.0).abs() < 1e-9);
    }

    #[test]
    fn colors_snap_to_the_vinyl_palette() {
        let palette: Vec<Rgb> = cut_model::VINYL_COLORS.iter().map(|(_, c)| *c).collect();
        let t = trace(
            &logo(),
            &TraceOptions {
                colors: 3,
                snap_to: Some(palette.clone()),
                ..Default::default()
            },
        );
        let colors: Vec<Rgb> = t.shapes.iter().map(|s| s.0).collect();
        assert!(colors.iter().all(|c| palette.contains(c)), "{colors:?}");
    }
}
