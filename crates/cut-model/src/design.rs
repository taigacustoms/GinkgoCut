//! A design: the media, the objects and the cut settings.

use cut_geom::{BBox, Point, Transform};
use serde::{Deserialize, Serialize};

use crate::object::{Object, ObjectId, ObjectKind};

/// The vinyl that the design is cut from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Media {
    /// The name shown in the media list.
    pub name: String,
    /// The width across the cutter, mm (for a roll, the roll width).
    pub width_mm: f64,
    /// The length that is shown on the canvas, mm. For a roll, the cut can
    /// be longer; the canvas grows with the design.
    pub length_mm: f64,
    /// A roll (the length has no limit) or a sheet.
    pub roll: bool,
    /// The space at each edge that the cutter cannot cut, mm.
    pub margin_mm: f64,
    /// The color of the vinyl on the canvas.
    pub color: crate::Rgb,
    /// A sheet on a cutting mat (Cricut, Silhouette).
    #[serde(default)]
    pub mat: bool,
    /// The bottom edge of the canvas goes into the cutter first (else the
    /// top edge). The cut is turned 180° for the machine, so it starts at
    /// the bottom right corner of the canvas.
    #[serde(default)]
    pub feed_bottom: bool,
}

impl Default for Media {
    fn default() -> Self {
        MEDIA_PRESETS[2].clone()
    }
}

impl Media {
    pub fn rect(&self) -> BBox {
        BBox::new(Point::ZERO, Point::new(self.width_mm, self.length_mm))
    }

    /// The corner of the cut area where the cut starts (the knife origin):
    /// top left, or bottom right with the feed edge at the bottom.
    pub fn origin(&self) -> Point {
        let a = self.cut_area();
        if self.feed_bottom { a.max } else { a.min }
    }

    /// The area that can be cut.
    pub fn cut_area(&self) -> BBox {
        let m = self.margin_mm.max(0.0);
        let r = self.rect();
        BBox::new(r.min + Point::new(m, m), r.max - Point::new(m, m))
    }
}

macro_rules! media {
    ($name:expr, $w:expr, $l:expr, $roll:expr) => {
        Media {
            name: String::new(),
            width_mm: $w,
            length_mm: $l,
            roll: $roll,
            margin_mm: 5.0,
            color: crate::Rgb(0xff, 0xff, 0xff),
            mat: false,
            feed_bottom: false,
        }
    };
}

/// The usual media sizes (roll widths of desktop and sign cutters, and the
/// sheets of craft cutters). The names come from [`Media::preset_name`].
pub static MEDIA_PRESETS: std::sync::LazyLock<Vec<Media>> = std::sync::LazyLock::new(|| {
    let mut v = vec![
        media!("", 304.8, 1000.0, true),  // 12 in roll
        media!("", 381.0, 1000.0, true),  // 15 in roll
        media!("", 609.6, 1000.0, true),  // 24 in roll
        media!("", 762.0, 1000.0, true),  // 30 in roll
        media!("", 1219.2, 1500.0, true), // 48 in roll
        media!("", 1371.6, 1500.0, true), // 54 in roll
        media!("", 304.8, 304.8, false),  // 12 x 12 in sheet
        media!("", 304.8, 609.6, false),  // 12 x 24 in sheet
        media!("", 215.9, 279.4, false),  // Letter
        media!("", 210.0, 297.0, false),  // A4
        media!("", 215.9, 304.8, false),  // 8.5 x 12 in mat (Silhouette Portrait)
    ];
    // The 12 x 12 and 12 x 24 in sizes are the mats of Cricut and Silhouette.
    for i in [6, 7, 10] {
        v[i].mat = true;
    }
    for m in &mut v {
        if !m.roll {
            // A mat cuts to about 1/4 in from its edge.
            m.margin_mm = if m.mat { 6.35 } else { 3.0 };
        }
        m.name = Media::preset_name(m);
    }
    v
});

impl Media {
    fn preset_name(m: &Media) -> String {
        let inch = |mm: f64| mm / 25.4;
        if m.mat {
            return format!("{} × {} in mat", fraction_inch(m.width_mm), fraction_inch(m.length_mm));
        }
        match (m.roll, m.width_mm, m.length_mm) {
            (false, w, l) if (w - 215.9).abs() < 0.1 && (l - 279.4).abs() < 0.1 => "Letter sheet".into(),
            (false, w, l) if (w - 210.0).abs() < 0.1 && (l - 297.0).abs() < 0.1 => "A4 sheet".into(),
            (true, w, _) => format!("{:.0} in roll", inch(w)),
            (false, w, l) => format!("{:.0} × {:.0} in sheet", inch(w), inch(l)),
        }
    }
}

/// Inches as "12" or "8.5".
fn fraction_inch(mm: f64) -> String {
    let v = mm / 25.4;
    if (v - v.round()).abs() < 0.01 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    }
}

/// The presets for a roll machine or a mat machine.
pub fn presets_for(mat: bool) -> Vec<Media> {
    MEDIA_PRESETS
        .iter()
        .filter(|m| if mat { m.mat } else { m.roll })
        .cloned()
        .collect()
}

