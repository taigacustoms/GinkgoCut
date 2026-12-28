//! The ribbon: a File button, the quick buttons, the tabs and the panels
//! of the tab.
//!
//! The layout and the button widgets (large, small, folded panels) come
//! from the ribbon of ShokujoDX (`crates/emb-app/src/ribbon.rs`, commit
//! 74552a4, GPL-3.0-or-later), so the programs of the suite look and work
//! the same. The tabs and the commands are GinkgoCut's own.

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Vec2, vec2};
use egui_phosphor::regular as ph;
use serde::{Deserialize, Serialize};

use crate::state::{AppState, Pending, Tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RibbonTab {
    #[default]
    Design,
    Edit,
    Arrange,
    View,
    Cut,
    Help,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 6] = [
        RibbonTab::Design,
        RibbonTab::Edit,
        RibbonTab::Arrange,
        RibbonTab::View,
        RibbonTab::Cut,
        RibbonTab::Help,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RibbonTab::Design => "Design",
            RibbonTab::Edit => "Edit",
            RibbonTab::Arrange => "Arrange",
            RibbonTab::View => "View",
            RibbonTab::Cut => "Cut",
            RibbonTab::Help => "Help",
        }
    }

    fn panels(self) -> &'static [Panel] {
        match self {
            RibbonTab::Design => DESIGN,
            RibbonTab::Edit => EDIT,
            RibbonTab::Arrange => ARRANGE,
            RibbonTab::View => VIEW,
            RibbonTab::Cut => CUT,
            RibbonTab::Help => HELP,
        }
    }
}

/// A setting that is on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Flag {
    Grid,
    Snap,
    CutPreview,
    Properties,
    Layers,
    DarkMode,
    WeedBox,
    WeedLines,
    Mirror,
    InsideFirst,
    Tiling,
    Rulers,
    SnapGuides,
}

/// A command of the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cmd {
    New,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    ImportSvg,
    ExportSvg,
    ExportCricut,
    ExportDxf,
    Tool(Tool),
    EditText,
    TracePicture,
    DeleteNode,
    ToLine,
    ToCurve,
    Simplify,
    StepRepeat,
    Names,
    ClearGuides,
    Materials,
    AddMarks,
    RemoveMarks,
    PrintPage,
    JobInfo,
    JobSheet,
    SaveToJob,
    Quote,
    Cut,
    Copy,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    SelectNone,
    SelectInvert,
    SelectSameColor,
    Weld,
    Subtract,
    Intersect,
    Exclude,
    Combine,
    BreakApart,
    TextToShape,
    Contour,
    FlipH,
    FlipV,
    RotateLeft,
    RotateRight,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignTop,
    AlignMiddle,
    AlignBottom,
    CenterOnMedia,
    ToFront,
    ToBack,
    Forward,
    Backward,
    Lock,
    Unlock,
    Nest,
    MoveToOrigin,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    ZoomSelection,
    Toggle(Flag),
    Media,
    CutterSetup,
    CutWindow,
    TestCut,
    SaveCutFile,
    Help,
    About,
    Options,
}

