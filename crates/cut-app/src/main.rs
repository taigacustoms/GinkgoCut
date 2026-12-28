//! GinkgoCut: vinyl cutting for print shops. The engine crates make the
//! cut paths and the cutter files; this crate has the ribbon, the canvas,
//! the panels and the windows.
#![forbid(unsafe_code)]
// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod a11y;
mod actions;
mod app;
mod canvas;
mod cutwin;
mod dock;
mod fontview;
mod icon;
mod jobsheet;
mod materials_ui;
mod names;
mod panels;
mod part;
mod printcut;
mod quote_ui;
mod reshape;
mod ribbon;
mod settings;
mod state;
mod trace;
mod windows;

use eframe::egui;

const USAGE: &str = "Use: GinkgoCut [<file>]

  <file>     open a GinkgoCut design (.gcut), import artwork (SVG, PDF,
             AI, DXF, PLT, EMF, WMF), trace a picture (PNG, JPG…), or open
             a part of a job from Uji-Bridge (its part.json or its folder)
  --version  write the version and stop
  --help     write this text and stop";

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("GinkgoCut {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    // For the packages: the icon file of the program.
    if args.first().map(String::as_str) == Some("--write-icon") {
        let out = args.get(1).map_or("app.ico", String::as_str);
        if let Err(e) = std::fs::write(out, icon::ico()) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let open = args.iter().find(|a| !a.starts_with("--")).map(std::path::PathBuf::from);
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("GinkgoCut {}", env!("CARGO_PKG_VERSION")))
        .with_app_id("ginkgocut")
        .with_inner_size([1366.0, 820.0])
        .with_min_inner_size([900.0, 560.0])
        .with_icon(icon::window_icon());
    let options = eframe::NativeOptions {
        viewport,
        wgpu_options: graphics(),
        ..Default::default()
    };
    eframe::run_native(
        "GinkgoCut",
        options,
        Box::new(|cc| Ok(Box::new(app::GinkgoApp::new(cc, open)))),
    )
}

/// The graphics setup. On Windows the window draws with DirectX 12 (OpenGL
/// if DirectX 12 fails), not Vulkan: some Intel Vulkan drivers crash at the
/// start. The environment variable `WGPU_BACKEND` (for example `vulkan`)
/// still chooses another one.
fn graphics() -> eframe::WgpuConfiguration {
    #[allow(unused_mut)]
    let mut config = eframe::WgpuConfiguration::default();
    #[cfg(windows)]
    if std::env::var_os("WGPU_BACKEND").is_none()
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup
    {
        setup.instance_descriptor.backends = eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::GL;
    }
    config
}
