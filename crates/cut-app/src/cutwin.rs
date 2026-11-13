//! Cutting: the Send to Cutter window, the test cut, cut files and the
//! port.
//!
//! A sign shop cuts one color at a time: load the vinyl of the color, send
//! the color, weed, then the next color. The window lists the colors of
//! the design with a Send and a Save button for each.

use std::io::Write as _;

use cut_formats::CutterProfile;
use cut_model::job::{self, CutJob, JobOptions};
use cut_model::materials::{CutPreset, Material, material_of};
use cut_model::{Design, Rgb};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;

use crate::settings::family;
use crate::state::AppState;

/// The path that the operating system opens for a port name: `COM3`
/// becomes `\\.\COM3` on Windows (a COM port above 9 needs it).
pub fn port_path(port: &str) -> String {
    let p = port.trim();
    let upper = p.to_ascii_uppercase();
    let is_dev = (upper.starts_with("COM") || upper.starts_with("LPT"))
        && upper.len() > 3
        && upper[3..].chars().all(|c| c.is_ascii_digit());
    if cfg!(windows) && is_dev {
        format!(r"\\.\{p}")
    } else {
        p.to_string()
    }
}

/// Writes the bytes to the port, the shared printer or the file of the
/// cutter profile.
pub fn send_bytes(port: &str, data: &[u8]) -> std::io::Result<()> {
    if port.trim().is_empty() {
        return Err(std::io::Error::other(
            "no port is set. Open Cutter Setup and type the port (for example COM3 or \\\\localhost\\Cutter).",
        ));
    }
    let path = port_path(port);
    let device = path.starts_with(r"\\") || path.starts_with("/dev/");
    let mut f = if device {
        std::fs::OpenOptions::new().write(true).open(&path)?
    } else {
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)?
    };
    f.write_all(data)?;
    f.flush()
}

/// The cutter commands of all panels of a job, one after the other.
pub fn job_bytes(job: &CutJob, d: &Design, cutter: &CutterProfile) -> Vec<Vec<u8>> {
    job.panels
        .iter()
        .map(|p| cutter.write(&p.knife_lines(&d.settings)))
        .collect()
}

/// The material of `color` (or of the design), its cut settings on the
/// current cutter, and whether these are the user's saved settings (else
/// the library values).
pub fn preset_for(st: &AppState, color: Option<Rgb>) -> Option<(Material, CutPreset, bool)> {
    let d = st.design();
    let id = match color {
        Some(c) => material_of(d, c).to_string(),
        None => d.material.clone(),
    };
    let m = st.settings.material(&id)?.clone();
    let fam = family(st.settings.cutter().language);
    Some(match st.settings.saved_preset(&id) {
        Some(p) => (m, p, true),
        None => {
            let p = m.preset(fam);
            (m, p, false)
        }
    })
}

/// The design with the cut settings of the material of `color`: blade
/// offset, overcut, passes, and the mirror of HTV.
pub fn effective_design(st: &AppState, color: Option<Rgb>) -> Design {
    let mut d = st.design().clone();
    if let Some((m, p, _)) = preset_for(st, color) {
        d.settings.blade_offset_mm = p.blade_offset_mm;
        d.settings.overcut_mm = p.overcut_mm;
        d.settings.passes = p.passes.max(1);
        d.settings.mirror |= m.mirror();
    }
    d
}

/// The cutter with the force and speed of the material of `color`.
pub fn effective_cutter(st: &AppState, color: Option<Rgb>) -> CutterProfile {
    let mut c = st.settings.cutter();
    if let Some((_, p, _)) = preset_for(st, color) {
        c.force = p.force;
        c.speed = p.speed;
    }
    c
}

fn job_for(st: &AppState, color: Option<Rgb>) -> (CutJob, Design, CutterProfile) {
    let only = st.cut_selection_only.then(|| st.selection.clone());
    let d = effective_design(st, color);
    let job = job::build(&d, &JobOptions { color, only });
    (job, d, effective_cutter(st, color))
}

/// Sends one tile of a job (the user loads the media again between tiles,
/// so each tile has its own button).
fn send(st: &mut AppState, color: Option<Rgb>, what: &str, tile: usize) {
    let (job, d, cutter) = job_for(st, color);
    let data = job_bytes(&job, &d, &cutter);
    let Some(bytes) = data.get(tile) else {
        return;
    };
    st.message = match send_bytes(&cutter.port, bytes) {
        Ok(()) => format!("Sent {what} to {} ({} bytes).", cutter.port, bytes.len()),
        Err(e) => format!("Cannot send {what}: {e}"),
    };
}

