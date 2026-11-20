//! The canvas: the media, the objects, the selection, the tools and the
//! cut preview.

use cut_geom::{BBox, Path, Point, Transform};
use cut_model::{ObjectId, Rgb, job::LineKind};
use eframe::egui::{self, Color32, CursorIcon, Mesh, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};

use crate::state::{AppState, Drag, Tool, View};

pub fn color32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// Handles of the selection box, points.
const HANDLE: f32 = 7.0;
/// The rotate handle is this far above the box, points.
const ROTATE_GAP: f32 = 24.0;

/// Fills rings (even-odd) with `color` by horizontal screen lines, so any
/// shape with holes fills without a triangulation. From ShokujoDX
/// (`crates/emb-app/src/applique.rs`, `scanline_mesh`, commit 74552a4).
pub fn scanline_mesh(rings: &[Vec<Pos2>], color: Color32, clip: Rect) -> Mesh {
    let mut mesh = Mesh::default();
    let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
    for r in rings {
        for p in r {
            top = top.min(p.y);
            bottom = bottom.max(p.y);
        }
    }
    let (top, bottom) = (top.max(clip.top()), bottom.min(clip.bottom()));
    if top >= bottom {
        return mesh;
    }
    const STEP: f32 = 1.0;
    let mut y = top.floor();
    let mut xs: Vec<f32> = Vec::new();
    while y < bottom {
        let yc = y + STEP / 2.0;
        xs.clear();
        for r in rings {
            let n = r.len();
            for i in 0..n {
                let (a, b) = (r[i], r[(i + 1) % n]);
                if (a.y <= yc) != (b.y <= yc) {
                    xs.push(a.x + (yc - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.as_chunks::<2>().0 {
            let (x0, x1) = (pair[0].max(clip.left()), pair[1].min(clip.right()));
            if x1 > x0 {
                mesh.add_colored_rect(Rect::from_min_max(Pos2::new(x0, y), Pos2::new(x1, y + STEP)), color);
            }
        }
        y += STEP;
    }
    mesh
}

/// The 8 scale handles of a screen box: corners and sides, clockwise from
/// the top left.
fn handles(r: Rect) -> [Pos2; 8] {
    [
        r.left_top(),
        r.center_top(),
        r.right_top(),
        r.right_center(),
        r.right_bottom(),
        r.center_bottom(),
        r.left_bottom(),
        r.left_center(),
    ]
}

fn handle_point(b: BBox, i: usize) -> Point {
    let (x0, x1, y0, y1, cx, cy) = (b.min.x, b.max.x, b.min.y, b.max.y, b.center().x, b.center().y);
    [
        Point::new(x0, y0),
        Point::new(cx, y0),
        Point::new(x1, y0),
        Point::new(x1, cy),
        Point::new(x1, y1),
        Point::new(cx, y1),
        Point::new(x0, y1),
        Point::new(x0, cy),
    ][i]
}

fn screen_box(view: View, rect: Rect, b: BBox) -> Rect {
    Rect::from_two_pos(view.to_screen(rect, b.min), view.to_screen(rect, b.max))
}

/// The width of the rulers, points.
pub const RULER: f32 = 18.0;

fn snap(st: &AppState, p: Point) -> Point {
    let mut p = p;
    if st.settings.snap_to_grid {
        let g = st.settings.grid_mm.max(0.1) / 4.0;
        p = Point::new((p.x / g).round() * g, (p.y / g).round() * g);
    }
    if st.settings.snap_guides {
        let tol = 6.0 / st.view.scale();
        for g in &st.design().guides {
            if g.vertical && (p.x - g.pos).abs() < tol {
                p.x = g.pos;
            } else if !g.vertical && (p.y - g.pos).abs() < tol {
                p.y = g.pos;
            }
        }
    }
    p
}

/// The move `raw` of a box `b`, changed so an edge or the center of the
/// box lies on a guide or on an edge or the center of another object, if
/// one is within `tol` mm. Returns the move and the lines it snapped to.
fn snap_move(st: &AppState, b: BBox, raw: Point, tol: f64) -> (Point, Vec<cut_model::Guide>) {
    let d = st.design();
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    for g in &d.guides {
        if g.vertical {
            xs.push(g.pos);
        } else {
            ys.push(g.pos);
        }
    }
    for o in d.objects.iter().filter(|o| o.visible && !st.selection.contains(&o.id)) {
        if let Some(ob) = o.bbox() {
            xs.extend([ob.min.x, ob.center().x, ob.max.x]);
            ys.extend([ob.min.y, ob.center().y, ob.max.y]);
        }
    }
    let m = d.media.rect();
    xs.extend([m.min.x, m.center().x, m.max.x]);
    let best = |vals: [f64; 3], targets: &[f64]| -> Option<(f64, f64)> {
        let mut best: Option<(f64, f64)> = None;
        for v in vals {
            for t in targets {
                let diff = t - v;
                if diff.abs() < tol && best.is_none_or(|(b, _)| diff.abs() < b.abs()) {
                    best = Some((diff, *t));
                }
            }
        }
        best
    };
    let mut out = raw;
    let mut hints = Vec::new();
    let moved = BBox::new(b.min + raw, b.max + raw);
    if let Some((dx, x)) = best([moved.min.x, moved.center().x, moved.max.x], &xs) {
        out.x += dx;
        hints.push(cut_model::Guide { vertical: true, pos: x });
    }
    if let Some((dy, y)) = best([moved.min.y, moved.center().y, moved.max.y], &ys) {
        out.y += dy;
        hints.push(cut_model::Guide {
            vertical: false,
            pos: y,
        });
    }
    (out, hints)
}

/// The object under `p` (the front one): inside its area or near its line.
fn hit(st: &mut AppState, p: Point, tol: f64) -> Option<ObjectId> {
    let order: Vec<(ObjectId, bool)> = st.design().objects.iter().rev().map(|o| (o.id, o.visible)).collect();
    let shapes = st.shapes();
    for (id, visible) in order {
        if !visible {
            continue;
        }
        let Some(lines) = shapes.get(&id) else {
            continue;
        };
        let mut inside = false;
        for pl in lines {
            let n = pl.points.len();
            let segs = if pl.closed { n } else { n.saturating_sub(1) };
            for i in 0..segs {
                let (a, b) = (pl.points[i], pl.points[(i + 1) % n]);
                if p.distance_to_segment(a, b) <= tol {
                    return Some(id);
                }
                if pl.closed && (a.y <= p.y) != (b.y <= p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                    inside = !inside;
                }
            }
        }
        if inside {
            return Some(id);
        }
    }
    None
}

/// The path that a shape tool makes from a drag box.
fn tool_path(st: &AppState, tool: Tool, a: Point, b: Point, square: bool) -> Option<Path> {
    let mut b = b;
    if square {
        let d = (b.x - a.x).abs().max((b.y - a.y).abs());
        b = Point::new(a.x + d * (b.x - a.x).signum(), a.y + d * (b.y - a.y).signum());
    }
    let r = BBox::new(
        Point::new(a.x.min(b.x), a.y.min(b.y)),
        Point::new(a.x.max(b.x), a.y.max(b.y)),
    );
    if r.width() < 0.5 && r.height() < 0.5 {
        return None;
    }
    let s = &st.shapes;
    Some(match tool {
        Tool::Rect => Path::rect(r),
        Tool::RoundRect => Path::rounded_rect(r, s.corner_mm.min(r.width() / 2.0).min(r.height() / 2.0)),
        Tool::Ellipse => Path::ellipse(r.center(), r.width() / 2.0, r.height() / 2.0),
        Tool::Polygon => crate::actions::polygon(r, s.sides),
        Tool::Star => crate::actions::star(r, s.star_points, s.star_inner),
        _ => return None,
    })
}

fn tool_name(t: Tool) -> &'static str {
    match t {
        Tool::Rect => "Rectangle",
        Tool::RoundRect => "Rounded Rectangle",
        Tool::Ellipse => "Ellipse",
        Tool::Polygon => "Polygon",
        Tool::Star => "Star",
        _ => "Shape",
    }
}

/// Shows the canvas and handles its input.
pub fn show(ui: &mut egui::Ui, st: &mut AppState) {
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let response = crate::a11y::named(response, "Design canvas");
    let rect = response.rect;
    st.canvas_rect = Some(rect);
    let dark = ui.visuals().dark_mode;
    painter.rect_filled(
        rect,
        0.0,
        if dark {
            Color32::from_gray(38)
        } else {
            Color32::from_gray(214)
        },
    );

    if st.fit_requested {
        st.fit_requested = false;
        let b = st.fit_box();
        st.view.fit(rect, b);
    }
    if let Some(b) = st.zoom_to.take() {
        st.view.fit(rect, b);
    }

    // Wheel zooms about the pointer; middle or right drag pans (as in his
    // canvas); the Pan tool and Space + drag pan too.
    if let Some(pos) = response.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let mut factor = f64::from(pinch);
        if scroll != 0.0 {
            factor *= (f64::from(scroll) * 0.0015).exp();
        }
        if factor != 1.0 {
            st.view.zoom_at(rect, pos, factor);
        }
        st.cursor_mm = Some(st.view.to_mm(rect, pos));
    } else {
        st.cursor_mm = None;
    }
    if response.hovered() && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Middle)) {
        st.fit_requested = true;
    }
    st.space_down = ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().egui_wants_keyboard_input();
    let panning = st.tool == Tool::Pan || st.space_down;
    if response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary)
        || (panning && response.dragged_by(egui::PointerButton::Primary))
    {
        let d = response.drag_delta();
        let s = st.view.scale();
        st.view.center -= Point::new(f64::from(d.x) / s, f64::from(d.y) / s);
    }

    let guide = !panning && guide_input(ui, &response, st, rect);
    // A click on the canvas outside the text box ends the typing and keeps
    // the text (the box itself is above the canvas, so its clicks stay there).
    let typing_ends =
        st.text_inline && !panning && (response.clicked() || response.drag_started_by(egui::PointerButton::Primary));
    if typing_ends {
        st.finish_text(true);
    } else if !panning && !guide {
        match st.tool {
            Tool::Select => select_input(ui, &response, st, rect),
            Tool::Reshape => crate::reshape::input(ui, &response, st, rect),
            Tool::Pen => pen_input(ui, &response, st, rect),
            Tool::Text => {
                if response.clicked()
                    && let Some(p) = st.cursor_mm
                {
                    let at = snap(st, p);
                    st.start_text_at(at);
                }
            }
            Tool::Pan => {}
            t => shape_input(ui, &response, st, rect, t),
        }
    }
    if panning {
        ui.ctx().set_cursor_icon(if response.dragged() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });
    } else if matches!(st.tool, Tool::Text) && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    } else if !matches!(st.tool, Tool::Select) && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }

    response.context_menu(|ui| context_menu(ui, st));

    let painter = painter.with_clip_rect(rect);
    draw_media(&painter, st, rect, dark);
    draw_objects(&painter, st, rect);
    draw_marks(&painter, st, rect);
    if st.show_cut_preview {
        draw_cut_preview(&painter, st, rect);
    }
    if st.windows.simplify {
        draw_simplified(&painter, st, rect);
    }
    if st.tool == Tool::Reshape {
        crate::reshape::draw(&painter, st, rect);
    } else {
        draw_selection(&painter, st, rect);
    }
    draw_tool(&painter, ui, st, rect);
    draw_guides(&painter, st, rect);
    if st.settings.show_rulers {
        draw_rulers(&painter, st, rect, dark);
    }
    if st.text_inline {
        draw_text_ghost(&painter, st, rect);
        text_box(ui.ctx(), st, rect);
    }
}

