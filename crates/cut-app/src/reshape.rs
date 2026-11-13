//! The Reshape tool: the nodes (points) and curve handles of one shape.
//!
//! A node is a path command with an end point (`M`, `L` or `C`), named by
//! its index in the command list. Drag a node to move it (its handles go
//! with it), drag a handle to change a curve, double-click the line to add
//! a node, Delete removes the selected nodes. A text becomes a shape when
//! its nodes change.

use cut_geom::{Path, PathCmd, Point};
use cut_model::ObjectKind;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, vec2};

use crate::state::{AppState, Drag};

/// The end point of command `i`, if it has one.
pub fn anchor(path: &Path, i: usize) -> Option<Point> {
    match path.cmds.get(i)? {
        PathCmd::MoveTo(p) | PathCmd::LineTo(p) | PathCmd::CubicTo(_, _, p) => Some(*p),
        PathCmd::Close => None,
    }
}

/// The nodes of a path: the command index and the point.
pub fn nodes(path: &Path) -> Vec<(usize, Point)> {
    (0..path.cmds.len())
        .filter_map(|i| anchor(path, i).map(|p| (i, p)))
        .collect()
}

/// The index of the `MoveTo` that starts the subpath of command `i`, and
/// the index of the last node of that subpath.
fn subpath_of(path: &Path, i: usize) -> (usize, usize) {
    let start = (0..=i)
        .rev()
        .find(|&k| matches!(path.cmds[k], PathCmd::MoveTo(_)))
        .unwrap_or(0);
    let mut end = i;
    for (k, c) in path.cmds.iter().enumerate().skip(i + 1) {
        match c {
            PathCmd::MoveTo(_) | PathCmd::Close => break,
            _ => end = k,
        }
    }
    (start, end)
}

/// The curve handles shown for the nodes `sel`: the command, which control
/// point (0 or 1), the handle and the node it belongs to.
pub fn handles(path: &Path, sel: &[usize]) -> Vec<(usize, usize, Point, Point)> {
    let mut out = Vec::new();
    for &i in sel {
        let Some(a) = anchor(path, i) else {
            continue;
        };
        if let Some(PathCmd::CubicTo(_, c2, _)) = path.cmds.get(i) {
            out.push((i, 1, *c2, a));
        }
        if let Some(PathCmd::CubicTo(c1, _, _)) = path.cmds.get(i + 1) {
            out.push((i + 1, 0, *c1, a));
        }
    }
    out
}

/// The nodes at the same point as node `i` in a closed subpath (the start
/// and the end of an ellipse are one node).
fn twins(path: &Path, i: usize) -> Vec<usize> {
    let Some(p) = anchor(path, i) else {
        return vec![];
    };
    let (start, end) = subpath_of(path, i);
    let closed = matches!(path.cmds.get(end + 1), Some(PathCmd::Close));
    let mut v = vec![i];
    if closed {
        for k in [start, end] {
            if k != i && anchor(path, k).is_some_and(|q| q.distance(p) < 1e-9) {
                v.push(k);
            }
        }
    }
    v
}

/// Moves the nodes `sel` by `d`; their handles go with them.
pub fn move_nodes(path: &mut Path, sel: &[usize], d: Point) {
    let mut all: Vec<usize> = sel.iter().flat_map(|&i| twins(path, i)).collect();
    all.sort_unstable();
    all.dedup();
    for i in all {
        match &mut path.cmds[i] {
            PathCmd::MoveTo(p) | PathCmd::LineTo(p) => *p += d,
            PathCmd::CubicTo(_, c2, p) => {
                *c2 += d;
                *p += d;
            }
            PathCmd::Close => {}
        }
        if let Some(PathCmd::CubicTo(c1, _, _)) = path.cmds.get_mut(i + 1) {
            *c1 += d;
        }
    }
}

/// Moves control point `which` of the curve `cmd` by `d`.
pub fn move_handle(path: &mut Path, cmd: usize, which: usize, d: Point) {
    if let Some(PathCmd::CubicTo(c1, c2, _)) = path.cmds.get_mut(cmd) {
        if which == 0 {
            *c1 += d;
        } else {
            *c2 += d;
        }
    }
}

/// One subpath: its nodes and the segments between them.
struct Sub {
    pts: Vec<Point>,
    /// `segs[j]` goes from `pts[j]` to `pts[j + 1]`: `None` is a line,
    /// `Some((c1, c2))` a curve.
    segs: Vec<Option<(Point, Point)>>,
    /// The command index of each node.
    idx: Vec<usize>,
    closed: bool,
}

