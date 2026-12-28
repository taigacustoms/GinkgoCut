//! What the commands do: `AppState::can`, `is_on` and `run`.

use cut_geom::{BBox, Join, Path, Point, Transform};
use cut_model::{Object, ObjectId, ObjectKind, Rgb, TextSpec, design::PROJECT_EXT, shaping};
use eframe::egui;

use crate::ribbon::{Cmd, Flag};
use crate::state::{AppState, Pending, Tool};

impl AppState {
    pub fn can(&self, cmd: Cmd) -> bool {
        let sel = self.selection.len();
        let movable = !self.movable().is_empty();
        let shapes = self.selected().iter().filter(|o| !o.locked).count();
        match cmd {
            Cmd::Undo => self.doc.can_undo(),
            Cmd::Redo => self.doc.can_redo(),
            Cmd::Cut | Cmd::Duplicate | Cmd::Delete => movable,
            Cmd::Copy | Cmd::ZoomSelection | Cmd::SelectSameColor | Cmd::Lock => sel > 0,
            Cmd::Paste => !self.clipboard.is_empty(),
            Cmd::EditText => self.selected().len() == 1 && self.selected()[0].is_text(),
            Cmd::DeleteNode | Cmd::ToLine | Cmd::ToCurve => self.tool == Tool::Reshape && !self.nodes.is_empty(),
            Cmd::Simplify | Cmd::StepRepeat | Cmd::Names => sel > 0,
            Cmd::ClearGuides => !self.design().guides.is_empty(),
            Cmd::RemoveMarks => self.design().marks.is_some(),
            Cmd::AddMarks | Cmd::PrintPage | Cmd::JobSheet => !self.design().objects.is_empty(),
            Cmd::SaveToJob => self.part.is_some(),
            Cmd::TextToShape => self.selected().iter().any(|o| o.is_text()),
            Cmd::Weld | Cmd::Combine | Cmd::Subtract | Cmd::Intersect | Cmd::Exclude => shapes >= 2,
            Cmd::BreakApart => shapes >= 1,
            Cmd::Contour => sel > 0,
            Cmd::FlipH | Cmd::FlipV | Cmd::RotateLeft | Cmd::RotateRight => movable,
            Cmd::CenterOnMedia | Cmd::MoveToOrigin => movable,
            Cmd::AlignLeft
            | Cmd::AlignCenter
            | Cmd::AlignRight
            | Cmd::AlignTop
            | Cmd::AlignMiddle
            | Cmd::AlignBottom => movable && sel >= 2,
            Cmd::ToFront | Cmd::ToBack | Cmd::Forward | Cmd::Backward => sel > 0,
            Cmd::Unlock => self.design().objects.iter().any(|o| o.locked),
            Cmd::Nest | Cmd::ExportSvg | Cmd::ExportCricut | Cmd::ExportDxf | Cmd::SaveCutFile => {
                !self.design().objects.is_empty()
            }
            Cmd::SelectAll | Cmd::SelectInvert => !self.design().objects.is_empty(),
            Cmd::SelectNone => sel > 0,
            _ => true,
        }
    }

    pub fn is_on(&self, cmd: Cmd) -> bool {
        let s = &self.design().settings;
        match cmd {
            Cmd::Tool(t) => self.tool == t,
            Cmd::Toggle(f) => match f {
                Flag::Grid => self.settings.show_grid,
                Flag::Snap => self.settings.snap_to_grid,
                Flag::CutPreview => self.show_cut_preview,
                Flag::Properties => self.settings.show_properties,
                Flag::Layers => self.settings.show_layers,
                Flag::DarkMode => self.settings.dark_mode,
                Flag::WeedBox => s.weed_box,
                Flag::WeedLines => s.weed_lines,
                Flag::Mirror => s.mirror,
                Flag::InsideFirst => s.inside_first,
                Flag::Tiling => s.tiling.on,
                Flag::Rulers => self.settings.show_rulers,
                Flag::SnapGuides => self.settings.snap_guides,
            },
            Cmd::Materials => self.windows.materials,
            Cmd::Simplify => self.windows.simplify,
            Cmd::StepRepeat => self.windows.step_repeat,
            Cmd::Names => self.windows.names,
            Cmd::TracePicture => self.windows.trace,
            Cmd::JobInfo => self.windows.job_info,
            Cmd::Quote => self.windows.quote,
            Cmd::CutWindow => self.windows.cut,
            Cmd::Media => self.windows.media,
            Cmd::CutterSetup => self.windows.cutter,
            Cmd::Contour => self.windows.contour,
            Cmd::Help => self.windows.help,
            _ => false,
        }
    }