/// Cuts the test square at the origin of the cut area, with the settings
/// of the design material.
pub fn test_cut(st: &mut AppState) {
    if !st.settings.cutter().language.sends() {
        st.message = "A Cricut machine takes no test cut from GinkgoCut: use the test cut of Design Space.".into();
        return;
    }
    let d = effective_design(st, None);
    let panel = job::test_cut(d.media.cut_area().min, &d.settings);
    let cutter = effective_cutter(st, None);
    let bytes = cutter.write(&panel.knife_lines(&d.settings));
    st.message = match send_bytes(&cutter.port, &bytes) {
        Ok(()) => format!(
            "Test cut sent to {}. Weed it: the right angle of the triangle must be at the top left, as on the canvas.",
            cutter.port
        ),
        Err(e) => format!("Cannot send the test cut: {e}"),
    };
}

/// Saves the cutter commands of the job (`color` or all) to a file.
pub fn save_cut_file(st: &mut AppState, color: Option<Rgb>) {
    if !st.settings.cutter().language.sends() {
        st.export_cricut();
        return;
    }
    let (job, d, cutter) = job_for(st, color);
    if job.is_empty() {
        st.message = "Nothing to cut.".into();
        return;
    }
    let ext = cutter.language.extension();
    let base = st
        .file
        .as_ref()
        .and_then(|f| f.file_stem())
        .map_or("design".into(), |s| s.to_string_lossy().into_owned());
    let suffix = color.map_or(String::new(), |c| format!("-{}", c.name().replace(' ', "-")));
    let Some(path) = rfd::FileDialog::new()
        .add_filter(cutter.language.name(), &[ext])
        .set_file_name(format!("{base}{suffix}.{ext}"))
        .save_file()
    else {
        return;
    };
    let files = job_bytes(&job, &d, &cutter);
    let mut written = Vec::new();
    for (k, bytes) in files.iter().enumerate() {
        let p = if files.len() == 1 {
            path.clone()
        } else {
            let stem = path
                .file_stem()
                .map_or("cut".into(), |s| s.to_string_lossy().into_owned());
            path.with_file_name(format!("{stem}-tile{}.{ext}", k + 1))
        };
        if let Err(e) = std::fs::write(&p, bytes) {
            st.message = format!("Cannot save {}: {e}", p.display());
            return;
        }
        written.push(p);
    }
    st.message = format!("Saved {} cut file(s): {}", written.len(), written[0].display());
}

