//! The state of the program: the open design, the selection, the tool,
//! the view and the windows.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use cut_geom::{BBox, Point, Polyline};
use cut_model::{Doc, Object, ObjectId, Rgb};
use eframe::egui::{Pos2, Rect};

use crate::settings::Settings;

/// The drawing tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Select,
    /// Node editing: move, add and delete the points of a shape.
    Reshape,
    Pan,
    Rect,
    RoundRect,
    Ellipse,
    Polygon,
    Star,
    Pen,
    Text,
}

/// Screen points per mm at 100 % zoom (96 dpi).
pub const POINTS_PER_MM: f64 = 96.0 / 25.4;
pub const MIN_ZOOM: f64 = 0.02;
pub const MAX_ZOOM: f64 = 64.0;

/// The view of the canvas (not part of the undo history). From the canvas
/// view of ShokujoDX (`crates/emb-app/src/canvas.rs`, commit 74552a4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The design point (mm) at the center of the canvas.
    pub center: Point,
    /// 1.0 is 100 %.
    pub zoom: f64,
}

impl Default for View {
    fn default() -> Self {
        View {
            center: Point::new(300.0, 300.0),
            zoom: 0.5,
        }
    }
}

impl View {
    pub fn scale(self) -> f64 {
        self.zoom * POINTS_PER_MM
    }

    pub fn to_screen(self, rect: Rect, p: Point) -> Pos2 {
        let s = self.scale();
        let c = rect.center();
        Pos2::new(
            (f64::from(c.x) + (p.x - self.center.x) * s) as f32,
            (f64::from(c.y) + (p.y - self.center.y) * s) as f32,
        )
    }

    pub fn to_mm(self, rect: Rect, pos: Pos2) -> Point {
        let s = self.scale();
        let c = rect.center();
        Point::new(
            self.center.x + f64::from(pos.x - c.x) / s,
            self.center.y + f64::from(pos.y - c.y) / s,
        )
    }

    /// Zooms by `factor` and keeps the design point under `pos` in place.
    pub fn zoom_at(&mut self, rect: Rect, pos: Pos2, factor: f64) {
        let before = self.to_mm(rect, pos);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.to_mm(rect, pos);
        self.center += before - after;
    }

    /// Shows the full box with a small border.
    pub fn fit(&mut self, rect: Rect, b: BBox) {
        let w = b.width().max(1.0);
        let h = b.height().max(1.0);
        let sx = f64::from(rect.width()) / (w * POINTS_PER_MM);
        let sy = f64::from(rect.height()) / (h * POINTS_PER_MM);
        self.zoom = (sx.min(sy) * 0.9).clamp(MIN_ZOOM, MAX_ZOOM);
        self.center = b.center();
    }
}

/// What a left drag on the canvas does.
#[derive(Debug, Clone, PartialEq)]
pub enum Drag {
    None,
    /// Moves the selection: the pointer and the box at the start, and the
    /// move that is on the objects now (it snaps to guides and objects).
    Move {
        start: Point,
        start_box: BBox,
        applied: Point,
    },
    /// Moves a node of the reshape tool (an index into the path commands).
    Node {
        cmd: usize,
        last: Point,
    },
    /// Moves a curve handle: the command and which control point (0, 1).
    Handle {
        cmd: usize,
        which: usize,
        last: Point,
    },
    /// Moves a guide (its index; a new guide is added at the start).
    Guide {
        index: usize,
    },
    /// Scales the selection about `anchor`; `start` is the box at the start
    /// and `applied` the scale that is on the objects now.
    Scale {
        handle: usize,
        start: BBox,
        anchor: Point,
        applied: cut_geom::Transform,
    },
    /// Turns the selection about `center`; `last` is the angle of the last frame.
    Rotate {
        center: Point,
        last: f64,
    },
    /// Selects the objects in the box.
    Box {
        start: Point,
        now: Point,
    },
    /// Draws a shape from `start` to `now`.
    Shape {
        start: Point,
        now: Point,
    },
}

/// The settings of the Text window.
#[derive(Debug, Clone, PartialEq)]
pub struct TextDraft {
    pub text: String,
    pub font: String,
    pub face: u32,
    pub height_mm: f64,
    pub spacing: f64,
    pub line_spacing: f64,
    pub align: u8,
    pub weld: bool,
    /// The radius of the arc, mm (0 straight; see `TextSpec::arc_mm`).
    pub arc_mm: f64,
    /// The text object that the window changes (`None`: a new text at `at`).
    pub target: Option<ObjectId>,
    pub at: Point,
}

