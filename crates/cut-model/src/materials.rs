//! The vinyl library: sign (adhesive) vinyl and heat transfer vinyl (HTV),
//! with the recommended cut settings for each family of cutters and the
//! heat press settings of HTV.
//!
//! The cut settings are **starting points**: blades, cutting strips and
//! the age of the vinyl change them. Make a test cut, then save the
//! settings that work as the settings of the machine ([`SavedPreset`]); they
//! are used in place of the library values on that machine.
//!
//! The press settings are the published starting points of the makers at
//! the time of writing; check the current sheet of the maker.

use serde::{Deserialize, Serialize};

use crate::Rgb;

/// What a material is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialKind {
    /// Sign vinyl with adhesive (decals, signs, vehicles, windows).
    Adhesive,
    /// Heat transfer vinyl for garments; it is cut mirrored, face down.
    Htv,
    /// Stencil film, paper, card and other materials.
    Other,
}

impl MaterialKind {
    pub fn name(self) -> &'static str {
        match self {
            MaterialKind::Adhesive => "Adhesive vinyl",
            MaterialKind::Htv => "Heat transfer vinyl",
            MaterialKind::Other => "Other",
        }
    }
}

/// The families of cutters: the force and speed have different units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CutterFamily {
    /// Roland and HPGL cutters: force in grams, speed in cm/s.
    Grams,
    /// Graphtec: force and speed levels.
    Graphtec,
    /// Silhouette: blade depth, force and speed levels.
    Silhouette,
}

impl CutterFamily {
    pub fn force_unit(self) -> &'static str {
        match self {
            CutterFamily::Grams => "g",
            _ => "",
        }
    }

    pub fn speed_unit(self) -> &'static str {
        match self {
            CutterFamily::Grams => "cm/s",
            _ => "",
        }
    }
}

/// The settings to cut one material on one family of cutters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CutPreset {
    /// The blade angle, degrees (45 or 60).
    pub blade_deg: u32,
    pub blade_offset_mm: f64,
    /// Silhouette AutoBlade depth (1 to 10); 0 for other cutters.
    #[serde(default)]
    pub blade_depth: u32,
    pub force: u32,
    pub speed: u32,
    pub passes: u32,
    pub overcut_mm: f64,
}

impl CutPreset {
    const fn new(blade_deg: u32, force: u32, speed: u32, passes: u32) -> CutPreset {
        CutPreset {
            blade_deg,
            blade_offset_mm: if blade_deg >= 60 { 0.5 } else { 0.25 },
            blade_depth: 0,
            force,
            speed,
            passes,
            overcut_mm: 0.5,
        }
    }

    const fn sil(depth: u32, force: u32, speed: u32, passes: u32) -> CutPreset {
        CutPreset {
            blade_deg: 45,
            blade_offset_mm: 0.0,
            blade_depth: depth,
            force,
            speed,
            passes,
            overcut_mm: 0.5,
        }
    }

    /// A short text: "45° blade, 60 g, 20 cm/s".
    pub fn summary(&self, f: CutterFamily) -> String {
        let mut s = match f {
            CutterFamily::Silhouette => format!(
                "blade depth {}, force {}, speed {}",
                self.blade_depth, self.force, self.speed
            ),
            _ => format!(
                "{}° blade, force {}{}, speed {}{}",
                self.blade_deg,
                self.force,
                f.force_unit(),
                self.speed,
                if f.speed_unit().is_empty() {
                    String::new()
                } else {
                    format!(" {}", f.speed_unit())
                }
            ),
        };
        if self.passes > 1 {
            s.push_str(&format!(", {} passes", self.passes));
        }
        s
    }
}

/// The heat press settings of an HTV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Press {
    pub temp_f: u32,
    pub seconds: String,
    pub pressure: String,
    pub peel: String,
}

impl Press {
    pub fn summary(&self) -> String {
        let c = (f64::from(self.temp_f) - 32.0) * 5.0 / 9.0;
        format!(
            "{} °F ({:.0} °C), {} s, {} pressure, {} peel",
            self.temp_f, c, self.seconds, self.pressure, self.peel
        )
    }
}

