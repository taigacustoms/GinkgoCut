//! The panels: Properties and Layers (dock tabs), the property bar under
//! the ribbon, the vinyl color strip and the status bar.

use cut_geom::{Point, Transform};
use cut_model::{ObjectId, ObjectKind, Rgb};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;

use crate::settings::Units;
use crate::state::AppState;

/// A number field for a length in the units of the program. Returns the
/// new value in mm when the user changes it.
pub fn length_field(ui: &mut egui::Ui, u: Units, mm: f64, min_mm: f64) -> Option<f64> {
    let mut v = mm * u.per_mm();
    let r = ui.add(
        egui::DragValue::new(&mut v)
            .speed(u.step())
            .range(min_mm * u.per_mm()..=100_000.0)
            .max_decimals(u.decimals())
            .min_decimals(u.decimals().min(2))
            .suffix(format!(" {}", u.suffix()))
            .clamp_existing_to_range(false),
    );
    (r.changed()).then_some(v / u.per_mm())
}

/// The property bar: position, size and turn of the selection.
pub fn property_bar(ui: &mut egui::Ui, st: &mut AppState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let u = st.settings.units;
        egui::ComboBox::from_id_salt("units")
            .width(52.0)
            .selected_text(u.suffix())
            .show_ui(ui, |ui| {
                for v in Units::ALL {
                    if ui.selectable_label(v == u, v.suffix()).clicked() {
                        let mut s = st.settings.clone();
                        s.units = v;
                        st.set_settings(s);
                    }
                }
            });
        ui.separator();
        let Some(b) = st.selection_bbox() else {
            ui.label(RichText::new(tool_hint(st)).weak());
            return;
        };
        let enabled = !st.movable().is_empty();
        ui.add_enabled_ui(enabled, |ui| {
            ui.label("X");
            if let Some(x) = length_field(ui, u, b.min.x, -100_000.0) {
                st.move_selection("Move", Point::new(x - b.min.x, 0.0));
            }
            ui.label("Y");
            if let Some(y) = length_field(ui, u, b.min.y, -100_000.0) {
                st.move_selection("Move", Point::new(0.0, y - b.min.y));
            }
            ui.separator();
            let lock_id = egui::Id::new("lock_aspect");
            let mut lock = ui.data(|d| d.get_temp::<bool>(lock_id)).unwrap_or(true);
            ui.label("W");
            let w = length_field(ui, u, b.width(), 0.1);
            ui.label("H");
            let h = length_field(ui, u, b.height(), 0.1);
            let icon = if lock { ph::LOCK_SIMPLE } else { ph::LOCK_SIMPLE_OPEN };
            if ui
                .selectable_label(lock, icon)
                .on_hover_text("Keep the proportions when the size changes")
                .clicked()
            {
                lock = !lock;
                ui.data_mut(|d| d.insert_temp(lock_id, lock));
            }
            if w.is_some() || h.is_some() {
                let mut sx = w.map_or(1.0, |w| w / b.width().max(1e-9));
                let mut sy = h.map_or(1.0, |h| h / b.height().max(1e-9));
                if lock {
                    let k = if w.is_some() { sx } else { sy };
                    sx = k;
                    sy = k;
                }
                let a = b.min;
                let t = Transform::translate(-a.x, -a.y)
                    .then(Transform::scale(sx, sy))
                    .then(Transform::translate(a.x, a.y));
                let ids = st.movable();
                st.doc.edit_merged("Size", "size_field", |d| d.transform(&ids, &t));
            }
            ui.separator();
            let id = egui::Id::new("rotate_by");
            let mut deg = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(15.0);
            ui.label(ph::ARROW_CLOCKWISE);
            ui.add(
                egui::DragValue::new(&mut deg)
                    .range(-360.0..=360.0)
                    .suffix("°")
                    .speed(1.0),
            );
            ui.data_mut(|d| d.insert_temp(id, deg));
            if ui
                .button("Rotate")
                .on_hover_text("Turn the selection by this angle")
                .clicked()
            {
                st.transform_about_center("Rotate", |_| Transform::rotate_deg(deg));
            }
        });
        ui.separator();
        ui.label(RichText::new(format!("{} selected", st.selection.len())).weak());
    });
}

fn tool_hint(st: &AppState) -> String {
    use crate::state::Tool::*;
    match st.tool {
        Select => "Click an object to select it; drag a box to select more. Shift adds to the selection.".into(),
        Pan => "Drag to move the view.".into(),
        Rect | RoundRect | Ellipse | Polygon | Star => "Drag on the media to draw. Shift: equal width and height.".into(),
        Pen => "Click the corners. Click the first point to close the shape; double-click or Enter for an open line; Esc cancels."
            .into(),
        Text => "Click on the media where the text goes.".into(),
        Reshape => "Click a shape, then drag its nodes or handles. Double-click the line to add a node; Delete removes nodes."
            .into(),
    }
}

