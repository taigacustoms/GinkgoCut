//! The languages of the cutters and the cutter profiles.
//!
//! The job gives knife lines in media mm: X across the media from the left
//! edge, Y along the media from the top edge of the canvas (the edge that
//! is at the origin of the cutter). A profile maps them to the steps of the
//! cutter: `steps_per_mm`, then `swap_xy`, `flip_x` and `flip_y`.
//!
//! The commands come from the public descriptions of the languages:
//! - HPGL: `IN`, `SP`, `PU`, `PD`, `VS` (40 steps per mm).
//! - Roland CAMM-GL III, mode 2 (HPGL-like): as HPGL, with `VS` for the
//!   speed and `FS` for the force.
//! - Graphtec GP-GL: `M` (move), `D` (draw), `!` (speed), `FX` (force),
//!   commands end with ETX (0x03); 20 steps per mm.
//! - Silhouette: GP-GL with an escape-sequence start (ESC EOT) and the
//!   portrait page (`FN0`); 20 steps per mm. Machines since the Cameo 4
//!   also take a tool select (`J1`).
//!
//! Cricut machines have no open cutter language. Their profile has the
//! language [`Language::Cricut`]: GinkgoCut makes an SVG file of the cut
//! lines for Cricut Design Space instead of sending to a port.
//!
//! Each machine is a little different. Check a new profile with the test
//! cut: the right angle of the triangle must be at the top left as on the
//! canvas, and the square must be 25.4 mm (1 in).

use cut_geom::Point;
use serde::{Deserialize, Serialize};

/// The command language of a cutter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    Hpgl,
    CammGl,
    GpGl,
    Silhouette,
    /// No commands: an SVG file for Cricut Design Space.
    Cricut,
}

/// How the material goes into the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MediaKind {
    /// From a roll, through the pinch rollers (sign cutters).
    #[default]
    Roll,
    /// A sheet on a sticky cutting mat (Cricut, Silhouette).
    Mat,
}

impl MediaKind {
    pub fn name(self) -> &'static str {
        match self {
            MediaKind::Roll => "Roll",
            MediaKind::Mat => "Sheet on a mat",
        }
    }
}

impl Language {
    pub const ALL: [Language; 5] = [
        Language::Hpgl,
        Language::CammGl,
        Language::GpGl,
        Language::Silhouette,
        Language::Cricut,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Language::Hpgl => "HPGL (generic)",
            Language::CammGl => "Roland CAMM-GL",
            Language::GpGl => "Graphtec GP-GL",
            Language::Silhouette => "Silhouette (GP-GL)",
            Language::Cricut => "Cricut (Design Space file)",
        }
    }

    /// The machine takes commands from GinkgoCut (else a file is made).
    pub fn sends(self) -> bool {
        self != Language::Cricut
    }

    pub fn default_steps_per_mm(self) -> f64 {
        match self {
            Language::Hpgl | Language::CammGl => 40.0,
            Language::GpGl | Language::Silhouette => 20.0,
            Language::Cricut => 1.0,
        }
    }

    /// The extension of a cut file.
    pub fn extension(self) -> &'static str {
        match self {
            Language::Hpgl | Language::CammGl => "plt",
            Language::GpGl | Language::Silhouette => "gpgl",
            Language::Cricut => "svg",
        }
    }
}

/// A cutter and how GinkgoCut talks to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutterProfile {
    pub name: String,
    pub language: Language,
    pub steps_per_mm: f64,
    /// Machine X is along the media (the feed) and machine Y across it.
    pub swap_xy: bool,
    pub flip_x: bool,
    pub flip_y: bool,
    /// The knife speed, cm/s (HPGL, CAMM-GL) or the speed level (GP-GL,
    /// Silhouette). 0: the setting of the machine.
    pub speed: u32,
    /// The knife force, grams (CAMM-GL) or the force level (GP-GL,
    /// Silhouette; also HPGL `FS` if the cutter knows it). 0: the setting
    /// of the machine.
    pub force: u32,
    /// Where "Send to Cutter" writes: a port (`COM3`, `LPT1`), a shared
    /// printer (`\\localhost\Cutter`, set to raw data) or a file.
    pub port: String,
    /// The usual knife speed in cm/s, for the time estimate.
    pub estimate_speed_cm_s: f64,
    /// How the material goes in: a roll or a sheet on a mat.
    #[serde(default)]
    pub media: MediaKind,
    /// The widest material that the machine takes, mm (0: not known).
    #[serde(default)]
    pub max_width_mm: f64,
    /// A mat machine that also takes rolls: a roll feeder (Silhouette Cameo
    /// 4) or matless smart materials (Cricut Maker 3, Explore 3).
    #[serde(default)]
    pub roll_feeder: bool,
}

