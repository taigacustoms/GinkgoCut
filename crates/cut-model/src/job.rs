//! The cut job: the knife moves for one color of a design.
//!
//! [`build`] takes the objects that cut, then:
//! 1. flattens them to lines (tolerance [`crate::CUT_TOLERANCE_MM`]);
//! 2. mirrors them (heat transfer vinyl);
//! 3. adds the weeding box and the weeding lines;
//! 4. cuts the design in tiles if it is larger than a tile;
//! 5. orders the lines: inner shapes first, then the nearest line next;
//!    each closed shape starts at its point nearest to the knife;
//! 6. adds the overcut to closed shapes.
//!
//! The lines are the path of the knife tip in media mm (Y down, origin at
//! the top left of the media, or of the tile). [`Panel::knife_lines`] adds
//! the blade offset (the path of the knife holder) and the passes; the
//! cutter languages write those.

use cut_geom::{BBox, Join, Point, Polyline, Region, Transform, math, region};

use crate::{CutSettings, Design, ObjectId, Rgb, shaping};

/// What a line of the job is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Design,
    WeedBox,
    WeedLine,
}

/// One knife-down line.
#[derive(Debug, Clone, PartialEq)]
pub struct CutLine {
    pub points: Vec<Point>,
    /// A closed shape before the overcut was added.
    pub closed: bool,
    pub kind: LineKind,
}

/// The lines of one tile (or of the whole job if there are no tiles).
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// The row and the column of the tile (0, 0 with no tiles).
    pub row: usize,
    pub col: usize,
    /// The area of the design that the tile cuts, in design mm.
    pub area: BBox,
    /// The lines in order, in media mm.
    pub lines: Vec<CutLine>,
}

/// The knife moves of one job.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CutJob {
    pub panels: Vec<Panel>,
}

/// What [`build`] cuts.
#[derive(Debug, Clone, Default)]
pub struct JobOptions {
    /// Only this color (`None`: all colors in one job).
    pub color: Option<Rgb>,
    /// Only these objects (`None`: all that cut).
    pub only: Option<Vec<ObjectId>>,
}

/// Lines closer than this are one point, mm.
const SAME: f64 = 1e-6;