/// The text that is typed, in its font, where it will be. The object that
/// is changed is hidden while it is typed (`draw_objects`).
fn draw_text_ghost(painter: &egui::Painter, st: &mut AppState, rect: Rect) {
    let Some(path) = st.text_ghost() else {
        return;
    };
    let color = st
        .text
        .target
        .and_then(|id| st.design().get(id))
        .map_or(st.color, |o| o.color);
    let view = st.view;
    let tol = (0.5 / view.scale()).max(0.01);
    let rings: Vec<Vec<Pos2>> = path
        .flatten(tol)
        .iter()
        .filter(|pl| pl.closed)
        .map(|pl| pl.points.iter().map(|p| view.to_screen(rect, *p)).collect())
        .collect();
    let fill = color32(color);
    painter.add(Shape::mesh(scanline_mesh(&rings, fill, rect)));
    for r in rings {
        painter.add(Shape::closed_line(r, Stroke::new(1.0, crate::app::ACCENT)));
    }
}

/// The screen point where the text box sits: just above the text (the top
/// left of its outline, or the point that was clicked for a new text).
pub fn text_box_anchor(st: &mut AppState, rect: Rect) -> Pos2 {
    let at = st
        .text_ghost()
        .and_then(|p| p.control_bbox())
        .map_or(st.text.at, |b| b.min);
    st.view.to_screen(rect, at) - vec2(0.0, 6.0)
}

