//! The Material window: the vinyl library, the material of the design and
//! of each color, and the cut settings saved for the current cutter.

use cut_model::materials::{CutPreset, CutterFamily, Material, MaterialKind, SavedPreset};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;

use crate::settings::family;
use crate::state::AppState;

/// The material that the window shows (kept in egui memory).
fn shown_id(_ctx: &egui::Context) -> egui::Id {
    egui::Id::new("material_shown")
}

pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.materials {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("materials_window");
    let w = egui::Window::new(format!("{}  Material", ph::STACK_SIMPLE))
        .id(id)
        .open(&mut open)
        .resizable(false);
    crate::dock::docked(w, ctx, id, st.canvas_rect).show(ctx, |ui| {
        ui.set_width(520.0);
        let mut shown: String = ctx
            .data(|d| d.get_temp::<String>(shown_id(ctx)))
            .unwrap_or_else(|| st.design().material.clone());
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(200.0);
                library_list(ui, st, &mut shown);
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(300.0);
                details(ui, st, &shown);
            });
        });
        ctx.data_mut(|d| d.insert_temp(shown_id(ctx), shown));
    });
    if !open {
        st.windows.materials = false;
    }
}

fn library_list(ui: &mut egui::Ui, st: &mut AppState, shown: &mut String) {
    let filter_id = egui::Id::new("material_filter");
    let mut filter = ui.data(|d| d.get_temp::<String>(filter_id)).unwrap_or_default();
    ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Search"));
    ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
    let f = filter.to_lowercase();
    let design_mat = st.design().material.clone();
    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
        for kind in [MaterialKind::Adhesive, MaterialKind::Htv, MaterialKind::Other] {
            let items: Vec<Material> = st
                .settings
                .materials
                .iter()
                .filter(|m| m.kind == kind)
                .filter(|m| f.is_empty() || m.label().to_lowercase().contains(&f))
                .cloned()
                .collect();
            if items.is_empty() {
                continue;
            }
            ui.label(RichText::new(kind.name()).strong());
            for m in items {
                let mark = if m.id == design_mat {
                    format!("{} ", ph::CHECK)
                } else {
                    String::new()
                };
                if ui
                    .selectable_label(*shown == m.id, format!("{mark}{}", m.label()))
                    .clicked()
                {
                    *shown = m.id.clone();
                }
            }
            ui.add_space(4.0);
        }
    });
    ui.horizontal(|ui| {
        if ui
            .button(format!("{} New", ph::PLUS))
            .on_hover_text("Add your own material (a copy of the one shown)")
            .clicked()
        {
            let mut m = st
                .settings
                .material(shown)
                .cloned()
                .unwrap_or_else(|| cut_model::materials::library()[0].clone());
            let n = st
                .settings
                .materials
                .iter()
                .filter(|x| x.id.starts_with("custom-"))
                .count()
                + 1;
            m.id = format!("custom-{n}");
            m.brand = "My".into();
            m.name = format!("Material {n}");
            *shown = m.id.clone();
            let mut s = st.settings.clone();
            s.materials.push(m);
            st.set_settings(s);
        }
    });
}