impl CutterProfile {
    fn new(name: &str, language: Language, swap_xy: bool, speed: u32, force: u32, est: f64) -> Self {
        CutterProfile {
            media: MediaKind::Roll,
            max_width_mm: 0.0,
            roll_feeder: false,
            name: name.into(),
            language,
            steps_per_mm: language.default_steps_per_mm(),
            swap_xy,
            flip_x: false,
            flip_y: false,
            speed,
            force,
            port: String::new(),
            estimate_speed_cm_s: est,
        }
    }

    /// The profiles that a new installation starts with.
    pub fn builtin() -> Vec<CutterProfile> {
        vec![
            CutterProfile::new(
                "Generic HPGL cutter (USCutter, Vevor, Redsail…)",
                Language::Hpgl,
                true,
                0,
                0,
                20.0,
            ),
            CutterProfile::new("Roland CAMM-1 (GS-24, GX, BN)", Language::CammGl, true, 20, 90, 20.0)
                .with_media(MediaKind::Roll, 700.0),
            CutterProfile::new("Graphtec CE / FC series", Language::GpGl, true, 0, 0, 30.0)
                .with_media(MediaKind::Roll, 712.0),
            CutterProfile::new("Silhouette Cameo / Portrait", Language::Silhouette, true, 5, 10, 10.0)
                .with_media(MediaKind::Mat, 330.0)
                .with_roll_feeder(),
            CutterProfile::new(
                "Cricut Maker / Explore (Design Space)",
                Language::Cricut,
                false,
                0,
                0,
                10.0,
            )
            .with_media(MediaKind::Mat, 330.0)
            .with_roll_feeder(),
        ]
    }

    fn with_roll_feeder(mut self) -> Self {
        self.roll_feeder = true;
        self
    }

    /// The machine takes this kind of media.
    pub fn takes(&self, k: MediaKind) -> bool {
        self.media == k
            || (k == MediaKind::Roll && self.roll_feeder)
            || (k == MediaKind::Mat && self.media == MediaKind::Mat)
    }

    /// The media of the machine, in words.
    pub fn media_text(&self) -> &'static str {
        match (self.media, self.roll_feeder) {
            (MediaKind::Roll, _) => "roll",
            (MediaKind::Mat, true) => "mat or roll",
            (MediaKind::Mat, false) => "mat",
        }
    }

    fn with_media(mut self, media: MediaKind, max_width_mm: f64) -> Self {
        self.media = media;
        self.max_width_mm = max_width_mm;
        self
    }

    /// The point `p` (media mm) in machine steps.
    pub fn to_steps(&self, p: Point) -> (i64, i64) {
        let (mut x, mut y) = (p.x, p.y);
        if self.swap_xy {
            std::mem::swap(&mut x, &mut y);
        }
        if self.flip_x {
            x = -x;
        }
        if self.flip_y {
            y = -y;
        }
        let k = self.steps_per_mm.max(1e-6);
        ((x * k).round() as i64, (y * k).round() as i64)
    }

    /// The cutter file for knife lines in media mm (from
    /// `cut_model::job::Panel::knife_lines`).
    pub fn write(&self, lines: &[Vec<Point>]) -> Vec<u8> {
        match self.language {
            Language::Hpgl | Language::CammGl => self.write_hpgl(lines),
            Language::GpGl | Language::Silhouette => self.write_gpgl(lines),
            Language::Cricut => write_svg_lines(lines),
        }
    }

    fn write_hpgl(&self, lines: &[Vec<Point>]) -> Vec<u8> {
        let mut s = String::from("IN;\n");
        if self.language == Language::CammGl {
            s.push_str("PA;\n");
        }
        if self.speed > 0 {
            s.push_str(&format!("VS{};\n", self.speed));
        }
        if self.force > 0 {
            s.push_str(&format!("FS{};\n", self.force));
        }
        s.push_str("SP1;\n");
        for line in lines {
            let pts: Vec<(i64, i64)> = dedup(line.iter().map(|p| self.to_steps(*p)));
            let Some((first, rest)) = pts.split_first() else {
                continue;
            };
            s.push_str(&format!("PU{},{};\n", first.0, first.1));
            // At most 64 points in one PD command, for small buffers.
            for chunk in rest.chunks(64) {
                let coords: Vec<String> = chunk.iter().map(|(x, y)| format!("{x},{y}")).collect();
                s.push_str(&format!("PD{};\n", coords.join(",")));
            }
        }
        s.push_str("PU0,0;\nSP0;\n");
        s.into_bytes()
    }

    fn write_gpgl(&self, lines: &[Vec<Point>]) -> Vec<u8> {
        const ETX: char = '\u{3}';
        let mut s = String::new();
        if self.language == Language::Silhouette {
            s.push_str("\u{1b}\u{4}");
            s.push_str(&format!("FN0{ETX}J1{ETX}"));
        }
        if self.speed > 0 {
            s.push_str(&format!("!{}{ETX}", self.speed));
        }
        if self.force > 0 {
            s.push_str(&format!("FX{}{ETX}", self.force));
        }
        for line in lines {
            let pts: Vec<(i64, i64)> = dedup(line.iter().map(|p| self.to_steps(*p)));
            let Some((first, rest)) = pts.split_first() else {
                continue;
            };
            s.push_str(&format!("M{},{}{ETX}", first.0, first.1));
            for chunk in rest.chunks(64) {
                let coords: Vec<String> = chunk.iter().map(|(x, y)| format!("{x},{y}")).collect();
                s.push_str(&format!("D{}{ETX}", coords.join(",")));
            }
        }
        s.push_str(&format!("M0,0{ETX}H{ETX}"));
        s.into_bytes()
    }
}

