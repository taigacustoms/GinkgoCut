//! Lettering for GinkgoCut: the outlines of TrueType and OpenType fonts as
//! cut paths in mm.
//!
//! The text is laid out with its top left at (0, 0), Y down. The height
//! is the height of the capital letters (the cap height of the font), as
//! sign makers measure letters. Kerning comes from the `kern` table.
#![forbid(unsafe_code)]

use std::path::{Path as FsPath, PathBuf};

use cut_geom::{Path, Point};

/// A font face that the computer has.
#[derive(Debug, Clone, PartialEq)]
pub struct FontInfo {
    pub family: String,
    pub style: String,
    pub file: PathBuf,
    pub face: u32,
}

impl FontInfo {
    pub fn label(&self) -> String {
        if self.style.is_empty() || self.style == "Regular" {
            self.family.clone()
        } else {
            format!("{} {}", self.family, self.style)
        }
    }
}

/// The folders where the systems keep their fonts.
fn font_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(w) = std::env::var_os("WINDIR") {
        v.push(PathBuf::from(w).join("Fonts"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
    }
    if let Some(h) = std::env::var_os("HOME") {
        let h = PathBuf::from(h);
        v.push(h.join("Library/Fonts"));
        v.push(h.join(".fonts"));
        v.push(h.join(".local/share/fonts"));
    }
    for d in [
        "/Library/Fonts",
        "/System/Library/Fonts",
        "/usr/share/fonts",
        "/usr/local/share/fonts",
    ] {
        v.push(PathBuf::from(d));
    }
    v
}

/// The font faces of the computer, sorted by name.
pub fn system_fonts() -> Vec<FontInfo> {
    let mut files = Vec::new();
    for d in font_dirs() {
        collect(&d, 0, &mut files);
    }
    let mut out = Vec::new();
    for f in files {
        let Ok(data) = std::fs::read(&f) else {
            continue;
        };
        let n = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
        for face in 0..n {
            if let Ok(ff) = ttf_parser::Face::parse(&data, face)
                && let Some(family) = name(
                    &ff,
                    &[ttf_parser::name_id::TYPOGRAPHIC_FAMILY, ttf_parser::name_id::FAMILY],
                )
            {
                let style = name(
                    &ff,
                    &[
                        ttf_parser::name_id::TYPOGRAPHIC_SUBFAMILY,
                        ttf_parser::name_id::SUBFAMILY,
                    ],
                )
                .unwrap_or_default();
                out.push(FontInfo {
                    family,
                    style,
                    file: f.clone(),
                    face,
                });
            }
        }
    }
    out.sort_by_key(|a| a.label().to_lowercase());
    out.dedup_by(|a, b| a.label() == b.label());
    out
}

fn collect(dir: &FsPath, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 3 {
                collect(&p, depth + 1, out);
            }
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "otc"))
        {
            out.push(p);
        }
    }
}

fn name(face: &ttf_parser::Face, ids: &[u16]) -> Option<String> {
    for id in ids {
        let found = face
            .names()
            .into_iter()
            .filter(|n| n.name_id == *id)
            .filter_map(|n| n.to_string())
            .find(|s| !s.trim().is_empty());
        if found.is_some() {
            return found;
        }
    }
    None
}

/// How to lay out the text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// The cap height, mm.
    pub height_mm: f64,
    /// Extra space between letters, as a part of the height.
    pub spacing: f64,
    /// The line distance, as a multiple of the line height of the font.
    pub line_spacing: f64,
    /// 0 left, 1 center, 2 right.
    pub align: u8,
}

/// The font file cannot be read.
#[derive(Debug)]
pub struct BadFont;

impl std::fmt::Display for BadFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the font file cannot be read")
    }
}

impl std::error::Error for BadFont {}

/// The outlines of `text`, one path for each letter (so the app can weld
/// them), in mm with the top left of the text at (0, 0).
pub fn glyph_paths(data: &[u8], face: u32, text: &str, l: &Layout) -> Result<Vec<Path>, BadFont> {
    let f = ttf_parser::Face::parse(data, face).map_err(|_| BadFont)?;
    let upm = f64::from(f.units_per_em());
    let cap = f
        .capital_height()
        .filter(|c| *c > 0)
        .map_or(f64::from(f.ascender()) * 0.7, f64::from);
    let cap = if cap > 0.0 { cap } else { upm * 0.7 };
    let scale = l.height_mm.max(0.1) / cap;
    let line_h = f64::from(f.ascender() - f.descender() + f.line_gap()).max(upm) * scale * l.line_spacing.max(0.1);
    let spacing = l.spacing * l.height_mm;
    let kern = f.tables().kern;
    let mut out = Vec::new();
    for (row, line) in text.split('\n').enumerate() {
        let baseline = l.height_mm + row as f64 * line_h;
        let mut pen = 0.0;
        let mut prev: Option<ttf_parser::GlyphId> = None;
        let mut glyphs: Vec<Path> = Vec::new();
        for ch in line.trim_end_matches('\r').chars() {
            let Some(g) = f.glyph_index(ch) else {
                pen += upm * 0.5 * scale + spacing;
                continue;
            };
            if let (Some(p), Some(k)) = (prev, kern) {
                let adj = k
                    .subtables
                    .into_iter()
                    .filter(|s| s.horizontal && !s.variable)
                    .find_map(|s| s.glyphs_kerning(p, g));
                if let Some(a) = adj {
                    pen += f64::from(a) * scale;
                }
            }
            let mut b = Builder {
                path: Path::new(),
                origin: Point::new(pen, baseline),
                scale,
                last: Point::ZERO,
            };
            if f.outline_glyph(g, &mut b).is_some() && !b.path.is_empty() {
                glyphs.push(b.path);
            }
            pen += f64::from(f.glyph_hor_advance(g).unwrap_or(0)) * scale + spacing;
            prev = Some(g);
        }
        let width = (pen - spacing).max(0.0);
        let shift = match l.align {
            1 => -width / 2.0,
            2 => -width,
            _ => 0.0,
        };
        for g in glyphs {
            out.push(if shift == 0.0 {
                g
            } else {
                g.transformed(&cut_geom::Transform::translate(shift, 0.0))
            });
        }
    }
    Ok(out)
}