fn details(ui: &mut egui::Ui, st: &mut AppState, id: &str) {
    let Some(mut m) = st.settings.material(id).cloned() else {
        ui.label("Choose a material on the left.");
        if !st.design().material.is_empty() && ui.button("Use no material").clicked() {
            st.doc.edit("Material", |d| d.material.clear());
        }
        return;
    };
    let custom = m.id.starts_with("custom-");
    if custom {
        ui.horizontal(|ui| {
            ui.label("Brand");
            ui.text_edit_singleline(&mut m.brand);
        });
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut m.name);
        });
        ui.horizontal(|ui| {
            for k in [MaterialKind::Adhesive, MaterialKind::Htv, MaterialKind::Other] {
                ui.radio_value(&mut m.kind, k, k.name());
            }
        });
    } else {
        ui.heading(m.label());
        ui.label(RichText::new(m.kind.name()).weak());
    }
    if !m.notes.is_empty() {
        ui.label(&m.notes);
    }
    if m.mirror() {
        ui.label(RichText::new(format!("{} Cut mirrored, shiny side down", ph::FLIP_HORIZONTAL)).small());
    }
    if let Some(p) = &m.press {
        ui.label(RichText::new(format!("Press: {}", p.summary())).small())
            .on_hover_text("Starting points from the maker; check the current sheet of the maker.");
    }
    ui.horizontal(|ui| {
        ui.label("Price");
        ui.add(
            egui::DragValue::new(&mut m.price_per_sqft)
                .range(0.0..=100.0)
                .speed(0.01)
                .prefix(st.settings.pricing.currency.clone())
                .suffix(" / sq ft")
                .fixed_decimals(2),
        );
    });
    // The cut settings on the current cutter.
    ui.separator();
    let cutter = st.settings.cutter();
    let fam = family(cutter.language);
    let saved = st.settings.saved_preset(&m.id);
    // An edit that is not saved yet stays in the window.
    let draft_id = egui::Id::new(("unsaved_preset", m.id.clone(), cutter.name.clone()));
    let draft: Option<CutPreset> = ui.data(|d| d.get_temp(draft_id));
    let mut p = draft.or(saved).unwrap_or(m.preset(fam));
    ui.label(RichText::new(format!("Cut settings on {}", cutter.name)).strong());
    ui.label(
        RichText::new(if saved.is_some() {
            "Your saved settings for this machine."
        } else {
            "Recommended starting point. Make a test cut, then save what works."
        })
        .small()
        .weak(),
    );
    preset_fields(ui, &mut p, fam);
    let dirty = Some(p) != saved && (saved.is_some() || p != m.preset(fam) || draft.is_some());
    if p != draft.or(saved).unwrap_or(m.preset(fam)) || draft.is_some() {
        ui.data_mut(|d| d.insert_temp(draft_id, p));
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                saved.is_none() || dirty,
                egui::Button::new(format!("{} Save for this machine", ph::FLOPPY_DISK)),
            )
            .on_hover_text("Use these settings for this material on this cutter from now on")
            .clicked()
        {
            let mut s = st.settings.clone();
            s.saved_presets
                .retain(|x| !(x.cutter == cutter.name && x.material == m.id));
            s.saved_presets.push(SavedPreset {
                cutter: cutter.name.clone(),
                material: m.id.clone(),
                preset: p,
            });
            st.set_settings(s);
            ui.data_mut(|d| d.remove::<CutPreset>(draft_id));
            st.message = format!("Saved the settings of {} on {}.", m.label(), cutter.name);
        }
        if dirty && ui.button("Undo Changes").clicked() {
            ui.data_mut(|d| d.remove::<CutPreset>(draft_id));
        }
        if saved.is_some()
            && ui
                .button("Recommended")
                .on_hover_text("Forget your settings and use the library values")
                .clicked()
        {
            let mut s = st.settings.clone();
            s.saved_presets
                .retain(|x| !(x.cutter == cutter.name && x.material == m.id));
            st.set_settings(s);
            ui.data_mut(|d| d.remove::<CutPreset>(draft_id));
        }
    });
    if dirty {
        ui.label(
            RichText::new("Not saved yet.")
                .small()
                .color(egui::Color32::from_rgb(230, 150, 20)),
        );
    }
    if custom {
        // The library values of a custom material are its settings.
        match fam {
            CutterFamily::Grams => m.grams = p,
            CutterFamily::Graphtec => m.graphtec = p,
            CutterFamily::Silhouette => m.silhouette = p,
        }
    }
    // Store a change of the material (price, name).
    if st.settings.material(&m.id) != Some(&m) {
        let mut s = st.settings.clone();
        if let Some(x) = s.materials.iter_mut().find(|x| x.id == m.id) {
            *x = m.clone();
        }
        st.set_settings(s);
    }
    ui.separator();
    let is_design = st.design().material == m.id;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                !is_design,
                egui::Button::new(format!("{} Use for the Design", ph::CHECK)),
            )
            .clicked()
        {
            let id = m.id.clone();
            st.doc.edit("Material", |d| d.material = id);
            st.message = format!("Material: {}.", m.label());
        }
        let colors: Vec<_> = st.selected().iter().map(|o| o.color).collect();
        if let Some(c) = colors.first().copied()
            && ui
                .button(format!("Use for {}", c.name()))
                .on_hover_text("Only this color (for example glitter HTV on a regular HTV job)")
                .clicked()
        {
            let id = m.id.clone();
            st.doc.edit("Color Material", |d| {
                d.color_materials.retain(|(x, _)| *x != c);
                d.color_materials.push((c, id));
            });
        }
    });
    if ui
        .checkbox(&mut (st.settings.default_material == m.id), "Default for new designs")
        .changed()
    {
        let mut s = st.settings.clone();
        s.default_material = m.id.clone();
        st.set_settings(s);
    }
    let overrides = st.design().color_materials.clone();
    if !overrides.is_empty() {
        ui.separator();
        ui.label(RichText::new("Colors with their own material").strong());
        for (c, mid) in overrides {
            ui.horizontal(|ui| {
                crate::ribbon::swatch(ui, c, 14.0, false);
                let label = st.settings.material(&mid).map_or(mid.clone(), Material::label);
                ui.label(format!("{}: {label}", c.name()));
                if ui
                    .small_button(ph::X)
                    .on_hover_text("Use the design material")
                    .clicked()
                {
                    st.doc
                        .edit("Color Material", |d| d.color_materials.retain(|(x, _)| *x != c));
                }
            });
        }
    }
}

