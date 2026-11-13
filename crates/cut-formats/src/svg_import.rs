//! SVG import: vector artwork to cut objects.
//!
//! - A path with a fill becomes one shape object (all its subpaths, so the
//!   holes stay holes) in the fill color.
//! - A path with only a stroke becomes the outline of the stroke (vinyl
//!   is cut round the painted line). A stroke thinner than 0.3 mm becomes a
//!   cut line instead.
//! - Text and images are not imported (a warning says so). Convert text to
//!   paths in the drawing program first.
//!
//! SVG user units are CSS pixels (96 per inch); `usvg` resolves units such
//! as `mm`. The result is in mm with the SVG origin at (0, 0).
//!
//! The conversion of the path data (`subpaths`) comes from the SVG import
//! of ShokujoDX (`crates/emb-formats/src/svg.rs`, commit 74552a4).

use cut_geom::{Join, Path, Point};
use cut_model::{Rgb, shaping};

const MM_PER_PX: f64 = 25.4 / 96.0;
/// Paints that are not a plain color (gradients, patterns) get this color.
pub(crate) const FALLBACK: Rgb = Rgb(128, 128, 128);
/// A stroke thinner than this is cut as a line, mm.
const THIN_STROKE_MM: f64 = 0.3;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("cannot read the SVG file: {0}")]
    Parse(String),
}

/// One imported shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub path: Path,
    pub color: Rgb,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct SvgImport {
    pub shapes: Vec<Imported>,
    /// What was not imported or was changed, for the user.
    pub warnings: Vec<String>,
}

pub fn import_svg(data: &[u8]) -> Result<SvgImport, ImportError> {
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_data(data, &opt).map_err(|e| ImportError::Parse(e.to_string()))?;
    let mut out = SvgImport::default();
    let mut c = Counts::default();
    walk(tree.root(), &mut out, &mut c);
    // usvg is built without text support, so it drops text. Count it in the
    // XML, so the user knows that something is missing.
    if let Ok(s) = std::str::from_utf8(data)
        && let Ok(doc) = usvg::roxmltree::Document::parse(s)
    {
        c.text = doc.descendants().filter(|n| n.tag_name().name() == "text").count();
    }
    if c.text > 0 {
        out.warnings.push(format!(
            "{} text element(s) not imported. Convert text to paths (outlines) first.",
            c.text
        ));
    }
    if c.images > 0 {
        out.warnings.push(format!(
            "{} picture(s) not imported. Trace them to vectors first.",
            c.images
        ));
    }
    if c.gradients > 0 {
        out.warnings.push(format!(
            "{} gradient or pattern paint(s) imported as gray.",
            c.gradients
        ));
    }
    Ok(out)
}

#[derive(Default)]
struct Counts {
    text: usize,
    images: usize,
    gradients: usize,
}

fn walk(group: &usvg::Group, out: &mut SvgImport, c: &mut Counts) {
    for node in group.children() {
        match node {
            usvg::Node::Group(g) => walk(g, out, c),
            usvg::Node::Path(p) => import_path(p, out, c),
            usvg::Node::Text(_) => c.text += 1,
            usvg::Node::Image(_) => c.images += 1,
        }
    }
}

fn paint_color(paint: &usvg::Paint, c: &mut Counts) -> Rgb {
    match paint {
        usvg::Paint::Color(col) => Rgb(col.red, col.green, col.blue),
        _ => {
            c.gradients += 1;
            FALLBACK
        }
    }
}

/// The path data with its absolute transform, as subpaths in mm.
fn subpaths(p: &usvg::Path) -> Vec<Path> {
    let t = p.abs_transform();
    let map = |q: usvg::tiny_skia_path::Point| {
        let (x, y) = (f64::from(q.x), f64::from(q.y));
        Point::new(
            (x * f64::from(t.sx) + y * f64::from(t.kx) + f64::from(t.tx)) * MM_PER_PX,
            (x * f64::from(t.ky) + y * f64::from(t.sy) + f64::from(t.ty)) * MM_PER_PX,
        )
    };
    let mut out = Vec::new();
    let mut cur = Path::new();
    let mut pen = Point::ZERO;
    for seg in p.data().segments() {
        use usvg::tiny_skia_path::PathSegment as S;
        match seg {
            S::MoveTo(a) => {
                if cur.cmds.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                pen = map(a);
                cur = Path::new().move_to(pen);
            }
            S::LineTo(a) => {
                pen = map(a);
                cur = cur.line_to(pen);
            }
            S::QuadTo(c, a) => {
                // Degree elevation: quadratic to cubic.
                let (c, a) = (map(c), map(a));
                let c1 = pen + (c - pen) * (2.0 / 3.0);
                let c2 = a + (c - a) * (2.0 / 3.0);
                cur = cur.cubic_to(c1, c2, a);
                pen = a;
            }
            S::CubicTo(c1, c2, a) => {
                pen = map(a);
                cur = cur.cubic_to(map(c1), map(c2), pen);
            }
            S::Close => cur = cur.close(),
        }
    }
    if cur.cmds.len() > 1 {
        out.push(cur);
    }
    out
}