fn subs(path: &Path) -> Vec<Sub> {
    let mut out: Vec<Sub> = Vec::new();
    for (i, c) in path.cmds.iter().enumerate() {
        match *c {
            PathCmd::MoveTo(p) => out.push(Sub {
                pts: vec![p],
                segs: vec![],
                idx: vec![i],
                closed: false,
            }),
            PathCmd::LineTo(p) => {
                if let Some(s) = out.last_mut() {
                    s.pts.push(p);
                    s.segs.push(None);
                    s.idx.push(i);
                }
            }
            PathCmd::CubicTo(a, b, p) => {
                if let Some(s) = out.last_mut() {
                    s.pts.push(p);
                    s.segs.push(Some((a, b)));
                    s.idx.push(i);
                }
            }
            PathCmd::Close => {
                if let Some(s) = out.last_mut() {
                    s.closed = true;
                }
            }
        }
    }
    out
}

fn build(subs: &[Sub]) -> Path {
    let mut p = Path::new();
    for s in subs {
        if s.pts.len() < 2 {
            continue;
        }
        p = p.move_to(s.pts[0]);
        for (j, seg) in s.segs.iter().enumerate() {
            let to = s.pts[j + 1];
            p = match seg {
                None => p.line_to(to),
                Some((a, b)) => p.cubic_to(*a, *b, to),
            };
        }
        if s.closed {
            p = p.close();
        }
    }
    p
}

/// The path without the nodes `sel`. The segments on each side of a
/// removed node become one (a curve if one of them was a curve).
pub fn delete_nodes(path: &Path, sel: &[usize]) -> Path {
    let mut all = subs(path);
    for s in &mut all {
        for j in (0..s.pts.len()).rev() {
            if !sel.contains(&s.idx[j]) {
                continue;
            }
            let n = s.pts.len();
            if j == 0 {
                s.pts.remove(0);
                s.idx.remove(0);
                if !s.segs.is_empty() {
                    s.segs.remove(0);
                }
            } else if j == n - 1 {
                s.pts.pop();
                s.idx.pop();
                s.segs.pop();
            } else {
                let (a, b) = (s.segs[j - 1], s.segs[j]);
                let (p0, p2) = (s.pts[j - 1], s.pts[j + 1]);
                let merged = match (a, b) {
                    (None, None) => None,
                    _ => Some((
                        a.map_or(p0 + (p2 - p0) * (1.0 / 3.0), |x| x.0),
                        b.map_or(p0 + (p2 - p0) * (2.0 / 3.0), |x| x.1),
                    )),
                };
                s.pts.remove(j);
                s.idx.remove(j);
                s.segs.remove(j);
                s.segs[j - 1] = merged;
            }
        }
        if s.pts.len() < 3 {
            s.closed = false;
        }
    }
    build(&all)
}

fn cubic_at(p0: Point, c1: Point, c2: Point, p1: Point, t: f64) -> Point {
    let u = 1.0 - t;
    p0 * (u * u * u) + c1 * (3.0 * u * u * t) + c2 * (3.0 * u * t * t) + p1 * (t * t * t)
}

/// The path with a new node on its line at the point nearest to `at`, if a
/// line is within `tol` mm. Returns the new path and the index of the node.
pub fn insert_node(path: &Path, at: Point, tol: f64) -> Option<(Path, usize)> {
    let mut all = subs(path);
    let mut best: Option<(f64, usize, usize, f64)> = None; // distance, sub, segment, t
    for (si, s) in all.iter().enumerate() {
        let n = s.segs.len() + usize::from(s.closed && s.pts.len() > 2);
        for j in 0..n {
            let p0 = s.pts[j];
            let p1 = s.pts[(j + 1) % s.pts.len()];
            let seg = s.segs.get(j).copied().flatten();
            for k in 0..=64 {
                let t = f64::from(k) / 64.0;
                let q = match seg {
                    None => p0.lerp(p1, t),
                    Some((a, b)) => cubic_at(p0, a, b, p1, t),
                };
                let d = q.distance(at);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, si, j, t));
                }
            }
        }
    }
    let (d, si, j, t) = best?;
    if d > tol || t <= 0.0 || t >= 1.0 {
        return None;
    }
    let s = &mut all[si];
    let p0 = s.pts[j];
    if j == s.segs.len() {
        // The closing line of a closed subpath: a new last node.
        let p1 = s.pts[0];
        s.pts.push(p0.lerp(p1, t));
        s.segs.push(None);
    } else {
        let p1 = s.pts[j + 1];
        match s.segs[j] {
            None => {
                s.pts.insert(j + 1, p0.lerp(p1, t));
                s.segs.insert(j + 1, None);
            }
            Some((a, b)) => {
                // De Casteljau: the two halves of the curve at t.
                let ab = p0.lerp(a, t);
                let bc = a.lerp(b, t);
                let cd = b.lerp(p1, t);
                let abc = ab.lerp(bc, t);
                let bcd = bc.lerp(cd, t);
                let m = abc.lerp(bcd, t);
                s.segs[j] = Some((ab, abc));
                s.pts.insert(j + 1, m);
                s.segs.insert(j + 1, Some((bcd, cd)));
            }
        }
    }
    let new = build(&all);
    // The index of the new node: count the commands before it.
    let mut idx = 0;
    for s2 in &all[..si] {
        if s2.pts.len() >= 2 {
            idx += s2.pts.len() + usize::from(s2.closed);
        }
    }
    idx += j + 1;
    Some((new, idx))
}