/// Cut a large design in tiles (panels) that fit the cutter, with an
/// overlap to join them on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tiling {
    pub on: bool,
    /// The largest tile, mm (across the cutter and along the media).
    pub tile_w_mm: f64,
    pub tile_h_mm: f64,
    /// The overlap of two tiles, mm.
    pub overlap_mm: f64,
}

impl Default for Tiling {
    fn default() -> Self {
        Tiling {
            on: false,
            tile_w_mm: 590.0,
            tile_h_mm: 1000.0,
            overlap_mm: 12.0,
        }
    }
}

/// How the knife cuts the design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CutSettings {
    /// The distance from the knife axis to the tip, mm (0.25 for a usual
    /// 45° blade, 0.5 to 1.0 for a 60° blade). 0: no compensation.
    pub blade_offset_mm: f64,
    /// The extra length that the knife cuts past the start of a closed
    /// shape, so the shape comes away clean, mm.
    pub overcut_mm: f64,
    /// Cut each line this many times (thick or hard material).
    pub passes: u32,
    /// Mirror the design (heat transfer vinyl is cut face down).
    pub mirror: bool,
    /// A box round each color, for easy weeding.
    pub weed_box: bool,
    /// The space between the design and the weeding box, mm.
    pub weed_margin_mm: f64,
    /// Lines from the weeding box to the design, so the waste comes off in
    /// pieces.
    pub weed_lines: bool,
    /// Cut the inner shapes (holes, counters of letters) before the outer
    /// shapes, so the vinyl does not move.
    pub inside_first: bool,
    /// The corners that need a turn of the knife: an angle change of more
    /// than this, degrees.
    pub corner_angle_deg: f64,
    pub tiling: Tiling,
}

impl Default for CutSettings {
    fn default() -> Self {
        CutSettings {
            blade_offset_mm: 0.25,
            overcut_mm: 0.5,
            passes: 1,
            mirror: false,
            weed_box: false,
            weed_margin_mm: 3.0,
            weed_lines: false,
            inside_first: true,
            corner_angle_deg: 10.0,
            tiling: Tiling::default(),
        }
    }
}

/// A design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub media: Media,
    /// The objects; the first one is at the back. The cut order of one color
    /// comes from the job (inside first, short moves), not from this order.
    pub objects: Vec<Object>,
    pub settings: CutSettings,
    /// The material of the design (an id of the vinyl library; empty: none,
    /// the cut settings of the design are used).
    #[serde(default)]
    pub material: String,
    /// Colors that use another material than the design material.
    #[serde(default)]
    pub color_materials: Vec<(crate::Rgb, String)>,
    /// The job details for the job sheet: field name and value.
    #[serde(default)]
    pub job_info: Vec<(String, String)>,
    /// Guides: vertical (an X position) or horizontal (a Y position), mm.
    #[serde(default)]
    pub guides: Vec<Guide>,
    /// Registration marks for print and cut.
    #[serde(default)]
    pub marks: Option<RegMarks>,
    next_id: u64,
}

/// A guide line on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub pos: f64,
}

/// Registration marks round a print-and-cut design: a filled square at the
/// top left and corner marks at the top right and the bottom left (an L
/// shape), so the cutter (or the operator) finds the printed design.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RegMarks {
    /// The rectangle through the outer corners of the marks, mm.
    pub rect: BBox,
    /// The length of a mark, mm.
    pub size_mm: f64,
    /// The width of the lines of a mark, mm.
    pub line_mm: f64,
    /// Turned 180° (the feed edge at the bottom): the square mark is at the
    /// bottom right, where the cut starts.
    #[serde(default)]
    pub rotated: bool,
}

impl RegMarks {
    /// Marks at `margin` round `b`.
    pub fn around(b: BBox, margin: f64) -> RegMarks {
        RegMarks {
            rect: b.expand(margin.max(0.0) + 5.0),
            size_mm: 5.0,
            line_mm: 0.5,
            rotated: false,
        }
    }

    /// The corner where the cut starts: the outer corner of the square mark.
    pub fn origin(&self) -> Point {
        if self.rotated { self.rect.max } else { self.rect.min }
    }

    /// The marks as filled rectangles (for the print and the canvas).
    pub fn shapes(&self) -> Vec<BBox> {
        let (r, s, w) = (self.rect, self.size_mm, self.line_mm);
        let mut v = vec![BBox::new(r.min, r.min + Point::new(s, s))];
        // Top right: an L along the top and down the right side.
        let tr = Point::new(r.max.x, r.min.y);
        v.push(BBox::new(Point::new(tr.x - s, tr.y), Point::new(tr.x, tr.y + w)));
        v.push(BBox::new(Point::new(tr.x - w, tr.y), Point::new(tr.x, tr.y + s)));
        // Bottom left: an L up the left side and along the bottom.
        let bl = Point::new(r.min.x, r.max.y);
        v.push(BBox::new(Point::new(bl.x, bl.y - s), Point::new(bl.x + w, bl.y)));
        v.push(BBox::new(Point::new(bl.x, bl.y - w), Point::new(bl.x + s, bl.y)));
        if self.rotated {
            // The same marks turned 180° round the middle.
            let c = r.min + r.max;
            v = v.into_iter().map(|b| BBox::new(c - b.max, c - b.min)).collect();
        }
        v
    }
}