/// The cut lines as an SVG file in mm (for Cricut Design Space: Upload,
/// then the lines cut as they are).
fn write_svg_lines(lines: &[Vec<Point>]) -> Vec<u8> {
    let pts = lines.iter().flatten();
    let (mut w, mut h) = (1.0f64, 1.0f64);
    for p in pts {
        w = w.max(p.x);
        h = h.max(p.y);
    }
    let mut s = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.3}mm\" height=\"{h:.3}mm\" viewBox=\"0 0 {w:.3} {h:.3}\">\n"
    );
    for l in lines {
        let d: Vec<String> = l.iter().map(|p| format!("{:.3} {:.3}", p.x, p.y)).collect();
        if d.len() >= 2 {
            s.push_str(&format!(
                "  <path fill=\"none\" stroke=\"#000\" stroke-width=\"0.25\" d=\"M{}\"/>\n",
                d.join(" L")
            ));
        }
    }
    s.push_str("</svg>\n");
    s.into_bytes()
}

/// Steps with no repeated point.
fn dedup(it: impl Iterator<Item = (i64, i64)>) -> Vec<(i64, i64)> {
    let mut v: Vec<(i64, i64)> = Vec::new();
    for p in it {
        if v.last() != Some(&p) {
            v.push(p);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Vec<Point>> {
        vec![vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(0.0, 0.0),
        ]]
    }

    #[test]
    fn hpgl_steps_and_swap() {
        let mut p = CutterProfile::builtin()[0].clone();
        p.swap_xy = false;
        let s = String::from_utf8(p.write(&square())).unwrap();
        assert!(s.starts_with("IN;\nSP1;\nPU0,0;\nPD400,0,400,400,0,400,0,0;\n"), "{s}");
        assert!(s.ends_with("PU0,0;\nSP0;\n"));
        p.swap_xy = true;
        assert_eq!(p.to_steps(Point::new(1.0, 2.0)), (80, 40));
        p.flip_y = true;
        assert_eq!(p.to_steps(Point::new(1.0, 2.0)), (80, -40));
    }

    #[test]
    fn roland_sets_speed_and_force() {
        let p = &CutterProfile::builtin()[1];
        let s = String::from_utf8(p.write(&square())).unwrap();
        assert!(s.starts_with("IN;\nPA;\nVS20;\nFS90;\nSP1;\n"), "{s}");
    }

    #[test]
    fn gpgl_and_silhouette() {
        let mut p = CutterProfile::builtin()[2].clone();
        p.swap_xy = false;
        let s = String::from_utf8(p.write(&square())).unwrap();
        assert_eq!(s, "M0,0\u{3}D200,0,200,200,0,200,0,0\u{3}M0,0\u{3}H\u{3}");
        let sil = String::from_utf8(CutterProfile::builtin()[3].write(&square())).unwrap();
        assert!(
            sil.starts_with("\u{1b}\u{4}FN0\u{3}J1\u{3}!5\u{3}FX10\u{3}M0,0\u{3}D0,200,"),
            "{sil:?}"
        );
    }

    #[test]
    fn cricut_makes_an_svg_and_machines_know_their_media() {
        let all = CutterProfile::builtin();
        let cricut = all.iter().find(|c| c.language == Language::Cricut).unwrap();
        assert!(!cricut.language.sends());
        assert_eq!(cricut.media, MediaKind::Mat);
        let s = String::from_utf8(cricut.write(&square())).unwrap();
        assert!(s.contains("width=\"10.000mm\""), "{s}");
        assert!(s.contains("d=\"M0.000 0.000 L10.000 0.000"));
        assert_eq!(all[0].media, MediaKind::Roll);
        assert!(!all[0].takes(MediaKind::Mat));
        let cameo = &all[3];
        assert_eq!(cameo.media, MediaKind::Mat, "Silhouette");
        assert!(
            cameo.takes(MediaKind::Roll) && cameo.takes(MediaKind::Mat),
            "the roll feeder"
        );
        assert_eq!(cameo.media_text(), "mat or roll");
        assert!(cricut.roll_feeder, "matless smart vinyl");
    }

    #[test]
    fn long_lines_split() {
        let p = &CutterProfile::builtin()[0];
        let line: Vec<Point> = (0..200).map(|i| Point::new(f64::from(i), 0.0)).collect();
        let s = String::from_utf8(p.write(&[line])).unwrap();
        assert_eq!(s.matches("PD").count(), 4);
    }
}