/// The Properties panel: the selected object, or the media and cut
/// settings when nothing is selected.
pub fn properties(ui: &mut egui::Ui, st: &mut AppState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        let sel: Vec<_> = st.selected().into_iter().cloned().collect();
        if sel.is_empty() {
            design_properties(ui, st);
            return;
        }
        if sel.len() > 1 {
            ui.heading(format!("{} objects", sel.len()));
        }
        let o = &sel[0];
        if sel.len() == 1 {
            let mut name = o.name.clone();
            ui.horizontal(|ui| {
                ui.label("Name");
                if ui.text_edit_singleline(&mut name).changed() {
                    let id = o.id;
                    st.doc.edit_merged("Rename", "rename", |d| {
                        if let Some(o) = d.get_mut(id) {
                            o.name = name.clone();
                        }
                    });
                }
            });
            let kind = match &o.kind {
                ObjectKind::Shape => "Shape",
                ObjectKind::Text(_) => "Text",
            };
            ui.label(RichText::new(kind).weak());
        }
        ui.separator();
        ui.label(RichText::new("Vinyl color").strong());
        ui.horizontal(|ui| {
            let mut c = [o.color.0, o.color.1, o.color.2];
            if ui.color_edit_button_srgb(&mut c).changed() {
                st.set_color(Rgb(c[0], c[1], c[2]));
            }
            ui.label(o.color.name());
            ui.label(RichText::new(o.color.hex()).weak().monospace());
        });
        let ids: Vec<ObjectId> = sel.iter().map(|o| o.id).collect();
        let mut cut = sel.iter().all(|o| o.cut);
        if ui
            .checkbox(&mut cut, "Cut this")
            .on_hover_text("Off: the object shows but does not cut (a guide, a mockup or printed art).")
            .changed()
        {
            st.doc.edit("Cut", |d| {
                for o in d.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                    o.cut = cut;
                }
            });
        }
        let mut print = sel.iter().all(|o| o.print);
        if ui
            .checkbox(&mut print, "Print this")
            .on_hover_text("Print and cut: the object is on the printed page (Cut > Print Page).")
            .changed()
        {
            st.doc.edit("Print", |d| {
                for o in d.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                    o.print = print;
                }
            });
        }
        if sel.len() == 1
            && let ObjectKind::Text(spec) = &o.kind
        {
            ui.separator();
            ui.label(RichText::new("Text").strong());
            ui.label(&spec.text);
            let font = std::path::Path::new(&spec.font_file)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            ui.label(RichText::new(font).weak());
            ui.label(format!("Letter height {}", st.settings.units.fmt(spec.height_mm)));
            if ui.button(format!("{}  Edit Text…", ph::TEXT_AA)).clicked() {
                st.open_text_editor();
            }
        }
        ui.separator();
        if let Some(b) = st.selection_bbox() {
            let u = st.settings.units;
            ui.label(format!("Size {} × {}", u.fmt(b.width()), u.fmt(b.height())));
        }
        let len: f64 = sel
            .iter()
            .flat_map(|o| o.path.flatten(cut_model::CUT_TOLERANCE_MM))
            .map(|pl| {
                let mut l = cut_model::job::length(&pl.points);
                if pl.closed && pl.points.len() > 1 {
                    l += pl.points[0].distance(*pl.points.last().unwrap_or(&pl.points[0]));
                }
                l
            })
            .sum();
        ui.label(format!("Cut length {}", st.settings.units.fmt(len)));
        let nodes: usize = sel.iter().map(|o| o.path.cmds.len()).sum();
        ui.label(RichText::new(format!("{nodes} nodes")).weak());
    });
}