impl Cmd {
    /// The icon, the name and the tooltip.
    pub fn meta(self) -> (&'static str, &'static str, &'static str) {
        use Cmd::*;
        match self {
            New => (ph::FILE_PLUS, "New", "Start a new design."),
            Open => (ph::FOLDER_OPEN, "Open", "Open a GinkgoCut design."),
            Save => (ph::FLOPPY_DISK, "Save", "Save the design."),
            SaveAs => (ph::FLOPPY_DISK, "Save As", "Save the design with a new name."),
            Undo => (ph::ARROW_U_UP_LEFT, "Undo", "Undo the last change."),
            Redo => (ph::ARROW_U_UP_RIGHT, "Redo", "Do the change again."),
            ImportSvg => (
                ph::FILE_ARROW_UP,
                "Import Artwork",
                "Add the shapes of an SVG, PDF, AI, DXF, PLT, EMF or WMF file. Fills become vinyl shapes; strokes become their outlines.",
            ),
            TracePicture => (
                ph::IMAGE,
                "Trace Picture",
                "Make vinyl shapes from a logo picture (PNG, JPG, BMP, GIF, TIFF), one shape for each color.",
            ),
            DeleteNode => (
                ph::MINUS_CIRCLE,
                "Delete Node",
                "Remove the selected nodes (Reshape tool).",
            ),
            ToLine => (
                ph::LINE_SEGMENT,
                "To Line",
                "Make the segments into the selected nodes straight.",
            ),
            ToCurve => (
                ph::WAVE_SINE,
                "To Curve",
                "Make the segments into the selected nodes curves, with handles.",
            ),
            Simplify => (
                ph::SPARKLE,
                "Simplify",
                "Fewer nodes for the selected shapes, with a slider for how simple: smooth traced and scanned art.",
            ),
            StepRepeat => (
                ph::DOTS_NINE,
                "Step and Repeat",
                "Make copies of the selection in rows and columns (quantities of a decal).",
            ),
            Names => (
                ph::T_SHIRT,
                "Names and Numbers",
                "Team shirts: one copy of the selection for each player, with the name and number (texts NAME and 00).",
            ),
            ClearGuides => (ph::ERASER, "Clear Guides", "Remove all guides."),
            Materials => (
                ph::SWATCHES,
                "Material",
                "The vinyl library (Oracal, Siser, adhesive and HTV): the material of the job, the recommended settings and your own settings for each machine.",
            ),
            AddMarks => (
                ph::CROSSHAIR_SIMPLE,
                "Add Marks",
                "Put registration marks round the art for print and cut.",
            ),
            RemoveMarks => (ph::X, "Remove Marks", "Remove the registration marks."),
            PrintPage => (
                ph::PRINTER,
                "Print Page",
                "Save the art and the marks as a PDF at real size, to print before the cut.",
            ),
            JobInfo => (
                ph::CLIPBOARD_TEXT,
                "Job Info",
                "Job number, customer and your own fields for the job sheet.",
            ),
            SaveToJob => (
                ph::TRAY_ARROW_UP,
                "Save to Job",
                "Save the design, the job sheet (Letter) and the 4 × 6 label with the barcode into the folder of the part on the job server. Uji-Bridge and GinkgoCutFL find them there.",
            ),
            JobSheet => (
                ph::FILE_TEXT,
                "Job Sheet",
                "A printed sheet for the operator: the layout with numbered decals, quantities, the vinyl and the machine settings of each color.",
            ),
            Quote => (
                ph::CURRENCY_DOLLAR,
                "Quote",
                "The price of the job: vinyl, tape, cut and weeding time, setup and markup.",
            ),
            ExportSvg => (
                ph::FILE_SVG,
                "Export SVG",
                "Save the design as an SVG file in mm, on the media.",
            ),
            ExportCricut => (
                ph::EXPORT,
                "Export for Cricut",
                "Save an SVG file for Cricut Design Space: the size of the design, one layer for each color.",
            ),
            ExportDxf => (
                ph::FILE_DASHED,
                "Export DXF",
                "Save the cut lines as a DXF R12 file in mm.",
            ),
            Tool(t) => tool_meta(t),
            EditText => (
                ph::TEXT_AA,
                "Edit Text",
                "Change the text, the font and the size of the selected text.",
            ),
            Cut => (
                ph::SCISSORS,
                "Cut",
                "Copy the selection to the clipboard and remove it.",
            ),
            Copy => (ph::COPY, "Copy", "Copy the selection to the clipboard."),
            Paste => (
                ph::CLIPBOARD,
                "Paste",
                "Add the objects of the clipboard, a little to the right.",
            ),
            Duplicate => (ph::COPY_SIMPLE, "Duplicate", "Make a copy of the selection next to it."),
            Delete => (ph::TRASH, "Delete", "Remove the selection."),
            SelectAll => (ph::SELECTION_ALL, "Select All", "Select all objects."),
            SelectNone => (ph::SELECTION_SLASH, "Select None", "Clear the selection."),
            SelectInvert => (
                ph::SELECTION_INVERSE,
                "Invert Selection",
                "Select the objects that are not selected.",
            ),
            SelectSameColor => (
                ph::PAINT_BUCKET,
                "Same Color",
                "Select all objects of the color of the selection.",
            ),
            Weld => (
                ph::UNITE_SQUARE,
                "Weld",
                "Join the selected shapes into one shape. Overlaps are removed, so the knife does not cut through letters that touch.",
            ),
            Subtract => (
                ph::SUBTRACT_SQUARE,
                "Subtract",
                "Cut the shapes in front out of the shape at the back.",
            ),
            Intersect => (
                ph::INTERSECT_SQUARE,
                "Intersect",
                "Keep only the area that all selected shapes have.",
            ),
            Exclude => (
                ph::EXCLUDE_SQUARE,
                "Exclude",
                "Keep the areas where the shapes do not overlap.",
            ),
            Combine => (
                ph::SQUARES_FOUR,
                "Combine",
                "Make the selected shapes one object (inner shapes become holes).",
            ),
            BreakApart => (
                ph::ARROWS_SPLIT,
                "Break Apart",
                "Make each separate shape of the selection an object.",
            ),
            TextToShape => (
                ph::PATH,
                "Text to Shape",
                "Make the selected text a shape, so its nodes can be changed.",
            ),
            Contour => (
                ph::BOUNDING_BOX,
                "Contour",
                "Add an outline at a distance round the selection: a shadow, a backing layer or a print-and-cut line.",
            ),
            FlipH => (
                ph::FLIP_HORIZONTAL,
                "Flip Horizontal",
                "Mirror the selection left to right.",
            ),
            FlipV => (
                ph::FLIP_VERTICAL,
                "Flip Vertical",
                "Mirror the selection top to bottom.",
            ),
            RotateLeft => (
                ph::ARROW_COUNTER_CLOCKWISE,
                "Rotate Left",
                "Turn the selection 90° to the left.",
            ),
            RotateRight => (
                ph::ARROW_CLOCKWISE,
                "Rotate Right",
                "Turn the selection 90° to the right.",
            ),
            AlignLeft => (ph::ALIGN_LEFT, "Align Left", "Align the left edges of the selection."),
            AlignCenter => (
                ph::ALIGN_CENTER_HORIZONTAL,
                "Align Center",
                "Align the centers of the selection, left to right.",
            ),
            AlignRight => (
                ph::ALIGN_RIGHT,
                "Align Right",
                "Align the right edges of the selection.",
            ),
            AlignTop => (ph::ALIGN_TOP, "Align Top", "Align the top edges of the selection."),
            AlignMiddle => (
                ph::ALIGN_CENTER_VERTICAL,
                "Align Middle",
                "Align the middles of the selection, top to bottom.",
            ),
            AlignBottom => (
                ph::ALIGN_BOTTOM,
                "Align Bottom",
                "Align the bottom edges of the selection.",
            ),
            CenterOnMedia => (
                ph::CROSSHAIR,
                "Center on Media",
                "Put the selection in the middle of the media width.",
            ),
            ToFront => (
                ph::ARROW_LINE_UP,
                "To Front",
                "Put the selection in front of the other objects.",
            ),
            ToBack => (
                ph::ARROW_LINE_DOWN,
                "To Back",
                "Put the selection behind the other objects.",
            ),
            Forward => (ph::ARROW_UP, "Forward", "Move the selection one step to the front."),
            Backward => (ph::ARROW_DOWN, "Backward", "Move the selection one step to the back."),
            Lock => (ph::LOCK, "Lock", "Lock the selection, so it cannot move by accident."),
            Unlock => (ph::LOCK_OPEN, "Unlock All", "Unlock all objects."),
            Nest => (
                ph::ROWS,
                "Nest",
                "Pack the selection (or all objects) in rows on the media, to use less vinyl.",
            ),
            MoveToOrigin => (
                ph::TARGET,
                "To Origin",
                "Move the selection to the top left corner of the cut area.",
            ),
            ZoomIn => (ph::MAGNIFYING_GLASS_PLUS, "Zoom In", "Zoom in."),
            ZoomOut => (ph::MAGNIFYING_GLASS_MINUS, "Zoom Out", "Zoom out."),
            ZoomFit => (ph::CORNERS_OUT, "Zoom to Fit", "Show the media and the whole design."),
            ZoomSelection => (ph::FRAME_CORNERS, "Zoom to Selection", "Show the selection."),
            Toggle(f) => flag_meta(f),
            Media => (
                ph::ROWS,
                "Media",
                "The vinyl: roll or sheet, its width and the margins.",
            ),
            CutterSetup => (
                ph::GEAR,
                "Cutter Setup",
                "Choose the cutter, its language, port, speed and force.",
            ),
            CutWindow => (
                ph::PAPER_PLANE_TILT,
                "Send to Cutter",
                "Cut the design: choose the colors, then send each one to the cutter or save a cut file.",
            ),
            TestCut => (
                ph::TEST_TUBE,
                "Test Cut",
                "Cut a 1 in square with a triangle in it, to check the force, the blade offset and the direction.",
            ),
            SaveCutFile => (
                ph::DOWNLOAD_SIMPLE,
                "Save Cut File",
                "Save the cutter commands (PLT or GP-GL) of the design to a file.",
            ),
            Help => (
                ph::BOOK_OPEN,
                "Getting Started",
                "How to cut a design with GinkgoCut, and the keys.",
            ),
            About => (ph::INFO, "About", "The version and the credits of GinkgoCut."),
            Options => (ph::GEAR, "Options", "Units, grid and the look of the program."),
        }
    }

