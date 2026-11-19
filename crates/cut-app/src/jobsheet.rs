//! The job sheet: a printed page for the operator with the job details,
//! the layout with numbered decals, the decal list with sizes and
//! quantities, and for each color the vinyl and the machine settings, so
//! the operator can load the layout, load the vinyl and run the job.
//! Also the Job Info window, where the fields (Job #, Customer and the
//! user's own fields) are filled in.

use cut_formats::pdf_out::{self, Page};
use cut_geom::{BBox, Point, Transform};
use cut_model::materials::material_of;
use cut_model::quote::{money, pieces};
use cut_model::{Design, Rgb};
use eframe::egui;
use egui_phosphor::regular as ph;

use crate::settings::family;
use crate::state::AppState;

const MARGIN: f64 = 12.0;
const GRAY: Rgb = Rgb(110, 110, 110);
const LIGHT: Rgb = Rgb(225, 225, 225);
const INK: Rgb = Rgb(20, 20, 20);

/// The fields of the job: the user's fields first, then any others that the
/// design has.
pub fn fields(st: &AppState) -> Vec<(String, String)> {
    let d = st.design();
    let mut out: Vec<(String, String)> = st
        .settings
        .job_fields
        .iter()
        .map(|f| {
            let v = d
                .job_info
                .iter()
                .find(|(k, _)| k == f)
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            (f.clone(), v)
        })
        .collect();
    for (k, v) in &d.job_info {
        if !out.iter().any(|(f, _)| f == k) {
            out.push((k.clone(), v.clone()));
        }
    }
    out
}

/// The Job Info window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.job_info {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("job_info_window");
    let w = egui::Window::new(format!("{}  Job Info", ph::CLIPBOARD_TEXT))
        .id(id)
        .open(&mut open)
        .resizable(false);
    crate::dock::docked(w, ctx, id, st.canvas_rect).show(ctx, |ui| {
        ui.set_width(330.0);
        let mut f = fields(st);
        let mut changed = false;
        let mut remove: Option<String> = None;
        egui::Grid::new("job_fields").num_columns(3).show(ui, |ui| {
            for (k, v) in &mut f {
                ui.label(k.as_str());
                changed |= ui.add(egui::TextEdit::singleline(v).desired_width(200.0)).changed();
                if ui
                    .small_button(ph::X)
                    .on_hover_text("Remove this field (also from new jobs)")
                    .clicked()
                {
                    remove = Some(k.clone());
                }
                ui.end_row();
            }
        });
        if changed {
            let info: Vec<(String, String)> = f.iter().filter(|(_, v)| !v.is_empty()).cloned().collect();
            st.doc.edit_merged("Job Info", "job_info", |d| d.job_info = info);
        }
        if let Some(k) = remove {
            let mut s = st.settings.clone();
            s.job_fields.retain(|x| *x != k);
            st.set_settings(s);
            st.doc.edit("Job Info", |d| d.job_info.retain(|(x, _)| *x != k));
        }
        ui.separator();
        let new_id = egui::Id::new("new_job_field");
        let mut name = ui.data(|d| d.get_temp::<String>(new_id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut name)
                    .hint_text("New field, as PO number")
                    .desired_width(200.0),
            );
            if ui
                .add_enabled(!name.trim().is_empty(), egui::Button::new(format!("{} Add", ph::PLUS)))
                .on_hover_text("Add the field; it is saved for new jobs too")
                .clicked()
            {
                let mut s = st.settings.clone();
                if !s.job_fields.iter().any(|x| x == name.trim()) {
                    s.job_fields.push(name.trim().to_string());
                }
                st.set_settings(s);
                name.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(new_id, name));
        ui.horizontal(|ui| {
            ui.label("Shop name");
            let mut shop = st.settings.shop_name.clone();
            if ui.text_edit_singleline(&mut shop).changed() {
                let mut s = st.settings.clone();
                s.shop_name = shop;
                st.set_settings(s);
            }
        });
        ui.checkbox(&mut st.quote_on_sheet, "Put the quote on the job sheet");
        if ui.button(format!("{} Job Sheet…", ph::PRINTER)).clicked() {
            save(st);
        }
    });
    if !open {
        st.windows.job_info = false;
    }
}