fn design_properties(ui: &mut egui::Ui, st: &mut AppState) {
    let u = st.settings.units;
    ui.heading("Design");
    let d = st.design().clone();
    ui.label(format!("{} objects, {} colors", d.objects.len(), d.cut_colors().len()));
    if let Some(b) = d.bbox(None) {
        ui.label(format!("Size {} × {}", u.fmt(b.width()), u.fmt(b.height())));
    }
    ui.separator();
    ui.label(RichText::new("Media").strong());
    ui.label(&d.media.name);
    ui.label(format!(
        "{} wide{}",
        u.fmt(d.media.width_mm),
        if d.media.roll {
            " (roll)".to_string()
        } else {
            format!(", {} long", u.fmt(d.media.length_mm))
        }
    ));
    if ui.button(format!("{}  Media…", ph::ROWS)).clicked() {
        st.windows.media = true;
    }
    ui.separator();
    ui.label(RichText::new("Cut settings").strong());
    // With a material, the blade, force, speed, overcut and passes come from
    // the material (or the settings saved for it on this machine).
    let from_material = crate::cutwin::preset_for(st, None);
    if let Some((m, p, saved)) = &from_material {
        let fam = crate::settings::family(st.settings.cutter().language);
        ui.label(m.label());
        ui.label(RichText::new(p.summary(fam)).small().weak());
        ui.label(
            RichText::new(format!(
                "Blade offset {} mm, overcut {} mm{}",
                p.blade_offset_mm,
                p.overcut_mm,
                if *saved {
                    " (your machine settings)"
                } else {
                    " (recommended)"
                }
            ))
            .small()
            .weak(),
        );
        if ui.button(format!("{}  Material…", ph::SWATCHES)).clicked() {
            st.windows.materials = true;
        }
    }
    let mut s = d.settings.clone();
    let mut changed = false;
    egui::Grid::new("cut_settings").num_columns(2).show(ui, |ui| {
        if from_material.is_some() {
            ui.label("Weed margin").on_hover_text("The space between the design and the weed box.");
            if let Some(v) = length_field(ui, u, s.weed_margin_mm, 0.5) {
                s.weed_margin_mm = v;
                changed = true;
            }
            ui.end_row();
            return;
        }
        ui.label("Blade offset").on_hover_text(
            "The distance from the axis of the knife to its tip: about 0.25 mm for a 45° blade, 0.5 to 1 mm for a 60° blade. 0: off.",
        );
        let mut v = s.blade_offset_mm;
        if ui
            .add(egui::DragValue::new(&mut v).range(0.0..=2.0).speed(0.01).suffix(" mm"))
            .changed()
        {
            s.blade_offset_mm = v;
            changed = true;
        }
        ui.end_row();
        ui.label("Overcut").on_hover_text("The knife cuts this far past the start of each closed shape.");
        let mut v = s.overcut_mm;
        if ui
            .add(egui::DragValue::new(&mut v).range(0.0..=5.0).speed(0.05).suffix(" mm"))
            .changed()
        {
            s.overcut_mm = v;
            changed = true;
        }
        ui.end_row();
        ui.label("Passes").on_hover_text("Cut each line this many times (thick or hard material).");
        let mut v = s.passes;
        if ui.add(egui::DragValue::new(&mut v).range(1..=5)).changed() {
            s.passes = v;
            changed = true;
        }
        ui.end_row();
        ui.label("Weed margin").on_hover_text("The space between the design and the weed box.");
        if let Some(v) = length_field(ui, u, s.weed_margin_mm, 0.5) {
            s.weed_margin_mm = v;
            changed = true;
        }
        ui.end_row();
    });
    for (on, label) in [
        (&mut s.weed_box, "Weed box"),
        (&mut s.weed_lines, "Weed lines"),
        (&mut s.mirror, "Mirror (heat transfer vinyl)"),
        (&mut s.inside_first, "Cut inside shapes first"),
    ] {
        changed |= ui.checkbox(on, label).changed();
    }
    changed |= ui.checkbox(&mut s.tiling.on, "Cut in tiles").changed();
    if s.tiling.on {
        egui::Grid::new("tiles").num_columns(2).show(ui, |ui| {
            ui.label("Tile width");
            if let Some(v) = length_field(ui, u, s.tiling.tile_w_mm, 10.0) {
                s.tiling.tile_w_mm = v;
                changed = true;
            }
            ui.end_row();
            ui.label("Tile length");
            if let Some(v) = length_field(ui, u, s.tiling.tile_h_mm, 10.0) {
                s.tiling.tile_h_mm = v;
                changed = true;
            }
            ui.end_row();
            ui.label("Overlap");
            if let Some(v) = length_field(ui, u, s.tiling.overlap_mm, 0.0) {
                s.tiling.overlap_mm = v;
                changed = true;
            }
            ui.end_row();
        });
    }
    if changed {
        st.doc.edit_merged("Cut Settings", "cut_settings", |d| d.settings = s);
    }
}