    /// The shortcut, as text.
    pub fn keys(self) -> Option<&'static str> {
        use Cmd::*;
        Some(match self {
            New => "Ctrl+N",
            Open => "Ctrl+O",
            Save => "Ctrl+S",
            Undo => "Ctrl+Z",
            Redo => "Ctrl+Y",
            ImportSvg => "Ctrl+I",
            Cut => "Ctrl+X",
            Copy => "Ctrl+C",
            Paste => "Ctrl+V",
            Duplicate => "Ctrl+D",
            Delete => "Del",
            SelectAll => "Ctrl+A",
            SelectNone => "Esc",
            Weld => "Ctrl+W",
            Combine => "Ctrl+L",
            BreakApart => "Ctrl+K",
            ZoomFit => "F4",
            ZoomIn => "+",
            ZoomOut => "-",
            CutWindow => "Ctrl+P",
            Help => "F1",
            Cmd::Tool(crate::state::Tool::Select) => "V",
            Cmd::Tool(crate::state::Tool::Rect) => "R",
            Cmd::Tool(crate::state::Tool::Ellipse) => "E",
            Cmd::Tool(crate::state::Tool::Pen) => "P",
            Cmd::Tool(crate::state::Tool::Text) => "T",
            Cmd::Tool(crate::state::Tool::Pan) => "H",
            Cmd::Tool(crate::state::Tool::Reshape) => "N",
            _ => return None,
        })
    }
}

fn tool_meta(t: Tool) -> (&'static str, &'static str, &'static str) {
    match t {
        Tool::Reshape => (
            ph::BEZIER_CURVE,
            "Reshape",
            "Edit the nodes of a shape: drag nodes and handles, double-click the line to add a node, Delete removes nodes.",
        ),
        Tool::Select => (
            ph::CURSOR,
            "Select",
            "Select, move, scale and turn objects. Drag a box to select objects in it.",
        ),
        Tool::Pan => (
            ph::HAND_GRABBING,
            "Pan",
            "Drag the view. (Also the middle mouse button, or Space and drag.)",
        ),
        Tool::Rect => (ph::SQUARE, "Rectangle", "Drag a rectangle. Shift: a square."),
        Tool::RoundRect => (
            ph::RECTANGLE,
            "Rounded Rectangle",
            "Drag a rectangle with round corners.",
        ),
        Tool::Ellipse => (ph::CIRCLE, "Ellipse", "Drag an ellipse. Shift: a circle."),
        Tool::Polygon => (ph::HEXAGON, "Polygon", "Drag a polygon with equal sides."),
        Tool::Star => (ph::STAR, "Star", "Drag a star."),
        Tool::Pen => (
            ph::PEN_NIB,
            "Pen",
            "Click the corners of a shape. Click the first point to close it; double-click or Enter ends an open line.",
        ),
        Tool::Text => (
            ph::TEXT_T,
            "Text",
            "Click where the text goes, then type it in the Text window.",
        ),
    }
}

fn flag_meta(f: Flag) -> (&'static str, &'static str, &'static str) {
    match f {
        Flag::Grid => (ph::GRID_FOUR, "Grid", "Show the grid on the media."),
        Flag::Snap => (ph::MAGNET, "Snap to Grid", "Moves and new shapes snap to the grid."),
        Flag::CutPreview => (
            ph::PATH,
            "Cut Preview",
            "Show the knife path: the cut order (light to dark), the direction and the moves with the knife up.",
        ),
        Flag::Properties => (ph::SIDEBAR_SIMPLE, "Properties", "Show the Properties panel."),
        Flag::Layers => (ph::STACK, "Layers", "Show the Layers panel (the objects by color)."),
        Flag::DarkMode => (ph::MOON, "Dark Mode", "Dark colors for the program."),
        Flag::WeedBox => (
            ph::SELECTION,
            "Weed Box",
            "Cut a box round each color, so the waste vinyl comes off easily.",
        ),
        Flag::WeedLines => (
            ph::SQUARE_SPLIT_HORIZONTAL,
            "Weed Lines",
            "Cut lines in the waste between the shapes, so it comes off in small pieces.",
        ),
        Flag::Mirror => (
            ph::FLIP_HORIZONTAL,
            "Mirror (HTV)",
            "Cut the design mirrored. Heat transfer vinyl is cut face down.",
        ),
        Flag::InsideFirst => (
            ph::CIRCLE_DASHED,
            "Inside First",
            "Cut holes and inner shapes before the shapes round them, so the vinyl does not move.",
        ),
        Flag::Rulers => (
            ph::RULER,
            "Rulers",
            "Show the rulers. Drag from a ruler to make a guide.",
        ),
        Flag::SnapGuides => (
            ph::MAGNET_STRAIGHT,
            "Snap to Guides",
            "Moves snap to guides and to the edges and centers of other objects (hold Alt to move freely).",
        ),
        Flag::Tiling => (
            ph::GRID_NINE,
            "Tiles",
            "Cut a design that is larger than the cutter in tiles (panels) with an overlap.",
        ),
    }
}

