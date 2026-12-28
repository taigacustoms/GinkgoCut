//! A part from Uji-Bridge (milestone G2).
//!
//! Uji-Bridge "Send to GinkgoCut" makes the part folder on the job server
//! and opens GinkgoCut with its `part.json`:
//!
//! ```text
//! jobs\1042\parts\01-vinyl\
//!   part.json        the ticket: job, customer, what to make, the art
//!   art\             the art of the part
//!   design.gcut      the design (Save to Job)
//!   sheet.pdf        the job sheet on Letter with the barcode (Save to Job)
//!   sheet-4x6.pdf    the same on a 4 × 6 in thermal label (Save to Job)
//! ```
//!
//! GinkgoCut opens the saved design if there is one, else it imports the
//! art into a new design. The job fields come from the ticket. **Save to
//! Job** writes the design and both sheets into the part folder, where
//! Uji-Bridge (Nest Sheet) and GinkgoCutFL (scan) find them.

use std::path::{Path, PathBuf};

use cut_formats::pdf_out::{self, Page};
use cut_geom::{BBox, Point, Transform};
use cut_model::Rgb;
use cut_model::quote::pieces;
use shop_job::PartTicket;
use shop_job::code128;

use crate::state::AppState;

pub const TICKET: &str = "part.json";
pub const DESIGN: &str = "design.gcut";
pub const SHEET: &str = "sheet.pdf";
pub const LABEL: &str = "sheet-4x6.pdf";

const INK: Rgb = Rgb(0, 0, 0);
const GRAY: Rgb = Rgb(90, 90, 90);

/// The part that the open design belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct PartLink {
    pub folder: PathBuf,
    pub ticket: PartTicket,
}

impl PartLink {
    /// `1042-01`.
    pub fn barcode(&self) -> String {
        if self.ticket.barcode.trim().is_empty() {
            format!("{}-{:02}", self.ticket.job, self.ticket.part)
        } else {
            self.ticket.barcode.trim().to_string()
        }
    }

    pub fn design_file(&self) -> PathBuf {
        self.folder.join(DESIGN)
    }
}

/// The part folder of `path` if it is a `part.json` or a folder with one.
pub fn part_folder(path: &Path) -> Option<PathBuf> {
    if path.is_dir() && path.join(TICKET).is_file() {
        return Some(path.to_path_buf());
    }
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    (name == TICKET && path.is_file()).then(|| path.parent().map(Path::to_path_buf))?
}

pub fn read(folder: &Path) -> Result<PartLink, String> {
    let p = folder.join(TICKET);
    let text = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    let ticket: PartTicket = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(PartLink {
        folder: folder.to_path_buf(),
        ticket,
    })
}

/// The part of a saved design: `design.gcut` with a `part.json` next to it.
pub fn link_for_design(path: &Path) -> Option<PartLink> {
    let folder = path.parent()?;
    if !path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(DESIGN))
    {
        return None;
    }
    read(folder).ok()
}

/// The job fields of a part, for the Job Info window and the job sheet.
pub fn job_info(link: &PartLink) -> Vec<(String, String)> {
    let t = &link.ticket;
    let mut due = t.due.map(|d| d.format("%a %b %-d, %Y").to_string()).unwrap_or_default();
    if t.rush {
        due = if due.is_empty() {
            "RUSH".into()
        } else {
            format!("{due} (RUSH)")
        };
    }
    let fields = [
        ("Job #", link.barcode()),
        ("Customer", t.customer.trim().to_string()),
        ("Phone", t.customer_contact.trim().to_string()),
        ("Due date", due),
        ("Job", t.title.trim().to_string()),
        ("Make", t.description.trim().to_string()),
        (
            "Quantity",
            if t.quantity > 0 {
                t.quantity.to_string()
            } else {
                String::new()
            },
        ),
        ("Material", t.material.trim().to_string()),
        ("Machine", t.machine.trim().to_string()),
        ("Notes", {
            let mut n = t.notes.trim().to_string();
            if !t.instructions.trim().is_empty() {
                if !n.is_empty() {
                    n.push_str(" / ");
                }
                n.push_str(t.instructions.trim());
            }
            n
        }),
    ];
    fields
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}