    pub fn run(&mut self, cmd: Cmd, ctx: &egui::Context) {
        if !self.can(cmd) {
            return;
        }
        match cmd {
            Cmd::New => self.open_new_design(),
            Cmd::Open => self.request(Pending::Open(None)),
            Cmd::Save => self.save(false),
            Cmd::SaveAs => self.save(true),
            Cmd::Undo => {
                let name = self.doc.undo_name().unwrap_or_default().to_string();
                self.doc.undo();
                self.clean_selection();
                self.message = format!("Undo: {name}");
            }
            Cmd::Redo => {
                let name = self.doc.redo_name().unwrap_or_default().to_string();
                self.doc.redo();
                self.clean_selection();
                self.message = format!("Redo: {name}");
            }
            Cmd::ImportSvg => self.import_svg(None),
            Cmd::ExportSvg => self.export(ExportKind::Svg),
            Cmd::ExportCricut => self.export(ExportKind::Cricut),
            Cmd::ExportDxf => self.export(ExportKind::Dxf),
            Cmd::Tool(t) => {
                self.tool = t;
                self.pen.clear();
                self.nodes.clear();
                if t == Tool::Text {
                    self.message = "Click on the media where the text goes.".into();
                }
            }
            Cmd::EditText => self.open_text_editor(),
            Cmd::TracePicture => {
                if self.trace.image.is_none() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Pictures", &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"])
                        .pick_file()
                    {
                        crate::trace::open_picture(self, &p);
                    }
                } else {
                    self.windows.trace = !self.windows.trace;
                }
            }
            Cmd::DeleteNode => crate::reshape::delete_selected(self),
            Cmd::ToLine => crate::reshape::to_curve(self, false),
            Cmd::ToCurve => crate::reshape::to_curve(self, true),
            Cmd::Simplify => self.windows.simplify = !self.windows.simplify,
            Cmd::StepRepeat => self.windows.step_repeat = !self.windows.step_repeat,
            Cmd::Names => self.windows.names = !self.windows.names,
            Cmd::ClearGuides => self.doc.edit("Clear Guides", |d| d.guides.clear()),
            Cmd::Materials => self.windows.materials = !self.windows.materials,
            Cmd::AddMarks => crate::printcut::add_marks(self),
            Cmd::RemoveMarks => crate::printcut::remove_marks(self),
            Cmd::PrintPage => crate::printcut::print_page(self),
            Cmd::JobInfo => self.windows.job_info = !self.windows.job_info,
            Cmd::JobSheet => crate::jobsheet::save(self),
            Cmd::SaveToJob => self.save_to_job(),
            Cmd::Quote => self.windows.quote = !self.windows.quote,
            Cmd::Cut => {
                self.copy();
                self.delete();
            }
            Cmd::Copy => self.copy(),
            Cmd::Paste => self.paste(),
            Cmd::Duplicate => {
                self.copy();
                self.paste();
            }
            Cmd::Delete => self.delete(),
            Cmd::SelectAll => self.selection = self.design().objects.iter().map(|o| o.id).collect(),
            Cmd::SelectNone => self.selection.clear(),
            Cmd::SelectInvert => {
                let sel = self.selection.clone();
                self.selection = self
                    .design()
                    .objects
                    .iter()
                    .filter(|o| !sel.contains(&o.id))
                    .map(|o| o.id)
                    .collect();
            }
            Cmd::SelectSameColor => {
                let colors: Vec<Rgb> = self.selected().iter().map(|o| o.color).collect();
                self.selection = self
                    .design()
                    .objects
                    .iter()
                    .filter(|o| colors.contains(&o.color))
                    .map(|o| o.id)
                    .collect();
            }
            Cmd::Weld => self.shape_op("Weld", |paths| vec![shaping::weld(paths)]),
            Cmd::Combine => self.shape_op("Combine", |paths| vec![Path::joined(paths.iter().copied())]),
            Cmd::Subtract => self.shape_op("Subtract", |paths| {
                let (back, front) = paths.split_first().expect("two or more");
                vec![shaping::subtract(back, front)]
            }),
            Cmd::Intersect => self.shape_op("Intersect", |paths| vec![shaping::intersect(paths)]),
            Cmd::Exclude => self.shape_op("Exclude", |paths| vec![shaping::exclude(paths)]),
            Cmd::BreakApart => self.break_apart(),
            Cmd::TextToShape => {
                let ids = self.selection.clone();
                self.doc.edit("Text to Shape", |d| {
                    for o in d.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                        o.kind = ObjectKind::Shape;
                    }
                });
            }
            Cmd::Contour => self.windows.contour = !self.windows.contour,
            Cmd::FlipH => self.transform_about_center("Flip", |_| Transform::scale(-1.0, 1.0)),
            Cmd::FlipV => self.transform_about_center("Flip", |_| Transform::scale(1.0, -1.0)),
            Cmd::RotateLeft => self.transform_about_center("Rotate", |_| Transform::rotate_deg(-90.0)),
            Cmd::RotateRight => self.transform_about_center("Rotate", |_| Transform::rotate_deg(90.0)),
            Cmd::AlignLeft => self.align(|b, all| Point::new(all.min.x - b.min.x, 0.0)),
            Cmd::AlignCenter => self.align(|b, all| Point::new(all.center().x - b.center().x, 0.0)),
            Cmd::AlignRight => self.align(|b, all| Point::new(all.max.x - b.max.x, 0.0)),
            Cmd::AlignTop => self.align(|b, all| Point::new(0.0, all.min.y - b.min.y)),
            Cmd::AlignMiddle => self.align(|b, all| Point::new(0.0, all.center().y - b.center().y)),
            Cmd::AlignBottom => self.align(|b, all| Point::new(0.0, all.max.y - b.max.y)),
            Cmd::CenterOnMedia => {
                if let Some(b) = self.selection_bbox() {
                    let cx = self.design().media.width_mm / 2.0;
                    self.move_selection("Center", Point::new(cx - b.center().x, 0.0));
                }
            }
            Cmd::MoveToOrigin => {
                if let Some(b) = self.selection_bbox() {
                    let m = &self.design().media;
                    let by = if m.feed_bottom {
                        m.origin() - b.max
                    } else {
                        m.origin() - b.min
                    };
                    self.move_selection("To Origin", by);
                }
            }
            Cmd::ToFront | Cmd::ToBack | Cmd::Forward | Cmd::Backward => self.reorder(cmd),
            Cmd::Lock => {
                let ids = self.selection.clone();
                self.doc.edit("Lock", |d| {
                    for o in d.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                        o.locked = true;
                    }
                });
            }
            Cmd::Unlock => self.doc.edit("Unlock", |d| {
                for o in &mut d.objects {
                    o.locked = false;
                }
            }),
            Cmd::Nest => self.nest(),
            Cmd::ZoomIn => self.zoom_by(1.25),
            Cmd::ZoomOut => self.zoom_by(0.8),
            Cmd::ZoomFit => self.fit_requested = true,
            Cmd::ZoomSelection => self.zoom_to = self.selection_bbox().map(|b| b.expand(5.0)),
            Cmd::Toggle(f) => self.toggle(f),
            Cmd::Media => self.windows.media = !self.windows.media,
            Cmd::CutterSetup => self.windows.cutter = !self.windows.cutter,
            Cmd::CutWindow => {
                self.windows.cut = !self.windows.cut;
                self.refresh_cut_colors();
            }
            Cmd::TestCut => crate::cutwin::test_cut(self),
            Cmd::SaveCutFile => crate::cutwin::save_cut_file(self, None),
            Cmd::Help => self.windows.help = !self.windows.help,
            Cmd::About => self.windows.about = !self.windows.about,
            Cmd::Options => self.windows.options = !self.windows.options,
        }
        ctx.request_repaint();
    }

    fn toggle(&mut self, f: Flag) {
        let mut s = self.settings.clone();
        let edit = |st: &mut AppState, name: &str, g: fn(&mut cut_model::CutSettings)| {
            st.doc.edit(name, |d| g(&mut d.settings));
        };
        match f {
            Flag::Grid => s.show_grid = !s.show_grid,
            Flag::Snap => s.snap_to_grid = !s.snap_to_grid,
            Flag::Properties => s.show_properties = !s.show_properties,
            Flag::Layers => s.show_layers = !s.show_layers,
            Flag::DarkMode => s.dark_mode = !s.dark_mode,
            Flag::CutPreview => self.show_cut_preview = !self.show_cut_preview,
            Flag::WeedBox => edit(self, "Weed Box", |c| c.weed_box = !c.weed_box),
            Flag::WeedLines => edit(self, "Weed Lines", |c| c.weed_lines = !c.weed_lines),
            Flag::Mirror => edit(self, "Mirror", |c| c.mirror = !c.mirror),
            Flag::InsideFirst => edit(self, "Inside First", |c| c.inside_first = !c.inside_first),
            Flag::Tiling => edit(self, "Tiles", |c| c.tiling.on = !c.tiling.on),
            Flag::Rulers => s.show_rulers = !s.show_rulers,
            Flag::SnapGuides => s.snap_guides = !s.snap_guides,
        }
        if matches!(f, Flag::WeedBox | Flag::WeedLines | Flag::Mirror | Flag::Tiling) {
            self.show_cut_preview = true;
        }
        self.set_settings(s);
    }

    fn zoom_by(&mut self, k: f64) {
        if let Some(r) = self.canvas_rect {
            self.view.zoom_at(r, r.center(), k);
        }
    }

    /// Sets the color of the selection (and of new objects).
    pub fn set_color(&mut self, c: Rgb) {
        self.color = c;
        let ids = self.selection.clone();
        if !ids.is_empty() {
            self.doc.edit("Color", |d| {
                for o in d.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                    o.color = c;
                }
            });
        }
    }

    // ---- Objects ----

    /// Adds a shape in the current color and selects it.
    pub fn add_shape(&mut self, name: &str, path: Path) -> ObjectId {
        let color = self.color;
        let id = self.doc.edit(&format!("Add {name}"), |d| {
            let name = d.next_name(name);
            d.add(Object {
                id: ObjectId(0),
                name,
                kind: ObjectKind::Shape,
                path,
                color,
                visible: true,
                locked: false,
                cut: true,
                print: false,
            })
        });
        self.selection = vec![id];
        id
    }

    fn copy(&mut self) {
        self.clipboard = self.selected().into_iter().cloned().collect();
        self.message = format!("{} object(s) copied.", self.clipboard.len());
    }

    fn paste(&mut self) {
        let items = self.clipboard.clone();
        let step = Transform::translate(5.0, 5.0);
        let ids = self.doc.edit("Paste", |d| {
            items
                .into_iter()
                .map(|mut o| {
                    o.transform(&step);
                    d.add(o)
                })
                .collect::<Vec<_>>()
        });
        // The next paste goes a step further.
        for o in &mut self.clipboard {
            o.transform(&step);
        }
        self.selection = ids;
    }

    fn delete(&mut self) {
        let ids = self.movable();
        self.doc.edit("Delete", |d| d.remove(&ids));
        self.selection.retain(|id| !ids.contains(id));
    }

    /// Replaces the selected shapes (not locked, in design order) by the
    /// result of `op`, in the color of the first one.
    fn shape_op(&mut self, name: &str, op: impl FnOnce(&[&Path]) -> Vec<Path>) {
        let sel: Vec<Object> = self.selected().into_iter().filter(|o| !o.locked).cloned().collect();
        if sel.len() < 2 && name != "Break Apart" {
            return;
        }
        let paths: Vec<&Path> = sel.iter().map(|o| &o.path).collect();
        let results: Vec<Path> = op(&paths).into_iter().filter(|p| !p.is_empty()).collect();
        if results.is_empty() {
            self.message = format!("{name}: nothing is left.");
            return;
        }
        let first = sel[0].clone();
        let ids: Vec<ObjectId> = sel.iter().map(|o| o.id).collect();
        let new = self.doc.edit(name, |d| {
            let at = d.index_of(first.id).unwrap_or(d.objects.len());
            d.remove(&ids);
            let at = at.min(d.objects.len());
            let mut new = Vec::new();
            for (k, path) in results.into_iter().enumerate() {
                let id = d.new_id();
                d.objects.insert(
                    at + k,
                    Object {
                        id,
                        name: if k == 0 {
                            first.name.clone()
                        } else {
                            format!("{} {}", first.name, k + 1)
                        },
                        kind: ObjectKind::Shape,
                        path,
                        color: first.color,
                        visible: true,
                        locked: false,
                        cut: first.cut,
                        print: false,
                    },
                );
                new.push(id);
            }
            new
        });
        self.selection = new;
        self.message = format!("{name}: done.");
    }

    fn break_apart(&mut self) {
        let sel: Vec<Object> = self.selected().into_iter().filter(|o| !o.locked).cloned().collect();
        let new = self.doc.edit("Break Apart", |d| {
            let mut new = Vec::new();
            for o in &sel {
                let parts = shaping::break_apart(&o.path);
                if parts.len() < 2 {
                    new.push(o.id);
                    continue;
                }
                let at = d.index_of(o.id).unwrap_or(d.objects.len());
                d.remove(&[o.id]);
                for (k, path) in parts.into_iter().enumerate() {
                    let id = d.new_id();
                    d.objects.insert(
                        (at + k).min(d.objects.len()),
                        Object {
                            id,
                            name: format!("{} {}", o.name, k + 1),
                            kind: ObjectKind::Shape,
                            path,
                            ..o.clone()
                        },
                    );
                    new.push(id);
                }
            }
            new
        });
        self.selection = new;
    }

    /// Applies `t(center)` about the center of the selection.
    pub fn transform_about_center(&mut self, name: &str, t: impl Fn(Point) -> Transform) {
        let Some(b) = self.selection_bbox() else {
            return;
        };
        let c = b.center();
        let m = Transform::translate(-c.x, -c.y)
            .then(t(c))
            .then(Transform::translate(c.x, c.y));
        let ids = self.movable();
        self.doc.edit(name, |d| d.transform(&ids, &m));
    }

    pub fn move_selection(&mut self, name: &str, by: Point) {
        let ids = self.movable();
        self.doc
            .edit(name, |d| d.transform(&ids, &Transform::translate(by.x, by.y)));
    }

    fn align(&mut self, delta: impl Fn(BBox, BBox) -> Point) {
        let Some(all) = self.selection_bbox() else {
            return;
        };
        let ids = self.movable();
        self.doc.edit("Align", |d| {
            for id in &ids {
                if let Some(b) = d.get(*id).and_then(Object::bbox) {
                    let v = delta(b, all);
                    d.transform(&[*id], &Transform::translate(v.x, v.y));
                }
            }
        });
    }

    fn reorder(&mut self, cmd: Cmd) {
        if matches!(cmd, Cmd::Forward | Cmd::Backward) {
            self.step_order(cmd == Cmd::Forward);
            return;
        }
        let ids = self.selection.clone();
        self.doc.edit("Order", |d| {
            let (mut sel, mut rest): (Vec<Object>, Vec<Object>) =
                d.objects.drain(..).partition(|o| ids.contains(&o.id));
            if cmd == Cmd::ToFront {
                rest.append(&mut sel);
                d.objects = rest;
            } else {
                sel.append(&mut rest);
                d.objects = sel;
            }
        });
    }

    /// Moves each selected object one place to the front (or back).
    fn step_order(&mut self, forward: bool) {
        let ids = self.selection.clone();
        self.doc.edit("Order", |d| {
            let n = d.objects.len();
            if forward {
                for i in (0..n.saturating_sub(1)).rev() {
                    if ids.contains(&d.objects[i].id) && !ids.contains(&d.objects[i + 1].id) {
                        d.objects.swap(i, i + 1);
                    }
                }
            } else {
                for i in 1..n {
                    if ids.contains(&d.objects[i].id) && !ids.contains(&d.objects[i - 1].id) {
                        d.objects.swap(i, i - 1);
                    }
                }
            }
        });
    }

    /// Packs the selection (or all objects) in rows across the media, the
    /// tallest first, with a gap of 1/4 in.
    fn nest(&mut self) {
        let ids: Vec<ObjectId> = if self.selection.is_empty() {
            self.design()
                .objects
                .iter()
                .filter(|o| !o.locked)
                .map(|o| o.id)
                .collect()
        } else {
            self.movable()
        };
        let area = self.design().media.cut_area();
        let gap = 6.35;
        let mut items: Vec<(ObjectId, BBox)> = ids
            .iter()
            .filter_map(|id| self.design().get(*id).and_then(Object::bbox).map(|b| (*id, b)))
            .collect();
        items.sort_by(|a, b| b.1.height().total_cmp(&a.1.height()));
        let (mut x, mut y, mut row_h) = (area.min.x, area.min.y, 0.0f64);
        let mut moves = Vec::new();
        for (id, b) in items {
            if x > area.min.x && x + b.width() > area.max.x {
                x = area.min.x;
                y += row_h + gap;
                row_h = 0.0;
            }
            moves.push((id, Point::new(x - b.min.x, y - b.min.y)));
            x += b.width() + gap;
            row_h = row_h.max(b.height());
        }
        self.doc.edit("Nest", |d| {
            for (id, v) in moves {
                d.transform(&[id], &Transform::translate(v.x, v.y));
            }
        });
        let used = self.design().bbox(Some(&ids)).map_or(0.0, |b| b.max.y);
        self.message = format!("Nested. Vinyl used: {} long.", self.settings.units.fmt(used));
        self.fit_requested = true;
    }

    // ---- Lettering ----

    pub fn open_text_editor(&mut self) {
        if let Some(o) = self.selected().first()
            && let ObjectKind::Text(spec) = &o.kind
        {
            self.text = crate::state::TextDraft {
                text: spec.text.clone(),
                font: spec.font_file.clone(),
                face: spec.face,
                height_mm: spec.height_mm,
                spacing: spec.spacing,
                line_spacing: spec.line_spacing,
                align: spec.align,
                weld: spec.weld,
                arc_mm: spec.arc_mm,
                target: Some(o.id),
                at: Point::new(spec.placement.e, spec.placement.f),
            };
            self.text_inline = true;
            self.text_focus = true;
            self.text_ghost = None;
        }
        self.windows.text = true;
    }

    /// Starts a new text at `at`: the user types it in a box on the canvas.
    pub fn start_text_at(&mut self, at: Point) {
        self.text.at = at;
        self.text.target = None;
        self.text.text.clear();
        self.text_inline = true;
        self.text_focus = true;
        self.text_ghost = None;
        self.windows.text = true;
    }

    /// Ends the typing on the canvas. `keep`: make the text (one Undo
    /// step); otherwise the typing is thrown away. Empty text makes nothing.
    pub fn finish_text(&mut self, keep: bool) {
        if !self.text_inline {
            return;
        }
        self.text_inline = false;
        self.text_focus = false;
        self.text_ghost = None;
        if keep && !self.text.text.trim().is_empty() {
            self.apply_text();
        } else if let Some(o) = self.text.target.and_then(|id| self.design().get(id))
            && let ObjectKind::Text(spec) = &o.kind
        {
            // The draft shows the text as it is again.
            self.text.text = spec.text.clone();
        }
    }

    /// The outline of the text that is typed, where it will be (mm). It is
    /// made again only when the draft changes.
    pub fn text_ghost(&mut self) -> Option<Path> {
        if let Some((d, p)) = &self.text_ghost
            && *d == self.text
        {
            return p.clone();
        }
        let p = self.text_spec().ok().map(|(_, p)| p);
        self.text_ghost = Some((self.text.clone(), p.clone()));
        p
    }

    /// The spec of the draft text and its outline where it goes.
    fn text_spec(&mut self) -> Result<(TextSpec, Path), &'static str> {
        let t = self.text.clone();
        if t.font.is_empty() {
            return Err("Choose a font first.");
        }
        let placement = match t.target.and_then(|id| self.design().get(id)) {
            Some(Object {
                kind: ObjectKind::Text(old),
                ..
            }) => old.placement,
            _ => Transform::translate(t.at.x, t.at.y),
        };
        let spec = TextSpec {
            text: t.text.clone(),
            font_file: t.font.clone(),
            face: t.face,
            height_mm: t.height_mm,
            spacing: t.spacing,
            line_spacing: t.line_spacing,
            align: t.align,
            weld: t.weld,
            arc_mm: t.arc_mm,
            placement,
        };
        let outline = self.text_outline(&spec).ok_or("The font cannot be read.")?;
        let path = outline.transformed(&placement);
        Ok((spec, path))
    }

    /// The outline of a text, in layout coordinates (top left at 0, 0).
    pub fn text_outline(&mut self, spec: &TextSpec) -> Option<Path> {
        let data = self.font_data(&spec.font_file)?;
        let layout = cut_text::Layout {
            height_mm: spec.height_mm,
            spacing: spec.spacing,
            line_spacing: spec.line_spacing,
            align: spec.align,
        };
        let mut glyphs = cut_text::glyph_paths(&data, spec.face, &spec.text, &layout).ok()?;
        if spec.arc_mm != 0.0 {
            glyphs = cut_text::arc(&glyphs, spec.height_mm, spec.arc_mm);
        }
        Some(if spec.weld {
            shaping::weld(&glyphs.iter().collect::<Vec<_>>())
        } else {
            Path::joined(&glyphs)
        })
    }

    /// Makes the text of the Text window: a new object or a change of the
    /// target.
    pub fn apply_text(&mut self) {
        let t = self.text.clone();
        let (spec, path) = match self.text_spec() {
            Ok(v) => v,
            Err(m) => {
                self.message = m.into();
                return;
            }
        };
        let mut s = self.settings.clone();
        s.last_font = t.font.clone();
        self.set_settings(s);
        match t.target.filter(|id| self.design().get(*id).is_some()) {
            Some(id) => {
                self.doc.edit("Edit Text", |d| {
                    if let Some(o) = d.get_mut(id) {
                        o.kind = ObjectKind::Text(spec);
                        o.path = path;
                    }
                });
            }
            None => {
                let color = self.color;
                let name: String = t.text.lines().next().unwrap_or("Text").chars().take(24).collect();
                let id = self.doc.edit("Add Text", |d| {
                    d.add(Object {
                        id: ObjectId(0),
                        name,
                        kind: ObjectKind::Text(spec),
                        path,
                        color,
                        visible: true,
                        locked: false,
                        cut: true,
                        print: false,
                    })
                });
                self.selection = vec![id];
                self.text.target = Some(id);
                self.tool = Tool::Select;
            }
        }
    }

    // ---- Contour ----

    pub fn apply_contour(&mut self) {
        let c = self.contour.clone();
        let join = [Join::Miter, Join::Round, Join::Bevel][c.corners.min(2)];
        let paths: Vec<Path> = self.selected().iter().map(|o| o.path.clone()).collect();
        let all = Path::joined(&paths);
        // One outline round all: weld first, so the outline has no inner lines.
        let welded = shaping::weld(&paths.iter().collect::<Vec<_>>());
        let base = if welded.is_empty() { all } else { welded };
        let out = shaping::contour(&base, c.distance_mm, join, c.holes);
        if out.is_empty() {
            self.message = "Contour: the distance leaves nothing.".into();
            return;
        }
        let first = self.selection.first().copied();
        let color = c.color;
        let art = self.selection.clone();
        let print_and_cut = c.print_and_cut;
        let id = self.doc.edit("Contour", |d| {
            if print_and_cut {
                for o in d.objects.iter_mut().filter(|o| art.contains(&o.id)) {
                    o.print = true;
                    o.cut = false;
                }
            }
            let id = d.new_id();
            let at = first.and_then(|f| d.index_of(f)).unwrap_or(0);
            let name = d.next_name("Contour");
            d.objects.insert(
                at,
                Object {
                    id,
                    name,
                    kind: ObjectKind::Shape,
                    path: out,
                    color,
                    visible: true,
                    locked: false,
                    cut: true,
                    print: false,
                },
            );
            id
        });
        self.selection = vec![id];
        self.message = "Contour added behind the selection.".into();
    }

    // ---- Files ----

    /// Runs `p` now, or asks first if the design has unsaved changes.
    pub fn request(&mut self, p: Pending) {
        if self.doc.is_modified() && !self.design().objects.is_empty() {
            self.pending = Some(p);
        } else {
            self.do_pending(p);
        }
    }

    pub fn do_pending(&mut self, p: Pending) {
        match p {
            Pending::Create(draft) => {
                self.create_design(&draft);
            }
            Pending::Open(path) => self.open(path),
            Pending::Quit => self.close_now = true,
        }
    }

    pub fn open(&mut self, path: Option<std::path::PathBuf>) {
        let path = match path {
            Some(p) => p,
            None => match rfd::FileDialog::new()
                .add_filter("GinkgoCut design", &[PROJECT_EXT])
                .add_filter("Artwork", ARTWORK)
                .add_filter("Pictures to trace", PICTURES)
                .pick_file()
            {
                Some(p) => p,
                None => return,
            },
        };
        self.open_any(&path);
    }

    /// Opens a design, or imports artwork (from Open, the command line or a
    /// file dropped on the window).
    pub fn open_any(&mut self, path: &std::path::Path) {
        if let Some(folder) = crate::part::part_folder(path) {
            self.open_part(&folder);
            return;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if ARTWORK.contains(&ext.as_str()) {
            self.import_svg(Some(path.to_path_buf()));
            return;
        }
        if PICTURES.contains(&ext.as_str()) {
            crate::trace::open_picture(self, path);
            return;
        }
        match std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|s| cut_model::Design::from_json(&s))
        {
            Ok(d) => {
                self.doc = cut_model::Doc::new(d);
                self.file = Some(path.to_path_buf());
                self.part = crate::part::link_for_design(path);
                self.selection.clear();
                self.fit_requested = true;
                self.add_recent(path);
                self.refresh_texts();
                self.message = format!("Opened {}.", path.display());
            }
            Err(e) => self.message = format!("Cannot open {}: {e}", path.display()),
        }
    }

    /// Opens the New Design window with the last choices.
    pub fn open_new_design(&mut self) {
        // The machine of the last new design (by name), else the current one.
        let cutter = self
            .settings
            .cutters
            .iter()
            .position(|c| !self.settings.new_cutter.is_empty() && c.name == self.settings.new_cutter)
            .unwrap_or(self.settings.cutter)
            .min(self.settings.cutters.len().saturating_sub(1));
        let media = self
            .settings
            .new_media
            .clone()
            .unwrap_or_else(|| self.design().media.clone());
        self.new_draft = Some(crate::state::NewDraft {
            cutter,
            media,
            material: self.settings.default_material.clone(),
        });
        self.windows.new_design = true;
    }

    /// Makes the new design of the New Design window, and keeps the choices
    /// for the next one.
    pub fn create_design(&mut self, d: &crate::state::NewDraft) {
        let mut design = cut_model::Design::with_material(&d.material);
        design.media = d.media.clone();
        self.doc = cut_model::Doc::new(design);
        self.file = None;
        self.part = None;
        self.selection.clear();
        self.fit_requested = true;
        let mut s = self.settings.clone();
        s.cutter = d.cutter;
        s.new_cutter = s.cutters.get(d.cutter).map(|c| c.name.clone()).unwrap_or_default();
        s.new_media = Some(d.media.clone());
        s.default_material = d.material.clone();
        self.set_settings(s);
        self.windows.new_design = false;
        self.new_draft = None;
        let cutter = self.settings.cutter().name;
        self.message = format!("New design: {}, on {cutter}.", d.media.name);
    }

    /// Exports the Cricut Design Space file (the cut of a Cricut machine).
    pub fn export_cricut(&mut self) {
        self.export(ExportKind::Cricut);
    }

    /// Text objects whose font is missing keep their outline; nothing to do
    /// here yet, but a moved font folder could be fixed here later.
    fn refresh_texts(&mut self) {}

    fn add_recent(&mut self, path: &std::path::Path) {
        let mut s = self.settings.clone();
        s.recent.retain(|p| p != path);
        s.recent.insert(0, path.to_path_buf());
        s.recent.truncate(8);
        self.set_settings(s);
    }

    pub fn save(&mut self, ask: bool) {
        let path = match (&self.file, ask) {
            (Some(p), false) => p.clone(),
            _ => match rfd::FileDialog::new()
                .add_filter("GinkgoCut design", &[PROJECT_EXT])
                .set_file_name(format!("design.{PROJECT_EXT}"))
                .save_file()
            {
                Some(p) => p,
                None => return,
            },
        };
        match std::fs::write(&path, self.design().to_json()) {
            Ok(()) => {
                self.doc.mark_saved();
                self.file = Some(path.clone());
                self.add_recent(&path);
                self.message = format!("Saved {}.", path.display());
            }
            Err(e) => self.message = format!("Cannot save: {e}"),
        }
    }

    pub fn import_svg(&mut self, path: Option<std::path::PathBuf>) {
        let path = match path {
            Some(p) => p,
            None => match rfd::FileDialog::new()
                .add_filter("Artwork", ARTWORK)
                .add_filter("SVG", &["svg"])
                .add_filter("PDF and Illustrator", &["pdf", "ai"])
                .add_filter("DXF (CAD)", &["dxf"])
                .add_filter("PLT (HPGL cut files)", &["plt", "hpgl"])
                .add_filter("EMF and WMF", &["emf", "wmf"])
                .pick_file()
            {
                Some(p) => p,
                None => return,
            },
        };
        let data = match std::fs::read(&path) {
            Ok(d) => d,
            Err(e) => {
                self.message = format!("Cannot read {}: {e}", path.display());
                return;
            }
        };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let result = match ext.as_str() {
            "pdf" | "ai" => cut_formats::pdf::import_pdf(&data, false),
            "dxf" => cut_formats::dxf::import_dxf(&data),
            "plt" | "hpgl" => cut_formats::plt::import_plt(&data),
            "emf" => cut_formats::emf::import_emf(&data, false),
            "wmf" => cut_formats::wmf::import_wmf(&data, false),
            _ => cut_formats::svg_import::import_svg(&data),
        };
        match result {
            Ok(imp) if !imp.shapes.is_empty() => {
                // The artwork goes to the top left of the cut area.
                let b = imp
                    .shapes
                    .iter()
                    .filter_map(|s| cut_model::object::bbox_of(&s.path))
                    .reduce(BBox::union);
                let a = self.design().media.cut_area();
                let shift = b.map_or(Point::ZERO, |b| a.min - b.min);
                let to = Transform::translate(shift.x, shift.y);
                let base = path
                    .file_stem()
                    .map_or("Artwork".into(), |s| s.to_string_lossy().into_owned());
                let n = imp.shapes.len();
                let ids = self.doc.edit("Import Artwork", |d| {
                    imp.shapes
                        .into_iter()
                        .enumerate()
                        .map(|(k, s)| {
                            d.add(Object {
                                id: ObjectId(0),
                                name: s.name.unwrap_or_else(|| format!("{base} {}", k + 1)),
                                kind: ObjectKind::Shape,
                                path: s.path.transformed(&to),
                                color: s.color,
                                visible: true,
                                locked: false,
                                cut: true,
                                print: false,
                            })
                        })
                        .collect::<Vec<_>>()
                });
                self.selection = ids;
                self.fit_requested = true;
                self.message = if imp.warnings.is_empty() {
                    format!("Imported {n} shape(s) from {}.", path.display())
                } else {
                    format!("Imported {n} shape(s). {}", imp.warnings.join(" "))
                };
            }
            Ok(imp) => {
                self.message = format!("No shapes in the file. {}", imp.warnings.join(" "));
            }
            Err(e) => self.message = format!("Cannot import {}: {e}", path.display()),
        }
    }

    fn export(&mut self, kind: ExportKind) {
        use cut_formats::export::{ExportOptions, dxf, svg};
        let (filter, ext) = match kind {
            ExportKind::Dxf => ("DXF R12", "dxf"),
            _ => ("SVG", "svg"),
        };
        let name = self
            .file
            .as_ref()
            .and_then(|f| f.file_stem())
            .map_or("design".into(), |s| s.to_string_lossy().into_owned());
        let Some(path) = rfd::FileDialog::new()
            .add_filter(filter, &[ext])
            .set_file_name(format!("{name}.{ext}"))
            .save_file()
        else {
            return;
        };
        let opts = ExportOptions {
            fit_to_design: kind == ExportKind::Cricut,
            only_cut: kind != ExportKind::Svg,
        };
        let text = match kind {
            ExportKind::Dxf => dxf(self.design(), opts),
            _ => svg(self.design(), opts),
        };
        self.message = match std::fs::write(&path, text) {
            Ok(()) if kind == ExportKind::Cricut => format!(
                "Saved {}. In Cricut Design Space: Upload, then Insert; each color is a layer.",
                path.display()
            ),
            Ok(()) => format!("Saved {}.", path.display()),
            Err(e) => format!("Cannot save: {e}"),
        };
    }

    /// The colors of the Cut window: the colors of the design, all on, and
    /// the earlier choice kept.
    pub fn refresh_cut_colors(&mut self) {
        let old = std::mem::take(&mut self.cut_colors);
        self.cut_colors = self
            .design()
            .cut_colors()
            .into_iter()
            .map(|c| (c, old.iter().find(|(o, _)| *o == c).is_none_or(|(_, on)| *on)))
            .collect();
    }
}