// ---- Layout of the tabs ----

/// One part of a panel.
enum Item {
    /// A large button: icon above the name.
    Large(Cmd),
    /// Up to three small buttons, one above the other.
    Small(&'static [Cmd]),
    /// Controls that are not plain buttons.
    Custom(fn(&mut egui::Ui, &mut AppState)),
}

struct Panel {
    title: &'static str,
    items: &'static [Item],
}

use Item::{Custom, Large, Small};

const fn t(tool: Tool) -> Cmd {
    Cmd::Tool(tool)
}

const fn f(flag: Flag) -> Cmd {
    Cmd::Toggle(flag)
}

const DESIGN: &[Panel] = &[
    Panel {
        title: "Select",
        items: &[Large(t(Tool::Select)), Small(&[t(Tool::Reshape), t(Tool::Pan)])],
    },
    Panel {
        title: "Shapes",
        items: &[
            Small(&[t(Tool::Rect), t(Tool::RoundRect), t(Tool::Ellipse)]),
            Small(&[t(Tool::Polygon), t(Tool::Star), t(Tool::Pen)]),
            Custom(shape_options),
        ],
    },
    Panel {
        title: "Lettering",
        items: &[Large(t(Tool::Text)), Small(&[Cmd::EditText, Cmd::TextToShape])],
    },
    Panel {
        title: "Artwork",
        items: &[Large(Cmd::ImportSvg), Large(Cmd::TracePicture)],
    },
    Panel {
        title: "Vinyl Color",
        items: &[Custom(color_pick)],
    },
];

const EDIT: &[Panel] = &[
    Panel {
        title: "Clipboard",
        items: &[
            Large(Cmd::Paste),
            Small(&[Cmd::Cut, Cmd::Copy, Cmd::Duplicate]),
            Small(&[Cmd::Delete]),
        ],
    },
    Panel {
        title: "Select",
        items: &[
            Small(&[Cmd::SelectAll, Cmd::SelectNone, Cmd::SelectInvert]),
            Small(&[Cmd::SelectSameColor]),
        ],
    },
    Panel {
        title: "Shaping",
        items: &[
            Large(Cmd::Weld),
            Small(&[Cmd::Subtract, Cmd::Intersect, Cmd::Exclude]),
            Small(&[Cmd::Combine, Cmd::BreakApart]),
        ],
    },
    Panel {
        title: "Outline",
        items: &[Large(Cmd::Contour), Small(&[Cmd::Simplify])],
    },
    Panel {
        title: "Nodes",
        items: &[
            Large(t(Tool::Reshape)),
            Small(&[Cmd::DeleteNode, Cmd::ToLine, Cmd::ToCurve]),
        ],
    },
];

const ARRANGE: &[Panel] = &[
    Panel {
        title: "Transform",
        items: &[
            Small(&[Cmd::FlipH, Cmd::FlipV]),
            Small(&[Cmd::RotateLeft, Cmd::RotateRight]),
        ],
    },
    Panel {
        title: "Align",
        items: &[
            Small(&[Cmd::AlignLeft, Cmd::AlignCenter, Cmd::AlignRight]),
            Small(&[Cmd::AlignTop, Cmd::AlignMiddle, Cmd::AlignBottom]),
        ],
    },
    Panel {
        title: "Order",
        items: &[
            Small(&[Cmd::ToFront, Cmd::Forward]),
            Small(&[Cmd::ToBack, Cmd::Backward]),
        ],
    },
    Panel {
        title: "Lock",
        items: &[Small(&[Cmd::Lock, Cmd::Unlock])],
    },
    Panel {
        title: "Media Layout",
        items: &[
            Large(Cmd::Nest),
            Small(&[Cmd::StepRepeat, Cmd::Names, Cmd::CenterOnMedia, Cmd::MoveToOrigin]),
        ],
    },
];

const VIEW: &[Panel] = &[
    Panel {
        title: "Zoom",
        items: &[
            Large(Cmd::ZoomFit),
            Small(&[Cmd::ZoomIn, Cmd::ZoomOut, Cmd::ZoomSelection]),
        ],
    },
    Panel {
        title: "Show",
        items: &[Small(&[f(Flag::Grid), f(Flag::Snap), f(Flag::CutPreview)])],
    },
    Panel {
        title: "Guides",
        items: &[Small(&[f(Flag::Rulers), f(Flag::SnapGuides), Cmd::ClearGuides])],
    },
    Panel {
        title: "Panels",
        items: &[Small(&[f(Flag::Properties), f(Flag::Layers), f(Flag::DarkMode)])],
    },
];

const CUT: &[Panel] = &[
    Panel {
        title: "Material",
        items: &[Large(Cmd::Materials), Custom(crate::materials_ui::ribbon_pick)],
    },
    Panel {
        title: "Media",
        items: &[Large(Cmd::Media), Custom(media_pick)],
    },
    Panel {
        title: "Cutter",
        items: &[Large(Cmd::CutterSetup), Custom(cutter_pick)],
    },
    Panel {
        title: "Weeding",
        items: &[Small(&[f(Flag::WeedBox), f(Flag::WeedLines)])],
    },
    Panel {
        title: "Cut Options",
        items: &[Small(&[f(Flag::Mirror), f(Flag::InsideFirst), f(Flag::Tiling)])],
    },
    Panel {
        title: "Print and Cut",
        items: &[Small(&[Cmd::AddMarks, Cmd::RemoveMarks, Cmd::PrintPage])],
    },
    Panel {
        title: "Output",
        items: &[
            Large(Cmd::CutWindow),
            Small(&[f(Flag::CutPreview), Cmd::TestCut, Cmd::SaveCutFile]),
            Small(&[Cmd::ExportCricut, Cmd::ExportSvg, Cmd::ExportDxf]),
        ],
    },
    Panel {
        title: "Job",
        items: &[
            Large(Cmd::SaveToJob),
            Large(Cmd::JobSheet),
            Small(&[Cmd::JobInfo, Cmd::Quote]),
        ],
    },
];

const HELP: &[Panel] = &[Panel {
    title: "Help",
    items: &[Large(Cmd::Help), Small(&[Cmd::About, Cmd::Options])],
}];

/// All commands of the ribbon (for the tests).
#[cfg(test)]
pub fn all_commands() -> Vec<Cmd> {
    let mut v = Vec::new();
    for tab in RibbonTab::ALL {
        for p in tab.panels() {
            for item in p.items {
                match item {
                    Large(c) => v.push(*c),
                    Small(cs) => v.extend_from_slice(cs),
                    Custom(_) => {}
                }
            }
        }
    }
    v.extend(QUICK);
    v
}

const QUICK: [Cmd; 5] = [Cmd::New, Cmd::Open, Cmd::Save, Cmd::Undo, Cmd::Redo];

// ---- Widgets (from ShokujoDX) ----

const LARGE: Vec2 = vec2(60.0, 68.0);
const SMALL_H: f32 = 22.0;
const ROW_GAP: f32 = 1.0;
const CONTENT_H: f32 = 3.0 * SMALL_H + 2.0 * ROW_GAP;
const TITLE_H: f32 = 15.0;

/// Paints the background of a button for its state.
fn frame(ui: &egui::Ui, rect: Rect, resp: &egui::Response, on: bool, enabled: bool) {
    let v = ui.visuals();
    let fill = if on {
        v.selection.bg_fill.gamma_multiply(0.45)
    } else if enabled && resp.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        return;
    };
    let stroke = if on {
        Stroke::new(1.0, v.selection.stroke.color.gamma_multiply(0.6))
    } else {
        Stroke::NONE
    };
    ui.painter().rect(rect, 4.0, fill, stroke, egui::StrokeKind::Inside);
}

