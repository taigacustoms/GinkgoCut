//! DXF import (the public DXF reference of the R12 to 2018 forms).
//!
//! Entities: `LINE`, `LWPOLYLINE` and `POLYLINE` (with bulges), `CIRCLE`,
//! `ARC`, `ELLIPSE` and `SPLINE`. Blocks (`INSERT`), text and hatches are
//! not imported (a warning says so). CAD drawings often have loose lines
//! whose ends meet; these are joined into chains, and a chain that comes
//! back to its start is a closed shape.
//!
//! One shape for each layer, in the color of the layer (the AutoCAD color
//! index; 7 is black). Units come from `$INSUNITS` (no units: mm). DXF Y
//! goes up; the result has Y down.

use cut_geom::{Path, Point, math};
use cut_model::Rgb;

use crate::svg_import::{ImportError, Imported, SvgImport};

/// Ends nearer than this are one point when lines are joined, mm.
const JOIN_TOL: f64 = 0.02;
/// The largest distance of a flattened arc from the true arc, mm.
const ARC_TOL: f64 = 0.01;

/// The pairs of group code and value.
fn pairs(text: &str) -> Vec<(i32, String)> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .chunks(2)
        .filter_map(|c| match c {
            [code, value] => Some((code.trim().parse().ok()?, value.trim().to_string())),
            _ => None,
        })
        .collect()
}

/// The AutoCAD color index as a color (the first 9; others are gray).
fn aci(i: i32) -> Rgb {
    match i.abs() {
        1 => Rgb(0xc8, 0x10, 0x2e),
        2 => Rgb(0xff, 0xd6, 0x00),
        3 => Rgb(0x00, 0x84, 0x3d),
        4 => Rgb(0x00, 0x9c, 0xa6),
        5 => Rgb(0x00, 0x33, 0xa0),
        6 => Rgb(0xc8, 0x00, 0x7a),
        8 => Rgb(0x53, 0x56, 0x5a),
        9 => Rgb(0xb1, 0xb3, 0xb3),
        0 | 7 | 256 => Rgb::BLACK,
        _ => Rgb(0x80, 0x80, 0x80),
    }
}

/// The points of an arc from angle `a0` to `a1` (radians, counterclockwise
/// in Y up) round `c`.
fn arc_points(c: Point, r: f64, a0: f64, a1: f64) -> Vec<Point> {
    let sweep = a1 - a0;
    let step = if r > ARC_TOL {
        2.0 * math::atan2((2.0 * r * ARC_TOL - ARC_TOL * ARC_TOL).sqrt(), r - ARC_TOL)
    } else {
        0.5
    };
    let n = ((sweep.abs() / step.max(1e-3)).ceil() as usize).clamp(2, 2000);
    (0..=n)
        .map(|k| {
            let a = a0 + sweep * k as f64 / n as f64;
            Point::new(c.x + r * math::cos(a), c.y + r * math::sin(a))
        })
        .collect()
}

/// The points of a polyline segment with a bulge (the tangent of a quarter
/// of the arc angle; 0 is a straight line).
fn bulge_points(p: Point, q: Point, bulge: f64) -> Vec<Point> {
    if bulge.abs() < 1e-9 {
        return vec![p, q];
    }
    let theta = 4.0 * math::atan2(bulge, 1.0);
    let chord = q - p;
    let d = chord.length();
    if d < 1e-12 {
        return vec![p, q];
    }
    let r = d / (2.0 * math::sin(theta / 2.0).abs());
    // The center is on the perpendicular of the chord.
    let mid = p.midpoint(q);
    let h = (r * r - d * d / 4.0).max(0.0).sqrt();
    let n = Point::new(-chord.y / d, chord.x / d);
    let side = if (theta > 0.0) == (theta.abs() < std::f64::consts::PI) {
        1.0
    } else {
        -1.0
    };
    let c = mid + n * (h * side);
    let a0 = math::atan2(p.y - c.y, p.x - c.x);
    let mut pts = arc_points(c, r, a0, a0 + theta);
    if let Some(last) = pts.last_mut() {
        *last = q;
    }
    if let Some(first) = pts.first_mut() {
        *first = p;
    }
    pts
}

