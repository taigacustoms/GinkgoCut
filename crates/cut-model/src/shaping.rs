//! Shaping of cut paths: weld, subtract, intersect, exclude, contour
//! (offset), break apart. The operations work on the areas of the closed
//! subpaths (even-odd: a subpath inside another one is a hole).

use cut_geom::{Join, Path, Region, region};

use crate::object::path_of_rings;

/// The tolerance for the area operations, mm.
const TOL: f64 = crate::CUT_TOLERANCE_MM;

/// The areas of the closed subpaths of `path`.
pub fn regions_of(path: &Path) -> Vec<Region> {
    let closed: Vec<Path> = path.subpaths().into_iter().filter(Path::is_closed).collect();
    region::nest(&closed)
        .into_iter()
        .filter_map(|(outer, holes)| {
            let o = outer.flatten(TOL).into_iter().next()?;
            let hs: Vec<_> = holes.iter().filter_map(|h| h.flatten(TOL).into_iter().next()).collect();
            Some(Region::from_polylines(&o, &hs))
        })
        .collect()
}

/// A path of the regions (closed polygons).
pub fn path_of_regions(regions: &[Region]) -> Path {
    path_of_rings(
        regions
            .iter()
            .flat_map(|r| std::iter::once(&r.outer).chain(r.holes.iter())),
    )
}

/// The area of all the paths, as one shape.
pub fn weld(paths: &[&Path]) -> Path {
    let mut acc: Vec<Region> = Vec::new();
    for p in paths {
        acc = region::union(&acc, &regions_of(p));
    }
    path_of_regions(&acc)
}

/// `base` with the areas of `cutters` removed.
pub fn subtract(base: &Path, cutters: &[&Path]) -> Path {
    let mut acc = regions_of(base);
    for c in cutters {
        acc = region::difference(&acc, &regions_of(c));
    }
    path_of_regions(&acc)
}

/// The area that all the paths have.
pub fn intersect(paths: &[&Path]) -> Path {
    let mut it = paths.iter();
    let Some(first) = it.next() else {
        return Path::default();
    };
    let mut acc = regions_of(first);
    for p in it {
        acc = region::intersection(&acc, &regions_of(p));
    }
    path_of_regions(&acc)
}

/// The areas that are in an odd number of the paths.
pub fn exclude(paths: &[&Path]) -> Path {
    let mut acc: Vec<Region> = Vec::new();
    for p in paths {
        acc = region::xor(&acc, &regions_of(p));
    }
    path_of_regions(&acc)
}

/// The outline of `path` moved out by `distance` mm (in for a negative
/// distance). Open lines get an outline on both sides. With `holes` off,
/// the result has no holes (a solid backing or a print-and-cut contour).
pub fn contour(path: &Path, distance: f64, join: Join, holes: bool) -> Path {
    let mut areas = region::offset(&regions_of(path), distance, join);
    let open: Vec<_> = path
        .subpaths()
        .into_iter()
        .filter(|s| !s.is_closed())
        .flat_map(|s| s.flatten(TOL))
        .collect();
    if !open.is_empty() && distance > 0.0 {
        areas = region::union(&areas, &region::offset_lines(&open, distance, join));
    }
    if !holes {
        for r in &mut areas {
            r.holes.clear();
        }
        // Outlines inside other outlines go (they are holes no more).
        areas = region::union(&[], &areas);
    }
    path_of_regions(&areas)
}

/// Each outer shape with its holes, as a path of its own. Open lines are a
/// path each.
pub fn break_apart(path: &Path) -> Vec<Path> {
    let subs = path.subpaths();
    let closed: Vec<Path> = subs.iter().filter(|s| s.is_closed()).cloned().collect();
    let mut out: Vec<Path> = region::nest(&closed)
        .into_iter()
        .map(|(outer, holes)| Path::joined(std::iter::once(&outer).chain(holes.iter())))
        .collect();
    out.extend(subs.into_iter().filter(|s| !s.is_closed()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::{BBox, Point};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
        Path::rect(BBox::new(Point::new(x0, y0), Point::new(x1, y1)))
    }

    fn area(p: &Path) -> f64 {
        regions_of(p).iter().map(Region::area).sum()
    }

    #[test]
    fn weld_subtract_intersect() {
        let a = rect(0.0, 0.0, 10.0, 10.0);
        let b = rect(5.0, 0.0, 15.0, 10.0);
        assert!((area(&weld(&[&a, &b])) - 150.0).abs() < 1e-6);
        assert!((area(&subtract(&a, &[&b])) - 50.0).abs() < 1e-6);
        assert!((area(&intersect(&[&a, &b])) - 50.0).abs() < 1e-6);
        assert!((area(&exclude(&[&a, &b])) - 100.0).abs() < 1e-6);
    }

    #[test]
    fn holes_and_break_apart() {
        let ring = Path::joined([&rect(0.0, 0.0, 10.0, 10.0), &rect(3.0, 3.0, 7.0, 7.0)]);
        assert!((area(&ring) - 84.0).abs() < 1e-6, "the inner square is a hole");
        let two = Path::joined([&ring, &rect(20.0, 0.0, 25.0, 5.0)]);
        let parts = break_apart(&two);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].subpaths().len(), 2, "the hole stays with its shape");
        let solid = contour(&ring, 1.0, Join::Miter, false);
        assert!((area(&solid) - 144.0).abs() < 0.5, "{}", area(&solid));
        let thin = contour(&ring, -0.5, Join::Miter, true);
        assert!(area(&thin) < 84.0);
    }
}