/// The Send to Cutter window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.cut {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("cut_window");
    let w = egui::Window::new(format!("{}  Send to Cutter", ph::PAPER_PLANE_TILT))
        .id(id)
        .open(&mut open)
        .resizable(false)
        .default_width(330.0);
    crate::dock::docked(w, ctx, id, st.canvas_rect).show(ctx, |ui| {
        let cutter = st.settings.cutter();
        ui.horizontal(|ui| {
            ui.label(RichText::new(&cutter.name).strong());
            if ui.small_button(ph::GEAR).on_hover_text("Cutter Setup").clicked() {
                st.windows.cutter = true;
            }
        });
        let port = if !cutter.language.sends() {
            RichText::new("Design Space file").weak()
        } else if cutter.port.is_empty() {
            RichText::new("No port is set: open Cutter Setup.").color(egui::Color32::from_rgb(230, 150, 20))
        } else {
            RichText::new(format!("Port: {}", cutter.port)).weak()
        };
        ui.label(port);
        let s = &effective_design(st, None).settings;
        let mut opts = Vec::new();
        if s.mirror {
            opts.push("mirrored");
        }
        if s.weed_box {
            opts.push("weed box");
        }
        if s.weed_lines {
            opts.push("weed lines");
        }
        if s.tiling.on {
            opts.push("tiles");
        }
        if !opts.is_empty() {
            ui.label(RichText::new(format!("Options: {}", opts.join(", "))).weak());
        }
        if !cutter.language.sends() {
            ui.separator();
            ui.label(
                "Cricut machines cut from Cricut Design Space. Export the design: each color is a layer, at its real size.",
            );
            if ui
                .button(format!("{} Export for Cricut Design Space…", ph::EXPORT))
                .clicked()
            {
                st.export_cricut();
            }
            ui.label(
                RichText::new("In Design Space: Upload, choose the file, then Insert. Set the material there; turn on Mirror for HTV.")
                    .small()
                    .weak(),
            );
            return;
        }
        ui.checkbox(&mut st.cut_selection_only, "Selected objects only");
        ui.separator();
        if st.cut_colors.is_empty() || st.cut_colors.len() != st.design().cut_colors().len() {
            st.refresh_cut_colors();
        }
        if st.cut_colors.is_empty() {
            ui.label("Nothing to cut. Draw, type or import a design first.");
            return;
        }
        ui.label(RichText::new("Cut one color at a time:").strong());
        let colors = st.cut_colors.clone();
        let fam = family(cutter.language);
        egui::Grid::new("cut_colors")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                for (c, _) in &colors {
                    let (job, d, cut) = job_for(st, Some(*c));
                    let preset = preset_for(st, Some(*c));
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            crate::ribbon::swatch(ui, *c, 18.0, false);
                            ui.label(RichText::new(c.name()).strong());
                        });
                        match &preset {
                            Some((m, p, saved)) => {
                                ui.label(RichText::new(m.label()).small());
                                let mut tip = p.summary(fam);
                                if m.mirror() {
                                    tip.push_str(", mirrored");
                                }
                                if *saved {
                                    tip.push_str(" (your settings)");
                                }
                                ui.label(RichText::new(tip).small().weak());
                            }
                            None => {
                                ui.label(RichText::new("No material: the design settings").small().weak());
                            }
                        }
                    });
                    let secs = job.seconds(cut.estimate_speed_cm_s, d.settings.passes);
                    ui.label(RichText::new(crate::panels::time_text(secs)).weak())
                        .on_hover_text("About how long the cut takes");
                    let tiles = job.panels.len();
                    ui.horizontal(|ui| {
                        if tiles <= 1 {
                            if ui
                                .add_enabled(
                                    !job.is_empty(),
                                    egui::Button::new(format!("{} Send", ph::PAPER_PLANE_TILT)),
                                )
                                .on_hover_text("Load this vinyl, then send")
                                .clicked()
                            {
                                send(st, Some(*c), c.name(), 0);
                            }
                        } else {
                            ui.menu_button(format!("{} Send tile", ph::PAPER_PLANE_TILT), |ui| {
                                for (k, p) in job.panels.iter().enumerate() {
                                    if ui.button(format!("Tile {}-{}", p.row + 1, p.col + 1)).clicked() {
                                        send(st, Some(*c), &format!("{} tile {}", c.name(), k + 1), k);
                                    }
                                }
                            });
                        }
                    });
                    if ui
                        .button(ph::DOWNLOAD_SIMPLE)
                        .on_hover_text("Save a cut file of this color")
                        .clicked()
                    {
                        save_cut_file(st, Some(*c));
                    }
                    ui.end_row();
                }
            });
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button(format!("{} Test Cut", ph::TEST_TUBE))
                .on_hover_text("A 1 in square with a triangle, at the origin")
                .clicked()
            {
                test_cut(st);
            }
            if ui
                .button(format!("{} Save All Colors…", ph::DOWNLOAD_SIMPLE))
                .on_hover_text("One cut file with all colors (for a single color or a print-and-cut contour)")
                .clicked()
            {
                save_cut_file(st, None);
            }
        });
        ui.checkbox(&mut st.show_cut_preview, "Show the cut preview");
    });
    if !open {
        st.windows.cut = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_names() {
        if cfg!(windows) {
            assert_eq!(port_path("COM12"), r"\\.\COM12");
            assert_eq!(port_path("lpt1"), r"\\.\lpt1");
        }
        assert_eq!(port_path(r"\\localhost\Cutter"), r"\\localhost\Cutter");
        assert_eq!(port_path("COMMON.plt"), "COMMON.plt");
        assert!(send_bytes("", b"IN;").is_err());
    }

    #[test]
    fn send_to_a_file() {
        let dir = std::env::temp_dir().join(format!("ginkgocut-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("out.plt");
        send_bytes(f.to_str().unwrap(), b"IN;PU0,0;").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"IN;PU0,0;");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