/// The box where the text is typed, on the canvas at the text (as in
/// ShokujoDX). Enter keeps the text, Shift+Enter starts a new line, Escape
/// throws the typing away. The text changes in one Undo step.
fn text_box(ctx: &egui::Context, st: &mut AppState, rect: Rect) {
    let anchor = text_box_anchor(st, rect);
    let shown = egui::Area::new(egui::Id::new("canvas_text_box"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .constrain_to(rect)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    let r = ui.add(
                        egui::TextEdit::multiline(&mut st.text.text)
                            .id(egui::Id::new("canvas_text_edit"))
                            .desired_rows(1)
                            .desired_width(240.0)
                            .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter))
                            .hint_text("Type the text"),
                    );
                    ui.label(
                        egui::RichText::new("Enter: done   Shift+Enter: new line   Esc: cancel")
                            .weak()
                            .small(),
                    );
                    r
                })
                .inner
        });
    let r = shown.inner;
    if st.text_focus {
        st.text_focus = false;
        r.request_focus();
    }
    // Enter without Shift (the modifiers of the key event itself).
    let (enter, escape) = ctx.input(|i| {
        let enter = i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.shift
            )
        });
        (enter, i.key_pressed(egui::Key::Escape))
    });
    if (r.has_focus() || r.lost_focus()) && escape {
        st.finish_text(false);
    } else if r.has_focus() && enter {
        st.finish_text(true);
    }
}

/// Drags from the rulers make guides; a guide can be dragged, and a guide
/// dragged back onto a ruler goes. Returns `true` if a guide takes the drag.
fn guide_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, rect: Rect) -> bool {
    let in_top = |p: Pos2| p.y < rect.top() + RULER && p.x > rect.left() + RULER;
    let in_left = |p: Pos2| p.x < rect.left() + RULER && p.y > rect.top() + RULER;
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let p = st.view.to_mm(rect, origin);
        if st.settings.show_rulers && (in_top(origin) || in_left(origin)) {
            // From the top ruler: a horizontal guide; from the left: vertical.
            let g = cut_model::Guide {
                vertical: in_left(origin),
                pos: if in_left(origin) { p.x } else { p.y },
            };
            let index = st.design().guides.len();
            st.doc.edit_merged("Add Guide", "guide", |d| d.guides.push(g));
            st.drag = Drag::Guide { index };
            return true;
        }
        if st.tool == Tool::Select {
            let tol = 4.0 / st.view.scale();
            let near = st.design().guides.iter().position(|g| {
                if g.vertical {
                    (p.x - g.pos).abs() < tol
                } else {
                    (p.y - g.pos).abs() < tol
                }
            });
            if let Some(index) = near
                && hit(st, p, tol).is_none()
            {
                st.drag = Drag::Guide { index };
                return true;
            }
        }
    }
    let Drag::Guide { index } = st.drag else {
        return false;
    };
    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let p = st.view.to_mm(rect, pos);
        st.doc.edit_merged("Move Guide", "guide", |d| {
            if let Some(g) = d.guides.get_mut(index) {
                g.pos = if g.vertical { p.x } else { p.y };
            }
        });
        ui.ctx().set_cursor_icon(CursorIcon::Move);
    }
    if response.drag_stopped() {
        if let Some(pos) = response.interact_pointer_pos().or(ui.input(|i| i.pointer.latest_pos()))
            && (pos.x < rect.left() + RULER || pos.y < rect.top() + RULER)
        {
            st.doc.edit_merged("Remove Guide", "guide", |d| {
                if index < d.guides.len() {
                    d.guides.remove(index);
                }
            });
        }
        st.drag = Drag::None;
        st.doc.end_merge();
    }
    true
}

fn draw_guides(painter: &egui::Painter, st: &AppState, rect: Rect) {
    let c = Color32::from_rgb(40, 190, 230);
    for g in &st.design().guides {
        if g.vertical {
            let x = st.view.to_screen(rect, Point::new(g.pos, 0.0)).x;
            painter.vline(x, rect.y_range(), Stroke::new(1.0, c));
        } else {
            let y = st.view.to_screen(rect, Point::new(0.0, g.pos)).y;
            painter.hline(rect.x_range(), y, Stroke::new(1.0, c));
        }
    }
    // The lines that a move snapped to.
    for g in &st.snap_hint {
        let s = Stroke::new(1.0, Color32::from_rgb(230, 60, 200));
        if g.vertical {
            let x = st.view.to_screen(rect, Point::new(g.pos, 0.0)).x;
            painter.extend(Shape::dashed_line(
                &[pos2(x, rect.top()), pos2(x, rect.bottom())],
                s,
                4.0,
                3.0,
            ));
        } else {
            let y = st.view.to_screen(rect, Point::new(0.0, g.pos)).y;
            painter.extend(Shape::dashed_line(
                &[pos2(rect.left(), y), pos2(rect.right(), y)],
                s,
                4.0,
                3.0,
            ));
        }
    }
}

/// The step between ruler labels, in the units of the program, so labels
/// are 50 points or more apart.
fn ruler_step(px_per_unit: f64) -> f64 {
    const STEPS: [f64; 19] = [
        0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0,
        10000.0,
    ];
    STEPS
        .iter()
        .copied()
        .find(|s| s * px_per_unit >= 50.0)
        .unwrap_or(10000.0)
}

