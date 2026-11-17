//! A part on the floor: what to cut, from the job server.
//!
//! The design of a part is, in order:
//! 1. `design.gcut` in the part folder (GinkgoCut saved it);
//! 2. else the art of the part (SVG, PDF, AI, DXF, PLT, EMF, WMF) from the
//!    part folder (`art\`, copied by Uji-Bridge "Send") or from the job.
//!
//! The operator makes only light changes ([`Adjust`]): move, a quarter
//! turn, mirror, copies. The design itself is changed in GinkgoCut.

use std::path::{Path, PathBuf};

use cut_geom::{BBox, Point, Transform};
use cut_model::object::{ObjectKind, bbox_of};
use cut_model::{Design, Media, Object, ObjectId};
use shop_job::{Job, JobServer, Part};

/// Where the design of a part came from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// A GinkgoCut design in the part folder.
    Design(PathBuf),
    /// Art files, imported.
    Art(Vec<PathBuf>),
}

/// A part that is open on the floor.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub job: Job,
    pub part: Part,
    pub customer: String,
    pub folder: PathBuf,
    /// The design as it came (before the operator's changes).
    pub base: Design,
    pub source: Source,
    /// Files that could not be read or have nothing to cut.
    pub warnings: Vec<String>,
}

impl Loaded {
    /// `1042-01`.
    pub fn code(&self) -> String {
        self.part.barcode(self.job.number)
    }

    /// Where the design came from, in words.
    pub fn source_text(&self) -> String {
        match &self.source {
            Source::Design(_) => "the GinkgoCut design of the part".into(),
            Source::Art(files) if files.is_empty() => "no cut art".into(),
            Source::Art(files) => {
                let names: Vec<String> = files
                    .iter()
                    .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().to_string()))
                    .collect();
                format!("the art {}", names.join(", "))
            }
        }
    }
}

/// The art files that a design program can cut.
pub fn is_cut_art(path: &Path) -> bool {
    matches!(
        path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(),
        Some("svg" | "pdf" | "ai" | "dxf" | "plt" | "hpgl" | "emf" | "wmf")
    )
}

/// Imports one art file as cut objects of `d`, below what is there.
fn import(d: &mut Design, path: &Path) -> Result<usize, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let imp = match ext.as_str() {
        "pdf" | "ai" => cut_formats::pdf::import_pdf(&data, false).map_err(|e| e.to_string()),
        "dxf" => cut_formats::dxf::import_dxf(&data).map_err(|e| e.to_string()),
        "plt" | "hpgl" => cut_formats::plt::import_plt(&data).map_err(|e| e.to_string()),
        "emf" => cut_formats::emf::import_emf(&data, false).map_err(|e| e.to_string()),
        "wmf" => cut_formats::wmf::import_wmf(&data, false).map_err(|e| e.to_string()),
        _ => cut_formats::svg_import::import_svg(&data).map_err(|e| e.to_string()),
    }?;
    if imp.shapes.is_empty() {
        return Err("no cut lines in the file".into());
    }
    // Below the art that is there already, with a gap of 10 mm.
    let top = d.bbox(None).map_or(0.0, |b| b.max.y + 10.0);
    let b = imp.shapes.iter().filter_map(|s| bbox_of(&s.path)).reduce(BBox::union);
    let shift = b.map_or(Point::ZERO, |b| Point::new(-b.min.x, top - b.min.y));
    let to = Transform::translate(shift.x, shift.y);
    let base = path
        .file_stem()
        .map_or("Art".into(), |s| s.to_string_lossy().into_owned());
    let n = imp.shapes.len();
    for (k, s) in imp.shapes.into_iter().enumerate() {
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
        });
    }
    Ok(n)
}