/// A B-spline curve of `degree` with its knots and control points, as
/// points (de Boor), 32 points for each control point.
fn spline_points(degree: usize, knots: &[f64], ctrl: &[Point]) -> Vec<Point> {
    let n = ctrl.len();
    if n < 2 || knots.len() != n + degree + 1 || degree == 0 {
        return ctrl.to_vec();
    }
    let (t0, t1) = (knots[degree], knots[n]);
    let samples = (n * 32).clamp(16, 4000);
    let at = |t: f64| -> Point {
        // The knot span.
        let mut k = degree;
        while k < n - 1 && t >= knots[k + 1] {
            k += 1;
        }
        let mut d: Vec<Point> = (0..=degree).map(|j| ctrl[j + k - degree]).collect();
        for r in 1..=degree {
            for j in (r..=degree).rev() {
                let i = j + k - degree;
                let den = knots[i + degree + 1 - r] - knots[i];
                let a = if den.abs() < 1e-12 { 0.0 } else { (t - knots[i]) / den };
                d[j] = d[j - 1] * (1.0 - a) + d[j] * a;
            }
        }
        d[degree]
    };
    (0..=samples)
        .map(|s| at(t0 + (t1 - t0) * s as f64 / samples as f64))
        .collect()
}

/// Joins lines whose ends meet into chains; returns each chain and whether
/// it is closed.
pub(crate) fn chains(mut lines: Vec<Vec<Point>>, tol: f64) -> Vec<(Vec<Point>, bool)> {
    lines.retain(|l| l.len() >= 2);
    let mut out = Vec::new();
    while let Some(mut chain) = lines.pop() {
        loop {
            let (head, tail) = (chain[0], chain[chain.len() - 1]);
            if head.distance(tail) <= tol && chain.len() > 2 {
                break;
            }
            let found = lines.iter().position(|l| {
                let (a, b) = (l[0], l[l.len() - 1]);
                a.distance(tail) <= tol || b.distance(tail) <= tol || a.distance(head) <= tol || b.distance(head) <= tol
            });
            let Some(i) = found else {
                break;
            };
            let mut l = lines.swap_remove(i);
            let (a, b) = (l[0], l[l.len() - 1]);
            if a.distance(tail) <= tol {
                chain.extend(l.drain(1..));
            } else if b.distance(tail) <= tol {
                l.reverse();
                chain.extend(l.drain(1..));
            } else if b.distance(head) <= tol {
                l.pop();
                l.extend(chain);
                chain = l;
            } else {
                l.reverse();
                l.pop();
                l.extend(chain);
                chain = l;
            }
        }
        let closed = chain.len() > 2 && chain[0].distance(chain[chain.len() - 1]) <= tol;
        if closed {
            chain.pop();
        }
        out.push((chain, closed));
    }
    out.reverse();
    out
}

/// The path of chains (Y flipped by the caller already).
pub(crate) fn path_of_chains(chains: &[(Vec<Point>, bool)]) -> Path {
    let mut p = Path::new();
    for (pts, closed) in chains {
        if pts.len() < 2 {
            continue;
        }
        p = p.move_to(pts[0]);
        for q in &pts[1..] {
            p = p.line_to(*q);
        }
        if *closed {
            p = p.close();
        }
    }
    p
}

#[derive(Default)]
struct Entity {
    kind: String,
    layer: String,
    color: Option<i32>,
    codes: Vec<(i32, f64)>,
    flags: i32,
}

impl Entity {
    fn get(&self, code: i32) -> Option<f64> {
        self.codes.iter().find(|(c, _)| *c == code).map(|(_, v)| *v)
    }

    fn all(&self, code: i32) -> Vec<f64> {
        self.codes.iter().filter(|(c, _)| *c == code).map(|(_, v)| *v).collect()
    }
}