fn draw_rulers(painter: &egui::Painter, st: &AppState, rect: Rect, dark: bool) {
    let bg = if dark {
        Color32::from_gray(52)
    } else {
        Color32::from_gray(236)
    };
    let fg = if dark {
        Color32::from_gray(170)
    } else {
        Color32::from_gray(90)
    };
    let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + RULER));
    let left = Rect::from_min_max(rect.min, pos2(rect.left() + RULER, rect.bottom()));
    painter.rect_filled(top, 0.0, bg);
    painter.rect_filled(left, 0.0, bg);
    let u = st.settings.units;
    let px_per_unit = st.view.scale() / u.per_mm();
    let step = ruler_step(px_per_unit);
    let minor = step / if (step * px_per_unit) / 10.0 >= 5.0 { 10.0 } else { 5.0 };
    let font = egui::FontId::proportional(9.5);
    let label = |v: f64| {
        let s = format!("{:.2}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    // Top: X.
    let x0 = st.view.to_mm(rect, rect.left_top()).x * u.per_mm();
    let x1 = st.view.to_mm(rect, rect.right_top()).x * u.per_mm();
    let mut k = (x0 / minor).floor() as i64;
    while (k as f64) * minor <= x1 {
        let v = k as f64 * minor;
        let x = st.view.to_screen(rect, Point::new(v / u.per_mm(), 0.0)).x;
        let major = (v / step - (v / step).round()).abs() < 1e-6;
        let h = if major { RULER - 2.0 } else { 5.0 };
        if x > rect.left() + RULER {
            painter.vline(x, (top.bottom() - h)..=top.bottom(), Stroke::new(1.0, fg));
            if major {
                painter.text(
                    pos2(x + 2.0, top.top() + 1.0),
                    egui::Align2::LEFT_TOP,
                    label(v),
                    font.clone(),
                    fg,
                );
            }
        }
        k += 1;
    }
    // Left: Y.
    let y0 = st.view.to_mm(rect, rect.left_top()).y * u.per_mm();
    let y1 = st.view.to_mm(rect, rect.left_bottom()).y * u.per_mm();
    let mut k = (y0 / minor).floor() as i64;
    while (k as f64) * minor <= y1 {
        let v = k as f64 * minor;
        let y = st.view.to_screen(rect, Point::new(0.0, v / u.per_mm())).y;
        let major = (v / step - (v / step).round()).abs() < 1e-6;
        let w = if major { RULER - 2.0 } else { 5.0 };
        if y > rect.top() + RULER {
            painter.hline((left.right() - w)..=left.right(), y, Stroke::new(1.0, fg));
            if major {
                painter.text(
                    pos2(left.left() + 1.0, y + 1.0),
                    egui::Align2::LEFT_TOP,
                    label(v),
                    font.clone(),
                    fg,
                );
            }
        }
        k += 1;
    }
    // The pointer on the rulers.
    if let Some(p) = st.cursor_mm {
        let s = st.view.to_screen(rect, p);
        let c = crate::app::ACCENT;
        painter.vline(s.x, top.y_range(), Stroke::new(1.0, c));
        painter.hline(left.x_range(), s.y, Stroke::new(1.0, c));
    }
    painter.rect_filled(Rect::from_min_size(rect.min, vec2(RULER, RULER)), 0.0, bg);
    painter.text(
        rect.min + vec2(RULER / 2.0, RULER / 2.0),
        egui::Align2::CENTER_CENTER,
        u.suffix(),
        font,
        fg,
    );
}

fn draw_marks(painter: &egui::Painter, st: &AppState, rect: Rect) {
    let Some(m) = st.design().marks else {
        return;
    };
    for r in m.shapes() {
        let s = screen_box(st.view, rect, r);
        painter.rect_filled(s, 0.0, Color32::BLACK);
    }
    let r = screen_box(st.view, rect, m.rect);
    dashed_rect(
        painter,
        r,
        Stroke::new(0.8, Color32::from_rgba_unmultiplied(0, 0, 0, 90)),
    );
    painter.text(
        r.left_top() + vec2(0.0, -3.0),
        egui::Align2::LEFT_BOTTOM,
        "Print and cut: the cut starts at this corner",
        egui::FontId::proportional(10.0),
        Color32::from_gray(120),
    );
}

/// The result of the Simplify window on the selection, dashed.
fn draw_simplified(painter: &egui::Painter, st: &AppState, rect: Rect) {
    let s = crate::windows::simplify_settings(st);
    let stroke = Stroke::new(1.5, Color32::from_rgb(230, 60, 200));
    for o in st.selected() {
        let p = cut_geom::simplify::simplified(&o.path, &s);
        for pl in p.flatten(0.05) {
            let mut pts: Vec<Pos2> = pl.points.iter().map(|q| st.view.to_screen(rect, *q)).collect();
            if pl.closed
                && let Some(f) = pts.first().copied()
            {
                pts.push(f);
            }
            painter.extend(Shape::dashed_line(&pts, stroke, 5.0, 3.0));
        }
    }
}

fn context_menu(ui: &mut egui::Ui, st: &mut AppState) {
    use crate::ribbon::Cmd;
    let ctx = ui.ctx().clone();
    for cmd in [
        Cmd::Cut,
        Cmd::Copy,
        Cmd::Paste,
        Cmd::Duplicate,
        Cmd::Delete,
        Cmd::Weld,
        Cmd::Combine,
        Cmd::BreakApart,
        Cmd::Contour,
        Cmd::EditText,
        Cmd::ToFront,
        Cmd::ToBack,
        Cmd::ZoomFit,
    ] {
        let (icon, name, _) = cmd.meta();
        let b = egui::Button::new(format!("{icon}  {name}")).shortcut_text(cmd.keys().unwrap_or_default());
        if ui.add_enabled(st.can(cmd), b).clicked() {
            st.run(cmd, &ctx);
            ui.close();
        }
    }
}

// ---- Input ----

fn select_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, rect: Rect) {
    let mods = ui.input(|i| i.modifiers);
    let tol = 4.0 / st.view.scale();
    let sel_screen = st.selection_bbox().map(|b| screen_box(st.view, rect, b));
    // Which handle is under the pointer.
    let handle_at = |pos: Pos2| -> Option<usize> {
        let r = sel_screen?;
        let rot = pos2(r.center().x, r.top() - ROTATE_GAP);
        if rot.distance(pos) <= HANDLE + 2.0 {
            return Some(8);
        }
        handles(r).iter().position(|h| h.distance(pos) <= HANDLE + 2.0)
    };
    if let Some(pos) = response.hover_pos()
        && st.drag == Drag::None
    {
        match handle_at(pos) {
            Some(8) => ui.ctx().set_cursor_icon(CursorIcon::Alias),
            Some(0 | 4) => ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe),
            Some(2 | 6) => ui.ctx().set_cursor_icon(CursorIcon::ResizeNeSw),
            Some(1 | 5) => ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical),
            Some(3 | 7) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
            _ => {}
        }
    }

    if response.double_clicked()
        && let Some(p) = st.cursor_mm
        && let Some(id) = hit(st, p, tol)
    {
        st.selection = vec![id];
        if st.design().get(id).is_some_and(|o| o.is_text()) {
            st.open_text_editor();
        }
        return;
    }
    if response.clicked()
        && let Some(p) = st.cursor_mm
    {
        match hit(st, p, tol) {
            Some(id) if mods.shift || mods.ctrl => {
                if let Some(k) = st.selection.iter().position(|s| *s == id) {
                    st.selection.remove(k);
                } else {
                    st.selection.push(id);
                }
            }
            Some(id) => st.selection = vec![id],
            None if !(mods.shift || mods.ctrl) => st.selection.clear(),
            None => {}
        }
    }

    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let p = st.view.to_mm(rect, origin);
        if let (Some(h), Some(b)) = (handle_at(origin), st.selection_bbox()) {
            st.drag = if h == 8 {
                let c = b.center();
                Drag::Rotate {
                    center: c,
                    last: (p.y - c.y).atan2(p.x - c.x),
                }
            } else {
                Drag::Scale {
                    handle: h,
                    start: b,
                    anchor: handle_point(b, (h + 4) % 8),
                    applied: Transform::IDENTITY,
                }
            };
        } else if let Some(id) = hit(st, p, tol) {
            if !st.selection.contains(&id) {
                st.selection = if mods.shift {
                    [st.selection.clone(), vec![id]].concat()
                } else {
                    vec![id]
                };
            }
            if let Some(b) = st.selection_bbox() {
                st.drag = Drag::Move {
                    start: p,
                    start_box: b,
                    applied: Point::ZERO,
                };
            }
        } else {
            st.drag = Drag::Box { start: p, now: p };
        }
    }

    if response.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        let p = st.view.to_mm(rect, pos);
        let ids = st.movable();
        match st.drag.clone() {
            Drag::Move {
                start,
                start_box,
                applied,
            } => {
                let raw = p - start;
                // Alt turns the snap off for this move.
                let (to, hints) = if st.settings.snap_guides && !mods.alt {
                    snap_move(st, start_box, raw, 6.0 / st.view.scale())
                } else {
                    (raw, Vec::new())
                };
                st.snap_hint = hints;
                let d = to - applied;
                st.doc.edit_merged("Move", "drag", |des| {
                    des.transform(&ids, &Transform::translate(d.x, d.y))
                });
                st.drag = Drag::Move {
                    start,
                    start_box,
                    applied: to,
                };
            }
            Drag::Rotate { center, last } => {
                let mut a = (p.y - center.y).atan2(p.x - center.x);
                if mods.shift {
                    // Steps of 15° from the start.
                    let step = 15f64.to_radians();
                    a = last + ((a - last) / step).round() * step;
                }
                let deg = (a - last).to_degrees();
                if deg.abs() > 1e-9 {
                    let t = Transform::translate(-center.x, -center.y)
                        .then(Transform::rotate_deg(deg))
                        .then(Transform::translate(center.x, center.y));
                    st.doc.edit_merged("Rotate", "drag", |des| des.transform(&ids, &t));
                    st.drag = Drag::Rotate { center, last: a };
                }
            }
            Drag::Scale {
                handle,
                start,
                anchor,
                applied,
            } => {
                let corner = handle_point(start, handle);
                let w0 = corner.x - anchor.x;
                let h0 = corner.y - anchor.y;
                let mut sx = if handle % 4 == 1 || w0.abs() < 1e-9 {
                    1.0
                } else {
                    (p.x - anchor.x) / w0
                };
                let mut sy = if handle % 4 == 3 || h0.abs() < 1e-9 {
                    1.0
                } else {
                    (p.y - anchor.y) / h0
                };
                // Corners keep the proportions (Shift: free).
                if handle % 2 == 0 && !mods.shift {
                    let k = if sx.abs() > sy.abs() { sx } else { sy };
                    sx = k;
                    sy = k;
                }
                let fix = |v: f64| if v.abs() < 0.01 { 0.01f64.copysign(v) } else { v };
                let total = Transform::translate(-anchor.x, -anchor.y)
                    .then(Transform::scale(fix(sx), fix(sy)))
                    .then(Transform::translate(anchor.x, anchor.y));
                if let Some(undo) = applied.inverse() {
                    let delta = undo.then(total);
                    st.doc.edit_merged("Scale", "drag", |des| des.transform(&ids, &delta));
                    st.drag = Drag::Scale {
                        handle,
                        start,
                        anchor,
                        applied: total,
                    };
                }
            }
            Drag::Box { start, .. } => st.drag = Drag::Box { start, now: p },
            _ => {}
        }
    }

    if response.drag_stopped() {
        if let Drag::Box { start, now } = st.drag {
            let b = BBox::new(
                Point::new(start.x.min(now.x), start.y.min(now.y)),
                Point::new(start.x.max(now.x), start.y.max(now.y)),
            );
            let inside: Vec<ObjectId> = st
                .design()
                .objects
                .iter()
                .filter(|o| o.visible && o.bbox().is_some_and(|ob| b.contains_box(&ob)))
                .map(|o| o.id)
                .collect();
            if mods.shift {
                for id in inside {
                    if !st.selection.contains(&id) {
                        st.selection.push(id);
                    }
                }
            } else {
                st.selection = inside;
            }
        }
        st.drag = Drag::None;
        st.snap_hint.clear();
        st.doc.end_merge();
    }
}

