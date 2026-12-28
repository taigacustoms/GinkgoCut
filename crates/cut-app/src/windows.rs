//! The command windows (they dock at the corners of the canvas, as in
//! ShokujoDX) and the large dialogs.

use cut_formats::{CutterProfile, Language, MediaKind};
use cut_model::Rgb;
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;

use crate::panels::length_field;
use crate::state::{AppState, Pending};

pub fn all(ctx: &egui::Context, st: &mut AppState) {
    text_window(ctx, st);
    contour_window(ctx, st);
    media_window(ctx, st);
    cutter_window(ctx, st);
    crate::cutwin::window(ctx, st);
    crate::materials_ui::window(ctx, st);
    crate::trace::window(ctx, st);
    crate::jobsheet::window(ctx, st);
    crate::quote_ui::window(ctx, st);
    simplify_window(ctx, st);
    step_window(ctx, st);
    crate::names::window(ctx, st);
    options_window(ctx, st);
    new_design_window(ctx, st);
    help_window(ctx, st);
    about_window(ctx, st);
    pending_dialog(ctx, st);
}

pub(crate) fn docked_window<'a>(
    ctx: &egui::Context,
    st: &AppState,
    title: String,
    key: &str,
    open: &'a mut bool,
) -> egui::Window<'a> {
    let id = egui::Id::new(key);
    let w = egui::Window::new(title).id(id).open(open).resizable(false);
    crate::dock::docked(w, ctx, id, st.canvas_rect)
}

fn text_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.text {
        return;
    }
    let mut open = true;
    let editing = st.text.target.is_some_and(|id| st.design().get(id).is_some());
    let title = format!("{}  {}", ph::TEXT_T, if editing { "Edit Text" } else { "Text" });
    docked_window(ctx, st, title, "text_window", &mut open).show(ctx, |ui| {
        ui.set_width(300.0);
        // The text is typed on the canvas (`canvas::text_box`).
        let hint = if st.text_inline {
            "Type the text in the box on the canvas."
        } else if editing {
            "Double-click the text, or click Edit Text, to type in it."
        } else {
            "Click the canvas with the Text tool to type a text."
        };
        ui.label(RichText::new(hint).weak());
        let fonts = st.font_list();
        let label = fonts
            .as_ref()
            .and_then(|fs| {
                fs.iter()
                    .find(|f| f.file.to_string_lossy() == st.text.font && f.face == st.text.face)
            })
            .map_or_else(
                || {
                    if fonts.is_none() {
                        "Reading the fonts…".to_string()
                    } else {
                        "Choose a font".to_string()
                    }
                },
                |f| f.label(),
            );
        ui.horizontal(|ui| {
            ui.label("Font");
            let filter_id = egui::Id::new("font_filter");
            let mut filter = ui.data(|d| d.get_temp::<String>(filter_id)).unwrap_or_default();
            egui::ComboBox::from_id_salt("font")
                .width(220.0)
                .height(400.0)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search"));
                    if let Some(fs) = &fonts {
                        // Each name in its own font. A font is read only
                        // when its row shows (`fontview`).
                        st.font_previews.poll();
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let f_low = filter.to_lowercase();
                        for f in fs
                            .iter()
                            .filter(|f| f_low.is_empty() || f.label().to_lowercase().contains(&f_low))
                        {
                            let file = f.file.to_string_lossy().into_owned();
                            let on = file == st.text.font && f.face == st.text.face;
                            if st.font_previews.row(ui, f, on).clicked() {
                                st.text.font = file;
                                st.text.face = f.face;
                            }
                        }
                    }
                });
            ui.data_mut(|d| d.insert_temp(filter_id, filter));
        });
        // A first font, so the window works at once.
        if st.text.font.is_empty()
            && let Some(fs) = &fonts
            && let Some(f) = fs
                .iter()
                .find(|f| f.family == "Arial" && f.label() == "Arial")
                .or_else(|| fs.first())
        {
            st.text.font = f.file.to_string_lossy().into_owned();
            st.text.face = f.face;
        }
        let u = st.settings.units;
        egui::Grid::new("text_grid").num_columns(2).show(ui, |ui| {
            ui.label("Letter height")
                .on_hover_text("The height of the capital letters");
            if let Some(v) = length_field(ui, u, st.text.height_mm, 1.0) {
                st.text.height_mm = v;
            }
            ui.end_row();
            ui.label("Letter spacing");
            ui.add(
                egui::DragValue::new(&mut st.text.spacing)
                    .range(-0.5..=2.0)
                    .speed(0.005)
                    .fixed_decimals(2),
            );
            ui.end_row();
            ui.label("Line spacing");
            ui.add(
                egui::DragValue::new(&mut st.text.line_spacing)
                    .range(0.5..=3.0)
                    .speed(0.01)
                    .fixed_decimals(2),
            );
            ui.end_row();
            ui.label("Align");
            ui.horizontal(|ui| {
                for (k, icon, tip) in [
                    (0u8, ph::TEXT_ALIGN_LEFT, "Left"),
                    (1, ph::TEXT_ALIGN_CENTER, "Center"),
                    (2, ph::TEXT_ALIGN_RIGHT, "Right"),
                ] {
                    if ui
                        .selectable_label(st.text.align == k, icon)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        st.text.align = k;
                    }
                }
            });
            ui.end_row();
        });
        ui.checkbox(&mut st.text.weld, "Weld letters").on_hover_text(
            "Join letters that touch (script fonts) into one shape, so the knife does not cut through them.",
        );
        // Text on an arc: straight, up (the top of a badge) or down.
        ui.horizontal(|ui| {
            ui.label("Shape");
            let mut mode = if st.text.arc_mm > 0.0 {
                1
            } else if st.text.arc_mm < 0.0 {
                2
            } else {
                0
            };
            let before = mode;
            for (k, label, tip) in [
                (0, "Straight", "Straight text"),
                (1, "Arc Up", "On top of a circle, as on a badge"),
                (2, "Arc Down", "At the bottom of a circle"),
            ] {
                ui.selectable_value(&mut mode, k, label).on_hover_text(tip);
            }
            if mode != before {
                let r = if st.text.arc_mm != 0.0 {
                    st.text.arc_mm.abs()
                } else {
                    st.text.height_mm * 4.0
                };
                st.text.arc_mm = match mode {
                    1 => r,
                    2 => -r,
                    _ => 0.0,
                };
            }
        });
        if st.text.arc_mm != 0.0 {
            ui.horizontal(|ui| {
                ui.label("Radius")
                    .on_hover_text("The radius of the circle at the baseline of the text");
                let u = st.settings.units;
                let sign = st.text.arc_mm.signum();
                if let Some(v) = crate::panels::length_field(ui, u, st.text.arc_mm.abs(), 5.0) {
                    st.text.arc_mm = sign * v;
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            if st.text_inline {
                if ui
                    .button("Done")
                    .on_hover_text("Keep the text that is typed on the canvas.")
                    .clicked()
                {
                    st.finish_text(true);
                }
                if ui.button("Cancel").on_hover_text("Throw the typing away.").clicked() {
                    st.finish_text(false);
                }
                return;
            }
            if editing {
                if ui
                    .add_enabled(!st.text.text.trim().is_empty(), egui::Button::new("Apply"))
                    .on_hover_text("Give the selected text these settings.")
                    .clicked()
                {
                    st.apply_text();
                }
                if ui
                    .button("Edit Text")
                    .on_hover_text("Type in the text on the canvas.")
                    .clicked()
                    && let Some(id) = st.text.target
                {
                    st.selection = vec![id];
                    st.open_text_editor();
                }
            }
            if editing
                && ui
                    .button("New Text")
                    .on_hover_text("Add this as another text")
                    .clicked()
            {
                st.text.target = None;
                if let Some(b) = st.selection_bbox() {
                    st.text.at = cut_geom::Point::new(b.min.x, b.max.y + 10.0);
                }
                st.apply_text();
            }
        });
    });
    if !open {
        st.windows.text = false;
    }
}

