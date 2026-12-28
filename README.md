# GinkgoCut

**Vinyl cutting for print shops.** Part of the same suite as
[ShokujoDX](https://github.com/K1ngNatsu/ShokujoDX) (embroidery), with the same
window: a ribbon with tabs, a property bar, a docked canvas with Properties and
Layers panels, command windows that dock at the canvas corners, a color strip
and a status bar.

The plan for the whole suite (job program, floor programs, shop server,
barcodes) is `SUITE.md` at the root of the suite folder (two folders up).

> **Status:** 0.3.0. The cutter commands follow the
> public descriptions of each language but have **not been tried on real
> cutters yet**. Run a Test Cut on scrap vinyl before the first real job on each
> machine.

**GinkgoCutFL**, the floor program for the computer at the cutters, is the
crate `crates/cut-floor` (its own README): scan a job sheet, set the
machine, cut each color, and report Done, Problem or a Request to
Uji-Bridge.

## Parts from Uji-Bridge

**Send to GinkgoCut** in Uji-Bridge opens GinkgoCut with the part: its
saved design, or a new design with all its art and the job details (Job
Info). The title shows the part, for example "Part 1042-01". Make the
layout, then **Save to Job** (Job tab, or the File menu): the design
(`design.gcut`), the job sheet on Letter with the barcode (`sheet.pdf`) and
a 4 × 6 label for the thermal printer (`sheet-4x6.pdf`) go into the part
folder on the job server. Uji-Bridge shows them on the part (Nest Sheet,
4×6 Label); GinkgoCutFL opens the part when its barcode is scanned.

GinkgoCut can also open a part by hand: open its `part.json`, or its
`design.gcut`.

## Features

**Design**
- Rectangles, rounded rectangles, ellipses, polygons, stars and a pen tool.
- Reshape tool (node editing): drag nodes and curve handles, add nodes,
  delete nodes, line to curve and back.
- Lettering with any TrueType/OpenType font on the computer: letter height
  (cap height, as sign makers measure), spacing, line spacing, alignment,
  weld for script fonts, and text on an arc (up or down, for badges).
- Import artwork: SVG, PDF, AI (PDF-based), DXF, PLT/HPGL, EMF, WMF. Fills
  become vinyl shapes with their holes; strokes become their outlines; loose
  CAD lines are joined into closed shapes.
- Trace Picture: a logo (PNG, JPG, BMP, GIF, TIFF) to vinyl shapes, one for
  each color, with the colors snapped to the vinyl palette.
- Simplify with an amount slider and a live preview of the result.
- Weld, subtract, intersect, exclude, combine, break apart, and contour
  (offset outlines for shadows, backing layers and print-and-cut lines).
- Flip, rotate, align, order, lock, nest (pack on the media to save vinyl),
  step and repeat.
- Names and Numbers (Media Layout): team shirts from one design. Select the
  design of one shirt with a text `NAME` and a text `00` (or `#`), paste the
  list (one player a line: name, number, size; commas or tabs, so a
  spreadsheet column works), then Make Shirts: one copy a player with the
  name and number, in rows on the vinyl. One Undo takes it back.
- Updates: a newer GinkgoCut in the installers folder of the job server
  shows a gold bar with Update now.
- Rulers, guides (drag from a ruler) and snapping to guides and to other
  objects (hold Alt to move freely).
- Arrow keys move the selection 1 mm (Shift: 10 mm) only while the key is
  down: it stops at once when the key is up. One hold is one Undo step.

**Materials**
- A vinyl library: Oracal 651, 631, 751, 951, 8300; Siser EasyWeed,
  EasyWeed Stretch, EasyWeed Extra, Glitter, Holographic, StripFlock Pro,
  Brick 600, EasyPSV; generic adhesive and HTV. Each has recommended
  starting settings for Roland/HPGL (grams), Graphtec and Silhouette
  cutters, heat press settings for HTV and a price per square foot.
- Save your own settings for a material on a machine; they replace the
  library values on that machine. HTV turns on the mirror by itself.
- A material for the design, and another one for any color.

**Shop**
- Job sheet (PDF): your own fields (Job #, Customer, add more), the layout
  with numbered decals, the decal list with sizes and quantities, and for
  each color the vinyl, the cutter, force, speed, blade, offset, passes,
  mirror, weeding and press settings, so an operator can run the job.
- Quotes: vinyl and transfer tape by area, cut and weeding time at the shop
  rate, setup, markup, minimum charge, price for each piece.
- Print and cut: registration marks round the art, a print PDF at real
  size, and a cut that starts at the corner of the square mark.

**Cut**
- One color at a time: Send to Cutter lists each vinyl color with a time
  estimate, a Send button and a Save button.
- Inside-first order (letter counters before letters), shortest moves,
  nearest start point, overcut, drag-knife blade offset compensation, passes.
- Weed boxes and weed lines (cut in the gaps between letters).
- Mirror for heat transfer vinyl.
- Tiles (panels) with overlap for designs larger than the cutter.
- Cut preview: order, direction, knife-up moves, weed lines and tiles.
- Test cut: a 1 in square with a right triangle that shows the orientation.

**Cutters**

| Cutter | How |
| --- | --- |
| Generic HPGL (USCutter, Vevor, Redsail…) | HPGL to a COM port, a Windows printer by name, a shared printer or a file |
| Roland CAMM-1 (GS-24, GX, BN) | CAMM-GL III mode 2 |
| Graphtec CE / FC | GP-GL |
| Silhouette Cameo / Portrait | GP-GL dialect (shared printer or file) |
| Cricut | No open protocol: **Export for Cricut** makes an SVG for Design Space (one layer per color) |

Ports: `COM3` (USB-serial); the **name of a Windows printer** (choose it
with **Printer** next to the port): the commands go to its print queue as
a RAW job; `\\localhost\Cutter` (a shared printer); or a file name.

A USB cutter that Windows shows as **"USB Printing Support"** has no COM
port. Add a printer for it: Settings → Printers & scanners → Add device →
add manually → a local printer → use the existing port `USB00x` ("Virtual
printer port for USB") → driver **Generic / Text Only** → name it, for
example `Cutter`. Then choose `Cutter` as the port. Do not print a test
page to it.

**Real cutters (results from the shop):**

| Cutter | Connection | Result |
| --- | --- | --- |
| Vevor SK-1350A (56", Generic HPGL) | USB, "USB Printing Support" (chip WCH CH554, `VID_0483&PID_5750`); the printer `Cutter` ("Generic / Text Only") | 2026-11-19: Test Cut from GinkgoCutFL 0.1.5 measures 1 in; a design from GinkgoCut cut well. A fresh Windows PC needed a **USB 2.0 hub** ("Device Descriptor Request Failed" without it). |
| Silhouette Portrait, Cameo 4 | — | not tested yet |

## Build and run

Needs Rust 1.95 or later (the MSVC toolchain on Windows). GinkgoCutFL
(`cut-floor`) also needs the suite's shared crate at
`../../Shared/shop-job` (repository `taigacustoms/shop-job`;
`tools\sync-all.ps1` of the suite puts it there).

```bash
cargo run --release -p cut-app
cargo run --release -p cut-floor
```

The GinkgoCutFL installer: `tools/package-floor.ps1` makes
`dist/GinkgoCutFL-<version>-setup.exe`.

Tests: `cargo test --workspace`. Lints: `cargo clippy --workspace --all-targets`.

Windows installer (needs Inno Setup 6 or 7):

```bash
powershell -ExecutionPolicy Bypass -File tools/package-windows.ps1
```

It makes `dist/GinkgoCut-<version>-setup.exe`: a Start menu entry, the
`.gcut` file type, and "Open with" for SVG, DXF, PLT and AI files.

## Layout

| Crate | What |
| --- | --- |
| `cut-geom` | 2D geometry: paths, flattening, boolean operations, offsets (from ShokujoDX `emb-geom`) |
| `cut-model` | The design, undo history, shaping, the cut job (order, overcut, blade offset, weeding, tiles, print and cut), the vinyl library and quotes |
| `cut-formats` | Import (SVG, PDF/AI, DXF, PLT, EMF, WMF; PDF/EMF/WMF readers from ShokujoDX), SVG/DXF export, a PDF writer, the cutter languages and profiles |
| `cut-text` | Font outlines for lettering, text on an arc |
| `cut-art` | Picture trace: color reduction and auto-trace (from ShokujoDX `emb-art`) |
| `cut-app` | The egui program (the ribbon, dock and window layout come from ShokujoDX `emb-app`) |
| `cut-floor` | GinkgoCutFL, the floor program (uses the suite's `shop-job` crate from `../../Shared/shop-job`) |

Engine crates use `cut_geom::math` for trig functions (a test checks it), so
cut files are the same on every system.

## License

GPL-3.0-or-later, as ShokujoDX, whose code it reuses.