fn shape_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, rect: Rect, tool: Tool) {
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let p = snap(st, st.view.to_mm(rect, origin));
        st.drag = Drag::Shape { start: p, now: p };
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && let (Some(pos), Drag::Shape { start, .. }) = (response.interact_pointer_pos(), st.drag.clone())
    {
        st.drag = Drag::Shape {
            start,
            now: snap(st, st.view.to_mm(rect, pos)),
        };
    }
    if response.drag_stopped() {
        if let Drag::Shape { start, now } = st.drag {
            let square = ui.input(|i| i.modifiers.shift);
            if let Some(path) = tool_path(st, tool, start, now, square) {
                st.add_shape(tool_name(tool), path);
                st.tool = Tool::Select;
            }
        }
        st.drag = Drag::None;
    }
}

fn pen_input(ui: &egui::Ui, response: &egui::Response, st: &mut AppState, rect: Rect) {
    let finish_open = response.double_clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter));
    if finish_open && st.pen.len() >= 2 {
        let mut pts = std::mem::take(&mut st.pen);
        // The double-click adds the last point twice.
        pts.dedup_by(|a, b| a.distance(*b) < 1e-6);
        if pts.len() >= 2 {
            let mut path = Path::new().move_to(pts[0]);
            for p in &pts[1..] {
                path = path.line_to(*p);
            }
            st.add_shape("Line", path);
        }
        return;
    }
    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let p = snap(st, st.view.to_mm(rect, pos));
        if let Some(first) = st.pen.first().copied()
            && st.pen.len() >= 3
            && st.view.to_screen(rect, first).distance(pos) < 8.0
        {
            let pts = std::mem::take(&mut st.pen);
            st.add_shape("Shape", Path::polygon(&pts));
            return;
        }
        st.pen.push(p);
    }
}