fn contour_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.contour {
        return;
    }
    let mut open = true;
    docked_window(
        ctx,
        st,
        format!("{}  Contour", ph::BOUNDING_BOX),
        "contour_window",
        &mut open,
    )
    .show(ctx, |ui| {
        ui.set_width(260.0);
        let u = st.settings.units;
        egui::Grid::new("contour_grid").num_columns(2).show(ui, |ui| {
            ui.label("Distance")
                .on_hover_text("Out from the shapes (a negative distance goes in)");
            let mut v = st.contour.distance_mm * u.per_mm();
            if ui
                .add(
                    egui::DragValue::new(&mut v)
                        .speed(u.step())
                        .range(-100.0..=1000.0)
                        .max_decimals(u.decimals())
                        .suffix(format!(" {}", u.suffix())),
                )
                .changed()
            {
                st.contour.distance_mm = v / u.per_mm();
            }
            ui.end_row();
            ui.label("Corners");
            egui::ComboBox::from_id_salt("contour_corners")
                .selected_text(["Sharp", "Round", "Bevel"][st.contour.corners.min(2)])
                .show_ui(ui, |ui| {
                    for (k, n) in ["Sharp", "Round", "Bevel"].iter().enumerate() {
                        ui.selectable_value(&mut st.contour.corners, k, *n);
                    }
                });
            ui.end_row();
            ui.label("Color");
            let mut c = [st.contour.color.0, st.contour.color.1, st.contour.color.2];
            if ui.color_edit_button_srgb(&mut c).changed() {
                st.contour.color = Rgb(c[0], c[1], c[2]);
            }
            ui.end_row();
        });
        ui.checkbox(&mut st.contour.holes, "Keep holes")
            .on_hover_text("Off: a solid outline (a backing layer or a print-and-cut line).");
        ui.checkbox(&mut st.contour.print_and_cut, "Print and cut")
            .on_hover_text("The selected art prints and does not cut; the contour cuts and does not print.");
        ui.add_enabled_ui(!st.selection.is_empty(), |ui| {
            if ui.button("Add Contour").clicked() {
                st.apply_contour();
            }
        });
        if st.selection.is_empty() {
            ui.label(RichText::new("Select the shapes first.").weak());
        }
    });
    if !open {
        st.windows.contour = false;
    }
}

