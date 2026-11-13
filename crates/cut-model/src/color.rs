//! Vinyl colors.

use serde::{Deserialize, Serialize};

/// A color, 8 bits for each channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const BLACK: Rgb = Rgb(0x1a, 0x1a, 0x1a);
    pub const WHITE: Rgb = Rgb(0xf7, 0xf7, 0xf5);

    /// `#rrggbb`.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// Reads `#rrggbb` or `rrggbb`.
    pub fn from_hex(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }

    /// The name of the nearest color in [`VINYL_COLORS`].
    pub fn name(self) -> &'static str {
        VINYL_COLORS
            .iter()
            .min_by_key(|(_, c)| {
                let d = |a: u8, b: u8| (i32::from(a) - i32::from(b)).pow(2);
                d(c.0, self.0) + d(c.1, self.1) + d(c.2, self.2)
            })
            .map_or("Color", |(n, _)| n)
    }

    /// The relative brightness, 0 to 1.
    pub fn luma(self) -> f64 {
        (0.299 * f64::from(self.0) + 0.587 * f64::from(self.1) + 0.114 * f64::from(self.2)) / 255.0
    }
}

/// A general palette of sign vinyl colors (our own names and values; they
/// are near the usual colors of the standard vinyl brands, not a brand chart).
pub const VINYL_COLORS: &[(&str, Rgb)] = &[
    ("Black", Rgb(0x1a, 0x1a, 0x1a)),
    ("White", Rgb(0xf7, 0xf7, 0xf5)),
    ("Signal Red", Rgb(0xc8, 0x10, 0x2e)),
    ("Cherry Red", Rgb(0x9b, 0x1b, 0x30)),
    ("Orange", Rgb(0xff, 0x6a, 0x13)),
    ("Golden Yellow", Rgb(0xff, 0xb8, 0x1c)),
    ("Yellow", Rgb(0xff, 0xd6, 0x00)),
    ("Lime Green", Rgb(0x78, 0xbe, 0x20)),
    ("Grass Green", Rgb(0x00, 0x84, 0x3d)),
    ("Forest Green", Rgb(0x00, 0x4b, 0x2d)),
    ("Turquoise", Rgb(0x00, 0x9c, 0xa6)),
    ("Sky Blue", Rgb(0x41, 0x8f, 0xde)),
    ("Brilliant Blue", Rgb(0x00, 0x5e, 0xb8)),
    ("Royal Blue", Rgb(0x00, 0x33, 0xa0)),
    ("Navy", Rgb(0x14, 0x21, 0x4d)),
    ("Purple", Rgb(0x5f, 0x25, 0x9f)),
    ("Pink", Rgb(0xe8, 0x6f, 0xa8)),
    ("Magenta", Rgb(0xc8, 0x00, 0x7a)),
    ("Brown", Rgb(0x5c, 0x3a, 0x21)),
    ("Beige", Rgb(0xd7, 0xc4, 0x9e)),
    ("Light Gray", Rgb(0xb1, 0xb3, 0xb3)),
    ("Dark Gray", Rgb(0x53, 0x56, 0x5a)),
    ("Silver Metallic", Rgb(0x9e, 0xa2, 0xa2)),
    ("Gold Metallic", Rgb(0xa8, 0x8b, 0x4c)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip_and_names() {
        let c = Rgb(0x12, 0xab, 0xef);
        assert_eq!(Rgb::from_hex(&c.hex()), Some(c));
        assert_eq!(Rgb::from_hex("zz"), None);
        assert_eq!(Rgb(0, 0, 0).name(), "Black");
        assert_eq!(Rgb(250, 250, 250).name(), "White");
    }
}
