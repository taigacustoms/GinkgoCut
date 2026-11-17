# CLAUDE.md

GinkgoCut is the vinyl cutter program of a print shop suite. The plan for
the whole suite is `../../SUITE.md` (the root of the folder
`Print Shop Software Suite`).

## Rules

1. Read `../../SUITE.md` before a task. If a task conflicts with it, stop and
   ask the owner. When a suite decision changes, update `../../SUITE.md` in
   the same change.
2. Keep the engine crates (`cut-geom`, `cut-model`, `cut-formats`,
   `cut-text`, `cut-art`) free of UI dependencies. A lower crate never
   depends on a higher crate. Suite pieces (jobs, the job folder, barcodes,
   part status) go in the shared `shop-job` crate when it exists, not in
   GinkgoCut.
3. Use mm as `f64`, Y down. Steps of the cutter languages are only in
   `cut-formats/src/cutter.rs`.
4. All design changes go through `cut_model::history::Doc::edit` (or
   `edit_merged` for a drag), so each change is one undo step.
5. Engine crates use `cut_geom::math` for trig functions, so cut files are
   the same on every computer (`cut-geom/tests/determinism.rs` checks it).
6. No `unsafe` code: each crate has `#![forbid(unsafe_code)]`.
7. Add or update tests with each change. Before each commit run
   `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and
   `cargo test --workspace`. Cargo is in `%USERPROFILE%\.cargo\bin`.
8. Commit or push only when the owner asks. Commits use the repository
   identity (TAIGA, the GitHub no-reply address). Do not put personal email
   addresses in commits or files.
9. Do not publish (a release, the public README) without the owner's yes
   for that release.

## Project notes

- egui is 0.36 (`eframe::App::ui`, `egui::Panel::top/bottom`,
  `egui::Modal`, `Popup::menu`). Check the source in the cargo registry
  before you use an API from memory.
- The UI shell (ribbon, dock, docked command windows, theme) comes from
  ShokujoDX (`emb-app`). Keep the same look, so the suite feels like one
  program. Commands are on the ribbon (`ribbon.rs`); command names are in
  title case, tooltips are sentences.
- Settings are `%APPDATA%\GinkgoCut\settings.json` (`settings.rs`). Each
  new field has `#[serde(default)]`. A change that needs a migration
  increases `SETTINGS_VERSION` and adds a step to `Settings::upgrade`.
  Tests never read or write the real settings file (`cfg!(test)` guards).
- The cut job is `cut_model::job::build` (flatten, mirror, weeding, feed
  edge turn, print and cut origin, tiles, order, overcut, blade offset).
- The cutter commands are not tested on real cutters yet. When the owner
  reports a result from a real machine, record it in `README.md`.
- Version: `version` in the workspace `Cargo.toml` (the installer reads it).
  A release: `tools/package-windows.ps1` makes
  `dist/GinkgoCut-<version>-setup.exe`; tag `v<version>` in this private
  repository; upload the installer and `docs/GinkgoCut-User-Guide.pdf` to
  the public repository `taigacustoms/GinkgoCut-releases` (no source there).
- The logo is `data/icon/logo.png`; `cut-app/src/icon.rs` makes the window
  icon and `data/icon/app.ico` from it.
- Write documentation and code comments in short, simple sentences, as
  ShokujoDX does.