fn media_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.media {
        return;
    }
    let mut open = true;
    docked_window(ctx, st, format!("{}  Media", ph::ROWS), "media_window", &mut open).show(ctx, |ui| {
        ui.set_width(270.0);
        let u = st.settings.units;
        let mut m = st.design().media.clone();
        let mut changed = false;
        egui::ComboBox::from_id_salt("media_preset")
            .selected_text(&m.name)
            .width(240.0)
            .show_ui(ui, |ui| {
                for p in cut_model::design::MEDIA_PRESETS.iter() {
                    if ui.selectable_label(p.name == m.name, &p.name).clicked() {
                        let (color, feed) = (m.color, m.feed_bottom);
                        m = p.clone();
                        m.color = color;
                        m.feed_bottom = feed;
                        changed = true;
                    }
                }
            });
        ui.horizontal(|ui| {
            let kind = if m.roll {
                0
            } else if m.mat {
                2
            } else {
                1
            };
            for (k, label) in [(0, "Roll"), (1, "Sheet"), (2, "Mat")] {
                if ui.radio(kind == k, label).clicked() && kind != k {
                    m.roll = k == 0;
                    m.mat = k == 2;
                    changed = true;
                }
            }
        });
        egui::Grid::new("media_grid").num_columns(2).show(ui, |ui| {
            ui.label("Width");
            if let Some(v) = length_field(ui, u, m.width_mm, 10.0) {
                m.width_mm = v;
                changed = true;
            }
            ui.end_row();
            ui.label(if m.roll { "Shown length" } else { "Length" });
            if let Some(v) = length_field(ui, u, m.length_mm, 10.0) {
                m.length_mm = v;
                changed = true;
            }
            ui.end_row();
            ui.label("Margin")
                .on_hover_text("The edge that the cutter cannot cut (the pinch rollers)");
            if let Some(v) = length_field(ui, u, m.margin_mm, 0.0) {
                m.margin_mm = v;
                changed = true;
            }
            ui.end_row();
            ui.label("Feed edge")
                .on_hover_text("The edge of the vinyl that goes into the cutter first");
            ui.horizontal(|ui| {
                changed |= ui.radio_value(&mut m.feed_bottom, false, "Top").changed();
                changed |= ui.radio_value(&mut m.feed_bottom, true, "Bottom").changed();
            });
            ui.end_row();
            ui.label("Vinyl color");
            let mut c = [m.color.0, m.color.1, m.color.2];
            if ui.color_edit_button_srgb(&mut c).changed() {
                m.color = Rgb(c[0], c[1], c[2]);
                changed = true;
            }
            ui.end_row();
        });
        if changed {
            if m.name.is_empty()
                || !cut_model::design::MEDIA_PRESETS
                    .iter()
                    .any(|p| p.name == m.name && p.width_mm == m.width_mm)
            {
                m.name = format!("Custom {}", u.fmt(m.width_mm));
            }
            st.doc.edit_merged("Media", "media", |d| d.media = m);
        }
    });
    if !open {
        st.windows.media = false;
    }
}

fn cutter_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.cutter {
        return;
    }
    let mut open = true;
    docked_window(
        ctx,
        st,
        format!("{}  Cutter Setup", ph::GEAR),
        "cutter_window",
        &mut open,
    )
    .show(ctx, |ui| {
        ui.set_width(330.0);
        let mut s = st.settings.clone();
        let i = s.cutter.min(s.cutters.len().saturating_sub(1));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("cutter_pick")
                .width(250.0)
                .selected_text(s.cutters.get(i).map_or("", |c| c.name.as_str()))
                .show_ui(ui, |ui| {
                    for (k, c) in s.cutters.iter().enumerate() {
                        ui.selectable_value(&mut s.cutter, k, &c.name);
                    }
                });
            if ui.button(ph::PLUS).on_hover_text("Add a cutter").clicked() {
                let mut c = s.cutter();
                c.name = format!("{} (copy)", c.name);
                s.cutters.push(c);
                s.cutter = s.cutters.len() - 1;
            }
            if ui
                .add_enabled(s.cutters.len() > 1, egui::Button::new(ph::TRASH))
                .on_hover_text("Remove this cutter")
                .clicked()
            {
                s.cutters.remove(i);
                s.cutter = 0;
            }
        });
        let i = s.cutter.min(s.cutters.len().saturating_sub(1));
        if let Some(c) = s.cutters.get_mut(i) {
            cutter_fields(ui, c);
        }
        ui.horizontal(|ui| {
            if ui
                .button("Reset all to the built-in cutters")
                .on_hover_text("Remove your changes and the cutters that you added")
                .clicked()
            {
                s.cutters = CutterProfile::builtin();
                s.cutter = 0;
            }
        });
        st.set_settings(s);
        ui.separator();
        ui.label(RichText::new("Ports").strong());
        ui.label(
            RichText::new(
                "COM3 (USB-serial, the baud rate as in Device Manager); the name of a printer (a USB cutter that \
                 Windows shows as \"USB Printing Support\": add a \"Generic / Text Only\" printer on its USB port, then \
                 choose it with Printer; it gets the commands as a RAW job); or a file name. Cricut machines take no \
                 direct commands: use File > Export for Cricut.",
            )
            .weak()
            .small(),
        );
        if ui.button(format!("{} Test Cut", ph::TEST_TUBE)).clicked() {
            crate::cutwin::test_cut(st);
        }
    });
    if !open {
        st.windows.cutter = false;
    }
}