fn fg_color(ui: &egui::Ui, enabled: bool) -> Color32 {
    let v = ui.visuals();
    if enabled {
        v.text_color()
    } else {
        v.weak_text_color().gamma_multiply(0.6)
    }
}

fn tooltip(resp: egui::Response, cmd: Cmd) -> egui::Response {
    let (_, name, tip) = cmd.meta();
    let text = match cmd.keys() {
        Some(k) => format!("{name} ({k})\n{tip}"),
        None => format!("{name}\n{tip}"),
    };
    resp.on_hover_text(&text).on_disabled_hover_text(text)
}

fn sense(enabled: bool) -> Sense {
    if enabled { Sense::click() } else { Sense::hover() }
}

const LARGE_MAX_W: f32 = 120.0;

/// The width of a large button and the font size of its name: two lines
/// at most, and no word wider than the button.
fn large_fit(ui: &egui::Ui, label: &str) -> (f32, f32) {
    let painter = ui.painter();
    let color = ui.visuals().text_color();
    let rows = |size: f32, w: f32| {
        painter
            .layout(label.to_string(), FontId::proportional(size), color, w - 4.0)
            .rows
            .len()
    };
    let widest = |size: f32| {
        label
            .split_whitespace()
            .map(|w| {
                painter
                    .layout_no_wrap(w.to_string(), FontId::proportional(size), color)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
    };
    let mut size = 11.5;
    while size > 8.5 && widest(size) > LARGE.x - 4.0 {
        size -= 0.5;
    }
    let mut w = LARGE.x.max((widest(size) + 4.0).min(LARGE_MAX_W));
    while w < LARGE_MAX_W && rows(size, w) > 2 {
        w += 4.0;
    }
    (w.ceil(), size)
}

fn paint_icon(ui: &egui::Ui, rect: Rect, icon: &str, color: Color32) {
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(rect.height()),
        color,
    );
}

/// A large button: the icon above the name (two lines at most).
fn large(ui: &mut egui::Ui, icon: &str, label: &str, on: bool, enabled: bool) -> egui::Response {
    let (w, size) = large_fit(ui, label);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, LARGE.y), sense(enabled));
    let resp = crate::a11y::named_toggle(resp, label, on);
    frame(ui, rect, &resp, on, enabled);
    let fg = fg_color(ui, enabled);
    let icon_rect = Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 20.0), Vec2::splat(28.0));
    paint_icon(ui, icon_rect, icon, fg);
    let galley = ui
        .painter()
        .layout(label.to_string(), FontId::proportional(size), fg, w - 4.0);
    let pos = egui::pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 38.0);
    ui.painter().galley(pos, galley, fg);
    resp
}

