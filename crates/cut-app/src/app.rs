//! The main window. The layout is the one of ShokujoDX: the ribbon, the
//! property bar, then the docked canvas and panels, with the color strip
//! and the status bar at the bottom.

use eframe::egui::{self, Color32, Key, Modifiers};
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};

use crate::ribbon::Cmd;
use crate::state::{AppState, Drag, Pending, Tool};

/// The accent color of GinkgoCut: the gold of the logo.
pub const ACCENT: Color32 = Color32::from_rgb(221, 192, 80);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Canvas,
    Properties,
    Layers,
}

pub struct GinkgoApp {
    pub state: AppState,
    dock: DockState<Tab>,
    started: bool,
    last_title: String,
}

impl GinkgoApp {
    pub fn new(cc: &eframe::CreationContext<'_>, open: Option<std::path::PathBuf>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        cc.egui_ctx.set_fonts(fonts);
        let mut dock = DockState::new(vec![Tab::Canvas]);
        let surface = dock.main_surface_mut();
        let [_, right] = surface.split_right(NodeIndex::root(), 0.78, vec![Tab::Properties]);
        surface.split_below(right, 0.5, vec![Tab::Layers]);
        let mut state = AppState::new(crate::settings::load());
        if let Some(p) = open {
            state.open_any(&p);
        }
        GinkgoApp {
            state,
            dock,
            started: false,
            last_title: String::new(),
        }
    }
}

fn apply_theme(ctx: &egui::Context, st: &AppState) {
    let want = if st.settings.dark_mode {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    };
    if ctx.options(|o| o.theme_preference) != want {
        ctx.set_theme(want);
    }
    let id = egui::Id::new("ginkgo_visuals");
    if ctx.data(|d| d.get_temp::<bool>(id)).is_none() {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let mut v = theme.default_visuals();
            // The gold of the logo: darker for the dark theme, lighter for
            // the light one.
            v.selection.bg_fill = if theme == egui::Theme::Dark {
                Color32::from_rgb(140, 118, 34)
            } else {
                Color32::from_rgb(240, 224, 160)
            };
            v.selection.stroke.color = if theme == egui::Theme::Dark {
                Color32::from_rgb(236, 214, 128)
            } else {
                Color32::from_rgb(110, 88, 10)
            };
            ctx.set_visuals_of(theme, v);
        }
        ctx.data_mut(|d| d.insert_temp(id, true));
    }
    let scale = st.settings.text_scale.clamp(0.5, 3.0);
    if (ctx.zoom_factor() - scale).abs() > 1e-4 {
        ctx.set_zoom_factor(scale);
    }
}

/// The keys of the program (not while a text field has the focus).
fn shortcuts(ctx: &egui::Context, st: &mut AppState) {
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    let cmd_keys: &[(Modifiers, Key, Cmd)] = &[
        (Modifiers::COMMAND, Key::N, Cmd::New),
        (Modifiers::COMMAND, Key::O, Cmd::Open),
        (Modifiers::COMMAND, Key::S, Cmd::Save),
        (Modifiers::COMMAND, Key::Z, Cmd::Undo),
        (Modifiers::COMMAND, Key::Y, Cmd::Redo),
        (Modifiers::COMMAND, Key::I, Cmd::ImportSvg),
        (Modifiers::COMMAND, Key::X, Cmd::Cut),
        (Modifiers::COMMAND, Key::C, Cmd::Copy),
        (Modifiers::COMMAND, Key::V, Cmd::Paste),
        (Modifiers::COMMAND, Key::D, Cmd::Duplicate),
        (Modifiers::COMMAND, Key::A, Cmd::SelectAll),
        (Modifiers::COMMAND, Key::W, Cmd::Weld),
        (Modifiers::COMMAND, Key::L, Cmd::Combine),
        (Modifiers::COMMAND, Key::K, Cmd::BreakApart),
        (Modifiers::COMMAND, Key::P, Cmd::CutWindow),
        (Modifiers::NONE, Key::Delete, Cmd::Delete),
        (Modifiers::NONE, Key::F4, Cmd::ZoomFit),
        (Modifiers::NONE, Key::F1, Cmd::Help),
        (Modifiers::NONE, Key::Plus, Cmd::ZoomIn),
        (Modifiers::NONE, Key::Equals, Cmd::ZoomIn),
        (Modifiers::NONE, Key::Minus, Cmd::ZoomOut),
        (Modifiers::NONE, Key::V, Cmd::Tool(Tool::Select)),
        (Modifiers::NONE, Key::R, Cmd::Tool(Tool::Rect)),
        (Modifiers::NONE, Key::E, Cmd::Tool(Tool::Ellipse)),
        (Modifiers::NONE, Key::P, Cmd::Tool(Tool::Pen)),
        (Modifiers::NONE, Key::T, Cmd::Tool(Tool::Text)),
        (Modifiers::NONE, Key::H, Cmd::Tool(Tool::Pan)),
        (Modifiers::NONE, Key::N, Cmd::Tool(Tool::Reshape)),
    ];
    let mut run = None;
    if st.tool == Tool::Reshape
        && !st.nodes.is_empty()
        && ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace)
        })
    {
        crate::reshape::delete_selected(st);
        return;
    }
    ctx.input_mut(|i| {
        for (m, k, c) in cmd_keys {
            if i.consume_key(*m, *k) {
                run = Some(*c);
                break;
            }
        }
    });
    // Ctrl+Shift+Z is redo too.
    if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)) {
        run = Some(Cmd::Redo);
    }
    if let Some(c) = run {
        if c == Cmd::Delete && st.tool == Tool::Reshape && !st.nodes.is_empty() {
            crate::reshape::delete_selected(st);
        } else {
            st.run(c, ctx);
        }
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        if !st.pen.is_empty() {
            st.pen.clear();
        } else if st.tool != Tool::Select {
            st.tool = Tool::Select;
        } else {
            st.selection.clear();
        }
        st.drag = Drag::None;
    }
    // Arrows move the selection 1 mm (Shift: 10 mm).
    let (dx, dy, big) = ctx.input(|i| {
        let mut d = (0.0, 0.0);
        if i.key_pressed(Key::ArrowLeft) {
            d.0 -= 1.0;
        }
        if i.key_pressed(Key::ArrowRight) {
            d.0 += 1.0;
        }
        if i.key_pressed(Key::ArrowUp) {
            d.1 -= 1.0;
        }
        if i.key_pressed(Key::ArrowDown) {
            d.1 += 1.0;
        }
        (d.0, d.1, i.modifiers.shift)
    });
    if (dx != 0.0 || dy != 0.0) && !st.movable().is_empty() {
        let k = if big { 10.0 } else { 1.0 };
        st.move_selection("Nudge", cut_geom::Point::new(dx * k, dy * k));
    }
}