/// The segments that end at the nodes `sel` become lines (`curve` false) or
/// curves.
pub fn set_curve(path: &mut Path, sel: &[usize], curve: bool) {
    for &i in sel {
        let prev = (0..i).rev().find_map(|k| anchor(path, k));
        match (path.cmds.get(i).copied(), prev) {
            (Some(PathCmd::CubicTo(_, _, p)), _) if !curve => path.cmds[i] = PathCmd::LineTo(p),
            (Some(PathCmd::LineTo(p)), Some(p0)) if curve => {
                path.cmds[i] = PathCmd::CubicTo(p0 + (p - p0) * (1.0 / 3.0), p0 + (p - p0) * (2.0 / 3.0), p);
            }
            _ => {}
        }
    }
}

// ---- The tool on the canvas ----

/// The object that the tool edits: the one selected object.
fn target(st: &AppState) -> Option<cut_model::ObjectId> {
    match st.selection.as_slice() {
        [id] => Some(*id),
        _ => None,
    }
}

/// Changes the path of the target in one undo step (a drag merges); a text
/// becomes a shape.
fn edit_path(st: &mut AppState, name: &str, merge: bool, f: impl FnOnce(&mut Path)) {
    let Some(id) = target(st) else {
        return;
    };
    let g = |d: &mut cut_model::Design| {
        if let Some(o) = d.get_mut(id) {
            f(&mut o.path);
            o.kind = ObjectKind::Shape;
        }
    };
    if merge {
        st.doc.edit_merged(name, "reshape", g);
    } else {
        st.doc.edit(name, g);
    }
}

pub fn input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, rect: Rect) {
    let view = st.view;
    let tol_px = 7.0;
    let mods = ui.input(|i| i.modifiers);
    let path = target(st).and_then(|id| st.design().get(id)).map(|o| o.path.clone());
    let node_at = |pos: Pos2, path: &Path| {
        nodes(path)
            .into_iter()
            .filter(|(_, p)| view.to_screen(rect, *p).distance(pos) <= tol_px)
            .min_by(|a, b| {
                view.to_screen(rect, a.1)
                    .distance(pos)
                    .total_cmp(&view.to_screen(rect, b.1).distance(pos))
            })
            .map(|(i, _)| i)
    };
    let handle_at = |pos: Pos2, path: &Path, sel: &[usize]| {
        handles(path, sel)
            .into_iter()
            .find(|(_, _, h, _)| view.to_screen(rect, *h).distance(pos) <= tol_px)
            .map(|(c, w, _, _)| (c, w))
    };
    if response.double_clicked()
        && let (Some(p), Some(path)) = (st.cursor_mm, &path)
    {
        let tol = tol_px as f64 / view.scale();
        if let Some((new, idx)) = insert_node(path, p, tol) {
            edit_path(st, "Add Node", false, |pp| *pp = new);
            st.nodes = vec![idx];
            return;
        }
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let p = view.to_mm(rect, origin);
        if let Some(path) = &path {
            if let Some((cmd, which)) = handle_at(origin, path, &st.nodes) {
                st.drag = Drag::Handle { cmd, which, last: p };
            } else if let Some(i) = node_at(origin, path) {
                if !st.nodes.contains(&i) {
                    if mods.shift {
                        st.nodes.push(i);
                    } else {
                        st.nodes = vec![i];
                    }
                }
                st.drag = Drag::Node { cmd: i, last: p };
            }
        }
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let p = view.to_mm(rect, pos);
        match st.drag.clone() {
            Drag::Node { cmd, last } => {
                let sel = st.nodes.clone();
                let d = p - last;
                edit_path(st, "Move Node", true, |pp| move_nodes(pp, &sel, d));
                st.drag = Drag::Node { cmd, last: p };
            }
            Drag::Handle { cmd, which, last } => {
                let d = p - last;
                edit_path(st, "Move Handle", true, |pp| move_handle(pp, cmd, which, d));
                st.drag = Drag::Handle { cmd, which, last: p };
            }
            _ => {}
        }
    }
    if response.drag_stopped() {
        st.drag = Drag::None;
        st.doc.end_merge();
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let on_node = path.as_ref().and_then(|p| node_at(pos, p));
        match on_node {
            Some(i) if mods.shift => {
                if let Some(k) = st.nodes.iter().position(|n| *n == i) {
                    st.nodes.remove(k);
                } else {
                    st.nodes.push(i);
                }
            }
            Some(i) => st.nodes = vec![i],
            None => {
                // Another object: edit it; the empty canvas: no nodes.
                st.nodes.clear();
                let p = view.to_mm(rect, pos);
                let hit = st
                    .design()
                    .objects
                    .iter()
                    .rev()
                    .find(|o| o.visible && o.bbox().is_some_and(|b| b.expand(1.0).contains(p)))
                    .map(|o| o.id);
                if let Some(id) = hit {
                    st.selection = vec![id];
                }
            }
        }
    }
}