/// A material of the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Material {
    /// A unique id, as "oracal-651".
    pub id: String,
    pub brand: String,
    pub name: String,
    pub kind: MaterialKind,
    /// The settings for each family of cutters.
    pub grams: CutPreset,
    pub graphtec: CutPreset,
    pub silhouette: CutPreset,
    /// Heat press settings (HTV).
    #[serde(default)]
    pub press: Option<Press>,
    /// The cost of the material, for quotes.
    #[serde(default)]
    pub price_per_sqft: f64,
    #[serde(default)]
    pub notes: String,
}

impl Material {
    pub fn label(&self) -> String {
        format!("{} {}", self.brand, self.name)
    }

    /// The material is cut mirrored (HTV is cut face down).
    pub fn mirror(&self) -> bool {
        self.kind == MaterialKind::Htv
    }

    pub fn preset(&self, f: CutterFamily) -> CutPreset {
        match f {
            CutterFamily::Grams => self.grams,
            CutterFamily::Graphtec => self.graphtec,
            CutterFamily::Silhouette => self.silhouette,
        }
    }
}

/// Settings that the user saved for one material on one cutter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPreset {
    /// The name of the cutter profile.
    pub cutter: String,
    pub material: String,
    pub preset: CutPreset,
}

fn press(temp_f: u32, seconds: &str, pressure: &str, peel: &str) -> Option<Press> {
    Some(Press {
        temp_f,
        seconds: seconds.into(),
        pressure: pressure.into(),
        peel: peel.into(),
    })
}

#[allow(clippy::too_many_arguments)]
fn m(
    id: &str,
    brand: &str,
    name: &str,
    kind: MaterialKind,
    grams: CutPreset,
    graphtec: CutPreset,
    silhouette: CutPreset,
    press: Option<Press>,
    price: f64,
    notes: &str,
) -> Material {
    Material {
        id: id.into(),
        brand: brand.into(),
        name: name.into(),
        kind,
        grams,
        graphtec,
        silhouette,
        press,
        price_per_sqft: price,
        notes: notes.into(),
    }
}

