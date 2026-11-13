//! Job quotes: the cost of the vinyl, the transfer tape and the work
//! (cutting and weeding), with setup, markup and a minimum charge. As the
//! quote window of ShokujoDX, in our own words; money is a plain number in
//! the currency of the shop.

use serde::{Deserialize, Serialize};

use crate::materials::{Material, MaterialKind};
use crate::{Design, Rgb};

/// The prices of the shop (user settings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pricing {
    pub currency: String,
    /// The shop rate for work, per hour.
    pub labor_per_hour: f64,
    /// Once per job (artwork setup, machine setup).
    pub setup_fee: f64,
    /// Application (transfer) tape, per square foot (adhesive vinyl).
    pub tape_per_sqft: f64,
    /// Weeding time for each meter of cut line, minutes.
    pub weed_min_per_m: f64,
    /// Extra vinyl for waste and test cuts, percent.
    pub waste_pct: f64,
    /// Charge the full width of the roll for the length used (else only the
    /// box round each color with a margin).
    pub full_width: bool,
    pub markup_pct: f64,
    pub min_charge: f64,
}

impl Default for Pricing {
    fn default() -> Self {
        Pricing {
            currency: "$".into(),
            labor_per_hour: 60.0,
            setup_fee: 15.0,
            tape_per_sqft: 0.35,
            weed_min_per_m: 1.5,
            waste_pct: 10.0,
            full_width: false,
            markup_pct: 100.0,
            min_charge: 25.0,
        }
    }
}

/// The part of a quote for one color.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorCost {
    pub color: Rgb,
    pub material: String,
    pub sqft: f64,
    pub vinyl: f64,
    pub tape: f64,
    pub cut_min: f64,
    pub weed_min: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Quote {
    pub colors: Vec<ColorCost>,
    /// How many times the layout is cut.
    pub runs: u32,
    /// The pieces (decals) in one layout.
    pub pieces: usize,
    pub materials: f64,
    pub labor: f64,
    pub setup: f64,
    /// Before the markup.
    pub cost: f64,
    pub total: f64,
    pub per_piece: f64,
}

const SQMM_PER_SQFT: f64 = 304.8 * 304.8;

/// The quote of `runs` copies of the layout. `cut_seconds` gives the cut
/// time of each color (from the job and the cutter speed).
pub fn quote(d: &Design, materials: &[Material], p: &Pricing, runs: u32, cut_seconds: impl Fn(Rgb) -> f64) -> Quote {
    let runs = runs.max(1);
    let margin = d.settings.weed_margin_mm.max(3.0);
    let mut colors = Vec::new();
    for c in d.cut_colors() {
        let ids: Vec<_> = d
            .objects
            .iter()
            .filter(|o| o.cut && o.visible && o.color == c)
            .map(|o| o.id)
            .collect();
        let Some(b) = d.bbox(Some(&ids)) else {
            continue;
        };
        let w = if p.full_width {
            d.media.width_mm
        } else {
            b.width() + 2.0 * margin
        };
        let area = w * (b.height() + 2.0 * margin) / SQMM_PER_SQFT * (1.0 + p.waste_pct / 100.0);
        let mat_id = crate::materials::material_of(d, c);
        let mat = crate::materials::find(materials, mat_id);
        let price = mat.map_or(0.0, |m| m.price_per_sqft);
        let tape = if mat.is_none_or(|m| m.kind == MaterialKind::Adhesive) {
            area * p.tape_per_sqft
        } else {
            0.0
        };
        let cut_len_m: f64 = d
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .flat_map(|o| o.path.flatten(crate::CUT_TOLERANCE_MM * 5.0))
            .map(|pl| {
                let mut l = crate::job::length(&pl.points);
                if pl.closed && pl.points.len() > 2 {
                    l += pl.points[0].distance(pl.points[pl.points.len() - 1]);
                }
                l
            })
            .sum::<f64>()
            / 1000.0;
        colors.push(ColorCost {
            color: c,
            material: mat.map_or_else(|| "No material".to_string(), Material::label),
            sqft: area,
            vinyl: area * price,
            tape,
            cut_min: cut_seconds(c) / 60.0,
            weed_min: cut_len_m * p.weed_min_per_m,
        });
    }
    let pieces = pieces(d).len().max(1);
    let r = f64::from(runs);
    let materials_cost: f64 = colors.iter().map(|c| c.vinyl + c.tape).sum::<f64>() * r;
    let minutes: f64 = colors.iter().map(|c| c.cut_min + c.weed_min).sum::<f64>() * r;
    let labor = minutes / 60.0 * p.labor_per_hour;
    let cost = materials_cost + labor + p.setup_fee;
    let total = (cost * (1.0 + p.markup_pct / 100.0)).max(p.min_charge);
    let total = (total * 100.0).round() / 100.0;
    Quote {
        colors,
        runs,
        pieces,
        materials: materials_cost,
        labor,
        setup: p.setup_fee,
        cost,
        total,
        per_piece: total / (r * pieces as f64),
    }
}