impl TabViewer for AppState {
    type Tab = Tab;

    fn title(&mut self, tab: &mut Tab) -> egui::WidgetText {
        match tab {
            Tab::Canvas => "Design",
            Tab::Properties => "Properties",
            Tab::Layers => "Layers",
        }
        .into()
    }

    fn id(&mut self, tab: &mut Tab) -> egui::Id {
        egui::Id::new(("tab", *tab))
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Tab) {
        match tab {
            Tab::Canvas => crate::canvas::show(ui, self),
            Tab::Properties => crate::panels::properties(ui, self),
            Tab::Layers => crate::panels::layers(ui, self),
        }
    }

    fn is_closeable(&self, tab: &Tab) -> bool {
        *tab != Tab::Canvas
    }

    fn on_close(&mut self, tab: &mut Tab) -> egui_dock::widgets::tab_viewer::OnCloseResponse {
        let mut s = self.settings.clone();
        match tab {
            Tab::Properties => s.show_properties = false,
            Tab::Layers => s.show_layers = false,
            Tab::Canvas => {}
        }
        self.set_settings(s);
        egui_dock::widgets::tab_viewer::OnCloseResponse::Close
    }

    fn clear_background(&self, tab: &Tab) -> bool {
        *tab != Tab::Canvas
    }
}

/// Opens or closes the panel tabs to match the settings.
fn sync_panels(dock: &mut DockState<Tab>, st: &AppState) {
    for (tab, want) in [
        (Tab::Properties, st.settings.show_properties),
        (Tab::Layers, st.settings.show_layers),
    ] {
        match (want, dock.find_tab(&tab)) {
            (true, None) => {
                // Next to the other panel, else right of the canvas.
                let other = if tab == Tab::Properties {
                    Tab::Layers
                } else {
                    Tab::Properties
                };
                if let Some(p) = dock.find_tab(&other) {
                    dock[p.surface][p.node].append_tab(tab);
                } else if let Some(p) = dock.find_tab(&Tab::Canvas) {
                    dock[p.surface].split_right(p.node, 0.78, vec![tab]);
                }
            }
            (false, Some(p)) => {
                dock.remove_tab(p);
            }
            _ => {}
        }
    }
}

impl eframe::App for GinkgoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        apply_theme(&ctx, &self.state);
        if !self.started {
            self.started = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.state.close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.state.request(Pending::Quit);
        }
        if self.state.close_now {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let title = self.state.window_title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        shortcuts(&ctx, &mut self.state);
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            let p = f.path().to_path_buf();
            if !p.as_os_str().is_empty() {
                self.state.open_any(&p);
            }
        }
        // The font list arrives from its thread.
        if self.state.font_list().is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        let st = &mut self.state;
        egui::Panel::top("ribbon").show(ui, |ui| crate::ribbon::show(ui, st));
        egui::Panel::top("property_bar").show(ui, |ui| crate::panels::property_bar(ui, st));
        egui::Panel::bottom("status").show(ui, |ui| crate::panels::status_bar(ui, st));
        egui::Panel::bottom("colors").show(ui, |ui| crate::panels::color_strip(ui, st));
        crate::windows::all(&ctx, st);
        sync_panels(&mut self.dock, st);
        egui::CentralPanel::no_frame().show(ui, |ui| {
            DockArea::new(&mut self.dock)
                .style(Style::from_egui(ui.style().as_ref()))
                .show_leaf_close_all_buttons(false)
                .show_leaf_collapse_buttons(false)
                .show_inside(ui, st);
        });
    }
}