/// The lines and the closed shapes of one layer and color.
type Layer = (String, Rgb, Vec<Vec<Point>>, Vec<Path>);

pub fn import_dxf(data: &[u8]) -> Result<SvgImport, ImportError> {
    let text = String::from_utf8_lossy(data);
    let pairs = pairs(&text);
    if !pairs.iter().any(|(c, v)| *c == 0 && v == "SECTION") {
        return Err(ImportError::Parse("not a DXF file".into()));
    }
    // Units.
    let mut scale = 1.0;
    let mut layer_colors: Vec<(String, i32)> = Vec::new();
    for (i, (c, v)) in pairs.iter().enumerate() {
        if *c == 9
            && v == "$INSUNITS"
            && let Some((70, u)) = pairs.get(i + 1).map(|(c, v)| (*c, v.as_str()))
        {
            scale = match u.parse::<i32>().unwrap_or(4) {
                1 => 25.4,
                2 => 304.8,
                5 => 10.0,
                6 => 1000.0,
                _ => 1.0,
            };
        }
        if *c == 0 && v == "LAYER" {
            let mut name = String::new();
            let mut color = 7;
            for (c2, v2) in pairs[i + 1..].iter().take_while(|(c, _)| *c != 0) {
                match c2 {
                    2 => name = v2.clone(),
                    62 => color = v2.parse().unwrap_or(7),
                    _ => {}
                }
            }
            layer_colors.push((name, color));
        }
    }
    // Entities of the ENTITIES section.
    let start = pairs
        .iter()
        .position(|(c, v)| *c == 2 && v == "ENTITIES")
        .ok_or_else(|| ImportError::Parse("the DXF file has no ENTITIES section".into()))?;
    let mut ents: Vec<Entity> = Vec::new();
    for (c, v) in &pairs[start + 1..] {
        match c {
            0 => {
                if v == "ENDSEC" {
                    break;
                }
                ents.push(Entity {
                    kind: v.clone(),
                    ..Default::default()
                });
            }
            8 => {
                if let Some(e) = ents.last_mut() {
                    e.layer = v.clone();
                }
            }
            62 => {
                if let Some(e) = ents.last_mut() {
                    e.color = v.parse().ok();
                }
            }
            70 => {
                if let Some(e) = ents.last_mut() {
                    e.flags = v.parse().unwrap_or(0);
                }
            }
            _ => {
                if let (Some(e), Ok(f)) = (ents.last_mut(), v.parse::<f64>()) {
                    e.codes.push((*c, f));
                }
            }
        }
    }
    let mut out = SvgImport::default();
    // Lines and closed shapes by layer.
    let mut layers: Vec<Layer> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut i = 0;
    while i < ents.len() {
        let e = &ents[i];
        let p = |x: f64, y: f64| Point::new(x, y);
        let mut lines: Vec<Vec<Point>> = Vec::new();
        let mut closed: Vec<Path> = Vec::new();
        match e.kind.as_str() {
            "LINE" => {
                if let (Some(x0), Some(y0), Some(x1), Some(y1)) = (e.get(10), e.get(20), e.get(11), e.get(21)) {
                    lines.push(vec![p(x0, y0), p(x1, y1)]);
                }
            }
            "LWPOLYLINE" => {
                // The bulge (42) belongs to the vertex before it.
                let mut verts: Vec<(Point, f64)> = Vec::new();
                let mut x = None;
                for (c, v) in &e.codes {
                    match c {
                        10 => x = Some(*v),
                        20 => {
                            if let Some(xv) = x.take() {
                                verts.push((p(xv, *v), 0.0));
                            }
                        }
                        42 => {
                            if let Some(last) = verts.last_mut() {
                                last.1 = *v;
                            }
                        }
                        _ => {}
                    }
                }
                lines.extend(poly(&verts, e.flags & 1 == 1));
            }
            "POLYLINE" => {
                let mut verts: Vec<(Point, f64)> = Vec::new();
                let mut j = i + 1;
                while j < ents.len() && ents[j].kind == "VERTEX" {
                    let v = &ents[j];
                    if let (Some(x), Some(y)) = (v.get(10), v.get(20)) {
                        verts.push((p(x, y), v.get(42).unwrap_or(0.0)));
                    }
                    j += 1;
                }
                lines.extend(poly(&verts, e.flags & 1 == 1));
                i = j;
            }
            "CIRCLE" => {
                if let (Some(x), Some(y), Some(r)) = (e.get(10), e.get(20), e.get(40)) {
                    closed.push(Path::ellipse(p(x, y), r, r));
                }
            }
            "ARC" => {
                if let (Some(x), Some(y), Some(r), Some(a0), Some(a1)) =
                    (e.get(10), e.get(20), e.get(40), e.get(50), e.get(51))
                {
                    let (a0, mut a1) = (math::to_radians(a0), math::to_radians(a1));
                    if a1 <= a0 {
                        a1 += std::f64::consts::TAU;
                    }
                    lines.push(arc_points(p(x, y), r, a0, a1));
                }
            }
            "ELLIPSE" => {
                if let (Some(cx), Some(cy), Some(mx), Some(my), Some(ratio)) =
                    (e.get(10), e.get(20), e.get(11), e.get(21), e.get(40))
                {
                    let (t0, mut t1) = (e.get(41).unwrap_or(0.0), e.get(42).unwrap_or(std::f64::consts::TAU));
                    if t1 <= t0 {
                        t1 += std::f64::consts::TAU;
                    }
                    let major = p(mx, my);
                    let minor = Point::new(-my, mx) * ratio;
                    let n = 360;
                    let pts: Vec<Point> = (0..=n)
                        .map(|k| {
                            let t = t0 + (t1 - t0) * f64::from(k) / f64::from(n);
                            p(cx, cy) + major * math::cos(t) + minor * math::sin(t)
                        })
                        .collect();
                    lines.push(pts);
                }
            }
            "SPLINE" => {
                let degree = e.all(71).first().copied().unwrap_or(3.0) as usize;
                let knots = e.all(40);
                let xs = e.all(10);
                let ys = e.all(20);
                let ctrl: Vec<Point> = xs.iter().zip(&ys).map(|(x, y)| p(*x, *y)).collect();
                let pts = if ctrl.is_empty() {
                    e.all(11).iter().zip(e.all(21)).map(|(x, y)| p(*x, y)).collect()
                } else {
                    spline_points(degree, &knots, &ctrl)
                };
                lines.push(pts);
            }
            "VERTEX" | "SEQEND" => {}
            other => {
                if !skipped.iter().any(|s| s == other) {
                    skipped.push(other.to_string());
                }
            }
        }
        if !lines.is_empty() || !closed.is_empty() {
            let color_index = e
                .color
                .filter(|c| *c != 256)
                .or_else(|| layer_colors.iter().find(|(n, _)| *n == e.layer).map(|(_, c)| *c))
                .unwrap_or(7);
            let layer = if e.layer.is_empty() {
                "0".to_string()
            } else {
                e.layer.clone()
            };
            let color = aci(color_index);
            match layers.iter_mut().find(|l| l.0 == layer && l.1 == color) {
                Some(l) => {
                    l.2.extend(lines);
                    l.3.extend(closed);
                }
                None => layers.push((layer, color, lines, closed)),
            }
        }
        i += 1;
    }
    // Y down and the units in mm.
    let to_mm = cut_geom::Transform::scale(scale, -scale);
    for (layer, color, lines, closed) in layers {
        let chained = chains(lines, JOIN_TOL / scale);
        let mut path = path_of_chains(&chained);
        for c in &closed {
            path.cmds.extend(c.cmds.iter().copied());
        }
        let path = path.transformed(&to_mm);
        if !path.is_empty() {
            out.shapes.push(Imported {
                path,
                color,
                name: Some(layer),
            });
        }
    }
    if !skipped.is_empty() {
        out.warnings.push(format!(
            "Not imported: {} (explode blocks and text in the CAD program first).",
            skipped.join(", ")
        ));
    }
    if out.shapes.is_empty() {
        out.warnings.push("The DXF file has no lines or shapes.".into());
    }
    Ok(out)
}