/// Deletes the selected nodes (the Delete key with the Reshape tool).
pub fn delete_selected(st: &mut AppState) {
    let sel = std::mem::take(&mut st.nodes);
    if sel.is_empty() {
        return;
    }
    edit_path(st, "Delete Node", false, |pp| *pp = delete_nodes(pp, &sel));
}

pub fn to_curve(st: &mut AppState, curve: bool) {
    let sel = st.nodes.clone();
    edit_path(st, if curve { "To Curve" } else { "To Line" }, false, |pp| {
        set_curve(pp, &sel, curve)
    });
}

pub fn draw(painter: &egui::Painter, st: &AppState, rect: Rect) {
    let Some(o) = target(st).and_then(|id| st.design().get(id)) else {
        return;
    };
    let accent = crate::app::ACCENT;
    let view = st.view;
    for pl in o.path.flatten(0.05) {
        let pts: Vec<Pos2> = pl.points.iter().map(|p| view.to_screen(rect, *p)).collect();
        let s = Stroke::new(1.2, accent);
        if pl.closed {
            painter.add(egui::Shape::closed_line(pts, s));
        } else {
            painter.add(egui::Shape::line(pts, s));
        }
    }
    for (_, _, h, a) in handles(&o.path, &st.nodes) {
        let (hs, as_) = (view.to_screen(rect, h), view.to_screen(rect, a));
        painter.line_segment([as_, hs], Stroke::new(1.0, accent.gamma_multiply(0.8)));
        painter.circle(hs, 3.5, Color32::WHITE, Stroke::new(1.2, accent));
    }
    for (i, p) in nodes(&o.path) {
        let s = view.to_screen(rect, p);
        let r = Rect::from_center_size(s, vec2(7.0, 7.0));
        let on = st.nodes.contains(&i);
        painter.rect(
            r,
            0.0,
            if on { accent } else { Color32::WHITE },
            Stroke::new(1.2, accent),
            egui::StrokeKind::Middle,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::BBox;

    fn square() -> Path {
        Path::rect(BBox::new(Point::new(0.0, 0.0), Point::new(10.0, 10.0)))
    }

    #[test]
    fn move_delete_insert_and_curve() {
        let mut p = square();
        assert_eq!(nodes(&p).len(), 4);
        move_nodes(&mut p, &[2], Point::new(5.0, 5.0));
        assert_eq!(anchor(&p, 2), Some(Point::new(15.0, 15.0)));
        // Delete a corner: a triangle.
        let t = delete_nodes(&p, &[1]);
        assert_eq!(nodes(&t).len(), 3);
        assert!(t.is_closed());
        // A node in the middle of the top line.
        let (q, idx) = insert_node(&square(), Point::new(5.0, 0.1), 0.5).unwrap();
        assert_eq!(nodes(&q).len(), 5);
        assert_eq!(anchor(&q, idx), Some(Point::new(5.0, 0.0)));
        assert!(insert_node(&square(), Point::new(5.0, 5.0), 0.5).is_none(), "too far");
        // The line into node 1 becomes a curve and back.
        let mut c = square();
        set_curve(&mut c, &[1], true);
        assert!(matches!(c.cmds[1], PathCmd::CubicTo(..)));
        assert_eq!(handles(&c, &[1]).len(), 1);
        set_curve(&mut c, &[1], false);
        assert_eq!(c, square());
    }

    #[test]
    fn a_curve_splits_on_the_curve_and_an_ellipse_moves_as_one() {
        let e = Path::ellipse(Point::new(0.0, 0.0), 10.0, 10.0);
        let n = nodes(&e).len();
        let (q, idx) = insert_node(&e, Point::new(7.07, 7.07), 0.2).unwrap();
        assert_eq!(nodes(&q).len(), n + 1);
        assert!((anchor(&q, idx).unwrap().length() - 10.0).abs() < 0.05);
        // The start and the end of the circle are one node.
        let mut m = e.clone();
        move_nodes(&mut m, &[0], Point::new(1.0, 0.0));
        let last = nodes(&m).last().unwrap().1;
        assert_eq!(anchor(&m, 0), Some(last));
    }
}