/// A small button: the icon left of the name.
fn small(ui: &mut egui::Ui, icon: &str, label: &str, on: bool, enabled: bool, menu: bool) -> egui::Response {
    let font = FontId::proportional(12.5);
    let fg = fg_color(ui, enabled);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let arrow = if menu { 12.0 } else { 0.0 };
    let size = vec2(4.0 + 17.0 + 5.0 + galley.size().x + arrow + 6.0, SMALL_H);
    let (rect, resp) = ui.allocate_exact_size(size, sense(enabled));
    let resp = crate::a11y::named_toggle(resp, label, on);
    frame(ui, rect, &resp, on, enabled);
    let icon_rect = Rect::from_center_size(egui::pos2(rect.left() + 12.5, rect.center().y), Vec2::splat(16.0));
    paint_icon(ui, icon_rect, icon, fg);
    let text_pos = egui::pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_pos, galley, fg);
    if menu {
        ui.painter().text(
            egui::pos2(rect.right() - 9.0, rect.center().y),
            Align2::CENTER_CENTER,
            ph::CARET_DOWN,
            FontId::proportional(10.0),
            fg,
        );
    }
    resp
}

/// A button with only an icon (the quick-access buttons).
fn icon_button(ui: &mut egui::Ui, icon: &str, label: &str, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(SMALL_H), sense(enabled));
    let resp = crate::a11y::named(resp, label);
    frame(ui, rect, &resp, false, enabled);
    let fg = fg_color(ui, enabled);
    paint_icon(ui, rect.shrink(3.0), icon, fg);
    resp
}

fn cmd_button(ui: &mut egui::Ui, st: &mut AppState, cmd: Cmd, big: bool) {
    let (icon, label, _) = cmd.meta();
    let enabled = st.can(cmd);
    let on = st.is_on(cmd);
    let resp = if big {
        large(ui, icon, label, on, enabled)
    } else {
        small(ui, icon, label, on, enabled, false)
    };
    let resp = tooltip(resp, cmd);
    if resp.hovered() {
        st.hover_cmd = Some(cmd);
    }
    if resp.clicked() {
        let ctx = ui.ctx().clone();
        st.run(cmd, &ctx);
    }
}

/// A small button that opens a menu.
fn dropdown(ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, content: impl FnOnce(&mut egui::Ui)) {
    let resp = small(ui, icon, label, false, true, true).on_hover_text(tip);
    egui::Popup::menu(&resp).show(content);
}

/// A column of controls with the height of three small buttons.
fn column(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        add(ui);
    });
}

/// The panels of `tab` that fold into one button, so the panels fit in
/// `width` (the panels on the right fold first).
fn folded_panels(st: &AppState, tab: RibbonTab, width: f32) -> Vec<bool> {
    let n = tab.panels().len();
    let w = |i: usize, f: bool| st.ribbon_widths.get(&(tab, i, f)).copied();
    let mut folded = vec![false; n];
    let Some(mut total) = (0..n).map(|i| w(i, false)).sum::<Option<f32>>() else {
        return folded;
    };
    for i in (0..n).rev() {
        if total <= width {
            break;
        }
        total -= w(i, false).unwrap_or(0.0) - w(i, true).unwrap_or(FOLDED_W);
        folded[i] = true;
    }
    folded
}

const FOLDED_W: f32 = LARGE.x + 13.0;

fn panel_icon(p: &Panel) -> &'static str {
    p.items
        .iter()
        .find_map(|item| match item {
            Large(c) => Some(c.meta().0),
            Small(cs) => cs.first().map(|c| c.meta().0),
            Custom(..) => None,
        })
        .unwrap_or(ph::DOTS_THREE)
}

fn panel_title(ui: &mut egui::Ui, title: &str, min_w: f32) {
    let color = ui.visuals().weak_text_color();
    let galley = ui
        .painter()
        .layout_no_wrap(title.to_string(), FontId::proportional(11.0), color);
    let (r, _) = ui.allocate_exact_size(vec2(min_w.max(galley.size().x), TITLE_H), Sense::hover());
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
}

fn panel_line(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(11.0, LARGE.y + TITLE_H), Sense::hover());
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().vline(r.center().x, r.y_range().shrink(3.0), stroke);
}

/// A panel that does not fit: one large button with the panel title; a
/// click shows the panel under it.
fn folded_panel(ui: &mut egui::Ui, st: &mut AppState, p: &Panel) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let label = format!("{} {}", p.title, ph::CARET_DOWN);
        let resp = ui
            .horizontal_top(|ui| {
                ui.set_min_height(LARGE.y.max(CONTENT_H));
                large(ui, panel_icon(p), &label, false, true)
            })
            .inner
            .on_hover_text(format!(
                "The {} tools (the window is too narrow to show them all)",
                p.title
            ));
        egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .layout(egui::Layout::left_to_right(egui::Align::Min))
            .show(|ui| panel(ui, st, p));
        panel_title(ui, p.title, LARGE.x);
    });
    panel_line(ui);
}

fn panel(ui: &mut egui::Ui, st: &mut AppState, p: &Panel) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        let content = ui
            .horizontal_top(|ui| {
                ui.set_min_height(LARGE.y.max(CONTENT_H));
                for item in p.items {
                    match item {
                        Large(cmd) => cmd_button(ui, st, *cmd, true),
                        Small(cmds) => column(ui, |ui| {
                            for cmd in *cmds {
                                cmd_button(ui, st, *cmd, false);
                            }
                        }),
                        Custom(add) => column(ui, |ui| add(ui, st)),
                    }
                }
            })
            .response
            .rect;
        panel_title(ui, p.title, content.width());
    });
    panel_line(ui);
}

// ---- Custom controls ----

fn shape_options(ui: &mut egui::Ui, st: &mut AppState) {
    let s = &mut st.shapes;
    ui.horizontal(|ui| {
        ui.label("Sides");
        ui.add(egui::DragValue::new(&mut s.sides).range(3..=24));
    });
    ui.horizontal(|ui| {
        ui.label("Points");
        ui.add(egui::DragValue::new(&mut s.star_points).range(3..=32));
    });
    let u = st.settings.units;
    let mut r = s.corner_mm * u.per_mm();
    ui.horizontal(|ui| {
        ui.label("Corner");
        if ui
            .add(
                egui::DragValue::new(&mut r)
                    .speed(u.step())
                    .range(0.0..=1000.0)
                    .max_decimals(u.decimals())
                    .suffix(format!(" {}", u.suffix())),
            )
            .changed()
        {
            s.corner_mm = r / u.per_mm();
        }
    });
}