/// The fields of a cut preset in the units of the cutter family.
pub fn preset_fields(ui: &mut egui::Ui, p: &mut CutPreset, fam: CutterFamily) {
    egui::Grid::new("preset_grid").num_columns(2).show(ui, |ui| {
        if fam == CutterFamily::Silhouette {
            ui.label("Blade depth");
            ui.add(egui::DragValue::new(&mut p.blade_depth).range(1..=10));
            ui.end_row();
        } else {
            ui.label("Blade");
            ui.horizontal(|ui| {
                for deg in [45u32, 60] {
                    if ui.radio(p.blade_deg == deg, format!("{deg}°")).clicked() {
                        p.blade_deg = deg;
                        p.blade_offset_mm = if deg >= 60 { 0.5 } else { 0.25 };
                    }
                }
            });
            ui.end_row();
            ui.label("Blade offset");
            ui.add(
                egui::DragValue::new(&mut p.blade_offset_mm)
                    .range(0.0..=2.0)
                    .speed(0.01)
                    .suffix(" mm"),
            );
            ui.end_row();
        }
        ui.label("Force");
        let unit = fam.force_unit();
        ui.add(
            egui::DragValue::new(&mut p.force)
                .range(1..=600)
                .suffix(if unit.is_empty() {
                    String::new()
                } else {
                    format!(" {unit}")
                }),
        );
        ui.end_row();
        ui.label("Speed");
        let unit = fam.speed_unit();
        ui.add(
            egui::DragValue::new(&mut p.speed)
                .range(1..=100)
                .suffix(if unit.is_empty() {
                    String::new()
                } else {
                    format!(" {unit}")
                }),
        );
        ui.end_row();
        ui.label("Passes");
        ui.add(egui::DragValue::new(&mut p.passes).range(1..=5));
        ui.end_row();
        ui.label("Overcut");
        ui.add(
            egui::DragValue::new(&mut p.overcut_mm)
                .range(0.0..=5.0)
                .speed(0.05)
                .suffix(" mm"),
        );
        ui.end_row();
    });
}

/// The material control of the ribbon: the design material and a button
/// that opens the window.
pub fn ribbon_pick(ui: &mut egui::Ui, st: &mut AppState) {
    let current = st
        .settings
        .material(&st.design().material)
        .map_or("No material".to_string(), Material::label);
    let mut chosen: Option<String> = None;
    egui::ComboBox::from_id_salt("ribbon_material")
        .width(170.0)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for kind in [MaterialKind::Adhesive, MaterialKind::Htv, MaterialKind::Other] {
                let items: Vec<&Material> = st.settings.materials.iter().filter(|m| m.kind == kind).collect();
                if items.is_empty() {
                    continue;
                }
                ui.label(RichText::new(kind.name()).small().weak());
                for m in items {
                    if ui.selectable_label(st.design().material == m.id, m.label()).clicked() {
                        chosen = Some(m.id.clone());
                    }
                }
            }
        });
    if let Some(id) = chosen {
        st.doc.edit("Material", |d| d.material = id);
    }
    let fam = family(st.settings.cutter().language);
    if let Some((m, p, saved)) = crate::cutwin::preset_for(st, None) {
        let mut t = p.summary(fam);
        if saved {
            t.push_str(" ★");
        }
        ui.label(RichText::new(t).small().weak()).on_hover_text(if saved {
            "Your saved settings for this machine"
        } else {
            "Recommended settings (Material window to change and save)"
        });
        if m.mirror() {
            ui.label(RichText::new("HTV: cut mirrored").small().weak());
        }
    }
}