/// Makes the job for `design`.
pub fn build(design: &Design, opts: &JobOptions) -> CutJob {
    let s = &design.settings;
    let objects: Vec<_> = design
        .objects
        .iter()
        .filter(|o| o.visible && o.cut)
        .filter(|o| opts.color.is_none_or(|c| o.color == c))
        .filter(|o| opts.only.as_ref().is_none_or(|ids| ids.contains(&o.id)))
        .collect();
    let mut lines: Vec<CutLine> = Vec::new();
    for o in &objects {
        for pl in o.path.flatten(crate::CUT_TOLERANCE_MM) {
            if pl.points.len() >= 2 {
                lines.push(CutLine {
                    points: pl.points,
                    closed: pl.closed,
                    kind: LineKind::Design,
                });
            }
        }
    }
    let Some(bbox) = BBox::from_points(lines.iter().flat_map(|l| l.points.iter().copied())) else {
        return CutJob::default();
    };
    if s.mirror {
        let cx = bbox.center().x;
        for l in &mut lines {
            for p in &mut l.points {
                p.x = 2.0 * cx - p.x;
            }
            // Keep the turn direction of the shapes.
            l.points.reverse();
        }
    }
    let mut all_box = bbox;
    if s.weed_box || s.weed_lines {
        let paths: Vec<_> = objects.iter().map(|o| &o.path).collect();
        let weed = weeding(&lines, &paths, bbox, s);
        if let Some(b) = BBox::from_points(weed.iter().flat_map(|l| l.points.iter().copied())) {
            all_box = all_box.union(b);
        }
        lines.extend(weed);
    }
    // Print and cut: the knife origin is the outer corner of the square
    // mark, so the cut follows the print. No tiles then.
    if let Some(m) = design.marks {
        let o = m.origin();
        let to = if m.rotated {
            Transform::scale(-1.0, -1.0).then(Transform::translate(o.x, o.y))
        } else {
            Transform::translate(-o.x, -o.y)
        };
        for l in &mut lines {
            for p in &mut l.points {
                *p = to.apply(*p);
            }
        }
        let mut lines = order(lines, s.inside_first);
        for l in &mut lines {
            if l.closed && s.overcut_mm > 0.0 {
                add_overcut(&mut l.points, s.overcut_mm);
            }
        }
        return CutJob {
            panels: vec![Panel {
                row: 0,
                col: 0,
                area: all_box,
                lines,
            }],
        };
    }
    // The feed edge at the bottom: the cut turned 180°, so the bottom right
    // of the media is the origin of the machine.
    if design.media.feed_bottom {
        let w = design.media.width_mm;
        let mut l = design.media.length_mm;
        if design.media.roll {
            // A roll starts below the lowest line.
            l = l.max(all_box.max.y + design.media.margin_mm);
        }
        let turn = Transform::scale(-1.0, -1.0).then(Transform::translate(w, l));
        for line in &mut lines {
            for p in &mut line.points {
                *p = turn.apply(*p);
            }
        }
        if let Some(b) = BBox::from_points(lines.iter().flat_map(|l| l.points.iter().copied())) {
            all_box = b;
        }
    }
    let tiles = tiles_of(all_box, s);
    let mut panels = Vec::new();
    for (row, col, area) in tiles {
        let mut tile_lines =
            if s.tiling.on && (all_box.width() > s.tiling.tile_w_mm || all_box.height() > s.tiling.tile_h_mm) {
                let clipped = clip_to(&lines, area);
                // A tile cuts at the media origin (top left of the cut area).
                let to = Transform::translate(
                    -area.min.x + design.media.margin_mm,
                    -area.min.y + design.media.margin_mm,
                );
                clipped
                    .into_iter()
                    .map(|mut l| {
                        for p in &mut l.points {
                            *p = to.apply(*p);
                        }
                        l
                    })
                    .collect()
            } else {
                lines.clone()
            };
        tile_lines = order(tile_lines, s.inside_first);
        for l in &mut tile_lines {
            if l.closed && s.overcut_mm > 0.0 {
                add_overcut(&mut l.points, s.overcut_mm);
            }
        }
        panels.push(Panel {
            row,
            col,
            area,
            lines: tile_lines,
        });
    }
    CutJob { panels }
}

impl CutJob {
    /// The length that the knife cuts, mm (one pass).
    pub fn cut_length(&self) -> f64 {
        self.panels
            .iter()
            .flat_map(|p| &p.lines)
            .map(|l| length(&l.points))
            .sum()
    }

    /// The length that the knife moves up, mm, from the origin.
    pub fn travel_length(&self) -> f64 {
        let mut total = 0.0;
        for p in &self.panels {
            let mut at = Point::ZERO;
            for l in &p.lines {
                if let (Some(a), Some(b)) = (l.points.first(), l.points.last()) {
                    total += at.distance(*a);
                    at = *b;
                }
            }
        }
        total
    }

    pub fn is_empty(&self) -> bool {
        self.panels.iter().all(|p| p.lines.is_empty())
    }

    /// About how long the cut takes, seconds, at `speed_cm_s` (a knife down
    /// moves at the speed, a knife up at twice the speed, and each line adds
    /// a lift and a drop of 0.15 s).
    pub fn seconds(&self, speed_cm_s: f64, passes: u32) -> f64 {
        let v = (speed_cm_s * 10.0).max(1.0);
        let lines: usize = self.panels.iter().map(|p| p.lines.len()).sum();
        f64::from(passes.max(1)) * (self.cut_length() / v + lines as f64 * 0.15) + self.travel_length() / (2.0 * v)
    }
}

impl Panel {
    /// The lines that the cutter gets: the knife-holder path (blade offset
    /// added) of each line, `passes` times.
    pub fn knife_lines(&self, s: &CutSettings) -> Vec<Vec<Point>> {
        let mut out = Vec::new();
        for l in &self.lines {
            let k = blade_offset(&l.points, s.blade_offset_mm, s.corner_angle_deg);
            for _ in 0..s.passes.max(1) {
                out.push(k.clone());
            }
        }
        out
    }
}