fn cutter_fields(ui: &mut egui::Ui, c: &mut CutterProfile) {
    egui::Grid::new("cutter_grid").num_columns(2).show(ui, |ui| {
        ui.label("Name");
        ui.text_edit_singleline(&mut c.name);
        ui.end_row();
        ui.label("Language");
        egui::ComboBox::from_id_salt("cutter_lang")
            .selected_text(c.language.name())
            .show_ui(ui, |ui| {
                for l in Language::ALL {
                    if ui.selectable_label(c.language == l, l.name()).clicked() && c.language != l {
                        c.language = l;
                        c.steps_per_mm = l.default_steps_per_mm();
                    }
                }
            });
        ui.end_row();
        ui.label("Port");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut c.port).hint_text("COM3"))
                .on_hover_text("COM3, the printer of a USB cutter (choose it with Printer), or a file.");
            // A USB cutter that Windows sees as a printer takes its printer
            // name. The list is read only while the menu is open.
            ui.menu_button(format!("{}  Printer", ph::PRINTER), |ui| {
                let names = cut_formats::port::printer_names();
                if names.is_empty() {
                    ui.label("No printers on this computer.");
                }
                for n in names {
                    if ui.selectable_label(c.port.trim() == n, &n).clicked() {
                        c.port = n;
                        ui.close();
                    }
                }
            });
        });
        ui.end_row();
        let (speed_tip, force_tip) = match c.language {
            Language::Hpgl => (
                "VS, cm/s. 0: the setting of the cutter.",
                "FS, if the cutter knows it. 0: the setting of the cutter.",
            ),
            Language::CammGl => (
                "VS, cm/s. 0: the setting of the cutter.",
                "FS, grams. 0: the setting of the cutter.",
            ),
            Language::GpGl | Language::Silhouette => (
                "The speed level. 0: the setting of the cutter.",
                "The force level (FX). 0: the setting of the cutter.",
            ),
            Language::Cricut => ("Set in Cricut Design Space.", "Set in Cricut Design Space."),
        };
        ui.label("Speed").on_hover_text(speed_tip);
        ui.add(egui::DragValue::new(&mut c.speed).range(0..=1000));
        ui.end_row();
        ui.label("Force").on_hover_text(force_tip);
        ui.add(egui::DragValue::new(&mut c.force).range(0..=1000));
        ui.end_row();
        ui.label("Steps per mm")
            .on_hover_text("40 for HPGL (0.025 mm), 20 for GP-GL (0.05 mm)");
        ui.add(egui::DragValue::new(&mut c.steps_per_mm).range(1.0..=1000.0).speed(0.1));
        ui.end_row();
        ui.label("Axes")
            .on_hover_text("If the test cut is turned or mirrored, change these.");
        ui.horizontal(|ui| {
            ui.checkbox(&mut c.swap_xy, "Swap X/Y");
            ui.checkbox(&mut c.flip_x, "Flip X");
            ui.checkbox(&mut c.flip_y, "Flip Y");
        });
        ui.end_row();
        ui.label("Material")
            .on_hover_text("How the vinyl goes in; the New Design window starts with it");
        ui.horizontal(|ui| {
            ui.radio_value(&mut c.media, MediaKind::Roll, "Roll");
            ui.radio_value(&mut c.media, MediaKind::Mat, "Sheet on a mat");
        });
        ui.end_row();
        if c.media == MediaKind::Mat {
            ui.label("");
            ui.checkbox(&mut c.roll_feeder, "Also takes rolls (roll feeder, matless)");
            ui.end_row();
        }
        ui.label("Widest material");
        ui.add(
            egui::DragValue::new(&mut c.max_width_mm)
                .range(0.0..=3000.0)
                .suffix(" mm"),
        )
        .on_hover_text("0: not known");
        ui.end_row();
        ui.label("Time estimate")
            .on_hover_text("The usual knife speed, for the time in the status bar");
        ui.add(
            egui::DragValue::new(&mut c.estimate_speed_cm_s)
                .range(1.0..=200.0)
                .suffix(" cm/s"),
        );
        ui.end_row();
    });
}

