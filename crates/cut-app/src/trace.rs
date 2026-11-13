//! The Trace Picture window: a logo picture (PNG, JPG, BMP, GIF, TIFF) to
//! vinyl shapes, one for each color (the trace engine is `cut-art`, from
//! ShokujoDX).

use std::sync::{Arc, Mutex};

use cut_art::{TraceOptions, Traced};
use cut_geom::Transform;
use cut_model::{Object, ObjectId, ObjectKind};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;
use image::RgbaImage;

use crate::state::AppState;

/// The state of the window.
#[derive(Default)]
pub struct TraceState {
    pub image: Option<Arc<RgbaImage>>,
    pub name: String,
    pub opts: Option<TraceOptions>,
    /// The result of the last trace (made by a thread).
    result: Arc<Mutex<Option<(u64, Traced)>>>,
    /// The number of the trace that is wanted (the newest settings).
    wanted: u64,
    running: bool,
    texture: Option<(u64, egui::TextureHandle)>,
    original: Option<egui::TextureHandle>,
}

impl TraceState {
    fn opts(&mut self) -> &mut TraceOptions {
        self.opts.get_or_insert_with(|| TraceOptions {
            snap_to: Some(cut_model::VINYL_COLORS.iter().map(|(_, c)| *c).collect()),
            ..Default::default()
        })
    }

    fn start(&mut self) {
        let Some(img) = self.image.clone() else {
            return;
        };
        self.wanted += 1;
        let n = self.wanted;
        let opts = self.opts().clone();
        let out = self.result.clone();
        self.running = true;
        std::thread::spawn(move || {
            let t = cut_art::trace(&img, &opts);
            if let Ok(mut r) = out.lock() {
                // An older trace never replaces a newer one.
                if r.as_ref().is_none_or(|(k, _)| *k < n) {
                    *r = Some((n, t));
                }
            }
        });
    }

    fn done(&self) -> Option<(u64, Traced)> {
        self.result.lock().ok().and_then(|r| r.clone())
    }
}

/// Opens the window with a picture file.
pub fn open_picture(st: &mut AppState, path: &std::path::Path) {
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(e) => {
            st.message = format!("Cannot read {}: {e}", path.display());
            return;
        }
    };
    match cut_art::decode(&data) {
        Ok(img) => {
            let t = &mut st.trace;
            t.image = Some(Arc::new(img));
            t.name = path
                .file_stem()
                .map_or("Picture".into(), |s| s.to_string_lossy().into_owned());
            t.original = None;
            t.texture = None;
            if let Ok(mut r) = t.result.lock() {
                *r = None;
            }
            t.start();
            st.windows.trace = true;
        }
        Err(e) => st.message = format!("Cannot read the picture {}: {e}", path.display()),
    }
}