pub fn length(points: &[Point]) -> f64 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

// ---- Weeding ----

fn weeding(lines: &[CutLine], paths: &[&cut_geom::Path], bbox: BBox, s: &CutSettings) -> Vec<CutLine> {
    let m = s.weed_margin_mm.max(0.5);
    let boxr = bbox.expand(m);
    let mut out = Vec::new();
    if s.weed_lines {
        // The areas of the design (and a thin area round each open line).
        let mut areas: Vec<Region> = Vec::new();
        for p in paths {
            areas = region::union(&areas, &shaping::regions_of(p));
        }
        let open: Vec<Polyline> = lines
            .iter()
            .filter(|l| !l.closed && l.kind == LineKind::Design)
            .map(|l| Polyline {
                points: l.points.clone(),
                closed: false,
            })
            .collect();
        if !open.is_empty() {
            areas = region::union(&areas, &region::offset_lines(&open, 0.2, Join::Round));
        }
        if s.mirror {
            let cx = bbox.center().x;
            for r in &mut areas {
                for p in r.outer.iter_mut().chain(r.holes.iter_mut().flatten()) {
                    p.x = 2.0 * cx - p.x;
                }
            }
        }
        let keep_off = region::offset(&areas, (m / 2.0).min(1.5), Join::Round);
        let waste = region::difference(&[Region::new(rect_ring(boxr), Vec::new())], &keep_off);
        let mut cuts: Vec<Polyline> = Vec::new();
        // Vertical lines in the gaps between the shapes (between letters).
        let mut spans: Vec<(f64, f64)> = areas
            .iter()
            .filter_map(|r| BBox::from_points(r.outer.iter().copied()))
            .map(|b| (b.min.x, b.max.x))
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut reach = f64::NEG_INFINITY;
        for (x0, x1) in spans {
            if reach.is_finite() && x0 - reach > 1.0 {
                let x = (reach + x0) / 2.0;
                cuts.push(Polyline {
                    points: vec![Point::new(x, boxr.min.y), Point::new(x, boxr.max.y)],
                    closed: false,
                });
            }
            reach = reach.max(x1);
        }
        // One line across the middle.
        let y = boxr.center().y;
        cuts.push(Polyline {
            points: vec![Point::new(boxr.min.x, y), Point::new(boxr.max.x, y)],
            closed: false,
        });
        for pl in region::clip_lines(&waste, &cuts) {
            if length(&pl.points) > 0.5 {
                out.push(CutLine {
                    points: pl.points,
                    closed: false,
                    kind: LineKind::WeedLine,
                });
            }
        }
    }
    if s.weed_box {
        out.push(CutLine {
            points: rect_ring(boxr),
            closed: true,
            kind: LineKind::WeedBox,
        });
    }
    out
}

fn rect_ring(b: BBox) -> Vec<Point> {
    vec![b.min, Point::new(b.max.x, b.min.y), b.max, Point::new(b.min.x, b.max.y)]
}

// ---- Tiles ----

/// The tiles of the area `b`: row, column and area. One tile if tiling is
/// off or the area fits.
pub fn tiles_of(b: BBox, s: &CutSettings) -> Vec<(usize, usize, BBox)> {
    let t = &s.tiling;
    if !t.on || (b.width() <= t.tile_w_mm && b.height() <= t.tile_h_mm) {
        return vec![(0, 0, b)];
    }
    // A little larger, so no line lies on the edge of a tile.
    let b = b.expand(1.0);
    let overlap = t.overlap_mm.clamp(0.0, t.tile_w_mm.min(t.tile_h_mm) / 2.0);
    let count = |len: f64, tile: f64| {
        if len <= tile {
            1
        } else {
            ((len - overlap) / (tile - overlap)).ceil().max(1.0) as usize
        }
    };
    let (cols, rows) = (count(b.width(), t.tile_w_mm), count(b.height(), t.tile_h_mm));
    // Tiles of equal size, so the joins are where the user expects.
    let w = (b.width() + overlap * (cols as f64 - 1.0)) / cols as f64;
    let h = (b.height() + overlap * (rows as f64 - 1.0)) / rows as f64;
    let mut out = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let x = b.min.x + c as f64 * (w - overlap);
            let y = b.min.y + r as f64 * (h - overlap);
            out.push((r, c, BBox::new(Point::new(x, y), Point::new(x + w, y + h))));
        }
    }
    out
}