// ---- Drawing ----

fn draw_media(painter: &egui::Painter, st: &AppState, rect: Rect, dark: bool) {
    let view = st.view;
    let media = st.shown_media();
    let m = screen_box(view, rect, media);
    painter.rect_filled(m.translate(vec2(4.0, 4.0)), 0.0, Color32::from_black_alpha(70));
    painter.rect_filled(m, 0.0, color32(st.design().media.color));
    let edge = if dark {
        Color32::from_gray(140)
    } else {
        Color32::from_gray(110)
    };
    painter.rect_stroke(m, 0.0, Stroke::new(1.0, edge), egui::StrokeKind::Outside);
    if st.settings.show_grid {
        let g = st.settings.grid_mm.max(1.0);
        let px = g * view.scale();
        if px > 6.0 {
            let c = Color32::from_rgba_unmultiplied(80, 120, 200, 40);
            let mut x = media.min.x + g;
            while x < media.max.x {
                let sx = view.to_screen(rect, Point::new(x, 0.0)).x;
                painter.vline(sx, m.y_range(), Stroke::new(1.0, c));
                x += g;
            }
            let mut y = media.min.y + g;
            while y < media.max.y {
                let sy = view.to_screen(rect, Point::new(0.0, y)).y;
                painter.hline(m.x_range(), sy, Stroke::new(1.0, c));
                y += g;
            }
        }
    }
    // The cut area (inside the margins).
    let a = screen_box(view, rect, {
        let mut a = st.design().media.cut_area();
        a.max.y = a.max.y.max(media.max.y - st.design().media.margin_mm);
        a
    });
    dashed_rect(
        painter,
        a,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(200, 60, 60, 110)),
    );
    // The origin of the cutter.
    let o = view.to_screen(rect, st.design().media.origin());
    painter.circle_filled(o, 3.5, Color32::from_rgb(220, 60, 50));
    // The feed edge: the edge that goes into the cutter first.
    let bottom = st.design().media.feed_bottom;
    let y = if bottom { m.bottom() } else { m.top() };
    let feed = Color32::from_rgb(220, 60, 50);
    painter.hline(m.x_range(), y, Stroke::new(2.5, feed));
    let arrow = if bottom {
        egui_phosphor::regular::ARROW_DOWN
    } else {
        egui_phosphor::regular::ARROW_UP
    };
    // Beside the media, just inside the feed edge (clear of the ruler).
    let (ty, align) = if bottom {
        (y - 3.0, egui::Align2::LEFT_BOTTOM)
    } else {
        (y + 3.0, egui::Align2::LEFT_TOP)
    };
    painter.text(
        pos2(m.right() + 6.0, ty),
        align,
        format!("{arrow} feed edge (into the cutter)"),
        egui::FontId::proportional(11.0),
        feed,
    );
    if st.design().media.roll {
        let label = format!("{} roll", st.settings.units.fmt(st.design().media.width_mm));
        let (at, align) = if bottom {
            (m.left_bottom() + vec2(0.0, 4.0), egui::Align2::LEFT_TOP)
        } else {
            (m.left_top() + vec2(0.0, -4.0), egui::Align2::LEFT_BOTTOM)
        };
        painter.text(at, align, label, egui::FontId::proportional(11.0), edge);
    }
}

fn dashed_rect(painter: &egui::Painter, r: Rect, stroke: Stroke) {
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    painter.extend(Shape::dashed_line(&pts, stroke, 6.0, 4.0));
}

fn draw_objects(painter: &egui::Painter, st: &mut AppState, rect: Rect) {
    let view = st.view;
    let objs: Vec<(ObjectId, Rgb, bool, bool)> = st
        .design()
        .objects
        .iter()
        .filter(|o| o.visible && !(st.text_inline && st.text.target == Some(o.id)))
        .map(|o| (o.id, o.color, o.cut || o.print, st.selection.contains(&o.id)))
        .collect();
    let media_luma = st.design().media.color.luma();
    let shapes = st.shapes().clone();
    for (id, color, cut, _sel) in objs {
        let Some(lines) = shapes.get(&id) else {
            continue;
        };
        let fill = if cut {
            color32(color)
        } else {
            color32(color).gamma_multiply(0.35)
        };
        let rings: Vec<Vec<Pos2>> = lines
            .iter()
            .filter(|pl| pl.closed)
            .map(|pl| pl.points.iter().map(|p| view.to_screen(rect, *p)).collect())
            .collect();
        if !rings.is_empty() {
            painter.add(Shape::mesh(scanline_mesh(&rings, fill, rect)));
        }
        // An outline that shows on the media: light colors on light vinyl
        // get a gray edge.
        let edge = if (color.luma() - media_luma).abs() < 0.25 {
            Color32::from_gray(if media_luma > 0.5 { 120 } else { 160 })
        } else {
            fill
        };
        for pl in lines {
            let pts: Vec<Pos2> = pl.points.iter().map(|p| view.to_screen(rect, *p)).collect();
            let w = if pl.closed { 1.0 } else { 1.6 };
            if pl.closed {
                painter.add(Shape::closed_line(pts, Stroke::new(w, edge)));
            } else {
                painter.add(Shape::line(pts, Stroke::new(w, if cut { fill } else { edge })));
            }
        }
    }
}