/// The Layers panel: the objects by color, front first.
pub fn layers(ui: &mut egui::Ui, st: &mut AppState) {
    let d = st.design().clone();
    if d.objects.is_empty() {
        ui.label(RichText::new("No objects yet. Draw a shape, add text or import artwork.").weak());
        return;
    }
    let mut colors: Vec<Rgb> = Vec::new();
    for o in d.objects.iter().rev() {
        if !colors.contains(&o.color) {
            colors.push(o.color);
        }
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for c in colors {
            let objs: Vec<_> = d.objects.iter().rev().filter(|o| o.color == c).collect();
            let id = ui.make_persistent_id(("layer", c));
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
                .show_header(ui, |ui| {
                    if crate::ribbon::swatch(ui, c, 16.0, false)
                        .on_hover_text("Select this color")
                        .clicked()
                    {
                        st.selection = objs.iter().map(|o| o.id).collect();
                    }
                    ui.label(RichText::new(c.name()).strong());
                    ui.label(RichText::new(format!("({})", objs.len())).weak());
                })
                .body(|ui| {
                    for o in objs {
                        let selected = st.selection.contains(&o.id);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let eye = if o.visible { ph::EYE } else { ph::EYE_SLASH };
                            let id = o.id;
                            if ui.small_button(eye).on_hover_text("Show or hide").clicked() {
                                st.doc.edit("Show", |d| {
                                    if let Some(o) = d.get_mut(id) {
                                        o.visible = !o.visible;
                                    }
                                });
                            }
                            let lock = if o.locked { ph::LOCK } else { ph::LOCK_OPEN };
                            if ui.small_button(lock).on_hover_text("Lock or unlock").clicked() {
                                st.doc.edit("Lock", |d| {
                                    if let Some(o) = d.get_mut(id) {
                                        o.locked = !o.locked;
                                    }
                                });
                            }
                            let cut = if o.cut {
                                RichText::new(ph::SCISSORS)
                            } else {
                                RichText::new(ph::SCISSORS).weak().strikethrough()
                            };
                            if ui.small_button(cut).on_hover_text("Cut or do not cut").clicked() {
                                st.doc.edit("Cut", |d| {
                                    if let Some(o) = d.get_mut(id) {
                                        o.cut = !o.cut;
                                    }
                                });
                            }
                            let icon = if o.is_text() { ph::TEXT_T } else { ph::POLYGON };
                            let r = ui.selectable_label(selected, format!("{icon} {}", o.name));
                            if r.clicked() {
                                if ui.input(|i| i.modifiers.shift || i.modifiers.ctrl) {
                                    if selected {
                                        st.selection.retain(|s| *s != id);
                                    } else {
                                        st.selection.push(id);
                                    }
                                } else {
                                    st.selection = vec![id];
                                }
                            }
                        });
                    }
                });
        }
    });
}

/// The strip of vinyl colors at the bottom: the colors of the design
/// first, then the palette.
pub fn color_strip(ui: &mut egui::Ui, st: &mut AppState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        let current = st.selected().first().map_or(st.color, |o| o.color);
        let used = st.design().cut_colors();
        if !used.is_empty() {
            ui.label(RichText::new("Design").small().weak());
            for c in &used {
                if crate::ribbon::swatch(ui, *c, 20.0, *c == current)
                    .on_hover_text(format!("{} {}", c.name(), c.hex()))
                    .clicked()
                {
                    st.set_color(*c);
                }
            }
            ui.separator();
        }
        ui.label(RichText::new("Vinyl").small().weak());
        for (name, c) in cut_model::VINYL_COLORS {
            if crate::ribbon::swatch(ui, *c, 20.0, *c == current)
                .on_hover_text(format!("{name} {}", c.hex()))
                .clicked()
            {
                st.set_color(*c);
            }
        }
    });
}

/// The status bar.
pub fn status_bar(ui: &mut egui::Ui, st: &mut AppState) {
    let u = st.settings.units;
    let cutter = st.settings.cutter();
    let passes = st.design().settings.passes;
    let n = st.design().objects.len();
    let size = st.design().bbox(None);
    let job = st.preview_job().clone();
    ui.horizontal(|ui| {
        ui.label(format!("Objects: {n}"));
        if let Some(b) = size {
            ui.separator();
            ui.label(format!("Size: {} × {}", u.fmt(b.width()), u.fmt(b.height())))
                .on_hover_text("The size of the design");
            ui.separator();
            ui.label(format!("Vinyl: {} long", u.fmt(b.max.y)))
                .on_hover_text("The length of media from its top edge to the end of the design");
        }
        if !job.is_empty() {
            ui.separator();
            let secs = job.seconds(cutter.estimate_speed_cm_s, passes);
            ui.label(format!(
                "Cut: {}  about {}",
                u.fmt(job.cut_length() * f64::from(passes)),
                time_text(secs)
            ))
            .on_hover_text("The length of the cut lines and about how long the cutter takes");
        }
        ui.separator();
        ui.label(format!("Zoom: {:.0} %", st.view.zoom * 100.0));
        if let Some(p) = st.cursor_mm {
            ui.separator();
            ui.label(format!("X {}  Y {}", u.fmt(p.x), u.fmt(p.y)));
        }
        if st.doc.is_modified() {
            ui.separator();
            ui.label("●").on_hover_text("Changed since last save");
        }
        if !st.message.is_empty() {
            ui.separator();
            ui.label(&st.message);
        }
    });
}

pub fn time_text(secs: f64) -> String {
    let s = secs.round() as u64;
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min {} s", s / 60, s % 60)
    } else {
        format!("{} h {} min", s / 3600, (s % 3600) / 60)
    }
}