fn choose_picture(st: &mut AppState) {
    if let Some(p) = rfd::FileDialog::new()
        .add_filter("Pictures", &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff"])
        .pick_file()
    {
        open_picture(st, &p);
    }
}

fn texture(ctx: &egui::Context, name: &str, img: &RgbaImage) -> egui::TextureHandle {
    let size = [img.width() as usize, img.height() as usize];
    let ci = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
}

pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.trace {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("trace_window");
    let w = egui::Window::new(format!("{}  Trace Picture", ph::IMAGE))
        .id(id)
        .open(&mut open)
        .resizable(false);
    let u = st.settings.units;
    crate::dock::docked(w, ctx, id, st.canvas_rect).show(ctx, |ui| {
        ui.set_width(460.0);
        if ui.button(format!("{} Choose Picture…", ph::FOLDER_OPEN)).clicked() {
            choose_picture(st);
        }
        let Some(img) = st.trace.image.clone() else {
            ui.label("Choose a logo or a picture with a few flat colors (PNG works best).");
            return;
        };
        // The result of the thread.
        let done = st.trace.done();
        if let Some((n, t)) = &done {
            if *n == st.trace.wanted {
                st.trace.running = false;
            }
            if st.trace.texture.as_ref().is_none_or(|(k, _)| k != n) {
                st.trace.texture = Some((*n, texture(ctx, "trace_result", &t.preview)));
            }
        }
        if st.trace.original.is_none() {
            st.trace.original = Some(texture(ctx, "trace_original", &img));
        }
        ui.horizontal(|ui| {
            let side = 220.0;
            let aspect = img.height() as f32 / img.width().max(1) as f32;
            let size = egui::vec2(side, (side * aspect).min(260.0));
            if let Some(t) = &st.trace.original {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Picture").small().weak());
                    ui.add(egui::Image::new(t).fit_to_exact_size(size));
                });
            }
            if let Some((_, t)) = &st.trace.texture {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Colors found").small().weak());
                    ui.add(egui::Image::new(t).fit_to_exact_size(size));
                });
            }
        });
        let mut changed = false;
        let o = st.trace.opts();
        egui::Grid::new("trace_grid").num_columns(2).show(ui, |ui| {
            ui.label("Colors");
            changed |= ui.add(egui::Slider::new(&mut o.colors, 2..=16)).changed();
            ui.end_row();
            ui.label("Smoothness")
                .on_hover_text("Low: sharp detail; high: smooth curves");
            changed |= ui
                .add(egui::Slider::new(&mut o.smooth_px, 0.3..=3.0).fixed_decimals(1))
                .changed();
            ui.end_row();
            ui.label("Remove specks")
                .on_hover_text("Areas smaller than this many pixels go");
            changed |= ui
                .add(egui::Slider::new(&mut o.min_area_px, 1..=400).logarithmic(true))
                .changed();
            ui.end_row();
            ui.label("Width");
            if let Some(v) = crate::panels::length_field(ui, u, o.width_mm, 5.0) {
                o.width_mm = v;
            }
            ui.end_row();
        });
        changed |= ui.checkbox(&mut o.drop_background, "Remove the background").changed();
        let mut snap = o.snap_to.is_some();
        if ui
            .checkbox(&mut snap, "Use vinyl colors")
            .on_hover_text("Each color becomes the nearest color of the vinyl palette")
            .changed()
        {
            o.snap_to = snap.then(|| cut_model::VINYL_COLORS.iter().map(|(_, c)| *c).collect());
            changed = true;
        }
        let width = o.width_mm;
        if changed {
            st.trace.start();
        }
        if st.trace.running {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Tracing…");
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        let Some((n, t)) = done else {
            return;
        };
        let height = t.size_mm.1 * width / t.size_mm.0.max(1e-9);
        ui.label(
            RichText::new(format!(
                "{} color(s), {} × {}",
                t.shapes.len(),
                u.fmt(width),
                u.fmt(height)
            ))
            .weak(),
        );
        ui.horizontal(|ui| {
            for (c, _) in &t.shapes {
                crate::ribbon::swatch(ui, *c, 16.0, false).on_hover_text(c.name());
            }
        });
        let ready = !st.trace.running && n == st.trace.wanted && !t.shapes.is_empty();
        if ui
            .add_enabled(ready, egui::Button::new(format!("{} Add to Design", ph::PLUS)))
            .clicked()
        {
            add_traced(st, &t, width);
        }
    });
    if !open {
        st.windows.trace = false;
    }
}

fn add_traced(st: &mut AppState, t: &Traced, width_mm: f64) {
    let k = width_mm / t.size_mm.0.max(1e-9);
    let a = st.design().media.cut_area();
    let to = Transform::scale(k, k).then(Transform::translate(a.min.x, a.min.y));
    let base = st.trace.name.clone();
    let shapes = t.shapes.clone();
    let ids = st.doc.edit("Trace Picture", |d| {
        shapes
            .into_iter()
            .map(|(c, path)| {
                d.add(Object {
                    id: ObjectId(0),
                    name: format!("{base} {}", c.name()),
                    kind: ObjectKind::Shape,
                    path: path.transformed(&to),
                    color: c,
                    visible: true,
                    locked: false,
                    cut: true,
                    print: false,
                })
            })
            .collect::<Vec<_>>()
    });
    st.message = format!("Traced {} color(s) from {base}.", ids.len());
    st.selection = ids;
    st.fit_requested = true;
}