/// A swatch button of a vinyl color.
pub fn swatch(ui: &mut egui::Ui, c: cut_model::Rgb, size: f32, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let fill = Color32::from_rgb(c.0, c.1, c.2);
    ui.painter().rect_filled(rect.shrink(1.0), 3.0, fill);
    let stroke = if on {
        Stroke::new(2.0, ui.visuals().selection.stroke.color)
    } else if resp.hovered() {
        Stroke::new(1.5, ui.visuals().text_color())
    } else {
        Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.6))
    };
    ui.painter()
        .rect_stroke(rect.shrink(1.0), 3.0, stroke, egui::StrokeKind::Inside);
    resp
}

fn color_pick(ui: &mut egui::Ui, st: &mut AppState) {
    let current = st.selected().first().map_or(st.color, |o| o.color);
    egui::Grid::new("ribbon_colors").spacing(vec2(2.0, 2.0)).show(ui, |ui| {
        for (i, (name, c)) in cut_model::VINYL_COLORS.iter().enumerate() {
            if swatch(ui, *c, 21.0, *c == current).on_hover_text(*name).clicked() {
                st.set_color(*c);
            }
            if i % 8 == 7 {
                ui.end_row();
            }
        }
    });
}

fn media_pick(ui: &mut egui::Ui, st: &mut AppState) {
    let name = st.design().media.name.clone();
    dropdown(ui, ph::CARET_DOWN, &name, "The media size", |ui| {
        for m in cut_model::design::MEDIA_PRESETS.iter() {
            if ui.button(&m.name).clicked() {
                let mut m = m.clone();
                m.color = st.design().media.color;
                m.feed_bottom = st.design().media.feed_bottom;
                st.doc.edit("Media", |d| d.media = m);
                st.fit_requested = true;
            }
        }
    });
    let u = st.settings.units;
    let m = &st.design().media;
    ui.label(RichText::new(format!("Width {}", u.fmt(m.width_mm))).small().weak());
}

fn cutter_pick(ui: &mut egui::Ui, st: &mut AppState) {
    let cutter = st.settings.cutter();
    let short: String = cutter.name.chars().take(22).collect();
    let mut chosen = None;
    dropdown(ui, ph::PLUGS, &short, "The cutter", |ui| {
        for (i, c) in st.settings.cutters.iter().enumerate() {
            if ui.selectable_label(i == st.settings.cutter, &c.name).clicked() {
                chosen = Some(i);
            }
        }
    });
    if let Some(i) = chosen {
        let mut s = st.settings.clone();
        s.cutter = i;
        st.set_settings(s);
    }
    ui.label(RichText::new(cutter.language.name()).small().weak());
    let port = if !cutter.language.sends() {
        "Design Space file".to_string()
    } else if cutter.port.is_empty() {
        "No port set".to_string()
    } else {
        cutter.port.clone()
    };
    ui.label(RichText::new(port).small().weak());
}

fn recent_menu(ui: &mut egui::Ui, st: &mut AppState) {
    let recent = st.settings.recent.clone();
    ui.add_enabled_ui(!recent.is_empty(), |ui| {
        ui.menu_button(format!("{}  Open Recent", ph::FOLDER_OPEN), |ui| {
            for p in recent {
                if ui.button(p.display().to_string()).clicked() {
                    st.request(Pending::Open(Some(p)));
                }
            }
        });
    });
}

fn file_menu(ui: &mut egui::Ui, st: &mut AppState) {
    let ctx = ui.ctx().clone();
    let item = |ui: &mut egui::Ui, st: &mut AppState, cmd: Cmd, text: &str| {
        let (icon, _, tip) = cmd.meta();
        let b = egui::Button::new(format!("{icon}  {text}")).shortcut_text(cmd.keys().unwrap_or_default());
        if ui.add_enabled(st.can(cmd), b).on_hover_text(tip).clicked() {
            st.run(cmd, &ctx);
        }
    };
    item(ui, st, Cmd::New, "New");
    item(ui, st, Cmd::Open, "Open…");
    recent_menu(ui, st);
    item(ui, st, Cmd::Save, "Save");
    item(ui, st, Cmd::SaveAs, "Save As…");
    ui.separator();
    item(ui, st, Cmd::ImportSvg, "Import Artwork (SVG, PDF, AI, DXF, PLT, EMF)…");
    item(ui, st, Cmd::TracePicture, "Trace Picture…");
    item(ui, st, Cmd::ExportCricut, "Export for Cricut Design Space (SVG)…");
    item(ui, st, Cmd::ExportSvg, "Export SVG…");
    item(ui, st, Cmd::ExportDxf, "Export DXF…");
    ui.separator();
    item(ui, st, Cmd::CutWindow, "Send to Cutter…");
    item(ui, st, Cmd::SaveCutFile, "Save Cut File…");
    item(ui, st, Cmd::TestCut, "Test Cut");
    item(ui, st, Cmd::SaveToJob, "Save to Job");
    item(ui, st, Cmd::JobSheet, "Job Sheet…");
    item(ui, st, Cmd::PrintPage, "Print Page (Print and Cut)…");
    ui.separator();
    item(ui, st, Cmd::Options, "Options…");
    item(ui, st, Cmd::About, "About…");
    ui.separator();
    if ui.button(format!("{}  Exit", ph::SIGN_OUT)).clicked() {
        st.request(Pending::Quit);
    }
}

