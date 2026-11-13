//! PLT (HPGL) import: the cut files of other sign programs.
//!
//! The commands `PU`, `PD`, `PA` and `PR` with their points are read; the
//! others (`IN`, `SP`, `VS` and so on) are skipped. HPGL has 40 steps per
//! mm and Y up; the result is in mm with Y down. Lines whose ends meet are
//! joined; a line that comes back to its start is a closed shape.

use cut_geom::Point;
use cut_model::Rgb;

use crate::svg_import::{ImportError, Imported, SvgImport};

const STEPS_PER_MM: f64 = 40.0;

pub fn import_plt(data: &[u8]) -> Result<SvgImport, ImportError> {
    let text = String::from_utf8_lossy(data);
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut pen = Point::ZERO;
    let mut down = false;
    let mut relative = false;
    let mut current: Vec<Point> = Vec::new();
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let mut commands = 0;
    let flush = |current: &mut Vec<Point>, lines: &mut Vec<Vec<Point>>| {
        if current.len() >= 2 {
            lines.push(std::mem::take(current));
        } else {
            current.clear();
        }
    };
    while i < bytes.len() {
        let c = bytes[i];
        if !c.is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let Some(&c2) = bytes.get(i + 1).filter(|c| c.is_ascii_alphabetic()) else {
            i += 1;
            continue;
        };
        let cmd: String = [c.to_ascii_uppercase(), c2.to_ascii_uppercase()].iter().collect();
        i += 2;
        // The arguments: numbers up to the next letter.
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        let args: Vec<f64> = bytes[start..i]
            .iter()
            .collect::<String>()
            .split(|ch: char| ch == ',' || ch == ' ' || ch == ';' || ch.is_whitespace())
            .filter_map(|t| t.trim().parse().ok())
            .collect();
        match cmd.as_str() {
            "PU" | "PD" | "PA" | "PR" => {
                commands += 1;
                match cmd.as_str() {
                    "PU" => {
                        down = false;
                        flush(&mut current, &mut lines);
                    }
                    "PD" => {
                        if !down {
                            current = vec![pen];
                        }
                        down = true;
                    }
                    "PA" => relative = false,
                    _ => relative = true,
                }
                for xy in args.as_chunks::<2>().0 {
                    let q = Point::new(xy[0], xy[1]) * (1.0 / STEPS_PER_MM);
                    pen = if relative { pen + q } else { q };
                    if down {
                        current.push(pen);
                    }
                }
            }
            "IN" => {
                flush(&mut current, &mut lines);
                down = false;
                relative = false;
                pen = Point::ZERO;
            }
            _ => {}
        }
    }
    flush(&mut current, &mut lines);
    if commands == 0 {
        return Err(ImportError::Parse("not an HPGL (PLT) file".into()));
    }
    let flipped: Vec<Vec<Point>> = lines
        .into_iter()
        .map(|l| l.into_iter().map(|p| Point::new(p.x, -p.y)).collect())
        .collect();
    let chains = crate::dxf::chains(flipped, 0.05);
    let path = crate::dxf::path_of_chains(&chains);
    let mut out = SvgImport::default();
    if path.is_empty() {
        out.warnings.push("The PLT file has no cut lines.".into());
    } else {
        out.shapes.push(Imported {
            path,
            color: Rgb::BLACK,
            name: Some("Cut lines".into()),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CutterProfile;
    use cut_model::object::bbox_of;

    #[test]
    fn our_own_cut_file_reads_back() {
        let sq = vec![vec![
            Point::new(10.0, 10.0),
            Point::new(30.0, 10.0),
            Point::new(30.0, 20.0),
            Point::new(10.0, 20.0),
            Point::new(10.0, 10.0),
        ]];
        let mut p = CutterProfile::builtin()[0].clone();
        p.swap_xy = false;
        let data = p.write(&sq);
        let r = import_plt(&data).unwrap();
        assert_eq!(r.shapes.len(), 1);
        let path = &r.shapes[0].path;
        assert!(path.is_closed());
        let b = bbox_of(path).unwrap();
        assert!(
            (b.width() - 20.0).abs() < 1e-9 && (b.height() - 10.0).abs() < 1e-9,
            "{b:?}"
        );
        assert!(import_plt(b"hello world").is_err());
    }

    #[test]
    fn relative_moves_and_spaces() {
        let r = import_plt(b"IN;PU0 0;PD;PR400 0 0 400 -400 0 0 -400;PU;").unwrap();
        let b = bbox_of(&r.shapes[0].path).unwrap();
        assert!((b.width() - 10.0).abs() < 1e-9 && (b.height() - 10.0).abs() < 1e-9);
        assert!(r.shapes[0].path.is_closed());
    }
}