impl Default for TextDraft {
    fn default() -> Self {
        TextDraft {
            text: "GinkgoCut".into(),
            font: String::new(),
            face: 0,
            height_mm: 50.8,
            spacing: 0.0,
            line_spacing: 1.0,
            align: 0,
            weld: false,
            arc_mm: 0.0,
            target: None,
            at: Point::new(25.4, 25.4),
        }
    }
}

/// The settings of the Contour window.
#[derive(Debug, Clone, PartialEq)]
pub struct ContourDraft {
    pub distance_mm: f64,
    pub corners: usize,
    pub holes: bool,
    pub color: Rgb,
    /// The art prints and the contour cuts.
    pub print_and_cut: bool,
}

impl Default for ContourDraft {
    fn default() -> Self {
        ContourDraft {
            distance_mm: 3.0,
            corners: 0,
            holes: false,
            color: Rgb::WHITE,
            print_and_cut: false,
        }
    }
}

/// The settings of the shape tools.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeSettings {
    pub corner_mm: f64,
    pub sides: u32,
    pub star_points: u32,
    /// The inner radius of a star, as a part of the outer radius.
    pub star_inner: f64,
}

impl Default for ShapeSettings {
    fn default() -> Self {
        ShapeSettings {
            corner_mm: 6.0,
            sides: 6,
            star_points: 5,
            star_inner: 0.45,
        }
    }
}

/// The open windows.
#[derive(Debug, Clone, Default)]
pub struct Windows {
    pub text: bool,
    pub contour: bool,
    pub media: bool,
    pub cutter: bool,
    pub cut: bool,
    pub about: bool,
    pub help: bool,
    pub options: bool,
    pub materials: bool,
    pub simplify: bool,
    pub trace: bool,
    pub step_repeat: bool,
    pub names: bool,
    pub job_info: bool,
    pub quote: bool,
    pub new_design: bool,
}

/// The choices of the New Design window.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDraft {
    /// The index of the cutter profile.
    pub cutter: usize,
    pub media: cut_model::Media,
    pub material: String,
}

/// The settings of the Simplify window.
#[derive(Debug, Clone, PartialEq)]
pub struct SimplifyDraft {
    /// 0 (a little) to 100 (very simple).
    pub amount: f64,
    pub corner_deg: f64,
    pub curves: bool,
}

impl Default for SimplifyDraft {
    fn default() -> Self {
        SimplifyDraft {
            amount: 30.0,
            corner_deg: 40.0,
            curves: true,
        }
    }
}

impl SimplifyDraft {
    /// The tolerance, mm: 0.01 mm to 5 mm on a log scale.
    pub fn tolerance_mm(&self) -> f64 {
        0.01 * 500f64.powf(self.amount.clamp(0.0, 100.0) / 100.0)
    }
}

/// The settings of Step and Repeat.
#[derive(Debug, Clone, PartialEq)]
pub struct StepDraft {
    pub columns: u32,
    pub rows: u32,
    pub gap_mm: f64,
}

impl Default for StepDraft {
    fn default() -> Self {
        StepDraft {
            columns: 3,
            rows: 2,
            gap_mm: 6.35,
        }
    }
}

/// A question that waits for the user (unsaved changes).
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    /// Makes the design of the New Design window.
    Create(NewDraft),
    Open(Option<PathBuf>),
    Quit,
}

/// The font list, read by a thread at the start (it takes a few seconds).
pub type FontList = Arc<Mutex<Option<Vec<cut_text::FontInfo>>>>;