/// The material of the library that the ticket names (by the most words).
fn match_material(st: &AppState, text: &str) -> Option<String> {
    let t = text.to_lowercase();
    st.settings
        .materials
        .iter()
        .map(|m| {
            let words = format!("{} {}", m.brand, m.name).to_lowercase();
            let score = words
                .split_whitespace()
                .filter(|w| w.len() > 1 && t.contains(w))
                .count();
            (score, m.id.clone())
        })
        .filter(|(s, _)| *s > 0)
        .max_by_key(|(s, _)| *s)
        .map(|(_, id)| id)
}

/// The cutter that the ticket names, if one of the cutters has that name.
fn match_cutter(st: &AppState, machine: &str) -> Option<usize> {
    let m = machine.trim().to_lowercase();
    if m.is_empty() {
        return None;
    }
    st.settings.cutters.iter().position(|c| {
        let n = c.name.trim().to_lowercase();
        !n.is_empty() && (n == m || n.contains(&m) || m.contains(&n))
    })
}

impl AppState {
    /// Opens a part from Uji-Bridge: its saved design, or its art in a new
    /// design with the job fields of the ticket.
    pub fn open_part(&mut self, folder: &Path) {
        let link = match read(folder) {
            Ok(l) => l,
            Err(e) => {
                self.message = format!("Cannot open the part: {e}");
                return;
            }
        };
        // Remember the job server: GinkgoCut looks there for its updates.
        if let Some(root) = server_root(folder) {
            let root = root.to_string_lossy().to_string();
            if self.settings.job_server != root {
                let mut s = self.settings.clone();
                s.job_server = root;
                self.set_settings(s);
                self.update.reset();
            }
        }
        if let Some(i) = match_cutter(self, &link.ticket.machine)
            && i != self.settings.cutter
        {
            let mut s = self.settings.clone();
            s.cutter = i;
            self.set_settings(s);
        }
        let design = link.design_file();
        if design.is_file() {
            self.open_any(&design);
            self.part = Some(link.clone());
            self.message = format!(
                "Part {} ({}): the saved design is open.",
                link.barcode(),
                link.ticket.customer.trim()
            );
            return;
        }
        // A new design with the art of the part.
        let material =
            match_material(self, &link.ticket.material).unwrap_or_else(|| self.settings.default_material.clone());
        let mut d = cut_model::Design::with_material(&material);
        if let Some(m) = &self.settings.new_media {
            d.media = m.clone();
        }
        d.job_info = job_info(&link);
        self.doc = cut_model::Doc::new(d);
        self.file = None;
        self.selection.clear();
        self.part = Some(link.clone());
        let mut imported = 0;
        let mut traced = false;
        let mut bottom: Option<f64> = None;
        for name in &link.ticket.art {
            let path = link.folder.join("art").join(name);
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if crate::actions::ARTWORK.contains(&ext.as_str()) {
                let before = self.design().objects.len();
                self.import_svg(Some(path));
                if self.design().objects.len() > before {
                    imported += 1;
                    // Each art below the one before, not on top of it.
                    if let (Some(b), Some(sel)) = (bottom, self.selection_bbox()) {
                        self.move_selection("Place Art", Point::new(0.0, b + 10.0 - sel.min.y));
                    }
                    bottom = self.design().bbox(None).map(|b| b.max.y);
                }
            } else if crate::actions::PICTURES.contains(&ext.as_str()) && !traced {
                crate::trace::open_picture(self, &path);
                traced = true;
            }
        }
        self.selection.clear();
        self.fit_requested = true;
        self.message = match (imported, traced) {
            (0, false) if link.ticket.art.is_empty() => format!(
                "Part {}: no art was sent. Make the design, then Save to Job.",
                link.barcode()
            ),
            (0, false) => format!(
                "Part {}: the art cannot be imported. Make the design, then Save to Job.",
                link.barcode()
            ),
            (_, true) => format!("Part {}: trace the picture, then Save to Job.", link.barcode()),
            _ => format!(
                "Part {} ({}): the art is in. Make the layout, then Save to Job.",
                link.barcode(),
                link.ticket.customer.trim()
            ),
        };
    }

    /// Writes the design, the Letter sheet and the 4 × 6 label into the
    /// part folder.
    pub fn save_to_job(&mut self) {
        let Some(link) = self.part.clone() else {
            self.message = "This design is not a part of a job. Send it from Uji-Bridge.".into();
            return;
        };
        match self.write_part(&link) {
            Ok(()) => {
                self.message = format!(
                    "Saved to job {}: the design, the sheet (Letter) and the 4 × 6 label.",
                    link.barcode()
                );
            }
            Err(e) => self.message = format!("Not saved to the job: {e}"),
        }
    }