/// Reads part `part` of job `job` (from a barcode). Part 0 (a job number
/// alone) opens the only vinyl part of the job.
pub fn load(server: &JobServer, job: u32, part: u32, media: &Media) -> Result<Loaded, String> {
    let j = server
        .load_job(job)
        .map_err(|_| format!("There is no job {job} on the job server."))?;
    let p = if part == 0 {
        let vinyl: Vec<&Part> = j.parts.iter().filter(|p| p.work == shop_job::WorkType::Vinyl).collect();
        match vinyl.as_slice() {
            [one] => (*one).clone(),
            [] => return Err(format!("Job {job} has no vinyl part.")),
            _ => {
                return Err(format!(
                    "Job {job} has {} vinyl parts: scan the barcode of the part.",
                    vinyl.len()
                ));
            }
        }
    } else {
        j.parts
            .iter()
            .find(|p| p.number == part)
            .cloned()
            .ok_or_else(|| format!("Job {job} has no part {part:02}."))?
    };
    let folder = server
        .find_part_folder(job, p.number)
        .unwrap_or_else(|| server.part_folder(job, &p));
    let ticket = server.part_ticket(job, &p);
    let customer = server
        .load_customer(&j.customer)
        .map(|c| c.display_name())
        .unwrap_or_default();
    let mut warnings = Vec::new();

    let gcut = folder.join("design.gcut");
    let (base, source) = if gcut.is_file() {
        let text = std::fs::read_to_string(&gcut).map_err(|e| format!("{}: {e}", gcut.display()))?;
        let d = Design::from_json(&text).map_err(|e| format!("{}: {e}", gcut.display()))?;
        (d, Source::Design(gcut))
    } else {
        // The art of the part: the copy in the part folder, else the job.
        let names: Vec<String> = ticket
            .as_ref()
            .map(|t| t.art.clone())
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| p.art.clone());
        let mut files = Vec::new();
        for n in &names {
            let in_part = folder.join("art").join(n);
            let in_job = server.files_folder(job).join(n);
            let f = if in_part.is_file() { in_part } else { in_job };
            if f.is_file() {
                files.push(f);
            } else {
                warnings.push(format!("{n} is not found."));
            }
        }
        let mut d = Design::default();
        d.media = media.clone();
        let mut used = Vec::new();
        for f in files {
            let name = f
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if !is_cut_art(&f) {
                warnings.push(format!("{name} is a picture: open the part in GinkgoCut to trace it."));
                continue;
            }
            match import(&mut d, &f) {
                Ok(_) => used.push(f),
                Err(e) => warnings.push(format!("{name}: {e}")),
            }
        }
        (d, Source::Art(used))
    };
    Ok(Loaded {
        job: j,
        part: p,
        customer,
        folder,
        base,
        source,
        warnings,
    })
}

/// The light changes of the operator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Adjust {
    /// From the corner of the cut area (where the knife starts), mm.
    pub dx_mm: f64,
    pub dy_mm: f64,
    /// Quarter turns clockwise (0 to 3).
    pub turns: u8,
    pub mirror: bool,
    /// The design this many times, along the roll.
    pub copies: u32,
    /// The space between two copies, mm.
    pub gap_mm: f64,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust {
            dx_mm: 0.0,
            dy_mm: 0.0,
            turns: 0,
            mirror: false,
            copies: 1,
            gap_mm: 6.35,
        }
    }
}

/// The design to cut: `base` with the changes of the operator, at the
/// knife origin of the media plus the offset.
pub fn apply(base: &Design, a: &Adjust, media: Option<&Media>) -> Design {
    let mut d = base.clone();
    if let Some(m) = media {
        d.media = m.clone();
    }
    d.settings.mirror |= a.mirror;
    let Some(b) = base.bbox(None) else {
        return d;
    };
    // The quarter turns about the center of the design.
    let c = b.center();
    let turn = Transform::translate(-c.x, -c.y)
        .then(Transform::rotate_deg(90.0 * f64::from(a.turns % 4)))
        .then(Transform::translate(c.x, c.y));
    let turned: Vec<Object> = base
        .objects
        .iter()
        .map(|o| Object {
            path: o.path.transformed(&turn),
            ..o.clone()
        })
        .collect();
    let tb = turned
        .iter()
        .filter_map(|o| bbox_of(&o.path))
        .reduce(BBox::union)
        .unwrap_or(b);
    // The copies along the roll, then all to the corner plus the offset.
    let area = d.media.cut_area();
    let to = area.min + Point::new(a.dx_mm, a.dy_mm) - tb.min;
    d.objects.clear();
    for k in 0..a.copies.max(1) {
        let step = f64::from(k) * (tb.height() + a.gap_mm);
        let t = Transform::translate(to.x, to.y + step);
        for o in &turned {
            d.add(Object {
                path: o.path.transformed(&t),
                ..o.clone()
            });
        }
    }
    d
}

/// The size of the design to cut (width across the vinyl, length along
/// it), mm.
pub fn size(d: &Design) -> Option<(f64, f64)> {
    d.bbox(None).map(|b| (b.width(), b.height()))
}