pub struct AppState {
    pub doc: Doc,
    pub file: Option<PathBuf>,
    pub selection: Vec<ObjectId>,
    pub tool: Tool,
    pub view: View,
    pub settings: Settings,
    pub message: String,
    pub canvas_rect: Option<Rect>,
    pub cursor_mm: Option<Point>,
    pub fit_requested: bool,
    pub zoom_to: Option<BBox>,
    pub drag: Drag,
    /// The points of the pen tool: the point and whether it is a curve point.
    pub pen: Vec<Point>,
    pub clipboard: Vec<Object>,
    pub fonts: FontList,
    pub font_cache: HashMap<String, Arc<Vec<u8>>>,
    pub windows: Windows,
    pub text: TextDraft,
    pub contour: ContourDraft,
    pub shapes: ShapeSettings,
    pub show_cut_preview: bool,
    /// The color of new objects.
    pub color: Rgb,
    /// Colors chosen in the Cut window.
    pub cut_colors: Vec<(Rgb, bool)>,
    pub cut_selection_only: bool,
    pub pending: Option<Pending>,
    pub close_now: bool,
    /// A newer GinkgoCut in the installers folder of the job server.
    pub update: shop_job::update::Checker,
    pub hover_cmd: Option<crate::ribbon::Cmd>,
    pub ribbon_widths: HashMap<(crate::ribbon::RibbonTab, usize, bool), f32>,
    /// Flattened objects for the canvas, made again when the design changes.
    pub shape_cache: (u64, HashMap<ObjectId, Vec<Polyline>>),
    /// The cut job for the preview, and the revision and settings it is for.
    pub job_cache: Option<(u64, cut_model::job::CutJob)>,
    pub space_down: bool,
    pub simplify: SimplifyDraft,
    pub step: StepDraft,
    /// The list of players of the Names and Numbers window.
    pub names_text: String,
    pub trace: crate::trace::TraceState,
    /// The selected nodes of the reshape tool (indices of path commands).
    pub nodes: Vec<usize>,
    /// How many times the layout runs, for the quote.
    pub quote_runs: u32,
    /// Put the quote on the job sheet.
    pub quote_on_sheet: bool,
    /// The lines that the current move snaps to (shown while it lasts).
    pub snap_hint: Vec<cut_model::Guide>,
    pub new_draft: Option<NewDraft>,
    /// The part of a job (from Uji-Bridge) that this design is for.
    pub part: Option<crate::part::PartLink>,
    /// The arrow keys are moving the selection (one Undo step for a hold).
    pub nudging: bool,
    /// The previews of the font list (each name in its own font).
    pub font_previews: crate::fontview::FontPreviews,
    /// The text is typed in a box on the canvas (see `canvas::text_box`).
    pub text_inline: bool,
    /// The box takes the keyboard on the next frame.
    pub text_focus: bool,
    /// The outline of the text that is typed, and the draft it is for.
    pub text_ghost: Option<(TextDraft, Option<cut_geom::Path>)>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        let fonts: FontList = Arc::new(Mutex::new(None));
        {
            let fonts = fonts.clone();
            std::thread::spawn(move || {
                let list = cut_text::system_fonts();
                if let Ok(mut f) = fonts.lock() {
                    *f = Some(list);
                }
            });
        }
        let text = TextDraft {
            font: settings.last_font.clone(),
            ..Default::default()
        };
        let mut first = cut_model::Design::with_material(&settings.default_material);
        if let Some(m) = &settings.new_media {
            first.media = m.clone();
        }
        AppState {
            doc: Doc::new(first),
            file: None,
            selection: Vec::new(),
            tool: Tool::Select,
            view: View::default(),
            settings,
            message: "Welcome to GinkgoCut.".into(),
            canvas_rect: None,
            cursor_mm: None,
            fit_requested: true,
            zoom_to: None,
            drag: Drag::None,
            pen: Vec::new(),
            clipboard: Vec::new(),
            fonts,
            font_cache: HashMap::new(),
            windows: Windows::default(),
            text,
            contour: ContourDraft::default(),
            shapes: ShapeSettings::default(),
            show_cut_preview: false,
            color: Rgb::BLACK,
            cut_colors: Vec::new(),
            cut_selection_only: false,
            pending: None,
            close_now: false,
            update: Default::default(),
            hover_cmd: None,
            ribbon_widths: HashMap::new(),
            shape_cache: (u64::MAX, HashMap::new()),
            job_cache: None,
            space_down: false,
            simplify: SimplifyDraft::default(),
            step: StepDraft::default(),
            names_text: String::new(),
            trace: Default::default(),
            nodes: Vec::new(),
            quote_runs: 1,
            quote_on_sheet: false,
            snap_hint: Vec::new(),
            new_draft: None,
            part: None,
            nudging: false,
            font_previews: Default::default(),
            text_inline: false,
            text_focus: false,
            text_ghost: None,
        }
    }

    pub fn design(&self) -> &cut_model::Design {
        self.doc.design()
    }

    /// The selected objects that exist (in design order).
    pub fn selected(&self) -> Vec<&Object> {
        self.design()
            .objects
            .iter()
            .filter(|o| self.selection.contains(&o.id))
            .collect()
    }

    /// The selected objects that are not locked.
    pub fn movable(&self) -> Vec<ObjectId> {
        self.selected()
            .into_iter()
            .filter(|o| !o.locked)
            .map(|o| o.id)
            .collect()
    }

    pub fn selection_bbox(&self) -> Option<BBox> {
        let ids = self.selection.clone();
        if ids.is_empty() {
            return None;
        }
        self.design().bbox(Some(&ids))
    }

    /// Drops ids of objects that do not exist (after undo).
    pub fn clean_selection(&mut self) {
        let d = self.doc.design();
        self.selection.retain(|id| d.get(*id).is_some());
    }

    pub fn set_settings(&mut self, s: Settings) {
        let mut s = s;
        // The current machine by name too, so it is found again when the
        // list of machines changes.
        s.cutter_name = s.cutter().name;
        if s != self.settings {
            self.settings = s;
            crate::settings::save(&self.settings);
        }
    }

    /// The flattened outlines of the objects (cached by revision).
    pub fn shapes(&mut self) -> &HashMap<ObjectId, Vec<Polyline>> {
        let rev = self.doc.revision();
        if self.shape_cache.0 != rev {
            let map = self
                .doc
                .design()
                .objects
                .iter()
                .map(|o| (o.id, o.path.flatten(0.05)))
                .collect();
            self.shape_cache = (rev, map);
        }
        &self.shape_cache.1
    }

    /// The cut job of the whole design, for the preview and the status bar.
    pub fn preview_job(&mut self) -> &cut_model::job::CutJob {
        let rev = self.doc.revision();
        if self.job_cache.as_ref().is_none_or(|(r, _)| *r != rev) {
            // The preview shows the lines on the design; the tiles are drawn
            // as boxes (a tiled job has its lines at the origin of each tile).
            let mut d = crate::cutwin::effective_design(self, None);
            d.settings.tiling.on = false;
            let job = cut_model::job::build(&d, &Default::default());
            self.job_cache = Some((rev, job));
        }
        &self.job_cache.as_ref().expect("made above").1
    }

    /// The bytes of a font file (read once).
    pub fn font_data(&mut self, file: &str) -> Option<Arc<Vec<u8>>> {
        if let Some(d) = self.font_cache.get(file) {
            return Some(d.clone());
        }
        let data = Arc::new(std::fs::read(file).ok()?);
        self.font_cache.insert(file.to_string(), data.clone());
        Some(data)
    }

    /// The fonts, if the list is ready.
    pub fn font_list(&self) -> Option<Vec<cut_text::FontInfo>> {
        self.fonts.lock().ok().and_then(|f| f.clone())
    }

    pub fn window_title(&self) -> String {
        let name = match &self.part {
            Some(p) => format!("Part {} ({})", p.barcode(), p.ticket.customer.trim()),
            None => self
                .file
                .as_ref()
                .and_then(|f| f.file_stem())
                .map_or("Untitled".to_string(), |s| s.to_string_lossy().into_owned()),
        };
        let star = if self.doc.is_modified() { "*" } else { "" };
        format!("{name}{star} - GinkgoCut {}", env!("CARGO_PKG_VERSION"))
    }

    /// The box that "zoom to extents" shows: the media and the design.
    pub fn fit_box(&self) -> BBox {
        let d = self.design();
        let mut b = d.media.rect();
        if let Some(db) = d.bbox(None) {
            b = b.union(db);
        }
        b
    }

    /// The media length that the canvas shows: a roll grows with the design
    /// (up, if the feed edge is at the bottom).
    pub fn shown_media(&self) -> BBox {
        let d = self.design();
        let mut r = d.media.rect();
        if d.media.roll
            && let Some(b) = d.bbox(None)
        {
            if d.media.feed_bottom {
                r.min.y = r.min.y.min(b.min.y - 50.0);
                r.max.y = r.max.y.max(b.max.y + d.media.margin_mm);
            } else {
                r.max.y = r.max.y.max(b.max.y + 50.0);
            }
        }
        r
    }
}