/// Bends text along a circle. `baseline` is the Y of the first baseline
/// (the letter height for text laid out by [`glyph_paths`]). A positive
/// `radius` bends it up (the text on top of a circle, as on a badge); a
/// negative radius bends it down (the bottom of a circle). The middle of
/// the text stays where it is. Curves become fine lines (0.02 mm).
pub fn arc(glyphs: &[Path], baseline: f64, radius: f64) -> Vec<Path> {
    if radius.abs() < 1.0 || glyphs.is_empty() {
        return glyphs.to_vec();
    }
    let Some(b) = glyphs
        .iter()
        .filter_map(Path::control_bbox)
        .reduce(cut_geom::BBox::union)
    else {
        return glyphs.to_vec();
    };
    let cx = b.center().x;
    let r = radius.abs();
    let up = radius > 0.0;
    let warp = |p: Point| -> Point {
        let theta = (p.x - cx) / r;
        let h = baseline - p.y;
        let (s, c) = (cut_geom::math::sin(theta), cut_geom::math::cos(theta));
        if up {
            // The center is under the text.
            let rr = r + h;
            Point::new(cx + rr * s, baseline + r - rr * c)
        } else {
            // The center is over the text.
            let rr = r - h;
            Point::new(cx + rr * s, baseline - r + rr * c)
        }
    };
    glyphs
        .iter()
        .map(|g| {
            let mut out = Path::new();
            for pl in g.flatten(0.02) {
                let mut pts = pl.points.iter().map(|p| warp(*p));
                if let Some(first) = pts.next() {
                    out = out.move_to(first);
                    for q in pts {
                        out = out.line_to(q);
                    }
                    if pl.closed {
                        out = out.close();
                    }
                }
            }
            out
        })
        .collect()
}

/// The outline of `text` as one path.
pub fn text_path(data: &[u8], face: u32, text: &str, l: &Layout) -> Result<Path, BadFont> {
    Ok(Path::joined(&glyph_paths(data, face, text, l)?))
}

struct Builder {
    path: Path,
    origin: Point,
    scale: f64,
    last: Point,
}

impl Builder {
    fn p(&self, x: f32, y: f32) -> Point {
        Point::new(
            self.origin.x + f64::from(x) * self.scale,
            self.origin.y - f64::from(y) * self.scale,
        )
    }

    fn take(&mut self) -> Path {
        std::mem::take(&mut self.path)
    }
}

impl ttf_parser::OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.path = self.take().move_to(p);
        self.last = p;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.path = self.take().line_to(p);
        self.last = p;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        // Degree elevation: quadratic to cubic.
        let (c, p) = (self.p(x1, y1), self.p(x, y));
        let c1 = self.last + (c - self.last) * (2.0 / 3.0);
        let c2 = p + (c - p) * (2.0 / 3.0);
        self.path = self.take().cubic_to(c1, c2, p);
        self.last = p;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, p) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.path = self.take().cubic_to(a, b, p);
        self.last = p;
    }

    fn close(&mut self) {
        self.path = self.take().close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arial or another font of the computer, for the tests.
    fn some_font() -> Option<(Vec<u8>, u32)> {
        let fonts = system_fonts();
        let f = fonts
            .iter()
            .find(|f| f.family == "Arial" && (f.style == "Regular" || f.style.is_empty()))
            .or_else(|| fonts.first())?;
        Some((std::fs::read(&f.file).ok()?, f.face))
    }

    #[test]
    fn letters_have_the_cap_height() {
        let Some((data, face)) = some_font() else {
            eprintln!("no fonts on this computer; test skipped");
            return;
        };
        let l = Layout {
            height_mm: 50.0,
            spacing: 0.0,
            line_spacing: 1.0,
            align: 0,
        };
        let p = text_path(&data, face, "H", &l).unwrap();
        let b = p.control_bbox().unwrap();
        assert!(b.min.y.abs() < 0.5, "{b:?}");
        assert!((b.max.y - 50.0).abs() < 0.5, "{b:?}");
        let three = glyph_paths(&data, face, "HH\nH", &l).unwrap();
        assert_eq!(three.len(), 3);
        let c = text_path(&data, face, "HH", &Layout { align: 1, ..l })
            .unwrap()
            .control_bbox()
            .unwrap();
        assert!(c.center().x.abs() < 1.0, "centered: {c:?}");
        assert!(text_path(b"no font", 0, "H", &l).is_err());
        // On an arc up, the middle letter stays and the ends go down.
        let flat = glyph_paths(&data, face, "HHH", &l).unwrap();
        let bent = arc(&flat, 50.0, 200.0);
        let down = arc(&flat, 50.0, -200.0);
        let top = |p: &Path| p.control_bbox().unwrap().min.y;
        // The corners of the middle letter drop a little; the ends much more.
        assert!((top(&bent[1]) - top(&flat[1])).abs() < 2.0);
        assert!(top(&bent[0]) > top(&flat[0]) + 2.0 && top(&bent[2]) > top(&flat[2]) + 2.0);

        assert!(top(&down[0]) < top(&flat[0]) - 5.0, "the ends go up on an arc down");
    }
}