fn options_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.options {
        return;
    }
    let mut open = true;
    egui::Window::new(format!("{}  Options", ph::GEAR))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            let mut s = st.settings.clone();
            egui::Grid::new("options").num_columns(2).show(ui, |ui| {
                ui.label("Units");
                ui.horizontal(|ui| {
                    for u in crate::settings::Units::ALL {
                        ui.radio_value(&mut s.units, u, u.suffix());
                    }
                });
                ui.end_row();
                ui.label("Grid spacing");
                if let Some(v) = length_field(ui, s.units, s.grid_mm, 1.0) {
                    s.grid_mm = v;
                }
                ui.end_row();
                ui.label("Text size");
                ui.add(egui::Slider::new(&mut s.text_scale, 0.75..=2.0).fixed_decimals(2));
                ui.end_row();
            });
            ui.checkbox(&mut s.dark_mode, "Dark mode");
            ui.checkbox(&mut s.show_grid, "Show the grid");
            ui.checkbox(
                &mut s.snap_to_grid,
                "Snap new shapes to the grid (a quarter of the grid)",
            );
            st.set_settings(s);
            if let Some(f) = crate::settings::folder() {
                ui.label(RichText::new(format!("Settings: {}", f.display())).weak().small());
            }
        });
    if !open {
        st.windows.options = false;
    }
}

const HELP_TEXT: &str = "\
1. Choose the media (Cut > Media): the roll width or the sheet.
2. Make the design: draw shapes, add text (Design > Text), or import SVG artwork (Ctrl+I).
3. Give each part its vinyl color (the colors at the bottom).
4. Weld letters that touch (Edit > Weld) and add weed boxes or lines (Cut > Weeding).
5. Turn on Cut Preview (View) to see the cut order and the direction.
6. Choose the vinyl (Cut > Material): the recommended settings of the material are used, or the settings
   you saved for it on this machine.
7. Job Sheet (Cut > Job): a printed sheet for the operator with the layout, the quantities and the settings.
8. Send to Cutter (Ctrl+P): load the vinyl of a color, press its Send button, weed, then the next color.

Pictures: Design > Trace Picture makes vinyl shapes from a logo. Edit > Simplify smooths traced shapes.
Print and cut: select the art, Edit > Contour with Print and cut on, then Cut > Add Marks and Print Page.

Heat transfer vinyl (HTV): turn on Cut > Mirror; the vinyl goes face down on the cutter.

A new cutter: Cut > Cutter Setup. Set the language and the port, then make a Test Cut. \
The right angle of the triangle must be at the top left, as on the canvas; if not, change Swap X/Y or Flip. \
The square must be 1 in (25.4 mm) on each side.

Cricut: File > Export for Cricut, then Upload in Design Space. Each color is a layer.
Silhouette Studio (Designer Edition and up) opens the SVG and DXF exports.";

const KEYS: &[(&str, &str)] = &[
    ("Ctrl+N / O / S", "New, open, save"),
    ("Ctrl+Z / Ctrl+Y", "Undo, redo"),
    ("Ctrl+X / C / V / D", "Cut, copy, paste, duplicate"),
    ("Del", "Delete the selection"),
    ("Ctrl+A, Esc", "Select all, select none"),
    ("Arrows (Shift)", "Move the selection 1 mm (10 mm)"),
    ("Ctrl+W", "Weld"),
    ("Ctrl+L / Ctrl+K", "Combine, break apart"),
    ("Ctrl+I", "Import artwork"),
    ("Ctrl+P", "Send to cutter"),
    ("V N R E P T H", "Select, reshape, rectangle, ellipse, pen, text, pan"),
    ("Wheel, middle drag", "Zoom, pan"),
    ("Space + drag", "Pan"),
    ("F4, +, -", "Zoom to fit, zoom in, zoom out"),
];

fn help_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.help {
        return;
    }
    let mut open = true;
    egui::Window::new(format!("{}  Getting Started", ph::BOOK_OPEN))
        .open(&mut open)
        .default_width(520.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                ui.label(HELP_TEXT);
                ui.separator();
                ui.label(RichText::new("Keys").strong());
                egui::Grid::new("keys").striped(true).show(ui, |ui| {
                    for (k, what) in KEYS {
                        ui.label(RichText::new(*k).monospace());
                        ui.label(*what);
                        ui.end_row();
                    }
                });
            });
        });
    if !open {
        st.windows.help = false;
    }
}

