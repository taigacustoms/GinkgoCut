//! The GinkgoCut design model.
//!
//! A design is a list of objects on a sheet or roll of vinyl (the media).
//! Each object is a vector path in mm (Y down, origin at the top left
//! corner of the media) with a vinyl color. The cut job ([`job`]) turns the
//! objects into the knife moves: the order, the overcut, the blade offset,
//! the weeding box and lines, and the tiles of a large design.
//!
//! All changes to a design go through [`Doc::edit`], so each one is one
//! undo step.
#![forbid(unsafe_code)]

pub mod color;
pub mod design;
pub mod history;
pub mod job;
pub mod materials;
pub mod object;
pub mod quote;
pub mod shaping;

pub use color::{Rgb, VINYL_COLORS};
pub use design::{CutSettings, Design, Guide, Media, RegMarks, Tiling};
pub use history::Doc;
pub use object::{Object, ObjectId, ObjectKind, TextSpec};

/// The tolerance in mm that curves are cut with.
pub const CUT_TOLERANCE_MM: f64 = 0.02;