fn arrow(painter: &egui::Painter, a: Pos2, b: Pos2, color: Color32) {
    let d = b - a;
    let len = d.length();
    if len < 18.0 {
        return;
    }
    let m = a + d * 0.5;
    let u = d / len;
    let n = vec2(-u.y, u.x);
    let tip = m + u * 4.0;
    painter.add(Shape::convex_polygon(
        vec![tip, m - u * 4.0 + n * 3.5, m - u * 4.0 - n * 3.5],
        color,
        Stroke::NONE,
    ));
}

fn draw_cut_preview(painter: &egui::Painter, st: &mut AppState, rect: Rect) {
    let view = st.view;
    let settings = st.design().settings.clone();
    let job = st.preview_job().clone();
    let Some(panel) = job.panels.first() else {
        return;
    };
    let n = panel.lines.len().max(1);
    let mut at = Point::ZERO;
    let travel = Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 120, 120, 160));
    for (k, l) in panel.lines.iter().enumerate() {
        let t = k as f32 / n as f32;
        let color = match l.kind {
            LineKind::Design => {
                // Light to dark in the cut order.
                let c0 = [120.0, 210.0, 255.0];
                let c1 = [20.0, 60.0, 200.0];
                let mix = |i: usize| (c0[i] + (c1[i] - c0[i]) * t) as u8;
                Color32::from_rgb(mix(0), mix(1), mix(2))
            }
            LineKind::WeedLine => Color32::from_rgb(240, 140, 30),
            LineKind::WeedBox => Color32::from_rgb(220, 60, 50),
        };
        let pts: Vec<Pos2> = l.points.iter().map(|p| view.to_screen(rect, *p)).collect();
        if let Some(first) = pts.first() {
            painter.extend(Shape::dashed_line(
                &[view.to_screen(rect, at), *first],
                travel,
                3.0,
                3.0,
            ));
            painter.circle_filled(*first, 2.5, color);
        }
        painter.add(Shape::line(pts.clone(), Stroke::new(1.8, color)));
        if let Some(w) = pts
            .windows(2)
            .max_by(|a, b| a[0].distance(a[1]).total_cmp(&b[0].distance(b[1])))
        {
            arrow(painter, w[0], w[1], color);
        }
        at = *l.points.last().unwrap_or(&at);
    }
    // The tiles, if the design is cut in tiles.
    if settings.tiling.on
        && let Some(b) = BBox::from_points(panel.lines.iter().flat_map(|l| l.points.iter().copied()))
    {
        let tiles = cut_model::job::tiles_of(b, &settings);
        if tiles.len() > 1 {
            for (r, c, area) in tiles {
                let s = screen_box(view, rect, area);
                painter.rect_stroke(
                    s,
                    0.0,
                    Stroke::new(1.5, Color32::from_rgb(160, 60, 200)),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    s.left_top() + vec2(4.0, 4.0),
                    egui::Align2::LEFT_TOP,
                    format!("Tile {}-{}", r + 1, c + 1),
                    egui::FontId::proportional(12.0),
                    Color32::from_rgb(160, 60, 200),
                );
            }
        }
    }
}

fn draw_selection(painter: &egui::Painter, st: &AppState, rect: Rect) {
    let Some(b) = st.selection_bbox() else {
        return;
    };
    let accent = crate::app::ACCENT;
    let r = screen_box(st.view, rect, b);
    dashed_rect(painter, r, Stroke::new(1.0, accent));
    let locked = st.movable().is_empty();
    if locked {
        painter.text(
            r.right_top() + vec2(4.0, 0.0),
            egui::Align2::LEFT_TOP,
            egui_phosphor::regular::LOCK,
            egui::FontId::proportional(14.0),
            accent,
        );
        return;
    }
    let rot = pos2(r.center().x, r.top() - ROTATE_GAP);
    painter.line_segment([r.center_top(), rot], Stroke::new(1.0, accent));
    painter.circle(rot, HANDLE / 2.0 + 1.0, Color32::WHITE, Stroke::new(1.5, accent));
    for h in handles(r) {
        let hr = Rect::from_center_size(h, vec2(HANDLE, HANDLE));
        painter.rect(
            hr,
            1.0,
            Color32::WHITE,
            Stroke::new(1.5, accent),
            egui::StrokeKind::Middle,
        );
    }
}