fn import_path(p: &usvg::Path, out: &mut SvgImport, c: &mut Counts) {
    if !p.is_visible() {
        return;
    }
    let subs = subpaths(p);
    if subs.is_empty() {
        return;
    }
    let name = (!p.id().is_empty()).then(|| p.id().to_string());
    let fill = p.fill().map(|f| paint_color(f.paint(), c));
    let stroke = p.stroke().map(|s| {
        let t = p.abs_transform();
        let scale = f64::from(t.sx * t.sy - t.kx * t.ky).abs().sqrt();
        (
            paint_color(s.paint(), c),
            f64::from(s.width().get()) * scale * MM_PER_PX,
        )
    });
    add_painted(
        out,
        Painted {
            subs,
            fill,
            stroke,
            name,
        },
        false,
    );
}

/// The other artwork readers (PDF, EMF, WMF, from ShokujoDX) report their
/// errors with this name.
pub type SvgError = ImportError;

/// A painted path of vector artwork (SVG, PDF, EMF, WMF), in mm.
pub(crate) struct Painted {
    pub subs: Vec<Path>,
    pub fill: Option<Rgb>,
    /// The color and the width of the stroke, in mm.
    pub stroke: Option<(Rgb, f64)>,
    pub name: Option<String>,
}

/// Adds the cut shape of a painted path: the filled area, else the outline
/// of the stroke (a thin stroke is a cut line). The `_vectors` argument is
/// the one of ShokujoDX; vinyl always cuts the outline.
pub(crate) fn add_painted(out: &mut SvgImport, p: Painted, _vectors: bool) {
    let Painted {
        subs,
        fill,
        stroke,
        name,
    } = p;
    if subs.is_empty() {
        return;
    }
    if let Some(color) = fill {
        let path = Path::joined(subs.iter().map(|s| s.clone().closed()).collect::<Vec<_>>().iter());
        // A line has the default fill of SVG but no area: use its stroke.
        let area: f64 = shaping::regions_of(&path).iter().map(cut_geom::Region::area).sum();
        if area > 1e-6 || stroke.is_none() {
            out.shapes.push(Imported { path, color, name });
            // A stroke on a fill makes the shape larger; cut the fill only.
            return;
        }
    }
    if let Some((color, width)) = stroke {
        let path = if width >= THIN_STROKE_MM {
            // The outline of the painted line: both sides of it.
            let lines = Path::joined(
                subs.iter()
                    .map(|s| if s.is_closed() { open_copy(s) } else { s.clone() })
                    .collect::<Vec<_>>()
                    .iter(),
            );
            shaping::contour(&lines, width / 2.0, Join::Miter, true)
        } else {
            Path::joined(&subs)
        };
        if !path.is_empty() {
            out.shapes.push(Imported { path, color, name });
        }
    }
}

/// A closed subpath as an open line that ends at its start, so the stroke
/// outline makes a band (not a filled shape).
fn open_copy(s: &Path) -> Path {
    let mut cmds: Vec<_> = s
        .cmds
        .iter()
        .copied()
        .filter(|c| !matches!(c, cut_geom::PathCmd::Close))
        .collect();
    if let Some(cut_geom::PathCmd::MoveTo(start)) = cmds.first().copied() {
        cmds.push(cut_geom::PathCmd::LineTo(start));
    }
    Path { cmds }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_model::object::bbox_of;

    fn svg(body: &str) -> Vec<u8> {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100">{body}</svg>"#
        )
        .into_bytes()
    }

    #[test]
    fn fills_in_mm_with_holes() {
        let r = import_svg(&svg(
            r##"<path id="ring" fill="#ff0000" fill-rule="evenodd" d="M10 10 H50 V50 H10 Z M20 20 H40 V40 H20 Z"/>
                <text x="0" y="0">Hi</text>"##,
        ))
        .unwrap();
        assert_eq!(r.shapes.len(), 1);
        let s = &r.shapes[0];
        assert_eq!(s.color, Rgb(255, 0, 0));
        assert_eq!(s.name.as_deref(), Some("ring"));
        assert_eq!(s.path.subpaths().len(), 2);
        let b = bbox_of(&s.path).unwrap();
        assert!((b.min.x - 10.0).abs() < 1e-3 && (b.width() - 40.0).abs() < 1e-3);
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
    }

    #[test]
    fn strokes_become_outlines() {
        let r = import_svg(&svg(
            r##"<line x1="10" y1="10" x2="60" y2="10" stroke="#000" stroke-width="4"/>"##,
        ))
        .unwrap();
        let b = bbox_of(&r.shapes[0].path).unwrap();
        assert!((b.height() - 4.0).abs() < 1e-2, "{b:?}");
        assert!(r.shapes[0].path.is_closed());
        let thin = import_svg(&svg(
            r##"<line x1="10" y1="10" x2="60" y2="10" stroke="#000" stroke-width="0.1"/>"##,
        ))
        .unwrap();
        assert!(!thin.shapes[0].path.is_closed(), "a cut line");
        assert!(import_svg(b"not svg").is_err());
    }
}