/// The artwork files that Import Artwork reads.
pub const ARTWORK: &[&str] = &["svg", "pdf", "ai", "dxf", "plt", "hpgl", "emf", "wmf"];
/// The pictures that open in the Trace Picture window.
pub const PICTURES: &[&str] = &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExportKind {
    Svg,
    Cricut,
    Dxf,
}

// ---- Shapes of the tools ----

/// A regular polygon with `n` sides in the box (the first corner at the top).
pub fn polygon(b: BBox, n: u32) -> Path {
    let n = n.max(3);
    let c = b.center();
    let (rx, ry) = (b.width() / 2.0, b.height() / 2.0);
    let pts: Vec<Point> = (0..n)
        .map(|k| {
            let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * f64::from(k) / f64::from(n);
            Point::new(c.x + rx * a.cos(), c.y + ry * a.sin())
        })
        .collect();
    Path::polygon(&pts)
}

/// A star with `n` points in the box; `inner` is the inner radius as a part
/// of the outer radius.
pub fn star(b: BBox, n: u32, inner: f64) -> Path {
    let n = n.max(3);
    let c = b.center();
    let (rx, ry) = (b.width() / 2.0, b.height() / 2.0);
    let pts: Vec<Point> = (0..2 * n)
        .map(|k| {
            let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * f64::from(k) / f64::from(n);
            let r = if k % 2 == 0 { 1.0 } else { inner.clamp(0.05, 0.95) };
            Point::new(c.x + rx * r * a.cos(), c.y + ry * r * a.sin())
        })
        .collect();
    Path::polygon(&pts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_design_takes_the_machine_the_mat_and_the_vinyl() {
        let mut st = AppState::new(crate::settings::Settings::default());
        st.add_shape(
            "Old",
            cut_geom::Path::rect(BBox::new(Point::ZERO, Point::new(5.0, 5.0))),
        );
        st.doc.mark_saved();
        st.open_new_design();
        assert!(st.windows.new_design);
        let mut d = st.new_draft.clone().unwrap();
        d.cutter = st
            .settings
            .cutters
            .iter()
            .position(|c| c.language == cut_formats::Language::Cricut)
            .unwrap();
        d.media = cut_model::design::presets_for(true)[0].clone();
        d.material = "siser-easyweed".into();
        st.request(Pending::Create(d));
        assert!(st.design().objects.is_empty(), "a new design");
        assert_eq!(st.design().media.name, "12 × 12 in mat");
        assert!(st.design().media.mat);
        assert_eq!(st.design().material, "siser-easyweed");
        assert_eq!(st.settings.cutter().language, cut_formats::Language::Cricut);
        // The next new design starts with these choices.
        st.open_new_design();
        let again = st.new_draft.clone().unwrap();
        assert_eq!(again.media.name, "12 × 12 in mat");
        assert_eq!(again.material, "siser-easyweed");
        // With unsaved changes, Create asks first.
        st.add_shape(
            "New",
            cut_geom::Path::rect(BBox::new(Point::ZERO, Point::new(5.0, 5.0))),
        );
        st.request(Pending::Create(again));
        assert!(st.pending.is_some());
        assert_eq!(st.design().objects.len(), 1);
    }

    #[test]
    fn the_last_new_design_choices_stay_after_a_restart() {
        let mut st = AppState::new(crate::settings::Settings::default());
        st.open_new_design();
        let mut d = st.new_draft.clone().unwrap();
        // The generic cutter, a 36 in roll (not a preset), feed at the bottom.
        d.cutter = st
            .settings
            .cutters
            .iter()
            .position(|c| c.name.starts_with("Generic"))
            .unwrap();
        d.media = cut_model::design::presets_for(false)[0].clone();
        d.media.width_mm = 914.4;
        d.media.name = "36.000 in roll".into();
        d.media.feed_bottom = true;
        d.material = "oracal-751".into();
        st.request(Pending::Create(d));
        // The settings file, written and read again (a restart).
        let text = serde_json::to_string(&st.settings).unwrap();
        let mut again: crate::settings::Settings = serde_json::from_str(&text).unwrap();
        // A machine added to the top of the list does not change the choice.
        let mut extra = again.cutters[0].clone();
        extra.name = "Another cutter".into();
        again.cutters.insert(0, extra);
        let mut st2 = AppState::new(crate::settings::upgrade(again));
        // The design at the start has the size and the feed edge.
        assert!((st2.design().media.width_mm - 914.4).abs() < 1e-9);
        assert!(st2.design().media.feed_bottom);
        assert_eq!(st2.design().material, "oracal-751");
        // So does the New Design window.
        st2.open_new_design();
        let n = st2.new_draft.clone().unwrap();
        assert!((n.media.width_mm - 914.4).abs() < 1e-9);
        assert!(n.media.feed_bottom && n.media.roll);
        assert_eq!(n.media.name, "36.000 in roll");
        assert_eq!(n.material, "oracal-751");
        assert!(
            st2.settings.cutters[n.cutter].name.starts_with("Generic"),
            "found by name"
        );
        assert!(
            st2.settings.cutter().name.starts_with("Generic"),
            "the current machine too"
        );
    }

    #[test]
    fn text_window_makes_and_changes_a_text() {
        let font = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_default()).join("Fonts/arial.ttf");
        if !font.exists() {
            eprintln!("no Arial; test skipped");
            return;
        }
        let mut st = AppState::new(crate::settings::Settings::default());
        st.text.font = font.to_string_lossy().into_owned();
        st.text.text = "VINYL".into();
        st.text.height_mm = 40.0;
        st.text.at = Point::new(20.0, 30.0);
        st.apply_text();
        assert_eq!(st.design().objects.len(), 1, "{}", st.message);
        let b = st.selection_bbox().unwrap();
        assert!((b.min.y - 30.0).abs() < 0.5 && (b.height() - 40.0).abs() < 0.5, "{b:?}");
        // Move it, then change the text: it stays where it was moved.
        st.move_selection("Move", Point::new(100.0, 0.0));
        st.open_text_editor();
        st.text.text = "VINYL SIGNS".into();
        st.text.weld = true;
        st.apply_text();
        assert_eq!(st.design().objects.len(), 1);
        let b2 = st.selection_bbox().unwrap();
        assert!((b2.min.x - b.min.x - 100.0).abs() < 0.5, "{b2:?}");
        assert!(b2.width() > b.width() * 1.5);
        // It cuts: inner shapes (the counters of letters) first.
        let job = cut_model::job::build(st.design(), &Default::default());
        assert!(job.panels[0].lines.len() >= 10);
    }

    #[test]
    fn text_typed_on_the_canvas_is_one_undo_step() {
        let font = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_default()).join("Fonts/arial.ttf");
        if !font.exists() {
            eprintln!("no Arial; test skipped");
            return;
        }
        let mut st = AppState::new(crate::settings::Settings::default());
        st.text.font = font.to_string_lossy().into_owned();
        st.text.height_mm = 30.0;
        // A click with the Text tool opens an empty box; nothing is made yet.
        st.start_text_at(Point::new(10.0, 20.0));
        assert!(st.text_inline && st.text_focus && st.text.text.is_empty());
        for ch in "SIGN".chars() {
            st.text.text.push(ch);
            // The canvas shows the text in its font while it is typed.
            let g = st.text_ghost().unwrap().control_bbox().unwrap();
            assert!((g.min.x - 10.0).abs() < 3.0 && (g.min.y - 20.0).abs() < 0.5, "{g:?}");
        }
        assert!(
            st.design().objects.is_empty() && !st.doc.can_undo(),
            "typing changes no design"
        );
        st.finish_text(true);
        assert!(!st.text_inline && st.text_ghost.is_none());
        assert_eq!(st.design().objects.len(), 1);
        assert_eq!(st.doc.undo_name(), Some("Add Text"));
        // Change it: Escape throws the typing away, Enter keeps it.
        st.open_text_editor();
        assert!(st.text_inline && st.text.text == "SIGN");
        st.text.text = "OOPS".into();
        st.finish_text(false);
        assert_eq!(st.text.text, "SIGN", "the draft is the text again");
        assert_eq!(st.doc.undo_name(), Some("Add Text"), "no change");
        st.open_text_editor();
        st.text.text = "SIGNS
TOO"
        .into();
        st.finish_text(true);
        assert_eq!(st.design().objects.len(), 1);
        assert_eq!(st.doc.undo_name(), Some("Edit Text"));
        assert!(st.doc.undo());
        assert_eq!(st.doc.undo_name(), Some("Add Text"), "one step for the whole edit");
        // An empty box makes nothing.
        st.start_text_at(Point::new(50.0, 50.0));
        st.text.text = "  ".into();
        st.finish_text(true);
        assert_eq!(st.design().objects.len(), 1);
    }
}