fn draw_tool(painter: &egui::Painter, ui: &egui::Ui, st: &AppState, rect: Rect) {
    let accent = crate::app::ACCENT;
    let stroke = Stroke::new(1.5, accent);
    match st.drag {
        Drag::Box { start, now } => {
            let r = Rect::from_two_pos(st.view.to_screen(rect, start), st.view.to_screen(rect, now));
            painter.rect(
                r,
                0.0,
                accent.gamma_multiply(0.08),
                Stroke::new(1.0, accent),
                egui::StrokeKind::Inside,
            );
        }
        Drag::Shape { start, now } => {
            let square = ui.input(|i| i.modifiers.shift);
            if let Some(path) = tool_path(st, st.tool, start, now, square) {
                for pl in path.flatten(0.1) {
                    let pts: Vec<Pos2> = pl.points.iter().map(|p| st.view.to_screen(rect, *p)).collect();
                    painter.add(Shape::closed_line(pts, stroke));
                }
                let u = st.settings.units;
                let (w, h) = ((now.x - start.x).abs(), (now.y - start.y).abs());
                painter.text(
                    st.view.to_screen(rect, now) + vec2(10.0, 10.0),
                    egui::Align2::LEFT_TOP,
                    format!("{} × {}", u.fmt(w), u.fmt(h)),
                    egui::FontId::proportional(12.0),
                    accent,
                );
            }
        }
        _ => {}
    }
    if st.tool == Tool::Pen && !st.pen.is_empty() {
        let mut pts: Vec<Pos2> = st.pen.iter().map(|p| st.view.to_screen(rect, *p)).collect();
        if let Some(c) = st.cursor_mm {
            pts.push(st.view.to_screen(rect, snap(st, c)));
        }
        painter.add(Shape::line(pts, stroke));
        if let Some(first) = st.pen.first() {
            painter.circle_stroke(st.view.to_screen(rect, *first), 5.0, stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, Rect, vec2};

    struct Run {
        ctx: egui::Context,
        st: AppState,
    }

    impl Run {
        fn new() -> Self {
            let mut st = AppState::new(crate::settings::Settings::default());
            st.fit_requested = false;
            st.view = View {
                center: Point::new(100.0, 100.0),
                zoom: 1.0,
            };
            Run {
                ctx: egui::Context::default(),
                st,
            }
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                events,
                ..Default::default()
            };
            let st = &mut self.st;
            let mut out = self.ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| show(ui, st));
            });
            out.textures_delta.clear();
        }

        fn screen(&self, p: Point) -> Pos2 {
            self.st.view.to_screen(self.st.canvas_rect.unwrap(), p)
        }

        /// A left drag from `a` to `b` (design mm), in a few frames.
        fn drag(&mut self, a: Point, b: Point, mods: Modifiers) {
            let (a, b) = (self.screen(a), self.screen(b));
            let button = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: mods,
            };
            self.frame(vec![Event::PointerMoved(a)]);
            self.frame(vec![button(a, true)]);
            for k in 1..=5 {
                self.frame(vec![Event::PointerMoved(a + (b - a) * (k as f32 / 5.0))]);
            }
            self.frame(vec![button(b, false)]);
            self.frame(vec![]);
        }
    }

    #[test]
    fn draw_move_and_box_select() {
        let mut r = Run::new();
        r.frame(vec![]);
        r.st.tool = Tool::Rect;
        r.drag(Point::new(50.0, 50.0), Point::new(90.0, 70.0), Modifiers::NONE);
        assert_eq!(r.st.design().objects.len(), 1, "a rectangle");
        assert_eq!(r.st.tool, Tool::Select);
        let b = r.st.selection_bbox().unwrap();
        assert!(
            (b.width() - 40.0).abs() < 0.5 && (b.height() - 20.0).abs() < 0.5,
            "{b:?}"
        );
        // Drag it by its middle: it moves, in one undo step.
        r.drag(Point::new(70.0, 60.0), Point::new(80.0, 80.0), Modifiers::NONE);
        let m = r.st.selection_bbox().unwrap();
        assert!(
            (m.min.x - (b.min.x + 10.0)).abs() < 0.5 && (m.min.y - (b.min.y + 20.0)).abs() < 0.5,
            "{m:?}"
        );
        r.st.doc.undo();
        assert_eq!(r.st.selection_bbox().unwrap(), b, "one undo step for the drag");
        // A box round it selects it again.
        r.st.selection.clear();
        r.drag(Point::new(20.0, 20.0), Point::new(150.0, 150.0), Modifiers::NONE);
        assert_eq!(r.st.selection.len(), 1);
    }

    #[test]
    fn corner_handle_scales_in_proportion() {
        let mut r = Run::new();
        r.frame(vec![]);
        r.st.add_shape(
            "Rectangle",
            Path::rect(BBox::new(Point::new(50.0, 50.0), Point::new(90.0, 70.0))),
        );
        r.frame(vec![]);
        // The bottom right handle, out by 20 mm to the right.
        r.drag(Point::new(90.0, 70.0), Point::new(110.0, 75.0), Modifiers::NONE);
        let b = r.st.selection_bbox().unwrap();
        assert!((b.width() - 60.0).abs() < 0.5, "{b:?}");
        assert!((b.height() - 30.0).abs() < 0.5, "the proportions stay: {b:?}");
        assert!(
            b.min.distance(Point::new(50.0, 50.0)) < 1e-9,
            "the opposite corner stays: {b:?}"
        );
    }

    #[test]
    fn pen_closes_on_its_first_point() {
        let mut r = Run::new();
        r.frame(vec![]);
        r.st.tool = Tool::Pen;
        let click = |r: &mut Run, p: Point| {
            let pos = r.screen(p);
            for pressed in [true, false] {
                r.frame(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            // Past the double-click time, so each click is one click.
            r.ctx.input_mut(|_| {});
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        for p in [
            Point::new(50.0, 50.0),
            Point::new(90.0, 50.0),
            Point::new(70.0, 80.0),
            Point::new(50.0, 50.0),
        ] {
            click(&mut r, p);
            r.frame(vec![Event::PointerMoved(Pos2::new(5.0, 5.0))]);
        }
        let objs = &r.st.design().objects;
        assert_eq!(objs.len(), 1, "pen points: {:?}", r.st.pen);
        assert!(objs[0].path.is_closed());
    }

    #[test]
    fn text_is_typed_in_a_box_on_the_canvas() {
        let font = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_default()).join("Fonts/arial.ttf");
        if !font.exists() {
            eprintln!("no Arial; test skipped");
            return;
        }
        let key = |k, shift: bool| Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: if shift { Modifiers::SHIFT } else { Modifiers::NONE },
        };
        let mut r = Run::new();
        r.st.text.font = font.to_string_lossy().into_owned();
        r.st.tool = Tool::Text;
        r.frame(vec![]);
        // A click with the Text tool opens the box at the point.
        let at = r.screen(Point::new(60.0, 80.0));
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        r.frame(vec![Event::PointerMoved(at)]);
        r.frame(vec![button(true)]);
        r.frame(vec![button(false)]);
        assert!(r.st.text_inline, "the click opens the box");
        assert!((r.st.text.at.x - 60.0).abs() < 1.0 && (r.st.text.at.y - 80.0).abs() < 1.0);
        r.frame(vec![]);
        // Shift+Enter is a new line; plain Enter keeps the text.
        r.frame(vec![Event::Text("AB".into())]);
        r.frame(vec![key(egui::Key::Enter, true)]);
        r.frame(vec![Event::Text("C".into())]);
        assert_eq!(
            r.st.text.text,
            "AB
C"
        );
        assert!(r.st.design().objects.is_empty());
        let cr = r.st.canvas_rect.unwrap();
        let box_at = text_box_anchor(&mut r.st, cr);
        assert!(
            (box_at.x - at.x).abs() < 4.0 && box_at.y < at.y,
            "the box is just above the text"
        );
        r.frame(vec![key(egui::Key::Enter, false)]);
        assert!(!r.st.text_inline);
        assert_eq!(r.st.design().objects.len(), 1);
        assert_eq!(r.st.doc.undo_name(), Some("Add Text"));
        // Double-click to change it; Escape throws the typing away.
        r.st.open_text_editor();
        r.frame(vec![]);
        r.frame(vec![Event::Text("X".into())]);
        assert_eq!(
            r.st.text.text,
            "AB
CX"
        );
        r.frame(vec![key(egui::Key::Escape, false)]);
        assert!(!r.st.text_inline);
        assert_eq!(
            r.st.text.text,
            "AB
C"
        );
        assert_eq!(r.st.doc.undo_name(), Some("Add Text"));
    }
}