    pub(crate) fn write_part(&mut self, link: &PartLink) -> Result<(), String> {
        if !link.folder.is_dir() {
            return Err(format!(
                "the part folder {} cannot be reached (is the job server on?)",
                link.folder.display()
            ));
        }
        // The job fields of the ticket, the user's own fields kept.
        let mut info = job_info(link);
        for (k, v) in &self.design().job_info {
            if !info.iter().any(|(x, _)| x == k) {
                info.push((k.clone(), v.clone()));
            }
        }
        if info != self.design().job_info {
            self.doc.edit("Job Info", |d| d.job_info = info);
        }
        let design = link.design_file();
        write_atomic(&design, self.design().to_json().as_bytes())?;
        self.doc.mark_saved();
        self.file = Some(design);
        let title = format!("{} job sheet", link.barcode());
        let letter = crate::jobsheet::pages(self);
        write_atomic(&link.folder.join(SHEET), &pdf_out::write(&letter, &title))?;
        let label = label_pages(self, link);
        write_atomic(&link.folder.join(LABEL), &pdf_out::write(&label, &title))?;
        touch_server(&link.folder);
        Ok(())
    }
}

/// Writes to a temporary name, then renames, so Uji-Bridge never reads
/// half a file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let r = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

/// Tells the other computers that the job server changed (Uji-Bridge
/// shows the new sheet within 2 seconds).
fn touch_server(part_folder: &Path) {
    if let Some(s) = server_root(part_folder).and_then(|r| shop_job::JobServer::open(r).ok()) {
        let _ = s.touch();
    }
}

/// The job server of a part folder (parts\01-vinyl -> parts -> 1042 ->
/// jobs -> the server), if it is one.
fn server_root(part_folder: &Path) -> Option<&Path> {
    part_folder
        .ancestors()
        .nth(4)
        .filter(|r| shop_job::JobServer::is_server(r))
}

/// A Code 128 barcode at `x`, `y` (with its quiet zones). Returns its width.
pub fn barcode(p: &mut Page, text: &str, x: f64, y: f64, module: f64, height: f64) -> f64 {
    let Some(bars) = code128::bars(text) else {
        return 0.0;
    };
    let left = x + f64::from(code128::QUIET) * module;
    for (start, w) in bars {
        p.rect(
            left + f64::from(start) * module,
            y,
            f64::from(w) * module,
            height,
            Some(INK),
            None,
        );
    }
    barcode_width(text, module)
}

pub fn barcode_width(text: &str, module: f64) -> f64 {
    f64::from(code128::modules(text).unwrap_or(0) + 2 * code128::QUIET) * module
}

