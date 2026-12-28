//! A small PDF writer (PDF 1.4) for the job sheets and the print-and-cut
//! pages: filled and stroked paths, rectangles and text in Helvetica (one
//! of the 14 standard fonts, so no font goes in the file).
//!
//! Positions are in mm from the top left of the page, Y down.

use std::fmt::Write as _;

use cut_geom::{Path, PathCmd, Point};
use cut_model::Rgb;

const PT_PER_MM: f64 = 72.0 / 25.4;

/// US Letter, mm.
pub const LETTER: (f64, f64) = (215.9, 279.4);

/// One page.
#[derive(Debug, Clone)]
pub struct Page {
    pub w_mm: f64,
    pub h_mm: f64,
    ops: String,
}

/// The width of the characters 32 to 126 of Helvetica, 1/1000 em (the
/// public font metrics of the standard 14 fonts).
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];

/// The width of `s` in Helvetica at `size_pt`, mm. Bold is a little wider.
pub fn text_width(s: &str, size_pt: f64, bold: bool) -> f64 {
    let units: f64 = s
        .chars()
        .map(|c| {
            let i = c as usize;
            if (32..127).contains(&i) {
                f64::from(HELVETICA[i - 32])
            } else {
                556.0
            }
        })
        .sum();
    units / 1000.0 * size_pt / PT_PER_MM * if bold { 1.06 } else { 1.0 }
}

/// The WinAnsi code (0x80 to 0x9F) of a character that Latin-1 does not
/// have: "…" (the cutter names), quotes, dashes, € and ™. Before, they
/// printed as "?" ("Redsail?)" on the job sheet).
pub fn win_ansi_high(c: char) -> Option<u8> {
    Some(match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8a,
        '‹' => 0x8b,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9a,
        '›' => 0x9b,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        _ => return None,
    })
}

/// `s` in the WinAnsi encoding of the standard fonts, as a PDF string.
fn pdf_string(s: &str) -> String {
    let mut out = String::from("(");
    for c in s.chars() {
        let b: u32 = match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                c as u32
            }
            ' '..='~' => c as u32,
            c if (c as u32) >= 0xa0 && (c as u32) <= 0xff => c as u32,
            c => win_ansi_high(c).map_or('?' as u32, u32::from),
        };
        if b < 128 {
            out.push(char::from_u32(b).unwrap_or('?'));
        } else {
            let _ = write!(out, "\\{b:03o}");
        }
    }
    out.push(')');
    out
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

impl Page {
    pub fn new(w_mm: f64, h_mm: f64) -> Page {
        Page {
            w_mm,
            h_mm,
            ops: String::new(),
        }
    }

    pub fn letter() -> Page {
        Page::new(LETTER.0, LETTER.1)
    }

    fn x(&self, mm: f64) -> String {
        n(mm * PT_PER_MM)
    }

    fn y(&self, mm: f64) -> String {
        n((self.h_mm - mm) * PT_PER_MM)
    }

    fn color(&mut self, c: Rgb, stroke: bool) {
        let f = |v: u8| n(f64::from(v) / 255.0);
        let op = if stroke { "RG" } else { "rg" };
        let _ = writeln!(self.ops, "{} {} {} {op}", f(c.0), f(c.1), f(c.2));
    }

    fn path_ops(&mut self, path: &Path) {
        let mut s = String::new();
        for c in &path.cmds {
            match *c {
                PathCmd::MoveTo(p) => {
                    let _ = writeln!(s, "{} {} m", self.x(p.x), self.y(p.y));
                }
                PathCmd::LineTo(p) => {
                    let _ = writeln!(s, "{} {} l", self.x(p.x), self.y(p.y));
                }
                PathCmd::CubicTo(a, b, p) => {
                    let _ = writeln!(
                        s,
                        "{} {} {} {} {} {} c",
                        self.x(a.x),
                        self.y(a.y),
                        self.x(b.x),
                        self.y(b.y),
                        self.x(p.x),
                        self.y(p.y)
                    );
                }
                PathCmd::Close => s.push_str("h\n"),
            }
        }
        self.ops.push_str(&s);
    }

    /// Fills the closed subpaths of `path` (even-odd: holes stay open).
    pub fn fill_path(&mut self, path: &Path, c: Rgb) {
        self.color(c, false);
        self.path_ops(path);
        self.ops.push_str("f*\n");
    }

    pub fn stroke_path(&mut self, path: &Path, c: Rgb, width_mm: f64) {
        self.color(c, true);
        let _ = writeln!(self.ops, "{} w", n(width_mm * PT_PER_MM));
        self.path_ops(path);
        self.ops.push_str("S\n");
    }