/// Shows the ribbon: the tab row and the panels of the current tab.
pub fn show(ui: &mut egui::Ui, st: &mut AppState) {
    st.hover_cmd = None;
    let mut settings = st.settings.clone();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let accent = ui.visuals().selection.bg_fill;
        let file = egui::Button::new(RichText::new("File").strong().color(Color32::WHITE))
            .fill(accent)
            .min_size(vec2(52.0, SMALL_H));
        let resp = ui.add(file);
        egui::Popup::menu(&resp).show(|ui| file_menu(ui, st));
        ui.add_space(6.0);
        for cmd in QUICK {
            let (icon, label, _) = cmd.meta();
            let r = icon_button(ui, icon, label, st.can(cmd));
            if tooltip(r, cmd).clicked() {
                let ctx = ui.ctx().clone();
                st.run(cmd, &ctx);
            }
        }
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
        for tab in RibbonTab::ALL {
            let active = settings.ribbon_tab == tab && !settings.ribbon_collapsed;
            let text = RichText::new(tab.label()).size(13.5);
            let text = if active { text.strong() } else { text };
            let r = ui.add(egui::Button::selectable(active, text).min_size(vec2(64.0, SMALL_H)));
            if active {
                let y = r.rect.bottom() - 1.0;
                let stroke = Stroke::new(2.0, ui.visuals().selection.stroke.color);
                ui.painter().hline(r.rect.x_range().shrink(6.0), y, stroke);
            }
            if r.double_clicked() {
                settings.ribbon_tab = tab;
                settings.ribbon_collapsed = !settings.ribbon_collapsed;
            } else if r.clicked() {
                settings.ribbon_tab = tab;
                settings.ribbon_collapsed = false;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (glyph, tip) = if settings.ribbon_collapsed {
                (ph::CARET_DOWN, "Show the ribbon")
            } else {
                (ph::CARET_UP, "Hide the ribbon (or double-click a tab)")
            };
            if icon_button(ui, glyph, "Collapse", true).on_hover_text(tip).clicked() {
                settings.ribbon_collapsed = !settings.ribbon_collapsed;
            }
            ui.label(RichText::new("GinkgoCut").strong().color(crate::app::ACCENT));
        });
    });
    if !settings.ribbon_collapsed {
        ui.add_space(2.0);
        let width = ui.available_width();
        egui::ScrollArea::horizontal()
            .id_salt("ribbon_panels")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                let tab = settings.ribbon_tab;
                let folded = folded_panels(st, tab, width);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (i, p) in tab.panels().iter().enumerate() {
                        let x0 = ui.cursor().min.x;
                        if folded[i] {
                            folded_panel(ui, st, p);
                        } else {
                            panel(ui, st, p);
                        }
                        let w = ui.cursor().min.x - x0;
                        if st.ribbon_widths.insert((tab, i, folded[i]), w) != Some(w) {
                            ui.ctx().request_repaint();
                        }
                    }
                });
            });
    }
    // Only the ribbon state from here; a command can change other settings.
    let mut new = st.settings.clone();
    new.ribbon_tab = settings.ribbon_tab;
    new.ribbon_collapsed = settings.ribbon_collapsed;
    st.set_settings(new);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cut_geom::{BBox, Path, Point};

    fn sample() -> AppState {
        let mut st = AppState::new(crate::settings::Settings::default());
        st.add_shape(
            "Rectangle",
            Path::rect(BBox::new(Point::new(10.0, 10.0), Point::new(60.0, 40.0))),
        );
        st.add_shape(
            "Rectangle",
            Path::rect(BBox::new(Point::new(40.0, 20.0), Point::new(90.0, 70.0))),
        );
        st.set_color(cut_model::Rgb(0xc8, 0x10, 0x2e));
        st.selection = st.design().objects.iter().map(|o| o.id).collect();
        st
    }

    /// Commands that open a file dialog or send to a port are left out.
    fn interactive(c: Cmd) -> bool {
        matches!(
            c,
            Cmd::Open
                | Cmd::Undo
                | Cmd::Redo
                | Cmd::Save
                | Cmd::SaveAs
                | Cmd::ImportSvg
                | Cmd::ExportSvg
                | Cmd::ExportCricut
                | Cmd::ExportDxf
                | Cmd::SaveCutFile
                | Cmd::TestCut
                | Cmd::JobSheet
                | Cmd::PrintPage
                | Cmd::TracePicture
        )
    }

    #[test]
    fn every_command_runs_and_undoes() {
        let ctx = egui::Context::default();
        for cmd in all_commands() {
            if interactive(cmd) {
                continue;
            }
            let mut st = sample();
            let before = st.design().clone();
            st.run(cmd, &ctx);
            st.clean_selection();
            while st.doc.can_undo() && st.design() != &before {
                st.doc.undo();
            }
            assert_eq!(st.design(), &before, "{cmd:?} undoes");
        }
    }

    #[test]
    fn weld_makes_one_shape() {
        let ctx = egui::Context::default();
        let mut st = sample();
        st.run(Cmd::Weld, &ctx);
        assert_eq!(st.design().objects.len(), 1);
        assert_eq!(st.selection.len(), 1);
        let b = st.selection_bbox().unwrap();
        assert!((b.width() - 80.0).abs() < 1e-6 && (b.height() - 60.0).abs() < 1e-6);
        st.run(Cmd::Undo, &ctx);
        assert_eq!(st.design().objects.len(), 2);
    }

    #[test]
    fn commands_of_a_tab_have_different_icons() {
        for tab in RibbonTab::ALL {
            let mut seen: Vec<(&str, Cmd)> = Vec::new();
            for p in tab.panels() {
                for item in p.items {
                    let cmds: Vec<Cmd> = match item {
                        Large(c) => vec![*c],
                        Small(cs) => cs.to_vec(),
                        Custom(_) => vec![],
                    };
                    for c in cmds {
                        let icon = c.meta().0;
                        if let Some((_, other)) = seen.iter().find(|(i, o)| *i == icon && *o != c) {
                            panic!("{c:?} and {other:?} on {tab:?} share an icon");
                        }
                        seen.push((icon, c));
                    }
                }
            }
        }
    }
}