/// The 4 × 6 in label for the Nelko thermal printer: black only, the job,
/// the customer, what to make, a small outline of the layout, the vinyl of
/// each color and the barcode.
pub fn label_pages(st: &mut AppState, link: &PartLink) -> Vec<Page> {
    const W: f64 = 101.6;
    const H: f64 = 152.4;
    const M: f64 = 5.0;
    let t = &link.ticket;
    let code = link.barcode();
    let mut p = Page::new(W, H);
    let right = W - M;
    // The job number and the part, big.
    p.text(M, 13.0, 22.0, true, INK, &code);
    if t.rush {
        let w = pdf_out::text_width("RUSH", 14.0, true);
        p.rect(right - w - 3.0, 5.5, w + 3.0, 8.0, Some(INK), None);
        p.text(right - w - 1.5, 11.6, 14.0, true, Rgb(255, 255, 255), "RUSH");
    }
    let mut y = 20.0;
    let mut line = |p: &mut Page, size: f64, bold: bool, text: &str| {
        if text.trim().is_empty() {
            return;
        }
        p.text_fit(M, y, size, bold, INK, text.trim(), right - M);
        y += size * 0.45 + 1.4;
    };
    line(&mut p, 12.0, true, &t.customer);
    line(&mut p, 10.0, false, &t.title);
    let due = t
        .due
        .map(|d| format!("Due {}", d.format("%a %b %-d")))
        .unwrap_or_default();
    let qty = if t.quantity > 0 {
        format!("Qty {}", t.quantity)
    } else {
        String::new()
    };
    line(
        &mut p,
        9.0,
        false,
        &[due, qty]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("   "),
    );
    line(&mut p, 9.0, false, &t.description);
    if !t.machine.trim().is_empty() {
        line(&mut p, 9.0, true, &format!("Machine: {}", t.machine.trim()));
    }
    y += 1.0;
    p.line(Point::new(M, y), Point::new(right, y), INK, 0.3);
    y += 3.0;

    // A small outline of the layout (black lines only).
    let d = st.design().clone();
    let box_h = 42.0;
    if let Some(b) = d.bbox(None) {
        let lb = BBox::new(
            Point::new(b.min.x.min(0.0), b.min.y.min(0.0)),
            Point::new(b.max.x.max(d.media.width_mm), b.max.y),
        );
        let k = ((right - M) / lb.width().max(1.0)).min(box_h / lb.height().max(1.0));
        let ox = M + ((right - M) - lb.width() * k) / 2.0;
        let to = Transform::translate(-lb.min.x, -lb.min.y)
            .then(Transform::scale(k, k))
            .then(Transform::translate(ox, y));
        p.rect(ox, y, d.media.width_mm * k, lb.height() * k, None, Some((GRAY, 0.2)));
        for o in d.objects.iter().filter(|o| o.visible && o.cut) {
            p.stroke_path(&o.path.transformed(&to), INK, 0.2);
        }
        y += lb.height() * k + 4.0;
    } else {
        y += 4.0;
    }

    // The decals and the vinyl of each color.
    let groups = pieces(&d);
    let total: usize = groups.iter().map(|g| g.2).sum();
    if total > 0 {
        p.text_fit(
            M,
            y,
            9.0,
            true,
            INK,
            &format!("{} decal(s), {total} piece(s)", groups.len()),
            right - M,
        );
        y += 5.0;
    }
    for c in d.cut_colors() {
        if y > H - 36.0 {
            break;
        }
        let preset = crate::cutwin::preset_for(st, Some(c));
        let cut = crate::cutwin::effective_cutter(st, Some(c));
        let mat = preset
            .as_ref()
            .map_or("design settings".to_string(), |(m, _, _)| m.label());
        let mirror = if crate::cutwin::effective_design(st, Some(c)).settings.mirror {
            "  MIRROR"
        } else {
            ""
        };
        p.rect(M, y - 2.8, 3.2, 3.2, None, Some((INK, 0.3)));
        p.text_fit(
            M + 5.0,
            y,
            8.5,
            true,
            INK,
            &format!("{}: {mat}", c.name()),
            right - M - 5.0,
        );
        y += 4.0;
        p.text_fit(
            M + 5.0,
            y,
            8.0,
            false,
            INK,
            &format!("Force {}  Speed {}{mirror}", cut.force, cut.speed),
            right - M - 5.0,
        );
        y += 5.0;
    }

    // The barcode at the bottom: 3 dots of 203 dpi for each module.
    let module = 3.0 * 25.4 / 203.0;
    let bw = barcode_width(&code, module);
    let bx = (W - bw) / 2.0;
    let by = H - 26.0;
    barcode(&mut p, &code, bx, by, module, 15.0);
    let w = pdf_out::text_width(&code, 10.0, true);
    p.text((W - w) / 2.0, by + 19.5, 10.0, true, INK, &code);
    vec![p]
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::Path as GPath;

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ginkgocut-part-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// A job server with a vinyl part, as Uji-Bridge makes it.
    fn server_with_part(name: &str) -> (shop_job::JobServer, PathBuf) {
        let root = temp(name);
        let s = shop_job::JobServer::create(&root, shop_job::ServerInfo::default()).unwrap();
        let c = s.new_customer(shop_job::Customer::new("Main St Diner")).unwrap();
        let mut job = shop_job::Job::new(&c.id, "Window hours");
        job.rush = true;
        let mut part = shop_job::Part::new(1, shop_job::WorkType::Vinyl);
        part.description = "Store hours, white".into();
        part.quantity = 2;
        part.material = "Oracal 651 white".into();
        part.machine = "Vevor 56\"".into();
        part.art = vec!["hours.svg".into()];
        job.parts.push(part.clone());
        let job = s.new_job(job).unwrap();
        std::fs::write(
            s.job_folder(job.number).join("art").join("hours.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="40mm" viewBox="0 0 100 40"><rect x="5" y="5" width="90" height="30" fill="#ffffff"/></svg>"##,
        )
        .unwrap();
        let ticket = s.send_part(&job, &part, Some(&c)).unwrap();
        (s, ticket)
    }

    /// Opening a part remembers its job server; a newer GinkgoCut in its
    /// installers folder shows the update bar (GinkgoCutFL's does not).
    #[test]
    fn a_part_remembers_its_server_for_updates() {
        let (server, ticket) = server_with_part("update");
        let dir = server.root().join(shop_job::update::INSTALLERS);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("GinkgoCutFL-99.0.0-setup.exe"), b"x").unwrap();
        let mut st = AppState::new(crate::settings::Settings::default());
        crate::app::check_update(&mut st);
        assert!(st.update.update.is_none(), "no job server known yet");
        st.open_part(&part_folder(&ticket).unwrap());
        assert_eq!(
            std::path::Path::new(&st.settings.job_server),
            server.root(),
            "the job server is remembered"
        );
        crate::app::check_update(&mut st);
        assert!(st.update.update.is_none(), "GinkgoCutFL is not GinkgoCut");
        std::fs::write(dir.join("GinkgoCut-99.0.0-setup.exe"), b"x").unwrap();
        st.update.reset();
        crate::app::check_update(&mut st);
        assert_eq!(
            st.update.update.as_ref().map(|u| u.version.to_string()),
            Some("99.0.0".into())
        );
        let _ = std::fs::remove_dir_all(server.root());
    }

    #[test]
    fn a_part_opens_with_its_art_and_saves_to_the_job() {
        let (server, ticket) = server_with_part("open");
        let folder = part_folder(&ticket).expect("part.json is a part");
        assert_eq!(part_folder(&folder), Some(folder.clone()), "the folder too");
        let mut st = AppState::new(crate::settings::Settings::default());
        st.open_part(&folder);
        let link = st.part.clone().expect("the part is linked");
        assert_eq!(link.barcode(), "1001-01");
        assert!(!st.design().objects.is_empty(), "{}", st.message);
        let info = &st.design().job_info;
        assert!(info.contains(&("Customer".into(), "Main St Diner".into())));
        assert!(info.iter().any(|(k, v)| k == "Due date" && v.contains("RUSH")));
        assert_eq!(st.design().material, "oracal-651", "the material of the ticket");
        assert!(st.window_title().starts_with("Part 1001-01"));

        // Save to Job: the design, the sheet and the label in the part folder.
        st.save_to_job();
        assert!(folder.join(DESIGN).is_file(), "{}", st.message);
        assert!(!st.doc.is_modified());
        let sheet = std::fs::read(folder.join(SHEET)).unwrap();
        let text = String::from_utf8_lossy(&sheet);
        assert!(text.contains("(Main St Diner)"));
        assert!(text.contains("(1001-01)"), "the barcode text on the sheet");
        let label = std::fs::read(folder.join(LABEL)).unwrap();
        assert!(String::from_utf8_lossy(&label).contains("(RUSH)"));
        let job = server.load_job(1001).unwrap();
        assert_eq!(
            server.part_sheet(1001, &job.parts[0]),
            Some(folder.join(SHEET)),
            "Uji-Bridge finds the sheet"
        );

        // Open again: the saved design, linked to the part.
        let mut st2 = AppState::new(crate::settings::Settings::default());
        st2.open_any(&ticket);
        assert_eq!(st2.file.as_deref(), Some(folder.join(DESIGN).as_path()));
        assert_eq!(st2.design().objects.len(), st.design().objects.len());
        assert!(st2.part.is_some());
        // Opening design.gcut itself also finds the part.
        let mut st3 = AppState::new(crate::settings::Settings::default());
        st3.open_any(&folder.join(DESIGN));
        assert!(st3.part.is_some());
    }

    #[test]
    fn the_barcode_has_its_quiet_zones() {
        let mut p = Page::new(100.0, 50.0);
        let w = barcode(&mut p, "1042-01", 0.0, 0.0, 0.375, 10.0);
        // 9 symbols of 11 modules, the stop (13) and 2 × 10 quiet modules.
        assert!((w - (9.0 * 11.0 + 13.0 + 20.0) * 0.375).abs() < 1e-9);
        let mut st = AppState::new(crate::settings::Settings::default());
        st.add_shape(
            "A",
            GPath::rect(BBox::new(Point::new(0.0, 0.0), Point::new(50.0, 20.0))),
        );
        let link = PartLink {
            folder: PathBuf::new(),
            ticket: PartTicket {
                job: 7,
                part: 2,
                ..Default::default()
            },
        };
        assert_eq!(link.barcode(), "7-02");
        let pages = label_pages(&mut st, &link);
        assert_eq!(pages.len(), 1);
    }
}