    /// A rectangle: filled with `fill`, outlined with `stroke`.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: Option<Rgb>, stroke: Option<(Rgb, f64)>) {
        let r = Path::rect(cut_geom::BBox::new(Point::new(x, y), Point::new(x + w, y + h)));
        if let Some(c) = fill {
            self.fill_path(&r, c);
        }
        if let Some((c, wd)) = stroke {
            self.stroke_path(&r, c, wd);
        }
    }

    pub fn line(&mut self, a: Point, b: Point, c: Rgb, width_mm: f64) {
        let p = Path::new().move_to(a).line_to(b);
        self.stroke_path(&p, c, width_mm);
    }

    /// Text with its baseline at `y` (mm).
    pub fn text(&mut self, x: f64, y: f64, size_pt: f64, bold: bool, c: Rgb, s: &str) {
        self.color(c, false);
        let font = if bold { "F2" } else { "F1" };
        let _ = writeln!(
            self.ops,
            "BT /{font} {} Tf {} {} Td {} Tj ET",
            n(size_pt),
            self.x(x),
            self.y(y),
            pdf_string(s)
        );
    }

    /// Text cut to `max_w` mm with "…" ("..." in the file).
    #[allow(clippy::too_many_arguments)]
    pub fn text_fit(&mut self, x: f64, y: f64, size_pt: f64, bold: bool, c: Rgb, s: &str, max_w: f64) {
        if text_width(s, size_pt, bold) <= max_w {
            self.text(x, y, size_pt, bold, c, s);
            return;
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && text_width(&format!("{t}..."), size_pt, bold) > max_w {
            t.pop();
        }
        self.text(x, y, size_pt, bold, c, &format!("{t}..."));
    }
}

/// The PDF file of the pages.
pub fn write(pages: &[Page], title: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");
    let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        let id = offsets.len();
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
        id
    };
    // 1 catalog, 2 pages, 3 and 4 fonts, 5 info, then a page and its
    // content for each page.
    let first_page = 6;
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect();
    obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(
        &mut out,
        &mut offsets,
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).as_bytes(),
    );
    obj(
        &mut out,
        &mut offsets,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    obj(
        &mut out,
        &mut offsets,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    );
    obj(
        &mut out,
        &mut offsets,
        format!("<< /Title {} /Producer (GinkgoCut) >>", pdf_string(title)).as_bytes(),
    );
    for (i, p) in pages.iter().enumerate() {
        let content = first_page + 2 * i + 1;
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content} 0 R >>",
                n(p.w_mm * PT_PER_MM),
                n(p.h_mm * PT_PER_MM)
            )
            .as_bytes(),
        );
        let mut body = format!("<< /Length {} >>\nstream\n", p.ops.len()).into_bytes();
        body.extend_from_slice(p.ops.as_bytes());
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offsets, &body);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::BBox;

    #[test]
    fn a_page_reads_back_with_our_pdf_import() {
        let mut p = Page::new(100.0, 80.0);
        let sq = Path::rect(BBox::new(Point::new(10.0, 10.0), Point::new(40.0, 30.0)));
        p.fill_path(&sq, Rgb(200, 20, 40));
        p.text(10.0, 70.0, 12.0, true, Rgb::BLACK, "Job (1) – 30 × 20 mm, 305 °F");
        let data = write(&[p.clone(), p], "Test");
        assert!(data.starts_with(b"%PDF-1.4"));
        let r = crate::pdf::import_pdf(&data, false).unwrap();
        assert_eq!(r.shapes.len(), 1, "{:?}", r.warnings);
        assert_eq!(r.shapes[0].color, Rgb(200, 20, 40));
        let b = cut_model::object::bbox_of(&r.shapes[0].path).unwrap();
        assert!((b.min.x - 10.0).abs() < 0.01 && (b.min.y - 10.0).abs() < 0.01, "{b:?}");
        assert!((b.width() - 30.0).abs() < 0.01 && (b.height() - 20.0).abs() < 0.01);
    }

    #[test]
    fn strings_and_widths() {
        assert_eq!(pdf_string("a(b)\\"), "(a\\(b\\)\\\\)");
        // "…" was "?" ("Redsail?)" on the job sheet): now WinAnsi 0x85.
        assert_eq!(pdf_string("Redsail…"), "(Redsail\\205)");
        assert_eq!(pdf_string("€5 ™ ‘x’"), "(\\2005 \\231 \\221x\\222)");
        assert_eq!(pdf_string("½ °"), "(\\275 \\260)");
        assert_eq!(pdf_string("→"), "(?)", "not in WinAnsi");
        assert_eq!(pdf_string("30 °F ×"), "(30 \\260F \\327)");
        // "Hello" at 10 pt: (722+556+222+222+556)/1000 * 10 pt.
        assert!((text_width("Hello", 10.0, false) - 2.278 * 10.0 / PT_PER_MM).abs() < 1e-9);
    }
}