/// The built-in library. Prices are typical shop costs per square foot of
/// roll stock; change them in the Material window.
pub fn library() -> Vec<Material> {
    use CutPreset as P;
    use MaterialKind::{Adhesive, Htv};
    vec![
        m(
            "oracal-651",
            "Oracal",
            "651 Intermediate Permanent",
            Adhesive,
            P::new(45, 60, 20, 1),
            P::new(45, 14, 30, 1),
            P::sil(2, 10, 5, 1),
            None,
            0.75,
            "2.5 mil calendered gloss. Signs, decals, flat surfaces. Outdoor life about 6 years.",
        ),
        m(
            "oracal-631",
            "Oracal",
            "631 Removable Matte",
            Adhesive,
            P::new(45, 50, 20, 1),
            P::new(45, 12, 30, 1),
            P::sil(2, 8, 5, 1),
            None,
            0.70,
            "Removable adhesive; indoor walls, stencils, temporary graphics.",
        ),
        m(
            "oracal-751",
            "Oracal",
            "751C High Performance Cast",
            Adhesive,
            P::new(45, 60, 20, 1),
            P::new(45, 14, 30, 1),
            P::sil(2, 10, 5, 1),
            None,
            1.40,
            "2 mil cast; vehicles and curved surfaces. Outdoor life about 8 years.",
        ),
        m(
            "oracal-951",
            "Oracal",
            "951 Premium Cast",
            Adhesive,
            P::new(45, 55, 20, 1),
            P::new(45, 13, 30, 1),
            P::sil(2, 9, 5, 1),
            None,
            1.80,
            "2 mil premium cast; vehicles, rivets and corrugations.",
        ),
        m(
            "oracal-8300",
            "Oracal",
            "8300 Transparent Glass Film",
            Adhesive,
            P::new(45, 55, 20, 1),
            P::new(45, 13, 30, 1),
            P::sil(2, 9, 5, 1),
            None,
            1.20,
            "Translucent color film for glass and lighting.",
        ),
        m(
            "siser-easypsv",
            "Siser",
            "EasyPSV Permanent",
            Adhesive,
            P::new(45, 60, 20, 1),
            P::new(45, 14, 30, 1),
            P::sil(2, 10, 5, 1),
            None,
            0.90,
            "Pressure-sensitive (adhesive) vinyl.",
        ),
        m(
            "siser-easyweed",
            "Siser",
            "EasyWeed",
            Htv,
            P::new(45, 70, 20, 1),
            P::new(45, 15, 30, 1),
            P::sil(2, 6, 5, 1),
            press(305, "10-15", "medium", "hot or cold"),
            1.40,
            "The most common HTV; cotton, polyester and blends. Cut shiny side down.",
        ),
        m(
            "siser-easyweed-stretch",
            "Siser",
            "EasyWeed Stretch",
            Htv,
            P::new(45, 70, 20, 1),
            P::new(45, 15, 30, 1),
            P::sil(2, 6, 5, 1),
            press(305, "10-15", "medium", "hot or cold"),
            1.70,
            "For stretch fabrics (spandex, lycra blends).",
        ),
        m(
            "siser-easyweed-extra",
            "Siser",
            "EasyWeed Extra",
            Htv,
            P::new(45, 75, 20, 1),
            P::new(45, 16, 30, 1),
            P::sil(2, 7, 5, 1),
            press(305, "10-15", "medium", "hot or cold"),
            1.70,
            "Heavier HTV for high-wear garments and leather.",
        ),
        m(
            "siser-glitter",
            "Siser",
            "Glitter",
            Htv,
            P::new(60, 130, 15, 1),
            P::new(60, 22, 20, 1),
            P::sil(4, 22, 3, 1),
            press(320, "15-20", "medium", "hot or cold"),
            2.60,
            "Thick; use a 60° blade. Avoid small details under 3 mm.",
        ),
        m(
            "siser-holographic",
            "Siser",
            "Holographic",
            Htv,
            P::new(45, 90, 15, 1),
            P::new(45, 18, 25, 1),
            P::sil(3, 12, 3, 1),
            press(305, "10-15", "medium", "cold"),
            2.40,
            "Peel cold.",
        ),
        m(
            "siser-stripflock-pro",
            "Siser",
            "StripFlock Pro",
            Htv,
            P::new(60, 120, 15, 1),
            P::new(60, 20, 20, 1),
            P::sil(4, 20, 3, 1),
            press(311, "15-20", "medium", "hot or cold"),
            2.80,
            "Flock (suede look); use a 60° blade.",
        ),
        m(
            "siser-brick-600",
            "Siser",
            "Brick 600",
            Htv,
            P::new(60, 180, 10, 2),
            P::new(60, 28, 15, 2),
            P::sil(6, 28, 2, 2),
            press(320, "15-20", "medium", "hot"),
            3.20,
            "Very thick (raised look); 60° blade, two passes.",
        ),
        m(
            "generic-adhesive",
            "Generic",
            "Adhesive Vinyl",
            Adhesive,
            P::new(45, 60, 20, 1),
            P::new(45, 14, 30, 1),
            P::sil(2, 10, 5, 1),
            None,
            0.60,
            "",
        ),
        m(
            "generic-htv",
            "Generic",
            "Heat Transfer Vinyl",
            Htv,
            P::new(45, 70, 20, 1),
            P::new(45, 15, 30, 1),
            P::sil(2, 6, 5, 1),
            press(305, "10-15", "medium", "hot or cold"),
            1.20,
            "Check the press settings of the maker.",
        ),
    ]
}

/// The material `id` of the library and the user's own materials.
pub fn find<'a>(all: &'a [Material], id: &str) -> Option<&'a Material> {
    all.iter().find(|m| m.id == id)
}

/// The colors of a design that use a material other than the design
/// material, and the material of each color.
pub fn material_of(design: &crate::Design, color: Rgb) -> &str {
    design
        .color_materials
        .iter()
        .find(|(c, _)| *c == color)
        .map_or(design.material.as_str(), |(_, m)| m.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_ids_are_unique_and_htv_mirrors() {
        let lib = library();
        let mut ids: Vec<&str> = lib.iter().map(|m| m.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), lib.len());
        let ew = find(&lib, "siser-easyweed").unwrap();
        assert!(ew.mirror() && ew.press.is_some());
        assert!(!find(&lib, "oracal-651").unwrap().mirror());
        assert!(ew.press.as_ref().unwrap().summary().starts_with("305 °F (152 °C)"));
        let g = find(&lib, "siser-glitter").unwrap().preset(CutterFamily::Grams);
        assert_eq!((g.blade_deg, g.blade_offset_mm), (60, 0.5));
        assert_eq!(
            find(&lib, "oracal-651").unwrap().grams.summary(CutterFamily::Grams),
            "45° blade, force 60g, speed 20 cm/s"
        );
    }
}
