# GinkgoCutFL

**The floor program of GinkgoCut: for the computer at the vinyl cutters.**
Scan a job sheet, check the vinyl and the machine settings, cut each color,
and tell the office how it went. No design work: changes to the design are
made in GinkgoCut.

> **Status:** 0.1.0, the first version. Tested with files and the demo job
> server; not yet on the real cutters.

## First start

1. Install GinkgoCutFL on the vinyl computer
   (`GinkgoCutFL-<version>-setup.exe`, no administrator rights needed). If
   GinkgoCut is installed on the same computer, its cutters, ports,
   materials and saved cut settings are used.
2. Type your name (it goes with each status and request).
3. Type the job server folder (the same as in Uji-Bridge, for example
   `\\nas\jobs`) and click **Connect**.
4. **Settings** (gear): the port of each cutter: `COM3`, a shared printer
   set to raw data (`\\localhost\Cutter`), or a file.

## Run a part

1. **Scan the barcode** of the job sheet (Letter or 4×6 label). The scan
   field always has the focus, so the scanner just works. The same sheet
   read again within 4 seconds is one scan. Or click a part in the
   **Vinyl parts** queue at the left (the vinyl parts of approved jobs:
   problems and requests first, then rush, then by due date).
2. The part opens: customer, job, due date, quantity, material, machine,
   the instructions, and the vinyl with the design as it will be cut. The
   red dot is where the knife starts; the top edge goes into the cutter.
3. **Cutter:** the machine of the part chooses it (GinkgoCutFL learns which
   cutter runs "Vevor 56"" the first time you choose it). Set the vinyl
   width.
4. **Place:** drag the design on the vinyl, or use the arrow keys (1 mm;
   Shift: 10 mm; it moves only while the key is down), **Turn** a quarter,
   **Mirror** (heat transfer vinyl), **Copies** along the roll.
5. **Cut one color at a time:** each color has its material and its cut
   settings (force, speed, passes, blade offset, overcut; blade depth on a
   Silhouette). **Settings** changes them for this cut; **Save for this
   material** keeps them for this material on this cutter. Load the vinyl,
   then **Cut**. **Test Cut** cuts a 1 in square with a triangle.

What it cuts: the GinkgoCut design of the part (`design.gcut` in the part
folder), else the art that Uji-Bridge sent with the part (SVG, PDF, AI,
DXF, PLT, EMF, WMF). A picture (PNG, JPG) has no cut lines: open the part in
GinkgoCut to trace it.

## Status: the office sees it at once

- Big buttons: **Start** (in production), **Done**, **Problem**,
  **Request**. Problem and Request need a short note (pick one or type).
- The first cut sets the part **In production**.
- After each cut GinkgoCutFL asks **How did it cut?**: Good (next color),
  All done, Cut again, or Problem.
- Before you leave a part that is in production (scan another sheet, Close,
  or close the window) it asks **Is it done?**
- Uji-Bridge shows the status on the Parts page of the job, with the name
  of the operator.

## Request

**Request** (top right, or the big button of a part): ask the office for
something, for example "Need more red vinyl", "Need a new blade", "Which
size?". About the open part or for the machine. Uji-Bridge shows
**Requests (n)** in its top bar; the office answers there, and the answer
shows here in green ("Office: a new roll is on the shelf"). **My requests**
at the left lists your requests and their answers.

All floor programs of the suite (SumiFL, HanabiFL, ShokujoFL) get the same
Request button: it is in the shared `shop-job` crate (`requests.rs`).

## Build

```bash
cargo run -p cut-floor
```

Installer: `powershell -ExecutionPolicy Bypass -File tools/package-floor.ps1`.

Start options: `--server <folder>`, `--scan <code>` (open a part at the
start, for example `1042-01`).