/// The parts of the lines in `area`. A closed line that is all in the area
/// stays closed.
fn clip_to(lines: &[CutLine], area: BBox) -> Vec<CutLine> {
    let tile = [Region::new(rect_ring(area), Vec::new())];
    let mut out = Vec::new();
    for l in lines {
        if l.points.iter().all(|p| area.contains(*p)) {
            out.push(l.clone());
            continue;
        }
        let pl = Polyline {
            points: l.points.clone(),
            closed: l.closed,
        };
        for part in region::clip_lines(&tile, &[pl]) {
            if part.points.len() >= 2 && length(&part.points) > 0.05 {
                out.push(CutLine {
                    points: part.points,
                    closed: false,
                    kind: l.kind,
                });
            }
        }
    }
    out
}

// ---- Order ----

/// Orders the lines: design lines before weeding lines and the weeding box
/// last; inner shapes before the shapes round them (if `inside_first`);
/// then each next line is the nearest one. A closed line starts at its
/// point nearest to the knife.
pub fn order(lines: Vec<CutLine>, inside_first: bool) -> Vec<CutLine> {
    let depth: Vec<usize> = lines
        .iter()
        .map(|l| {
            if !inside_first || l.kind != LineKind::Design {
                return 0;
            }
            let probe = l.points[0];
            lines
                .iter()
                .filter(|o| o.closed && o.kind == LineKind::Design && !std::ptr::eq(*o, l))
                .filter(|o| region::ring_contains(&o.points, probe) && contains_all(&o.points, &l.points))
                .count()
        })
        .collect();
    let group = |l: &CutLine, d: usize| -> (u8, std::cmp::Reverse<usize>) {
        let k = match l.kind {
            LineKind::Design => 0,
            LineKind::WeedLine => 1,
            LineKind::WeedBox => 2,
        };
        (k, std::cmp::Reverse(d))
    };
    let mut items: Vec<(CutLine, (u8, std::cmp::Reverse<usize>))> = lines
        .into_iter()
        .zip(depth)
        .map(|(l, d)| {
            let g = group(&l, d);
            (l, g)
        })
        .collect();
    items.sort_by_key(|a| a.1);
    let mut out = Vec::with_capacity(items.len());
    let mut at = Point::ZERO;
    let mut i = 0;
    while i < items.len() {
        let g = items[i].1;
        let mut j = i;
        while j < items.len() && items[j].1 == g {
            j += 1;
        }
        let mut pool: Vec<CutLine> = items[i..j].iter().map(|(l, _)| l.clone()).collect();
        while !pool.is_empty() {
            let (k, start, rev) = nearest(&pool, at);
            let mut l = pool.swap_remove(k);
            if l.closed {
                l.points.rotate_left(start);
            } else if rev {
                l.points.reverse();
            }
            at = if l.closed {
                l.points[0]
            } else {
                *l.points.last().unwrap_or(&at)
            };
            out.push(l);
        }
        i = j;
    }
    out
}

fn contains_all(ring: &[Point], pts: &[Point]) -> bool {
    pts.iter()
        .step_by((pts.len() / 8).max(1))
        .all(|p| region::ring_contains(ring, *p))
}

/// The line nearest to `at`: its index, the start point of a closed line,
/// and whether an open line is cut from its end.
fn nearest(pool: &[CutLine], at: Point) -> (usize, usize, bool) {
    let mut best = (0, 0, false);
    let mut best_d = f64::INFINITY;
    for (k, l) in pool.iter().enumerate() {
        if l.closed {
            for (s, p) in l.points.iter().enumerate() {
                let d = p.distance(at);
                if d < best_d {
                    best_d = d;
                    best = (k, s, false);
                }
            }
        } else {
            let (a, b) = (l.points[0], *l.points.last().unwrap_or(&l.points[0]));
            for (d, rev) in [(a.distance(at), false), (b.distance(at), true)] {
                if d < best_d {
                    best_d = d;
                    best = (k, 0, rev);
                }
            }
        }
    }
    best
}

