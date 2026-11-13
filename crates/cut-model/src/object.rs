//! Objects of a design.

use cut_geom::{BBox, Path, PathCmd, Point, Transform};
use serde::{Deserialize, Serialize};

use crate::Rgb;

/// The id of an object; it stays the same while the object exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

/// What an object is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ObjectKind {
    /// A shape: its path is the cut line.
    Shape,
    /// Lettering: the app makes the path from the text settings again when
    /// they change.
    Text(TextSpec),
}

/// The settings of a lettering object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSpec {
    pub text: String,
    /// The font file.
    pub font_file: String,
    /// The face in the file (for `.ttc` collections).
    #[serde(default)]
    pub face: u32,
    /// The height of the capital letters, mm.
    pub height_mm: f64,
    /// Extra space between letters, as a part of the letter height.
    #[serde(default)]
    pub spacing: f64,
    /// The distance between lines, as a multiple of the font line height.
    #[serde(default = "one")]
    pub line_spacing: f64,
    /// 0 left, 1 center, 2 right.
    #[serde(default)]
    pub align: u8,
    /// Weld the letters into one shape (for script fonts that touch).
    #[serde(default)]
    pub weld: bool,
    /// Bend the text along a circle of this radius, mm: positive up (top
    /// of a badge), negative down (bottom of a badge), 0 straight.
    #[serde(default)]
    pub arc_mm: f64,
    /// Where the laid-out text goes: the layout has its top left at (0, 0).
    pub placement: Transform,
}

fn one() -> f64 {
    1.0
}

/// One object: a cut path and its settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: ObjectId,
    pub name: String,
    pub kind: ObjectKind,
    /// The cut line in design mm (Y down). Closed subpaths are areas of
    /// vinyl; open subpaths are cut as lines.
    pub path: Path,
    /// The vinyl color.
    pub color: Rgb,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    /// Cut this object (off: shown only, for example a guide or a mockup).
    #[serde(default = "yes")]
    pub cut: bool,
    /// Print this object (print and cut: the printed art; its contour cuts).
    #[serde(default)]
    pub print: bool,
}

fn yes() -> bool {
    true
}

impl Object {
    pub fn bbox(&self) -> Option<BBox> {
        bbox_of(&self.path)
    }

    /// Applies `t` to the object (the path, and the placement of a text).
    pub fn transform(&mut self, t: &Transform) {
        self.path = self.path.transformed(t);
        if let ObjectKind::Text(spec) = &mut self.kind {
            spec.placement = spec.placement.then(*t);
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self.kind, ObjectKind::Text(_))
    }
}

/// The exact bounding box of a path (curves flattened).
pub fn bbox_of(path: &Path) -> Option<BBox> {
    BBox::from_points(
        path.flatten(crate::CUT_TOLERANCE_MM * 5.0)
            .into_iter()
            .flat_map(|pl| pl.points),
    )
}

/// The path reversed: each subpath runs the other way (for direction
/// changes and for holes of welded shapes).
pub fn reverse_subpath(points: &[Point]) -> Vec<Point> {
    points.iter().rev().copied().collect()
}

/// A path made of closed polygons.
pub fn path_of_rings<'a>(rings: impl IntoIterator<Item = &'a Vec<Point>>) -> Path {
    let mut cmds = Vec::new();
    for r in rings {
        if r.len() < 3 {
            continue;
        }
        cmds.push(PathCmd::MoveTo(r[0]));
        cmds.extend(r[1..].iter().map(|p| PathCmd::LineTo(*p)));
        cmds.push(PathCmd::Close);
    }
    Path { cmds }
}
