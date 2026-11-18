//! GinkgoCutFL: the floor program of GinkgoCut, for the computer at the
//! vinyl cutters. Scan the barcode of a job sheet, check the vinyl and the
//! machine settings, cut each color, and mark the part done (or a problem,
//! or a request to the office). No design work: that is GinkgoCut.
#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod part;
mod settings;
mod ui;

use eframe::egui;

const USAGE: &str = "Use: GinkgoCutFL [--server <folder>] [--scan <code>]

  --server <folder>  use this job server folder
  --scan <code>      open this part at the start (for example 1042-01)
  --version          write the version and stop
  --help             write this text and stop";

struct Fl {
    app: app::FlApp,
    start_scan: Option<String>,
}

impl eframe::App for Fl {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ui::apply_theme(&ctx, self.app.settings.dark_mode, self.app.settings.text_scale);
        if let Some(code) = self.start_scan.take() {
            self.app.scan(&code);
        }
        self.app.tick(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.app.can_quit() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if self.app.quit {
            self.app.quit = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let title = match &self.app.open {
            Some(o) => format!("{} · {} — GinkgoCutFL", o.loaded.code(), o.loaded.customer),
            None => format!("GinkgoCutFL {}", env!("CARGO_PKG_VERSION")),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        ui::show(ui, &mut self.app);
        ui::modals(&ctx, &mut self.app);
        ui::settings_window(&ctx, &mut self.app);
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("GinkgoCutFL {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let server = arg("--server").map(std::path::PathBuf::from);
    let start_scan = arg("--scan");
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("GinkgoCutFL {}", env!("CARGO_PKG_VERSION")))
        .with_app_id("ginkgocutfl")
        .with_inner_size([1366.0, 860.0])
        .with_min_inner_size([1000.0, 620.0])
        .with_icon(ui::window_icon());
    let options = eframe::NativeOptions {
        viewport,
        wgpu_options: graphics(),
        ..Default::default()
    };
    eframe::run_native(
        "GinkgoCutFL",
        options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
            cc.egui_ctx.set_fonts(fonts);
            let app = app::FlApp::new(settings::load(), server);
            Ok(Box::new(Fl { app, start_scan }))
        }),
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