// ---- Overcut and blade offset ----

/// Closes a ring and goes on along its start for `overcut` mm.
pub fn add_overcut(ring: &mut Vec<Point>, overcut: f64) {
    let Some(&first) = ring.first() else {
        return;
    };
    let start: Vec<Point> = ring.clone();
    ring.push(first);
    let mut left = overcut;
    for w in start
        .windows(2)
        .chain(std::iter::once([start[start.len() - 1], first].as_slice()))
    {
        let (a, b) = (w[0], w[1]);
        let len = a.distance(b);
        if len < SAME {
            continue;
        }
        if len >= left {
            ring.push(a.lerp(b, left / len));
            return;
        }
        ring.push(b);
        left -= len;
    }
}

/// The path of the knife holder for a drag knife whose tip is `offset` mm
/// behind its axis: the holder goes `offset` past each point along the
/// line, and turns round each corner sharper than `corner_deg` on an arc,
/// so the tip turns on the corner point. With no offset, the line itself.
pub fn blade_offset(points: &[Point], offset: f64, corner_deg: f64) -> Vec<Point> {
    let mut pts: Vec<Point> = Vec::with_capacity(points.len());
    for p in points {
        if pts.last().is_none_or(|q: &Point| q.distance(*p) > SAME) {
            pts.push(*p);
        }
    }
    if offset <= 0.0 || pts.len() < 2 {
        return pts;
    }
    let dirs: Vec<Point> = pts
        .windows(2)
        .map(|w| (w[1] - w[0]).normalized().unwrap_or(Point::new(1.0, 0.0)))
        .collect();
    let limit = corner_deg.to_radians();
    let mut out = vec![pts[0] + dirs[0] * offset];
    for i in 0..dirs.len() {
        let corner = pts[i + 1];
        out.push(corner + dirs[i] * offset);
        if let Some(&next) = dirs.get(i + 1) {
            let a0 = math::atan2(dirs[i].y, dirs[i].x);
            let turn = math::atan2(dirs[i].cross(next), dirs[i].dot(next));
            if turn.abs() > limit {
                let steps = ((turn.abs() / 10f64.to_radians()).ceil() as usize).max(2);
                for k in 1..=steps {
                    let a = a0 + turn * k as f64 / steps as f64;
                    out.push(corner + Point::new(math::cos(a), math::sin(a)) * offset);
                }
            } else {
                out.push(corner + next * offset);
            }
        }
    }
    out
}

