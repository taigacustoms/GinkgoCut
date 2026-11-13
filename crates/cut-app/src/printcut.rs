//! Print and cut: print the art with registration marks, then cut its
//! contour.
//!
//! 1. Make the contour of the art (Edit > Contour, "Print and cut"): the art
//!    prints and does not cut; the contour cuts and does not print.
//! 2. Add Marks: the marks go round the art.
//! 3. Print Page: a PDF at the real size of the media sheet. Print it at
//!    100 % (actual size, no "fit to page").
//! 4. Load the print on the cutter. The cut starts at the outer corner of
//!    the square mark: set the knife origin there (or let a cutter with an
//!    optical eye find the marks with its own procedure).

use cut_formats::pdf_out::{self, Page};
use cut_geom::BBox;
use cut_model::{RegMarks, Rgb};

use crate::state::AppState;

/// The box of the art: the objects that print, else the selection, else all.
fn art_box(st: &AppState) -> Option<BBox> {
    let d = st.design();
    let print: Vec<_> = d
        .objects
        .iter()
        .filter(|o| o.print && o.visible)
        .map(|o| o.id)
        .collect();
    let all: Vec<_> = d.objects.iter().filter(|o| o.visible).map(|o| o.id).collect();
    let ids = if !print.is_empty() {
        print
    } else if !st.selection.is_empty() {
        st.selection.clone()
    } else {
        all
    };
    // The contour round the art is inside the marks too.
    let cut: Vec<_> = d.objects.iter().filter(|o| o.cut && o.visible).map(|o| o.id).collect();
    let b = d.bbox(Some(&ids))?;
    Some(d.bbox(Some(&cut)).map_or(b, |c| b.union(c)))
}

pub fn add_marks(st: &mut AppState) {
    let Some(b) = art_box(st) else {
        st.message = "Make the art first.".into();
        return;
    };
    let mut marks = RegMarks::around(b, 5.0);
    marks.rotated = st.design().media.feed_bottom;
    let media = st.design().media.rect();
    if !media.contains_box(&marks.rect) {
        st.message = "The marks are outside the media: move the art away from the edges.".into();
    } else {
        st.message = "Marks added. Print Page, then cut: the cut starts at the outer corner of the square mark.".into();
    }
    st.doc.edit("Add Marks", |d| d.marks = Some(marks));
    st.show_cut_preview = true;
}

pub fn remove_marks(st: &mut AppState) {
    st.doc.edit("Remove Marks", |d| d.marks = None);
}

/// The page to print: the size of the media sheet (Letter for a roll),
/// with the art and the marks at their real size.
pub fn page(st: &AppState) -> Page {
    let d = st.design();
    let (w, h) = if d.media.roll {
        pdf_out::LETTER
    } else {
        (d.media.width_mm, d.media.length_mm)
    };
    let mut p = Page::new(w, h);
    for o in d.objects.iter().filter(|o| o.visible && o.print) {
        p.fill_path(&o.path, o.color);
    }
    if let Some(m) = d.marks {
        for r in m.shapes() {
            p.rect(r.min.x, r.min.y, r.width(), r.height(), Some(Rgb(0, 0, 0)), None);
        }
    }
    p
}

pub fn print_page(st: &mut AppState) {
    if !st.design().objects.iter().any(|o| o.print && o.visible) {
        st.message =
            "Nothing prints: select the art and turn on Print in Properties (or use Contour > Print and cut).".into();
        return;
    }
    if st.design().marks.is_none() {
        add_marks(st);
    }
    let Some(path) = rfd::FileDialog::new()
        .add_filter("PDF", &["pdf"])
        .set_file_name("print and cut.pdf")
        .save_file()
    else {
        return;
    };
    let data = pdf_out::write(&[page(st)], "Print and cut");
    match std::fs::write(&path, data) {
        Ok(()) => {
            crate::jobsheet::open_file(&path);
            st.message = "Print it at 100 % (actual size, no fit to page), then load it on the cutter.".into();
        }
        Err(e) => st.message = format!("Cannot save: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::{Path, Point};

    #[test]
    fn marks_go_round_the_art_and_print_at_real_size() {
        let mut st = AppState::new(crate::settings::Settings::default());
        st.doc
            .edit("Media", |d| d.media = cut_model::design::MEDIA_PRESETS[8].clone());
        let id = st.add_shape(
            "Art",
            Path::rect(BBox::new(Point::new(50.0, 50.0), Point::new(100.0, 90.0))),
        );
        st.doc.edit("Print", |d| {
            let o = d.get_mut(id).unwrap();
            o.print = true;
            o.cut = false;
        });
        st.selection = vec![id];
        st.contour.distance_mm = 2.0;
        st.apply_contour();
        add_marks(&mut st);
        let m = st.design().marks.unwrap();
        assert!(
            m.rect
                .contains_box(&BBox::new(Point::new(48.0, 48.0), Point::new(102.0, 92.0)))
        );
        let p = page(&st);
        assert!((p.w_mm - 215.9).abs() < 1e-9, "the Letter sheet");
        let data = pdf_out::write(&[p], "t");
        let back = cut_formats::pdf::import_pdf(&data, false).unwrap();
        // The art and the five parts of the marks.
        assert_eq!(back.shapes.len(), 6, "{:?}", back.warnings);
        let art = cut_model::object::bbox_of(&back.shapes[0].path).unwrap();
        assert!(
            (art.min.x - 50.0).abs() < 0.01 && (art.width() - 50.0).abs() < 0.01,
            "{art:?}"
        );
        // The cut is the contour only, from the mark corner.
        let job = cut_model::job::build(st.design(), &Default::default());
        assert_eq!(job.panels[0].lines.len(), 1);
    }
}