/// The lines of a polyline with bulges.
fn poly(verts: &[(Point, f64)], closed: bool) -> Vec<Vec<Point>> {
    if verts.len() < 2 {
        return Vec::new();
    }
    let mut pts = vec![verts[0].0];
    let n = verts.len();
    let segs = if closed { n } else { n - 1 };
    for k in 0..segs {
        let (a, bulge) = verts[k];
        let b = verts[(k + 1) % n].0;
        let seg = bulge_points(a, b, bulge);
        pts.extend_from_slice(&seg[1..]);
    }
    vec![pts]
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_model::object::bbox_of;

    fn dxf(entities: &str) -> Vec<u8> {
        let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
        s.push_str(entities);
        s.push_str("0\nENDSEC\n0\nEOF\n");
        s.into_bytes()
    }

    #[test]
    fn loose_lines_join_into_a_closed_square() {
        let lines = "0\nLINE\n8\nCut\n10\n0\n20\n0\n11\n10\n21\n0\n\
                     0\nLINE\n8\nCut\n10\n10\n20\n10\n11\n10\n21\n0\n\
                     0\nLINE\n8\nCut\n10\n10\n20\n10\n11\n0\n21\n10\n\
                     0\nLINE\n8\nCut\n10\n0\n20\n10\n11\n0\n21\n0\n";
        let r = import_dxf(&dxf(lines)).unwrap();
        assert_eq!(r.shapes.len(), 1);
        let s = &r.shapes[0];
        assert!(s.path.is_closed(), "{:?}", s.path);
        assert_eq!(s.path.subpaths().len(), 1);
        let b = bbox_of(&s.path).unwrap();
        assert!(
            (b.width() - 10.0).abs() < 1e-9 && (b.min.y + 10.0).abs() < 1e-9,
            "{b:?}"
        );
        assert_eq!(s.name.as_deref(), Some("Cut"));
    }

    #[test]
    fn circles_bulges_and_inches() {
        // A circle of radius 1 in, and a closed polyline of two half
        // circles (a circle of 2 in).
        let ents = "0\nCIRCLE\n8\n0\n62\n1\n10\n0\n20\n0\n40\n1\n\
                    0\nLWPOLYLINE\n8\n0\n62\n1\n90\n2\n70\n1\n10\n3\n20\n0\n42\n1\n10\n5\n20\n0\n42\n1\n";
        let mut data = String::from_utf8(dxf(ents)).unwrap();
        data = data.replace("70\n4\n0\nENDSEC", "70\n1\n0\nENDSEC");
        let r = import_dxf(data.as_bytes()).unwrap();
        assert_eq!(r.shapes.len(), 1);
        assert_eq!(r.shapes[0].color, aci(1));
        let subs = r.shapes[0].path.subpaths();
        assert_eq!(subs.len(), 2);
        let b = bbox_of(&subs[1]).unwrap();
        assert!(
            (b.width() - 50.8).abs() < 0.05 && (b.height() - 50.8).abs() < 0.05,
            "{b:?}"
        );
        assert!(import_dxf(b"hello").is_err());
    }

    #[test]
    fn spline_ends_at_its_end_points() {
        let pts = spline_points(
            3,
            &[0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            &[
                Point::new(0.0, 0.0),
                Point::new(1.0, 2.0),
                Point::new(3.0, 2.0),
                Point::new(4.0, 0.0),
            ],
        );
        assert_eq!(pts[0], Point::new(0.0, 0.0));
        assert!(pts.last().unwrap().distance(Point::new(4.0, 0.0)) < 1e-9);
        let top = pts.iter().map(|p| p.y).fold(0.0, f64::max);
        assert!((top - 1.5).abs() < 0.01, "{top}");
    }
}