/// The decals of a layout: the objects that cut, grouped by name and
/// color, with how many there are. Copies keep the name, so they count
/// as one decal with a larger quantity.
pub fn pieces(d: &Design) -> Vec<(String, Rgb, usize)> {
    let mut out: Vec<(String, Rgb, usize)> = Vec::new();
    for o in d.objects.iter().filter(|o| o.cut && o.visible) {
        match out.iter_mut().find(|(n, c, _)| *n == o.name && *c == o.color) {
            Some(e) => e.2 += 1,
            None => out.push((o.name.clone(), o.color, 1)),
        }
    }
    out
}

pub fn money(p: &Pricing, v: f64) -> String {
    format!("{}{:.2}", p.currency, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Object, ObjectId, ObjectKind};
    use cut_geom::{BBox, Path, Point};

    fn design() -> Design {
        let mut d = Design::default();
        d.material = "oracal-651".into();
        d.settings.weed_margin_mm = 3.0;
        for k in 0..3 {
            let x = 100.0 * f64::from(k);
            d.add(Object {
                id: ObjectId(0),
                name: "Logo".into(),
                kind: ObjectKind::Shape,
                // 1 ft square, less the margins.
                path: Path::rect(BBox::new(Point::new(x, 0.0), Point::new(x + 50.0, 298.8))),
                color: Rgb::BLACK,
                visible: true,
                locked: false,
                cut: true,
                print: false,
            });
        }
        d
    }

    #[test]
    fn quote_adds_up() {
        let d = design();
        let lib = crate::materials::library();
        let p = Pricing {
            waste_pct: 0.0,
            markup_pct: 0.0,
            min_charge: 0.0,
            ..Pricing::default()
        };
        let q = quote(&d, &lib, &p, 2, |_| 120.0);
        assert_eq!(q.pieces, 1, "three copies of one decal");
        assert_eq!(pieces(&d)[0].2, 3);
        let c = &q.colors[0];
        // The box is 256 x 304.8 mm with the margins.
        assert!((c.sqft - 256.0 / 304.8).abs() < 1e-9, "{}", c.sqft);
        assert!((c.vinyl - c.sqft * 0.75).abs() < 1e-9);
        assert!(c.tape > 0.0, "adhesive vinyl needs tape");
        assert!((c.cut_min - 2.0).abs() < 1e-9);
        let expect = 2.0 * (c.vinyl + c.tape) + (2.0 * (c.cut_min + c.weed_min)) / 60.0 * 60.0 + 15.0;
        assert!((q.cost - expect).abs() < 1e-9);
        assert!((q.total - (expect * 100.0).round() / 100.0).abs() < 1e-9);
        let min = quote(&d, &lib, &Pricing::default(), 1, |_| 0.0);
        assert!(min.total >= 25.0);
        assert_eq!(money(&p, 12.5), "$12.50");
    }
}