fn about_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.about {
        return;
    }
    let mut open = true;
    egui::Window::new("About GinkgoCut")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&logo_texture(ctx)).fit_to_exact_size(egui::vec2(64.0, 64.0)));
                ui.heading(RichText::new("GinkgoCut").color(crate::app::ACCENT));
            });
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            ui.label("Vinyl cutting for print shops.");
            ui.separator();
            ui.label(
                "The program window, the ribbon, the docked windows and the geometry engine come from \
                 ShokujoDX, the embroidery digitizer of the same suite (GPL-3.0-or-later).",
            );
            ui.label("Icons: Phosphor (MIT). UI: egui and egui_dock (MIT or Apache-2.0).");
            ui.label("License: GPL-3.0-or-later.");
        });
    if !open {
        st.windows.about = false;
    }
}

fn pending_dialog(ctx: &egui::Context, st: &mut AppState) {
    let Some(p) = st.pending.clone() else {
        return;
    };
    egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
        ui.heading("Save the changes?");
        ui.label("The design has changes that are not saved.");
        ui.horizontal(|ui| {
            if ui.button("Save").clicked() {
                st.save(false);
                st.pending = None;
                if !st.doc.is_modified() {
                    st.do_pending(p.clone());
                }
            }
            if ui.button("Don't Save").clicked() {
                st.pending = None;
                st.do_pending(p.clone());
            }
            if ui.button("Cancel").clicked() {
                st.pending = None;
                if p == Pending::Quit {
                    st.close_now = false;
                }
            }
        });
    });
}

fn simplify_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.simplify {
        return;
    }
    let mut open = true;
    docked_window(
        ctx,
        st,
        format!("{}  Simplify", ph::SPARKLE),
        "simplify_window",
        &mut open,
    )
    .show(ctx, |ui| {
        ui.set_width(280.0);
        if st.selection.is_empty() {
            ui.label(RichText::new("Select the shapes first.").weak());
            return;
        }
        ui.label("Fewer nodes: smoother cuts and no tiny steps (traced or scanned art).");
        ui.add(
            egui::Slider::new(&mut st.simplify.amount, 0.0..=100.0)
                .text("Amount")
                .fixed_decimals(0),
        );
        let u = st.settings.units;
        ui.label(
            RichText::new(format!(
                "The outline moves at most {}",
                u.fmt(st.simplify.tolerance_mm())
            ))
            .small()
            .weak(),
        );
        ui.add(
            egui::Slider::new(&mut st.simplify.corner_deg, 10.0..=90.0)
                .text("Corner angle")
                .suffix("°"),
        )
        .on_hover_text("A turn sharper than this stays a sharp corner");
        ui.checkbox(&mut st.simplify.curves, "Smooth curves (else straight lines)");
        let s = simplify_settings(st);
        let (before, after) = st
            .selected()
            .iter()
            .map(|o| {
                let n = cut_geom::simplify::node_count(&o.path);
                (
                    n,
                    cut_geom::simplify::node_count(&cut_geom::simplify::simplified(&o.path, &s)),
                )
            })
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        ui.label(format!("Nodes: {before} → {after}"));
        ui.label(
            RichText::new("The dashed line on the canvas shows the result.")
                .small()
                .weak(),
        );
        if ui.add_enabled(after < before, egui::Button::new("Apply")).clicked() {
            let ids = st.movable();
            st.doc.edit("Simplify", |d| {
                for o in d.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
                    o.path = cut_geom::simplify::simplified(&o.path, &s);
                    o.kind = cut_model::ObjectKind::Shape;
                }
            });
            st.message = format!("Simplified: {before} nodes to {after}.");
        }
    });
    if !open {
        st.windows.simplify = false;
    }
}

/// The settings of the Simplify window.
pub fn simplify_settings(st: &AppState) -> cut_geom::simplify::Simplify {
    cut_geom::simplify::Simplify {
        tolerance_mm: st.simplify.tolerance_mm(),
        corner_deg: st.simplify.corner_deg,
        curves: st.simplify.curves,
    }
}

fn step_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.step_repeat {
        return;
    }
    let mut open = true;
    docked_window(
        ctx,
        st,
        format!("{}  Step and Repeat", ph::GRID_FOUR),
        "step_window",
        &mut open,
    )
    .show(ctx, |ui| {
        ui.set_width(260.0);
        if st.selection.is_empty() {
            ui.label(RichText::new("Select the decal first.").weak());
            return;
        }
        let u = st.settings.units;
        egui::Grid::new("step_grid").num_columns(2).show(ui, |ui| {
            ui.label("Across");
            ui.add(egui::DragValue::new(&mut st.step.columns).range(1..=100));
            ui.end_row();
            ui.label("Down");
            ui.add(egui::DragValue::new(&mut st.step.rows).range(1..=500));
            ui.end_row();
            ui.label("Gap");
            if let Some(v) = length_field(ui, u, st.step.gap_mm, 0.0) {
                st.step.gap_mm = v;
            }
            ui.end_row();
        });
        let n = st.step.columns * st.step.rows;
        let fits = st.selection_bbox().is_some_and(|b| {
            let w = f64::from(st.step.columns) * (b.width() + st.step.gap_mm) - st.step.gap_mm;
            b.min.x + w <= st.design().media.cut_area().max.x
        });
        ui.label(format!("{n} pieces in all."));
        if !fits {
            ui.label(
                RichText::new("The row is wider than the media.")
                    .small()
                    .color(egui::Color32::from_rgb(230, 150, 20)),
            );
        }
        if ui.button("Make Copies").clicked() {
            step_repeat(st);
        }
    });
    if !open {
        st.windows.step_repeat = false;
    }
}