impl Default for Design {
    fn default() -> Self {
        Design {
            media: Media::default(),
            objects: Vec::new(),
            settings: CutSettings::default(),
            material: String::new(),
            color_materials: Vec::new(),
            job_info: Vec::new(),
            guides: Vec::new(),
            marks: None,
            next_id: 1,
        }
    }
}

impl Design {
    /// A new design of the material `id` (an id of the vinyl library).
    pub fn with_material(id: &str) -> Design {
        Design {
            material: id.to_string(),
            ..Design::default()
        }
    }

    pub fn new_id(&mut self) -> ObjectId {
        let id = ObjectId(self.next_id);
        self.next_id += 1;
        id
    }

    /// Adds an object and gives it a new id; returns the id.
    pub fn add(&mut self, mut o: Object) -> ObjectId {
        o.id = self.new_id();
        let id = o.id;
        self.objects.push(o);
        id
    }

    pub fn get(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    pub fn get_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }

    pub fn index_of(&self, id: ObjectId) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

    pub fn remove(&mut self, ids: &[ObjectId]) {
        self.objects.retain(|o| !ids.contains(&o.id));
    }

    /// The bounding box of the objects `ids` (all objects for `None`).
    pub fn bbox(&self, ids: Option<&[ObjectId]>) -> Option<BBox> {
        self.objects
            .iter()
            .filter(|o| ids.is_none_or(|ids| ids.contains(&o.id)))
            .filter_map(Object::bbox)
            .reduce(BBox::union)
    }

    /// Applies `t` to the objects `ids`.
    pub fn transform(&mut self, ids: &[ObjectId], t: &Transform) {
        for o in self.objects.iter_mut().filter(|o| ids.contains(&o.id)) {
            o.transform(t);
        }
    }

    /// The colors of the objects that cut, in the order they first appear.
    pub fn cut_colors(&self) -> Vec<crate::Rgb> {
        let mut v: Vec<crate::Rgb> = Vec::new();
        for o in self.objects.iter().filter(|o| o.cut && o.visible) {
            if !v.contains(&o.color) {
                v.push(o.color);
            }
        }
        v
    }

    /// A name for a new object of this kind, as "Shape 3".
    pub fn next_name(&self, base: &str) -> String {
        let n = self.objects.iter().filter(|o| o.name.starts_with(base)).count();
        format!("{base} {}", n + 1)
    }

    /// The text objects (for a refresh of the outlines after a font change).
    pub fn texts(&self) -> impl Iterator<Item = &Object> {
        self.objects.iter().filter(|o| matches!(o.kind, ObjectKind::Text(_)))
    }

    /// The project file (JSON).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&ProjectFile {
            format: FORMAT.into(),
            version: 1,
            design: self.clone(),
        })
        .unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Result<Design, String> {
        let f: ProjectFile = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if f.format != FORMAT {
            return Err("This is not a GinkgoCut project.".into());
        }
        let mut d = f.design;
        // Ids must be new after a load of a file that was edited by hand.
        let max = d.objects.iter().map(|o| o.id.0).max().unwrap_or(0);
        d.next_id = d.next_id.max(max + 1);
        Ok(d)
    }
}

/// The extension of a GinkgoCut project file.
pub const PROJECT_EXT: &str = "gcut";
const FORMAT: &str = "ginkgocut";

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    format: String,
    version: u32,
    design: Design,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rgb, object::ObjectKind};
    use cut_geom::Path;

    fn square(d: &mut Design, x: f64, color: Rgb) -> ObjectId {
        let path = Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 10.0, 10.0)));
        d.add(Object {
            id: ObjectId(0),
            name: "Square".into(),
            kind: ObjectKind::Shape,
            path,
            color,
            visible: true,
            locked: false,
            cut: true,
            print: false,
        })
    }

    #[test]
    fn project_round_trip() {
        let mut d = Design::default();
        let a = square(&mut d, 0.0, Rgb::BLACK);
        square(&mut d, 20.0, Rgb(200, 0, 0));
        let back = Design::from_json(&d.to_json()).unwrap();
        assert_eq!(back, d);
        assert_eq!(back.cut_colors().len(), 2);
        let mut back = back;
        assert_ne!(back.new_id(), a);
        assert!(Design::from_json("{}").is_err());
    }

    #[test]
    fn presets_have_names() {
        assert_eq!(MEDIA_PRESETS[2].name, "24 in roll");
        assert_eq!(MEDIA_PRESETS[6].name, "12 × 12 in mat");
        assert_eq!(MEDIA_PRESETS[10].name, "8.5 × 12 in mat");
        assert_eq!(presets_for(true).len(), 3);
        assert_eq!(presets_for(false).len(), 6);
        assert!((MEDIA_PRESETS[6].cut_area().width() - 292.1).abs() < 1e-9, "11.5 in");
        assert!(MEDIA_PRESETS.iter().all(|m| !m.name.is_empty()));
    }
}
