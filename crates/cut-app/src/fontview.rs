//! Font previews: the font list shows each font name drawn in its own font.
//!
//! A thread reads a font only when its row shows in the list, and a font is
//! read once. So the list stays fast with many fonts. The preview is drawn
//! as the canvas draws shapes (a scanline fill and a thin edge).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use cut_text::FontInfo;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, vec2};

/// The height of a row of the font list, points.
pub const ROW: f32 = 26.0;
/// The cap height of a preview, points.
const CAP: f32 = 14.0;

/// The outline of a font name. The capitals are 1 high; their top is at
/// y = 0 (Y down).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sample {
    pub rings: Vec<Vec<[f32; 2]>>,
    pub width: f32,
}

/// The file and the face of a font.
type Key = (PathBuf, u32);
/// The ends of the thread: the fonts to read, and what it read.
type Worker = (Sender<(Key, String)>, Receiver<(Key, Option<Sample>)>);

enum Slot {
    /// The thread reads it.
    Waiting,
    /// Read. `None`: the font has no letters for its name.
    Done(Option<Sample>),
}

/// The previews that are read, and the thread that reads them.
#[derive(Default)]
pub struct FontPreviews {
    cache: HashMap<Key, Slot>,
    worker: Option<Worker>,
}

/// The outline of `text` in a font file. `None` if the font cannot be read
/// or has none of the letters.
pub fn sample(file: &std::path::Path, face: u32, text: &str) -> Option<Sample> {
    let data = std::fs::read(file).ok()?;
    let layout = cut_text::Layout {
        height_mm: 1.0,
        spacing: 0.0,
        line_spacing: 1.0,
        align: 0,
    };
    let glyphs = cut_text::glyph_paths(&data, face, text, &layout).ok()?;
    let mut s = Sample::default();
    for g in &glyphs {
        for pl in g.flatten(0.01) {
            if !pl.closed || pl.points.len() < 3 {
                continue;
            }
            let ring: Vec<[f32; 2]> = pl.points.iter().map(|p| [p.x as f32, p.y as f32]).collect();
            for p in &ring {
                s.width = s.width.max(p[0]);
            }
            s.rings.push(ring);
        }
    }
    (!s.rings.is_empty()).then_some(s)
}

impl FontPreviews {
    /// Takes the previews that the thread has read.
    pub fn poll(&mut self) {
        if let Some((_, rx)) = &self.worker {
            for (k, s) in rx.try_iter() {
                self.cache.insert(k, Slot::Done(s));
            }
        }
    }

    /// The preview of a font: `Some(None)` if it has none, `None` while it
    /// is read. The first call asks the thread for it.
    pub fn get(&mut self, ctx: &egui::Context, f: &FontInfo) -> Option<Option<&Sample>> {
        let key = (f.file.clone(), f.face);
        if !self.cache.contains_key(&key) {
            let tx = &self.worker.get_or_insert_with(|| start(ctx.clone())).0;
            if tx.send((key.clone(), f.label())).is_err() {
                self.cache.insert(key.clone(), Slot::Done(None));
            } else {
                self.cache.insert(key.clone(), Slot::Waiting);
            }
        }
        match self.cache.get(&key) {
            Some(Slot::Done(s)) => Some(s.as_ref()),
            _ => None,
        }
    }

    /// A row of the font list: the name in its own font. The row asks for
    /// the preview only when it shows.
    pub fn row(&mut self, ui: &mut egui::Ui, f: &FontInfo, selected: bool) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let visuals = ui.style().interact_selectable(&resp, selected);
        if selected || resp.hovered() {
            ui.painter()
                .rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
        }
        let color = visuals.text_color();
        let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
        let label = f.label();
        let ctx = ui.ctx().clone();
        match self.get(&ctx, f) {
            Some(Some(s)) => draw(&painter, s, rect, color),
            // No letters (a symbol font) or still read: the plain name.
            other => {
                let c = if other.is_none() {
                    color.gamma_multiply(0.5)
                } else {
                    color
                };
                painter.text(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &label,
                    egui::FontId::proportional(13.0),
                    c,
                );
            }
        }
        resp.on_hover_text(label)
    }
}

/// Draws a sample in a row: the capitals are `CAP` points high, in the
/// middle of the row.
fn draw(painter: &egui::Painter, s: &Sample, rect: Rect, color: Color32) {
    let x0 = rect.left() + 6.0;
    let y0 = rect.center().y - CAP * 0.6;
    let rings: Vec<Vec<Pos2>> = s
        .rings
        .iter()
        .map(|r| r.iter().map(|p| Pos2::new(x0 + p[0] * CAP, y0 + p[1] * CAP)).collect())
        .collect();
    painter.add(Shape::mesh(crate::canvas::scanline_mesh(
        &rings,
        color,
        painter.clip_rect(),
    )));
    // A thin edge in the same color smooths the steps of the fill.
    for r in rings {
        painter.add(Shape::closed_line(r, Stroke::new(0.5, color)));
    }
}

/// Starts the thread. It reads the newest request first, so the rows that
/// show now come before rows that were scrolled past.
fn start(ctx: egui::Context) -> Worker {
    let (req_tx, req_rx) = mpsc::channel::<(Key, String)>();
    let (res_tx, res_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stack: Vec<(Key, String)> = Vec::new();
        loop {
            if stack.is_empty() {
                match req_rx.recv() {
                    Ok(r) => stack.push(r),
                    Err(_) => return,
                }
            }
            stack.extend(req_rx.try_iter());
            let Some((key, text)) = stack.pop() else {
                continue;
            };
            let s = sample(&key.0, key.1, &text);
            if res_tx.send((key, s)).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    });
    (req_tx, res_rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arial() -> Option<PathBuf> {
        let f = std::path::Path::new(&std::env::var("WINDIR").unwrap_or_default()).join("Fonts/arial.ttf");
        f.exists().then_some(f)
    }

    #[test]
    fn a_sample_is_the_name_in_its_font() {
        let Some(f) = arial() else {
            eprintln!("no Arial; test skipped");
            return;
        };
        let s = sample(&f, 0, "Arial").unwrap();
        // A, r, i (two parts), a (two rings), l.
        assert!(s.rings.len() >= 6, "{}", s.rings.len());
        // The capitals are 1 high, from y = 0.
        let top = s.rings.iter().flatten().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        assert!(top.abs() < 0.05, "{top}");
        assert!(s.width > 2.0 && s.width < 4.0, "{}", s.width);
        // A file that is not a font, and a missing file.
        assert!(sample(std::path::Path::new("Cargo.toml"), 0, "Arial").is_none());
        assert!(sample(std::path::Path::new("no such font.ttf"), 0, "Arial").is_none());
    }

    #[test]
    fn the_thread_reads_a_preview_once() {
        let Some(file) = arial() else {
            eprintln!("no Arial; test skipped");
            return;
        };
        let ctx = egui::Context::default();
        let f = FontInfo {
            family: "Arial".into(),
            style: "Regular".into(),
            file,
            face: 0,
        };
        let mut p = FontPreviews::default();
        assert!(p.get(&ctx, &f).is_none(), "the first call only asks");
        let t = std::time::Instant::now();
        loop {
            p.poll();
            if let Some(s) = p.get(&ctx, &f) {
                assert!(s.is_some());
                break;
            }
            assert!(t.elapsed().as_secs() < 10, "the thread does not answer");
            std::thread::yield_now();
        }
        assert_eq!(p.cache.len(), 1);
    }
}