/// Copies the selection in a grid; the copies keep their names, so the job
/// sheet counts them as one decal.
pub fn step_repeat(st: &mut AppState) {
    let Some(b) = st.selection_bbox() else {
        return;
    };
    let (cols, rows, gap) = (st.step.columns.max(1), st.step.rows.max(1), st.step.gap_mm);
    let items: Vec<cut_model::Object> = st.selected().into_iter().cloned().collect();
    let new = st.doc.edit("Step and Repeat", |d| {
        let mut new = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                if r == 0 && c == 0 {
                    continue;
                }
                let t =
                    cut_geom::Transform::translate(f64::from(c) * (b.width() + gap), f64::from(r) * (b.height() + gap));
                for o in &items {
                    let mut o = o.clone();
                    o.transform(&t);
                    new.push(d.add(o));
                }
            }
        }
        new
    });
    st.selection.extend(new);
    st.message = format!("{} pieces.", cols * rows);
    st.fit_requested = true;
}

/// The New Design window: the machine, how the vinyl goes in (a roll or a
/// sheet on a mat), the size and the vinyl.
fn new_design_window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.new_design {
        return;
    }
    let Some(mut d) = st.new_draft.clone() else {
        st.windows.new_design = false;
        return;
    };
    let u = st.settings.units;
    let mut create = false;
    let mut cancel = false;
    let modal = egui::Modal::new(egui::Id::new("new_design")).show(ctx, |ui| {
        ui.set_width(440.0);
        ui.heading(format!("{}  New Design", ph::FILE_PLUS));
        ui.add_space(4.0);
        // 1. The machine.
        ui.label(RichText::new("Machine").strong());
        let cutters = st.settings.cutters.clone();
        let before = d.cutter;
        egui::ComboBox::from_id_salt("new_machine")
            .width(420.0)
            .selected_text(cutters.get(d.cutter).map_or("", |c| c.name.as_str()))
            .show_ui(ui, |ui| {
                for (k, c) in cutters.iter().enumerate() {
                    ui.selectable_value(&mut d.cutter, k, format!("{}   ({})", c.name, c.media_text()));
                }
            });
        let machine = cutters
            .get(d.cutter)
            .cloned()
            .unwrap_or_else(|| CutterProfile::builtin()[0].clone());
        // A new machine: its kind of media, at the same width if it fits.
        if d.cutter != before {
            let now = if d.media.mat { MediaKind::Mat } else { MediaKind::Roll };
            let mat = if machine.takes(now) {
                d.media.mat
            } else {
                machine.media == MediaKind::Mat
            };
            if mat != d.media.mat {
                d.media = cut_model::design::presets_for(mat)
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| d.media.clone());
            }
        }
        let mut note = if machine.language.sends() {
            machine.language.name().to_string()
        } else {
            "Cuts from Cricut Design Space (GinkgoCut makes the file)".to_string()
        };
        note.push_str(match (machine.media, machine.roll_feeder, machine.language) {
            (MediaKind::Mat, true, Language::Cricut) => "; a mat, or matless smart vinyl from a roll",
            (MediaKind::Mat, true, _) => "; a mat, or a roll on the roll feeder",
            (MediaKind::Mat, false, _) => "; sheets on a mat",
            (MediaKind::Roll, _, _) => "; rolls",
        });
        if machine.max_width_mm > 0.0 {
            note.push_str(&format!(", material up to {} wide", u.fmt(machine.max_width_mm)));
        }
        ui.label(RichText::new(note).small().weak());
        ui.add_space(6.0);
        // 2. Roll or mat.
        ui.label(RichText::new("The vinyl goes in as").strong());
        ui.horizontal(|ui| {
            for (mat, label, tip) in [
                (
                    false,
                    format!("{}  Roll", ph::ROWS),
                    "From a roll through the pinch rollers (Vevor, Siser, Roland, Graphtec…)",
                ),
                (
                    true,
                    format!("{}  Sheet on a mat", ph::SQUARE),
                    "A sheet on a sticky cutting mat (Cricut, Silhouette)",
                ),
            ] {
                let kind = if mat { MediaKind::Mat } else { MediaKind::Roll };
                let tip = if machine.takes(kind) {
                    tip.to_string()
                } else {
                    format!("{tip}. This machine is not set up for it (Cut > Cutter Setup).")
                };
                if ui
                    .selectable_label(d.media.mat == mat, label)
                    .on_hover_text(tip)
                    .clicked()
                    && d.media.mat != mat
                {
                    d.media = cut_model::design::presets_for(mat)
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| d.media.clone());
                }
            }
        });
        let kind = if d.media.mat { MediaKind::Mat } else { MediaKind::Roll };
        if !machine.takes(kind) {
            ui.label(
                RichText::new(format!(
                    "This machine takes {} (change it in Cut > Cutter Setup if it has a roll feeder).",
                    machine.media_text()
                ))
                .small()
                .color(egui::Color32::from_rgb(230, 150, 20)),
            );
        }
        ui.add_space(6.0);
        // 3. The size.
        ui.label(RichText::new(if d.media.mat { "Mat size" } else { "Roll width" }).strong());
        ui.horizontal_wrapped(|ui| {
            for p in cut_model::design::presets_for(d.media.mat) {
                let on = (p.width_mm - d.media.width_mm).abs() < 0.05
                    && (d.media.roll || (p.length_mm - d.media.length_mm).abs() < 0.05);
                let label = p.name.replace(" roll", "").replace(" mat", "");
                if ui.selectable_label(on, label).clicked() {
                    let (color, feed) = (d.media.color, d.media.feed_bottom);
                    d.media = p;
                    d.media.color = color;
                    d.media.feed_bottom = feed;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Width");
            if let Some(v) = crate::panels::length_field(ui, u, d.media.width_mm, 10.0) {
                d.media.width_mm = v;
                d.media.name = custom_name(&d.media, u);
            }
            if d.media.mat {
                ui.label("Length");
                if let Some(v) = crate::panels::length_field(ui, u, d.media.length_mm, 10.0) {
                    d.media.length_mm = v;
                    d.media.name = custom_name(&d.media, u);
                }
            }
        });
        if machine.max_width_mm > 0.0 && d.media.width_mm > machine.max_width_mm + 0.5 {
            ui.label(
                RichText::new(format!(
                    "{} is wider than this machine takes ({}).",
                    u.fmt(d.media.width_mm),
                    u.fmt(machine.max_width_mm)
                ))
                .color(egui::Color32::from_rgb(230, 150, 20)),
            );
        }
        ui.horizontal(|ui| {
            ui.label("Feed edge").on_hover_text(
                "The edge of the vinyl that goes into the cutter first. The cut starts at its left corner as you face the cutter.",
            );
            for (b, label) in [(false, format!("{}  Top", ph::ARROW_LINE_UP)), (true, format!("{}  Bottom", ph::ARROW_LINE_DOWN))] {
                if ui.selectable_label(d.media.feed_bottom == b, label).clicked() {
                    d.media.feed_bottom = b;
                }
            }
        });
        ui.add_space(6.0);
        // 4. The vinyl.
        ui.label(RichText::new("Vinyl").strong());
        let label = st
            .settings
            .material(&d.material)
            .map_or("No material".to_string(), cut_model::materials::Material::label);
        egui::ComboBox::from_id_salt("new_material")
            .width(420.0)
            .selected_text(label)
            .show_ui(ui, |ui| {
                for kind in [
                    cut_model::materials::MaterialKind::Adhesive,
                    cut_model::materials::MaterialKind::Htv,
                    cut_model::materials::MaterialKind::Other,
                ] {
                    let items: Vec<_> = st.settings.materials.iter().filter(|m| m.kind == kind).collect();
                    if items.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(kind.name()).small().weak());
                    for m in items {
                        ui.selectable_value(&mut d.material, m.id.clone(), m.label());
                    }
                }
            });
        if let Some(m) = st.settings.material(&d.material)
            && m.mirror()
        {
            ui.label(
                RichText::new("Heat transfer vinyl: the cut is mirrored.")
                    .small()
                    .weak(),
            );
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.button(RichText::new("Create").strong()).clicked() {
                create = true;
            }
            if ui.button("Cancel").clicked() {
                cancel = true;
            }
            ui.label(RichText::new("The choices stay for the next design.").small().weak());
        });
    });
    if modal.should_close() {
        cancel = true;
    }
    st.new_draft = Some(d.clone());
    if create {
        st.windows.new_design = false;
        st.request(Pending::Create(d));
    } else if cancel {
        st.windows.new_design = false;
        st.new_draft = None;
    }
}

/// The name of a media size that the user typed.
fn custom_name(m: &cut_model::Media, u: crate::settings::Units) -> String {
    if m.roll {
        format!("{} roll", u.fmt(m.width_mm))
    } else {
        format!(
            "{} × {} {}",
            u.fmt(m.width_mm),
            u.fmt(m.length_mm),
            if m.mat { "mat" } else { "sheet" }
        )
    }
}

/// The logo as a texture (made once).
fn logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("logo_texture");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let size = 128;
    let img = egui::ColorImage::from_rgba_unmultiplied([size, size], &crate::icon::pixels(size as u32));
    let t = ctx.load_texture("logo", img, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}
