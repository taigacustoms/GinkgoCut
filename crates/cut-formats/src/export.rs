//! SVG and DXF files of a design.
//!
//! SVG: millimetres (`width`, `height` and `viewBox` in mm), one group for
//! each vinyl color with the color as its fill (Cricut Design Space and
//! Silhouette Studio make a layer of each color). Closed subpaths are
//! filled (even-odd); open lines are thin strokes.
//!
//! DXF: the R12 form (most cutter and sign programs read it), millimetres
//! (`$INSUNITS` 4), Y up, `POLYLINE` entities on one layer for each color.
//! These are the public file descriptions of SVG 1.1 and DXF R12.

use std::fmt::Write as _;

use cut_geom::{BBox, Path, PathCmd, Point};
use cut_model::{Design, Rgb};

/// What an export holds.
#[derive(Debug, Clone, Copy, Default)]
pub struct ExportOptions {
    /// The page is the size of the design and the design is at its top
    /// left (for Cricut Design Space). Else the page is the media.
    pub fit_to_design: bool,
    /// Only the objects that cut (else all visible objects).
    pub only_cut: bool,
}

fn groups(d: &Design, o: ExportOptions) -> Vec<(Rgb, Vec<&Path>)> {
    let mut out: Vec<(Rgb, Vec<&Path>)> = Vec::new();
    for ob in d.objects.iter().filter(|ob| ob.visible && (!o.only_cut || ob.cut)) {
        match out.iter_mut().find(|(c, _)| *c == ob.color) {
            Some((_, v)) => v.push(&ob.path),
            None => out.push((ob.color, vec![&ob.path])),
        }
    }
    out
}

fn page(d: &Design, o: ExportOptions) -> BBox {
    if o.fit_to_design {
        d.bbox(None).unwrap_or(d.media.rect())
    } else {
        d.media.rect()
    }
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// SVG path data, moved by `-origin`.
pub fn path_data(path: &Path, origin: Point, closed: bool) -> String {
    let mut s = String::new();
    let q = |p: Point| format!("{} {}", n(p.x - origin.x), n(p.y - origin.y));
    for sub in path.subpaths() {
        if sub.is_closed() != closed {
            continue;
        }
        for c in &sub.cmds {
            let _ = match *c {
                PathCmd::MoveTo(p) => write!(s, "M{}", q(p)),
                PathCmd::LineTo(p) => write!(s, "L{}", q(p)),
                PathCmd::CubicTo(a, b, p) => write!(s, "C{} {} {}", q(a), q(b), q(p)),
                PathCmd::Close => write!(s, "Z"),
            };
        }
    }
    s
}

/// The design as an SVG file.
pub fn svg(d: &Design, o: ExportOptions) -> String {
    let b = page(d, o);
    let (w, h) = (b.width().max(1.0), b.height().max(1.0));
    let mut s = String::new();
    let _ = writeln!(s, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#,
        w = n(w),
        h = n(h)
    );
    let _ = writeln!(s, "  <!-- Made by GinkgoCut -->");
    for (color, paths) in groups(d, o) {
        let id = color.name().replace(' ', "_");
        let _ = writeln!(s, r#"  <g id="{id}_{hex}">"#, hex = &color.hex()[1..]);
        for p in paths {
            let fill = path_data(p, b.min, true);
            if !fill.is_empty() {
                let _ = writeln!(
                    s,
                    r#"    <path fill="{}" fill-rule="evenodd" d="{fill}"/>"#,
                    color.hex()
                );
            }
            let lines = path_data(p, b.min, false);
            if !lines.is_empty() {
                let _ = writeln!(
                    s,
                    r#"    <path fill="none" stroke="{}" stroke-width="0.25" d="{lines}"/>"#,
                    color.hex()
                );
            }
        }
        let _ = writeln!(s, "  </g>");
    }
    s.push_str("</svg>\n");
    s
}

/// The design as a DXF R12 file of polylines.
pub fn dxf(d: &Design, o: ExportOptions) -> String {
    let b = page(d, o);
    let mut s = String::new();
    let pair = |s: &mut String, code: i32, v: &str| {
        let _ = write!(s, "{code}\r\n{v}\r\n");
    };
    pair(&mut s, 0, "SECTION");
    pair(&mut s, 2, "HEADER");
    pair(&mut s, 9, "$ACADVER");
    pair(&mut s, 1, "AC1009");
    pair(&mut s, 9, "$INSUNITS");
    pair(&mut s, 70, "4");
    pair(&mut s, 0, "ENDSEC");
    pair(&mut s, 0, "SECTION");
    pair(&mut s, 2, "ENTITIES");
    for (color, paths) in groups(d, o) {
        let layer = format!("{}_{}", color.name().replace(' ', "_"), &color.hex()[1..]);
        for p in paths {
            for pl in p.flatten(cut_model::CUT_TOLERANCE_MM) {
                pair(&mut s, 0, "POLYLINE");
                pair(&mut s, 8, &layer);
                pair(&mut s, 66, "1");
                pair(&mut s, 70, if pl.closed { "1" } else { "0" });
                for q in &pl.points {
                    pair(&mut s, 0, "VERTEX");
                    pair(&mut s, 8, &layer);
                    pair(&mut s, 10, &n(q.x - b.min.x));
                    pair(&mut s, 20, &n(b.max.y - q.y));
                }
                pair(&mut s, 0, "SEQEND");
                pair(&mut s, 8, &layer);
            }
        }
    }
    pair(&mut s, 0, "ENDSEC");
    pair(&mut s, 0, "EOF");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_model::{Object, ObjectId, ObjectKind};

    fn design() -> Design {
        let mut d = Design::default();
        for (x, c) in [(10.0, Rgb::BLACK), (40.0, Rgb(0xc8, 0x10, 0x2e))] {
            d.add(Object {
                id: ObjectId(0),
                name: "r".into(),
                kind: ObjectKind::Shape,
                path: Path::rect(BBox::new(Point::new(x, 20.0), Point::new(x + 10.0, 30.0))),
                color: c,
                visible: true,
                locked: false,
                cut: true,
                print: false,
            });
        }
        d
    }

    #[test]
    fn svg_for_cricut_fits_the_design() {
        let s = svg(
            &design(),
            ExportOptions {
                fit_to_design: true,
                only_cut: true,
            },
        );
        assert!(s.contains(r#"width="40mm" height="10mm" viewBox="0 0 40 10""#), "{s}");
        assert!(s.contains(r#"<g id="Signal_Red_c8102e">"#));
        assert!(s.contains(r#"d="M0 0L10 0L10 10L0 10Z""#), "{s}");
        // It reads back.
        let back = crate::svg_import::import_svg(s.as_bytes()).unwrap();
        assert_eq!(back.shapes.len(), 2);
        assert_eq!(back.shapes[1].color, Rgb(0xc8, 0x10, 0x2e));
    }

    #[test]
    fn dxf_has_closed_polylines() {
        let s = dxf(&design(), ExportOptions::default());
        assert_eq!(s.matches("POLYLINE").count(), 2);
        assert!(s.contains("70\r\n1\r\n"));
        assert!(s.ends_with("0\r\nEOF\r\n"));
    }
}