/// The area of the layout picture: the design with the media width.
fn layout_box(d: &Design) -> BBox {
    let mut b = BBox::new(Point::ZERO, Point::new(d.media.width_mm, 1.0));
    if let Some(db) = d.bbox(None) {
        b = b.union(db);
        b.max.y = db.max.y + 5.0;
    }
    if let Some(m) = d.marks {
        b = b.union(m.rect);
    }
    if !d.media.roll {
        b = b.union(d.media.rect());
    }
    b
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The job sheet as PDF pages.
pub fn pages(st: &mut AppState) -> Vec<Page> {
    let d = st.design().clone();
    let u = st.settings.units;
    let mut pages = Vec::new();
    let mut p = Page::letter();
    let (pw, ph_) = (p.w_mm, p.h_mm);
    let right = pw - MARGIN;
    // Title.
    p.text(MARGIN, 20.0, 18.0, true, INK, "JOB SHEET");
    let shop = if st.settings.shop_name.is_empty() {
        "GinkgoCut".to_string()
    } else {
        st.settings.shop_name.clone()
    };
    // A part of a job: its barcode at the top right (a floor scanner opens
    // the part from it), the shop name and the date at its left.
    let mut text_right = right;
    if let Some(link) = st.part.clone() {
        let code = link.barcode();
        let module = 0.33;
        let bw = crate::part::barcode_width(&code, module);
        crate::part::barcode(&mut p, &code, right - bw, 5.0, module, 11.0);
        let cw = pdf_out::text_width(&code, 8.0, true);
        p.text(right - bw / 2.0 - cw / 2.0, 19.8, 8.0, true, INK, &code);
        text_right = right - bw - 3.0;
    }
    let w = pdf_out::text_width(&shop, 11.0, true);
    p.text(text_right - w, 16.0, 11.0, true, INK, &shop);
    let date = today();
    let w = pdf_out::text_width(&date, 9.0, false);
    p.text(text_right - w, 21.0, 9.0, false, GRAY, &date);
    p.line(Point::new(MARGIN, 24.0), Point::new(right, 24.0), INK, 0.4);
    // Job fields, two columns.
    let mut y = 31.0;
    let f: Vec<(String, String)> = fields(st);
    let col_w = (right - MARGIN) / 2.0;
    for (k, (name, value)) in f.iter().enumerate() {
        let x = MARGIN + (k % 2) as f64 * col_w;
        let yy = y + (k / 2) as f64 * 6.5;
        p.text(x, yy, 8.0, true, GRAY, &format!("{name}:"));
        let lw = pdf_out::text_width(&format!("{name}: "), 8.0, true);
        p.text_fit(
            x + lw.max(22.0),
            yy,
            10.0,
            false,
            INK,
            value,
            col_w - lw.max(22.0) - 3.0,
        );
    }
    y += f.len().div_ceil(2) as f64 * 6.5 + 2.0;
    // The layout picture.
    let groups = pieces(&d);
    let lb = layout_box(&d);
    let box_w = right - MARGIN;
    let box_h = 92.0;
    let k = (box_w / lb.width().max(1.0)).min(box_h / lb.height().max(1.0));
    let ox = MARGIN + (box_w - lb.width() * k) / 2.0;
    let to = Transform::translate(-lb.min.x, -lb.min.y)
        .then(Transform::scale(k, k))
        .then(Transform::translate(ox, y));
    p.rect(MARGIN, y - 1.0, box_w, box_h + 2.0, None, Some((LIGHT, 0.3)));
    let media = BBox::new(
        Point::new(0.0, lb.min.y.max(0.0)),
        Point::new(d.media.width_mm, lb.max.y),
    );
    let mr = BBox::new(to.apply(media.min), to.apply(media.max));
    p.rect(
        mr.min.x,
        mr.min.y,
        mr.width(),
        mr.height(),
        Some(Rgb(248, 248, 246)),
        Some((GRAY, 0.2)),
    );
    for o in d.objects.iter().filter(|o| o.visible) {
        let path = o.path.transformed(&to);
        if o.cut || o.print {
            p.fill_path(&path, o.color);
        }
        p.stroke_path(&path, if o.color.luma() > 0.8 { GRAY } else { o.color }, 0.15);
    }
    if let Some(m) = d.marks {
        for r in m.shapes() {
            let r = BBox::new(to.apply(r.min), to.apply(r.max));
            p.rect(
                r.min.x,
                r.min.y,
                r.width().max(0.3),
                r.height().max(0.3),
                Some(INK),
                None,
            );
        }
    }
    // Numbers on the decals.
    for o in d.objects.iter().filter(|o| o.visible && o.cut) {
        let Some(n) = groups.iter().position(|(name, c, _)| *name == o.name && *c == o.color) else {
            continue;
        };
        let Some(b) = o.bbox() else {
            continue;
        };
        let c = to.apply(b.center());
        let label = format!("{}", n + 1);
        let tw = pdf_out::text_width(&label, 7.0, true);
        p.rect(
            c.x - tw / 2.0 - 1.0,
            c.y - 2.0,
            tw + 2.0,
            3.6,
            Some(Rgb(255, 255, 255)),
            Some((INK, 0.2)),
        );
        p.text(c.x - tw / 2.0, c.y + 1.0, 7.0, true, INK, &label);
    }
    // Width and length of the layout.
    let used = d.bbox(None).map_or(0.0, |b| b.max.y);
    p.text(
        MARGIN,
        y + box_h + 5.0,
        8.0,
        false,
        GRAY,
        &format!(
            "Layout: {} media, {} wide, {} long. Feed the {} edge into the cutter; the cut starts at the {} (red dot).",
            d.media.name,
            u.fmt(d.media.width_mm),
            u.fmt(used),
            if d.media.feed_bottom { "BOTTOM" } else { "top" },
            if d.media.feed_bottom {
                "bottom right"
            } else {
                "top left"
            }
        ),
    );
    y += box_h + 12.0;
    // The decals.
    p.text(MARGIN, y, 11.0, true, INK, "Decals");
    y += 5.0;
    let cols = [
        MARGIN,
        MARGIN + 9.0,
        MARGIN + 72.0,
        MARGIN + 110.0,
        MARGIN + 140.0,
        right - 12.0,
    ];
    let head = ["#", "Decal", "Size", "Color", "Material", "Qty"];
    p.rect(MARGIN, y - 3.8, right - MARGIN, 5.2, Some(LIGHT), None);
    for (x, h) in cols.iter().zip(head) {
        p.text(*x + 1.0, y, 8.0, true, INK, h);
    }
    y += 5.5;
    let total_qty: usize = groups.iter().map(|g| g.2).sum();
    for (n, (name, color, qty)) in groups.iter().enumerate() {
        if y > ph_ - 25.0 {
            pages.push(std::mem::replace(&mut p, Page::letter()));
            y = 20.0;
        }
        let ids: Vec<_> = d
            .objects
            .iter()
            .filter(|o| o.name == *name && o.color == *color)
            .map(|o| o.id)
            .take(1)
            .collect();
        let size = d.bbox(Some(&ids)).map_or(String::new(), |b| {
            format!("{} × {}", u.fmt(b.width()), u.fmt(b.height()))
        });
        let mat = st
            .settings
            .material(material_of(&d, *color))
            .map_or("-".to_string(), |m| m.label());
        p.text(cols[0] + 1.0, y, 9.0, true, INK, &format!("{}", n + 1));
        p.text_fit(cols[1] + 1.0, y, 9.0, false, INK, name, cols[2] - cols[1] - 2.0);
        p.text(cols[2] + 1.0, y, 9.0, false, INK, &size);
        p.rect(cols[3] + 1.0, y - 3.0, 3.5, 3.5, Some(*color), Some((GRAY, 0.15)));
        p.text_fit(cols[3] + 6.0, y, 9.0, false, INK, color.name(), cols[4] - cols[3] - 7.0);
        p.text_fit(cols[4] + 1.0, y, 9.0, false, INK, &mat, cols[5] - cols[4] - 2.0);
        p.text(cols[5] + 1.0, y, 9.0, true, INK, &format!("{qty}"));
        p.line(Point::new(MARGIN, y + 1.6), Point::new(right, y + 1.6), LIGHT, 0.2);
        y += 6.0;
    }
    p.text(cols[4] + 1.0, y, 9.0, true, INK, "Total pieces");
    p.text(cols[5] + 1.0, y, 9.0, true, INK, &format!("{total_qty}"));
    y += 9.0;
    // Each color: the vinyl and the machine settings.
    let cutter = st.settings.cutter();
    let fam = family(cutter.language);
    for c in d.cut_colors() {
        if y > ph_ - 40.0 {
            pages.push(std::mem::replace(&mut p, Page::letter()));
            y = 20.0;
        }
        let eff = crate::cutwin::effective_design(st, Some(c));
        let job = cut_model::job::build(
            &eff,
            &cut_model::job::JobOptions {
                color: Some(c),
                only: None,
            },
        );
        let cut = crate::cutwin::effective_cutter(st, Some(c));
        let secs = job.seconds(cut.estimate_speed_cm_s, eff.settings.passes);
        let preset = crate::cutwin::preset_for(st, Some(c));
        p.rect(MARGIN, y - 4.0, 5.0, 5.0, Some(c), Some((GRAY, 0.2)));
        let mat = preset
            .as_ref()
            .map_or("No material (design cut settings)".to_string(), |(m, _, _)| {
                format!("{} ({})", m.label(), m.kind.name())
            });
        p.text(MARGIN + 7.0, y, 11.0, true, INK, &format!("{}  -  {mat}", c.name()));
        y += 5.5;
        let mut lines = vec![format!(
            "Cutter: {}   Port: {}   Force {}{}   Speed {}{}",
            cutter.name,
            if cutter.port.is_empty() {
                "-"
            } else {
                cutter.port.as_str()
            },
            cut.force,
            fam.force_unit(),
            cut.speed,
            if fam.speed_unit().is_empty() {
                String::new()
            } else {
                format!(" {}", fam.speed_unit())
            },
        )];
        if let Some((_, pr, saved)) = &preset {
            lines.push(format!(
                "Blade: {}   Blade offset {} mm   Overcut {} mm   Passes {}{}",
                if fam == cut_model::materials::CutterFamily::Silhouette {
                    format!("depth {}", pr.blade_depth)
                } else {
                    format!("{}°", pr.blade_deg)
                },
                pr.blade_offset_mm,
                pr.overcut_mm,
                pr.passes,
                if *saved {
                    "   (machine settings)"
                } else {
                    "   (recommended)"
                }
            ));
        }
        let s = &eff.settings;
        lines.push(format!(
            "Mirror: {}   Weed box: {}   Weed lines: {}   Inside first: {}   Cut: {} in about {}",
            if s.mirror { "YES" } else { "no" },
            if s.weed_box { "yes" } else { "no" },
            if s.weed_lines { "yes" } else { "no" },
            if s.inside_first { "yes" } else { "no" },
            u.fmt(job.cut_length() * f64::from(s.passes)),
            crate::panels::time_text(secs)
        ));
        if let Some((m, _, _)) = &preset
            && let Some(pr) = &m.press
        {
            lines.push(format!("Heat press: {}", pr.summary()));
        }
        for l in lines {
            p.text_fit(MARGIN + 7.0, y, 8.5, false, INK, &l, right - MARGIN - 7.0);
            y += 4.6;
        }
        y += 3.0;
    }
    // The quote.
    if st.quote_on_sheet {
        if y > ph_ - 30.0 {
            pages.push(std::mem::replace(&mut p, Page::letter()));
            y = 20.0;
        }
        let q = crate::quote_ui::compute(st);
        let pr = &st.settings.pricing;
        p.line(Point::new(MARGIN, y - 3.0), Point::new(right, y - 3.0), LIGHT, 0.3);
        p.text(MARGIN, y + 2.0, 11.0, true, INK, "Quote");
        p.text(
            MARGIN + 20.0,
            y + 2.0,
            10.0,
            false,
            INK,
            &format!(
                "{} run(s) x {} piece(s): {}   ({} each)",
                q.runs,
                q.pieces,
                money(pr, q.total),
                money(pr, q.per_piece)
            ),
        );
    }
    pages.push(p);
    let n = pages.len();
    for (i, pg) in pages.iter_mut().enumerate() {
        pg.text(
            MARGIN,
            ph_ - 8.0,
            7.0,
            false,
            GRAY,
            &format!("GinkgoCut {}   Page {} of {n}", env!("CARGO_PKG_VERSION"), i + 1),
        );
    }
    let _ = pw;
    pages
}

/// Saves the job sheet and opens it (to print).
pub fn save(st: &mut AppState) {
    let base = st
        .file
        .as_ref()
        .and_then(|f| f.file_stem())
        .map_or("job".into(), |s| s.to_string_lossy().into_owned());
    let Some(path) = rfd::FileDialog::new()
        .add_filter("PDF", &["pdf"])
        .set_file_name(format!("{base} job sheet.pdf"))
        .save_file()
    else {
        return;
    };
    let pages = pages(st);
    let data = pdf_out::write(&pages, &format!("{base} job sheet"));
    match std::fs::write(&path, data) {
        Ok(()) => {
            open_file(&path);
            st.message = format!("Saved the job sheet {}.", path.display());
        }
        Err(e) => st.message = format!("Cannot save the job sheet: {e}"),
    }
}

/// Opens a file in its program (to print a PDF).
pub fn open_file(path: &std::path::Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::Path;

    #[test]
    fn a_job_sheet_has_the_fields_the_decals_and_the_settings() {
        let mut st = AppState::new(crate::settings::Settings::default());
        st.add_shape(
            "Logo",
            Path::rect(BBox::new(Point::new(10.0, 10.0), Point::new(60.0, 40.0))),
        );
        st.run(crate::ribbon::Cmd::Duplicate, &egui::Context::default());
        st.doc.edit("Job Info", |d| {
            d.job_info = vec![
                ("Customer".into(), "Main St Diner".into()),
                ("PO number".into(), "1234".into()),
            ];
        });
        let f = fields(&st);
        assert_eq!(f[1], ("Customer".to_string(), "Main St Diner".to_string()));
        assert_eq!(
            f.last().unwrap().0,
            "PO number",
            "a field of the design that is not in the settings"
        );
        let pages = pages(&mut st);
        let data = pdf_out::write(&pages, "t");
        let text = String::from_utf8_lossy(&data);
        assert!(text.contains("(Main St Diner)"));
        assert!(
            text.contains(r"Oracal 651 Intermediate Permanent \(Adhesive vinyl\)"),
            "the material"
        );
        assert!(text.contains("Force 60g"), "the machine settings");
        // Two copies of one decal: quantity 2.
        assert!(text.contains("(2)"));
    }
}