/// The design is wider than the vinyl, or starts outside the cut area.
pub fn fits(d: &Design) -> bool {
    let area = d.media.cut_area();
    d.bbox(None)
        .is_none_or(|b| b.min.x >= area.min.x - 0.01 && b.max.x <= area.max.x + 0.01 && b.min.y >= area.min.y - 0.01)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use shop_job::{Customer, ServerInfo, WorkType};

    pub fn temp_folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ginkgocutfl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    pub const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 50"><rect x="0" y="0" width="100" height="50" fill="#e2343a"/><circle cx="25" cy="25" r="10" fill="#1f3b73"/></svg>"##;

    /// A job server with a job, a vinyl part and its art, sent as
    /// Uji-Bridge sends it. Returns the server and the job number.
    pub fn server_with_part(name: &str) -> (JobServer, u32, PathBuf) {
        let root = temp_folder(name);
        let s = JobServer::create(&root, ServerInfo::default())
            .unwrap()
            .with_name("DESIGN-1");
        let c = s.new_customer(Customer::new("Ana Ruiz")).unwrap();
        let mut job = s.new_job(Job::new(&c.id, "Truck doors")).unwrap();
        let src = temp_folder(&format!("{name}-src"));
        std::fs::write(src.join("door.svg"), SVG).unwrap();
        std::fs::write(src.join("photo.png"), b"not really").unwrap();
        s.add_files(job.number, &[src.join("door.svg"), src.join("photo.png")])
            .unwrap();
        let mut p = Part::new(1, WorkType::Vinyl);
        p.machine = "Vevor 56\"".into();
        p.material = "Oracal 651".into();
        p.quantity = 2;
        p.art = vec!["door.svg".into(), "photo.png".into()];
        job.parts.push(p.clone());
        let job = s.save_job(&job).unwrap();
        s.send_part(&job, &p, Some(&c)).unwrap();
        (s, job.number, root)
    }

    #[test]
    fn a_scanned_part_opens_with_its_art() {
        let (s, n, root) = server_with_part("load");
        let media = Media::default();
        let l = load(&s, n, 1, &media).unwrap();
        assert_eq!(l.code(), format!("{n}-01"));
        assert_eq!(l.customer, "Ana Ruiz");
        assert!(matches!(&l.source, Source::Art(f) if f.len() == 1));
        assert_eq!(l.base.objects.len(), 2);
        assert_eq!(l.base.cut_colors().len(), 2);
        assert!(l.warnings.iter().any(|w| w.contains("photo.png")));
        let (w, h) = size(&l.base).unwrap();
        assert!((w - 100.0).abs() < 0.01 && (h - 50.0).abs() < 0.01, "{w} {h}");
        // A job number alone opens its only vinyl part.
        assert_eq!(load(&s, n, 0, &media).unwrap().part.number, 1);
        assert!(load(&s, n, 7, &media).is_err());
        assert!(load(&s, 99999, 1, &media).is_err());

        // A GinkgoCut design in the part folder comes first.
        let mut d = Design::default();
        d.objects = l.base.objects[..1].to_vec();
        std::fs::write(l.folder.join("design.gcut"), {
            let mut d2 = Design::default();
            for o in &d.objects {
                d2.add(o.clone());
            }
            d2.to_json()
        })
        .unwrap();
        let l2 = load(&s, n, 1, &media).unwrap();
        assert!(matches!(l2.source, Source::Design(_)));
        assert_eq!(l2.base.objects.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn move_turn_mirror_and_copies() {
        let (s, n, root) = server_with_part("adjust");
        let media = Media::default();
        let l = load(&s, n, 1, &media).unwrap();
        let area = media.cut_area();

        let d = apply(&l.base, &Adjust::default(), None);
        let b = d.bbox(None).unwrap();
        assert!((b.min.x - area.min.x).abs() < 1e-6 && (b.min.y - area.min.y).abs() < 1e-6);
        assert!(fits(&d));

        let a = Adjust {
            dx_mm: 20.0,
            dy_mm: 5.0,
            turns: 1,
            copies: 3,
            gap_mm: 10.0,
            mirror: true,
        };
        let d = apply(&l.base, &a, None);
        let (w, h) = size(&d).unwrap();
        // Turned: 50 wide, 100 long; 3 copies along the roll.
        assert!((w - 50.0).abs() < 0.01, "{w}");
        assert!((h - (3.0 * 100.0 + 2.0 * 10.0)).abs() < 0.01, "{h}");
        assert_eq!(d.objects.len(), 6);
        assert!(d.settings.mirror);
        let b = d.bbox(None).unwrap();
        assert!((b.min.x - (area.min.x + 20.0)).abs() < 1e-6);

        // Too wide for a 12 in roll.
        let narrow = Media {
            width_mm: 80.0,
            ..media.clone()
        };
        assert!(!fits(&apply(&l.base, &Adjust::default(), Some(&narrow))));
        let _ = std::fs::remove_dir_all(&root);
    }
}