/// A test cut at `at` (the top left, media mm): a square of 25.4 mm (1 in)
/// with a right triangle in it. Weed the triangle and the square: the knife depth
/// and the force are right if the vinyl comes off clean and the backing
/// paper is not cut through; the blade offset is right if the corners are
/// sharp.
pub fn test_cut(at: Point, s: &CutSettings) -> Panel {
    let sq = 25.4;
    let o = at;
    let square = vec![
        o,
        o + Point::new(sq, 0.0),
        o + Point::new(sq, sq),
        o + Point::new(0.0, sq),
    ];
    // A right triangle with its right angle at the top left: it shows if
    // the cutter turns or mirrors the design.
    let tri = vec![
        o + Point::new(5.0, 5.0),
        o + Point::new(sq - 5.0, 5.0),
        o + Point::new(5.0, sq - 5.0),
    ];
    let mut lines = Vec::new();
    for (points, closed) in [(tri, true), (square, true)] {
        let mut p = points;
        if closed && s.overcut_mm > 0.0 {
            add_overcut(&mut p, s.overcut_mm);
        }
        lines.push(CutLine {
            points: p,
            closed,
            kind: LineKind::Design,
        });
    }
    Panel {
        row: 0,
        col: 0,
        area: BBox::new(o, o + Point::new(sq, sq)),
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Object, ObjectKind};
    use cut_geom::Path;

    fn design_with(paths: &[Path]) -> Design {
        let mut d = Design::default();
        d.settings.overcut_mm = 0.0;
        for p in paths {
            d.add(Object {
                id: ObjectId(0),
                name: "x".into(),
                kind: ObjectKind::Shape,
                path: p.clone(),
                color: Rgb::BLACK,
                visible: true,
                locked: false,
                cut: true,
                print: false,
            });
        }
        d
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Path {
        Path::rect(BBox::new(Point::new(x0, y0), Point::new(x1, y1)))
    }

    #[test]
    fn holes_cut_before_their_shape() {
        let o = Path::joined([&rect(10.0, 10.0, 50.0, 50.0), &rect(20.0, 20.0, 30.0, 30.0)]);
        let job = build(&design_with(&[o]), &JobOptions::default());
        let lines = &job.panels[0].lines;
        assert_eq!(lines.len(), 2);
        let first = BBox::from_points(lines[0].points.iter().copied()).unwrap();
        assert!(first.width() < 11.0, "the hole first: {first:?}");
    }

    #[test]
    fn nearest_start_and_overcut() {
        let mut d = design_with(&[rect(100.0, 0.0, 110.0, 10.0), rect(0.0, 0.0, 10.0, 10.0)]);
        d.settings.overcut_mm = 2.0;
        let job = build(&d, &JobOptions::default());
        let l0 = &job.panels[0].lines[0];
        assert_eq!(l0.points[0], Point::new(0.0, 0.0), "nearest the origin first");
        // 4 corners, the start again, and 2 mm along the first side.
        assert_eq!(l0.points.len(), 6);
        assert!((length(&l0.points) - 42.0).abs() < 1e-9);
    }

    #[test]
    fn blade_offset_turns_round_corners() {
        let sq = [Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 10.0)];
        let k = blade_offset(&sq, 0.25, 10.0);
        assert_eq!(k[0], Point::new(0.25, 0.0));
        assert_eq!(k[1], Point::new(10.25, 0.0));
        assert!(k.len() > 4, "an arc at the corner");
        for p in &k[1..k.len() - 1] {
            assert!((p.distance(Point::new(10.0, 0.0)) - 0.25).abs() < 1e-9);
        }
        assert_eq!(*k.last().unwrap(), Point::new(10.0, 10.25));
        assert_eq!(blade_offset(&sq, 0.0, 10.0).len(), 3);
    }

    #[test]
    fn weed_box_and_lines() {
        let mut d = design_with(&[rect(0.0, 0.0, 10.0, 20.0), rect(20.0, 0.0, 30.0, 20.0)]);
        d.settings.weed_box = true;
        d.settings.weed_lines = true;
        let job = build(&d, &JobOptions::default());
        let lines = &job.panels[0].lines;
        assert_eq!(lines.last().unwrap().kind, LineKind::WeedBox);
        let weed: Vec<_> = lines.iter().filter(|l| l.kind == LineKind::WeedLine).collect();
        // A line between the two shapes, and the middle line in three parts.
        assert!(weed.len() >= 3, "{weed:?}");
        let has = |q: Point| weed.iter().any(|l| l.points.iter().any(|p| p.distance(q) < 1e-3));
        let x15 = has(Point::new(15.0, -3.0)) && has(Point::new(15.0, 23.0));
        assert!(x15, "a line in the gap: {weed:?}");
    }

    #[test]
    fn tiles_cover_a_large_design() {
        let mut d = design_with(&[rect(0.0, 0.0, 1500.0, 200.0)]);
        d.settings.tiling.on = true;
        d.settings.tiling.tile_w_mm = 600.0;
        d.settings.tiling.overlap_mm = 10.0;
        let job = build(&d, &JobOptions::default());
        assert_eq!(job.panels.len(), 3);
        let w = job.panels[0].area.width();
        assert!(w <= 600.0 + 1e-9);
        assert!((job.panels[1].area.min.x - job.panels[0].area.min.x - (w - 10.0)).abs() < 1e-9);
        for p in &job.panels {
            assert!(!p.lines.is_empty());
        }
    }

    #[test]
    fn print_and_cut_cuts_from_the_first_mark() {
        let mut d = design_with(&[rect(50.0, 40.0, 60.0, 50.0)]);
        d.marks = Some(crate::RegMarks::around(
            BBox::new(Point::new(50.0, 40.0), Point::new(60.0, 50.0)),
            5.0,
        ));
        let job = build(&d, &JobOptions::default());
        let b = BBox::from_points(job.panels[0].lines[0].points.iter().copied()).unwrap();
        // The marks are 10 mm out (5 margin + 5), so the shape starts at 10, 10.
        assert!((b.min.x - 10.0).abs() < 1e-9 && (b.min.y - 10.0).abs() < 1e-9, "{b:?}");
        assert_eq!(d.marks.unwrap().shapes().len(), 5);
    }

    #[test]
    fn feed_edge_at_the_bottom_turns_the_cut() {
        let mut d = design_with(&[rect(10.0, 10.0, 30.0, 20.0)]);
        d.media = crate::design::MEDIA_PRESETS[6].clone(); // 12 x 12 in mat
        let top = build(&d, &JobOptions::default());
        let b = BBox::from_points(top.panels[0].lines[0].points.iter().copied()).unwrap();
        assert!((b.min.x - 10.0).abs() < 1e-9 && (b.min.y - 10.0).abs() < 1e-9);
        d.media.feed_bottom = true;
        let bottom = build(&d, &JobOptions::default());
        let b = BBox::from_points(bottom.panels[0].lines[0].points.iter().copied()).unwrap();
        // 304.8 mm square: the shape is now 10 mm from the far corner.
        assert!((b.min.x - (304.8 - 30.0)).abs() < 1e-9, "{b:?}");
        assert!((b.min.y - (304.8 - 20.0)).abs() < 1e-9, "{b:?}");
        assert!((b.width() - 20.0).abs() < 1e-9, "turned, not mirrored");
        assert_eq!(d.media.origin(), d.media.cut_area().max);
        // A roll starts under the design.
        d.media = crate::design::MEDIA_PRESETS[2].clone();
        d.media.feed_bottom = true;
        d.objects[0].transform(&Transform::translate(0.0, 1500.0));
        let roll = build(&d, &JobOptions::default());
        let b = BBox::from_points(roll.panels[0].lines[0].points.iter().copied()).unwrap();
        assert!((b.min.y - d.media.margin_mm).abs() < 1e-9, "{b:?}");
    }

    #[test]
    fn rotated_marks_put_the_square_at_the_bottom_right() {
        let mut m = crate::RegMarks::around(BBox::new(Point::new(0.0, 0.0), Point::new(100.0, 50.0)), 0.0);
        m.rotated = true;
        let sq = m.shapes()[0];
        assert!((sq.max.x - m.rect.max.x).abs() < 1e-9 && (sq.max.y - m.rect.max.y).abs() < 1e-9);
        assert_eq!(m.origin(), m.rect.max);
        let mut d = design_with(&[rect(20.0, 10.0, 30.0, 20.0)]);
        d.marks = Some(m);
        let job = build(&d, &JobOptions::default());
        let b = BBox::from_points(job.panels[0].lines[0].points.iter().copied()).unwrap();
        // From the bottom right corner (105, 55): the shape is 75 to 85 across, 35 to 45 along.
        assert!((b.min.x - 75.0).abs() < 1e-9 && (b.min.y - 35.0).abs() < 1e-9, "{b:?}");
    }

    #[test]
    fn mirror_flips_and_colors_filter() {
        let mut d = design_with(&[rect(0.0, 0.0, 10.0, 10.0), rect(40.0, 0.0, 60.0, 10.0)]);
        d.objects[1].color = Rgb(200, 0, 0);
        let only_red = build(
            &d,
            &JobOptions {
                color: Some(Rgb(200, 0, 0)),
                only: None,
            },
        );
        assert_eq!(only_red.panels[0].lines.len(), 1);
        d.settings.mirror = true;
        let job = build(&d, &JobOptions::default());
        let b = BBox::from_points(job.panels[0].lines[0].points.iter().copied()).unwrap();
        assert!(b.width() > 15.0, "the wide shape is on the left after the mirror");
        assert!(job.seconds(20.0, 1) > 0.0);
    }
}
