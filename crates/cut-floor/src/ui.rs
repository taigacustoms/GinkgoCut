//! The screen of GinkgoCutFL: made for the machine, not for design.
//!
//! - Top: the scan field (the barcode scanner types into it), the operator,
//!   the job server.
//! - Left: the queue of the vinyl parts.
//! - Middle: the open part, its status buttons, and the vinyl with the
//!   design as it will be cut (drag it to move it).
//! - Right: the cutter, then each color with its material, its settings
//!   and a big Cut button.

use cut_model::Rgb;
use cut_model::job::{self, JobOptions};
use eframe::egui::{self, Color32, RichText, Stroke};
use egui_phosphor::regular as ph;
use shop_job::PartState;

use crate::app::{FlApp, Modal, Then};
use crate::settings::{self, family};

pub const GOLD: Color32 = Color32::from_rgb(225, 195, 81);
const OK: Color32 = Color32::from_rgb(76, 175, 80);
const BLUE: Color32 = Color32::from_rgb(82, 150, 242);
const RED: Color32 = Color32::from_rgb(226, 72, 72);
const ORANGE: Color32 = Color32::from_rgb(240, 150, 40);

pub fn state_color(s: PartState) -> Color32 {
    match s {
        PartState::Waiting => Color32::from_rgb(150, 150, 160),
        PartState::InProduction => BLUE,
        PartState::Done => OK,
        PartState::Problem => RED,
        PartState::Request => ORANGE,
    }
}

fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

fn inch(mm: f64) -> String {
    format!("{:.2} in", mm / 25.4)
}

/// The floor icon (charcoal leaf on a gold tile), built into the program.
pub const ICON_PNG: &[u8] = include_bytes!("../../../data/icon/floor.png");

fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let id = egui::Id::new("fl_logo");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let img = image::load_from_memory(ICON_PNG)
        .map(|i| i.thumbnail(128, 128).into_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let t = ctx.load_texture("fl_logo", ci, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

pub fn window_icon() -> egui::IconData {
    let img = image::load_from_memory(ICON_PNG)
        .map(|i| i.thumbnail(64, 64).into_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    egui::IconData {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    }
}

pub fn apply_theme(ctx: &egui::Context, dark: bool, scale: f32) {
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.selection.bg_fill = GOLD.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, GOLD);
    v.hyperlink_color = GOLD;
    ctx.set_visuals(v);
    ctx.set_zoom_factor(scale.clamp(0.75, 2.0));
}

fn chip(ui: &mut egui::Ui, text: &str, c: Color32, big: bool) {
    let t = RichText::new(text).color(Color32::WHITE).strong();
    let t = if big { t.size(18.0) } else { t };
    egui::Frame::new()
        .fill(c)
        .corner_radius(10.0)
        .inner_margin(if big {
            egui::Margin::symmetric(12, 4)
        } else {
            egui::Margin::symmetric(6, 1)
        })
        .show(ui, |ui| ui.label(t));
}

/// A big button with an icon, a color and a hint.
fn big_button(ui: &mut egui::Ui, icon: &str, text: &str, c: Color32, hint: &str) -> bool {
    ui.add_sized(
        [150.0, 46.0],
        egui::Button::new(
            RichText::new(format!("{icon}  {text}"))
                .size(18.0)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(c.gamma_multiply(0.85)),
    )
    .on_hover_text(hint)
    .clicked()
}

pub fn show(ui: &mut egui::Ui, app: &mut FlApp) {
    if let Some(u) = app.update.update.clone() {
        egui::Panel::top("update_bar")
            .frame(
                egui::Frame::NONE
                    .fill(GOLD)
                    .inner_margin(egui::Margin::symmetric(10, 8)),
            )
            .show(ui, |ui| {
                let dark = Color32::from_rgb(43, 42, 51);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  GinkgoCutFL {} is on the job server (this computer has {}).",
                            ph::ARROW_CIRCLE_UP,
                            u.version,
                            env!("CARGO_PKG_VERSION")
                        ))
                        .size(16.0)
                        .color(dark)
                        .strong(),
                    );
                    if ui.button(RichText::new("Update now").size(16.0).strong()).clicked() {
                        app.start_update();
                    }
                    if ui.button(RichText::new("Later").size(16.0)).clicked() {
                        app.update.later();
                    }
                });
            });
    }
    egui::Panel::top("top").show(ui, |ui| top_bar(ui, app));
    egui::Panel::bottom("status").show(ui, |ui| status_bar(ui, app));
    if app.server.is_none() {
        egui::CentralPanel::default_margins().show(ui, |ui| setup(ui, app));
        return;
    }
    egui::Panel::left("queue")
        .resizable(true)
        .default_size(330.0)
        .min_size(240.0)
        .show(ui, |ui| queue(ui, app));
    if app.open.is_some() {
        egui::Panel::right("cut")
            .resizable(true)
            .default_size(380.0)
            .min_size(320.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| cut_panel(ui, app));
            });
    }
    egui::CentralPanel::default_margins().show(ui, |ui| middle(ui, app));
}

fn top_bar(ui: &mut egui::Ui, app: &mut FlApp) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let logo = logo(ui.ctx());
        ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(34.0, 34.0)));
        ui.label(RichText::new("GinkgoCutFL").size(22.0).strong().color(GOLD));
        ui.add_space(18.0);
        let r = ui.add(
            egui::TextEdit::singleline(&mut app.scan_text)
                .hint_text(format!("{}  Scan a sheet, or type 1042-01 and Enter", ph::BARCODE))
                .font(egui::TextStyle::Heading)
                .desired_width(360.0),
        );
        // Enter (the scanner sends it after the code) takes the focus away.
        // Check it before the focus comes back below: after that, egui no
        // longer sees that the field lost the focus.
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            let t = std::mem::take(&mut app.scan_text);
            app.scan(&t);
        }
        // The scanner types into this field: it has the focus when no other
        // field has it.
        let other_focus = ui.ctx().memory(|m| m.focused()).is_some_and(|id| id != r.id);
        if !other_focus && app.modal.is_none() {
            r.request_focus();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(RichText::new(ph::GEAR).size(18.0))
                .on_hover_text("Settings")
                .clicked()
            {
                app.show_settings = !app.show_settings;
            }
            let op = if app.settings.operator.trim().is_empty() {
                "Who is working?".to_string()
            } else {
                app.settings.operator.clone()
            };
            if ui
                .button(format!("{}  {op}", ph::USER))
                .on_hover_text("The operator: the name goes with each status and request.")
                .clicked()
            {
                app.modal = Some(Modal::Operator {
                    name: app.settings.operator.clone(),
                });
            }
            if ui
                .button(RichText::new(format!("{}  Request", ph::HAND)).color(ORANGE).strong())
                .on_hover_text("Ask the office for something: more vinyl, a new blade, an answer…")
                .clicked()
            {
                app.modal = Some(Modal::Note {
                    state: PartState::Request,
                    part: app.open.is_some(),
                    text: String::new(),
                    focus: true,
                });
            }
        });
    });
    ui.add_space(4.0);
}

fn status_bar(ui: &mut egui::Ui, app: &mut FlApp) {
    ui.horizontal(|ui| {
        if let Some(m) = &app.message {
            let (icon, c) = if m.error {
                (ph::WARNING, RED)
            } else {
                (ph::CHECK_CIRCLE, ui.visuals().text_color())
            };
            ui.label(RichText::new(format!("{icon}  {}", m.text)).color(c));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(s) = &app.server {
                ui.label(RichText::new(format!("{}  {}", ph::HARD_DRIVES, s.root().display())).weak());
            }
            let c = app.settings.cutter();
            ui.label(
                RichText::new(format!(
                    "{}  {} · {}",
                    ph::SCISSORS,
                    c.name,
                    if c.port.is_empty() { "no port" } else { &c.port }
                ))
                .weak(),
            );
        });
    });
}

fn setup(ui: &mut egui::Ui, app: &mut FlApp) {
    ui.add_space(60.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(ph::HARD_DRIVES).size(48.0).color(GOLD));
        ui.heading("Where is the job server?");
        ui.label("The same folder as in Uji-Bridge, for example \\\\nas\\jobs.");
        ui.add_space(8.0);
        ui.add(egui::TextEdit::singleline(&mut app.server_text).desired_width(420.0));
        if ui.button(RichText::new("Connect").strong()).clicked() {
            let p = std::path::PathBuf::from(app.server_text.trim());
            app.connect(&p);
        }
    });
}

fn queue(ui: &mut egui::Ui, app: &mut FlApp) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{}  Vinyl parts", ph::LIST_CHECKS))
                .strong()
                .size(16.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.checkbox(&mut app.show_queue_done, "Done");
        });
    });
    ui.separator();
    let today = chrono::Local::now().date_naive();
    let open_code = app.open.as_ref().map(|o| (o.loaded.job.number, o.loaded.part.number));
    let mut open = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let items: Vec<_> = app
            .queue
            .iter()
            .filter(|q| app.show_queue_done || q.state != PartState::Done)
            .cloned()
            .collect();
        if items.is_empty() {
            ui.label(RichText::new("No vinyl parts are waiting. Parts of approved jobs show here.").weak());
        }
        for q in items {
            let sel = open_code == Some((q.job, q.part));
            let fill = if sel {
                ui.visuals().widgets.active.weak_bg_fill
            } else {
                Color32::TRANSPARENT
            };
            let r = egui::Frame::new()
                .fill(fill)
                .corner_radius(6.0)
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(shop_job::text::barcode_text(q.job, q.part))
                                .strong()
                                .size(16.0),
                        );
                        if q.rush {
                            ui.label(RichText::new(format!("{} RUSH", ph::LIGHTNING)).color(RED).strong());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            chip(ui, q.state.name(), state_color(q.state), false);
                        });
                    });
                    ui.label(&q.customer);
                    let mut line = q.description.clone();
                    if line.is_empty() {
                        line = q.title.clone();
                    }
                    ui.label(RichText::new(line).small().weak());
                    ui.horizontal(|ui| {
                        if !q.machine.is_empty() {
                            ui.label(RichText::new(format!("{}  {}", ph::SCISSORS, q.machine)).small().weak());
                        }
                        if let Some(d) = q.due {
                            let late = d < today;
                            let t = RichText::new(format!("{}  {}", ph::CALENDAR, d.format("%a %b %-d"))).small();
                            ui.label(if late { t.color(RED) } else { t.weak() });
                        }
                    });
                    if q.state.needs_attention() && !q.note.is_empty() {
                        ui.label(RichText::new(&q.note).small().color(state_color(q.state)));
                    }
                });
            let resp = ui.interact(
                r.response.rect,
                ui.id().with(("q", q.job, q.part)),
                egui::Sense::click(),
            );
            if resp.hovered() && !sel {
                ui.painter()
                    .rect_stroke(r.response.rect, 6.0, Stroke::new(1.0, GOLD), egui::StrokeKind::Inside);
            }
            if resp.clicked() {
                open = Some((q.job, q.part));
            }
            ui.add_space(2.0);
        }
        if !app.my_requests.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new(format!("{}  My requests", ph::HAND)).strong());
            ui.separator();
            for r in &app.my_requests {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let about = r.about();
                    let head = if about.is_empty() { r.machine.clone() } else { about };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(head).small().strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if r.is_open() {
                                chip(ui, "Waiting", ORANGE, false);
                            } else {
                                chip(ui, "Answered", OK, false);
                            }
                        });
                    });
                    ui.label(&r.note);
                    if !r.is_open() {
                        let a = if r.answer.is_empty() {
                            "Done.".to_string()
                        } else {
                            r.answer.clone()
                        };
                        ui.label(RichText::new(format!("{}  {a} ({})", ph::CHAT_CIRCLE_TEXT, r.done_by)).color(OK));
                    }
                });
            }
        }
    });
    if let Some((j, p)) = open
        && open_code != Some((j, p))
    {
        app.leave_then(Then::Open(j, p));
    }
}

fn middle(ui: &mut egui::Ui, app: &mut FlApp) {
    let Some(o) = &app.open else {
        ui.add_space(80.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(ph::BARCODE).size(80.0).color(GOLD));
            ui.label(RichText::new("Scan the barcode of a job sheet").size(26.0).strong());
            ui.label(RichText::new("or click a part at the left.").size(16.0).weak());
            ui.add_space(20.0);
            if ui
                .button(format!("{}  Test Cut", ph::TEST_TUBE))
                .on_hover_text("A 1 in square with a triangle at the knife origin")
                .clicked()
            {
                app.test_cut(None);
            }
        });
        return;
    };
    let l = &o.loaded;
    let today = chrono::Local::now().date_naive();
    let code = l.code();
    let state = o.status.state;
    let mut set: Option<PartState> = None;
    let mut close = false;

    // The part.
    ui.horizontal(|ui| {
        ui.label(RichText::new(&code).size(30.0).strong());
        chip(ui, state.name(), state_color(state), true);
        if l.job.rush {
            ui.label(
                RichText::new(format!("{} RUSH", ph::LIGHTNING))
                    .size(20.0)
                    .strong()
                    .color(RED),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(format!("{}  Close", ph::X))
                .on_hover_text("Close the part (scan the next one).")
                .clicked()
            {
                close = true;
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&l.customer).size(17.0).strong());
        ui.label(RichText::new(format!("·  {}", l.job.title)).size(16.0));
        if let Some(d) = l.job.due {
            let t = RichText::new(format!("·  due {}", d.format("%a %b %-d"))).size(16.0);
            ui.label(if d < today { t.color(RED).strong() } else { t });
        }
    });
    let p = &l.part;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{}  {}", ph::HASH, p.quantity)).strong())
            .on_hover_text("Quantity");
        if !p.material.is_empty() {
            ui.label(format!("{}  {}", ph::STACK, p.material));
        }
        if !p.machine.is_empty() {
            ui.label(format!("{}  {}", ph::SCISSORS, p.machine));
        }
        if !p.description.is_empty() {
            ui.label(RichText::new(&p.description).italics());
        }
    });
    let notes: Vec<&str> = [p.notes.as_str(), l.job.notes.as_str()]
        .into_iter()
        .filter(|t| !t.trim().is_empty())
        .collect();
    if !notes.is_empty() {
        egui::Frame::new()
            .fill(GOLD.gamma_multiply(0.12))
            .corner_radius(6.0)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for n in notes {
                    ui.label(RichText::new(n).size(15.0));
                }
            });
    }
    if state.needs_attention() && !o.status.note.is_empty() {
        ui.label(
            RichText::new(format!("{}  {}: {}", ph::WARNING, state.name(), o.status.note))
                .color(state_color(state))
                .strong(),
        );
    }
    for r in o.requests.iter().filter(|r| !r.is_open()).take(2) {
        egui::Frame::new()
            .fill(OK.gamma_multiply(0.18))
            .corner_radius(6.0)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let a = if r.answer.is_empty() {
                    "Done.".to_string()
                } else {
                    r.answer.clone()
                };
                ui.label(
                    RichText::new(format!("{}  Office ({}): {a}", ph::CHAT_CIRCLE_TEXT, r.done_by))
                        .size(15.0)
                        .strong(),
                );
                ui.label(RichText::new(format!("Your request: {}", r.note)).small().weak());
            });
    }

    // The status buttons.
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        if big_button(
            ui,
            ph::PLAY,
            "Start",
            BLUE,
            "I am working on this part (In production).",
        ) {
            set = Some(PartState::InProduction);
        }
        if big_button(ui, ph::CHECK_FAT, "Done", OK, "The part is cut and weeded.") {
            set = Some(PartState::Done);
        }
        if big_button(ui, ph::WARNING, "Problem", RED, "Something is wrong: say what.") {
            set = Some(PartState::Problem);
        }
        if big_button(
            ui,
            ph::HAND,
            "Request",
            ORANGE,
            "Ask the office for something to go on: say what.",
        ) {
            set = Some(PartState::Request);
        }
    });
    let material = l.part.material.trim().to_string();
    let mut low = false;
    if !material.is_empty()
        && ui
            .button(RichText::new(format!("{}  Low on {material}", ph::PACKAGE)).color(ORANGE))
            .on_hover_text("Tell the office that this material is running low (Stock in Uji-Bridge).")
            .clicked()
    {
        low = true;
    }
    if !o.status.by.is_empty()
        && let Some(at) = o.status.at
    {
        ui.label(
            RichText::new(format!(
                "{} by {} at {}",
                state.name(),
                o.status.by,
                at.with_timezone(&chrono::Local).format("%b %-d %-I:%M %p")
            ))
            .small()
            .weak(),
        );
    }
    ui.label(
        RichText::new(format!("{}  Cutting {}", ph::FILE, l.source_text()))
            .small()
            .weak(),
    )
    .on_hover_text(l.folder.display().to_string());
    for w in &l.warnings {
        ui.label(RichText::new(format!("{}  {w}", ph::INFO)).small().color(ORANGE));
    }
    ui.add_space(6.0);
    mockup(ui, app);
    canvas(ui, app);

    if low {
        app.mark_material_low();
    }
    if close {
        app.leave_then(Then::Close);
    }
    match set {
        Some(PartState::Problem) | Some(PartState::Request) => {
            app.modal = Some(Modal::Note {
                state: set.unwrap_or(PartState::Problem),
                part: true,
                text: String::new(),
                focus: true,
            });
        }
        Some(s) => app.set_state(s, ""),
        None => {}
    }
}

/// The vinyl and the design as it will be cut. Drag to move the design;
/// the arrow keys move it 1 mm (Shift: 10 mm) while they are down.
fn canvas(ui: &mut egui::Ui, app: &mut FlApp) {
    let Some(d) = app.design() else { return };
    let media = d.media.clone();
    let b = d.bbox(None);
    let len = b.map_or(300.0, |b| b.max.y + 40.0).max(250.0);
    let avail = ui.available_size() - egui::vec2(0.0, 40.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(avail.x, avail.y.max(200.0)), egui::Sense::click_and_drag());
    let k = ((rect.width() - 40.0) as f64 / media.width_mm)
        .min((rect.height() - 30.0) as f64 / len)
        .max(0.01);
    let origin = rect.left_top()
        + egui::vec2(
            20.0 + ((rect.width() - 40.0) as f64 - media.width_mm * k) as f32 / 2.0,
            22.0,
        );
    let to = |x: f64, y: f64| origin + egui::vec2((x * k) as f32, (y * k) as f32);
    let painter = ui.painter_at(rect);
    // The vinyl: a roll goes on below the canvas.
    let vinyl = egui::Rect::from_min_max(to(0.0, 0.0), to(media.width_mm, len));
    painter.rect_filled(vinyl, 2.0, Color32::from_gray(238));
    let area = media.cut_area();
    painter.rect_stroke(
        egui::Rect::from_min_max(to(area.min.x, area.min.y), to(area.max.x, len.min(area.max.y.max(len)))),
        0.0,
        Stroke::new(1.0, Color32::from_gray(190)),
        egui::StrokeKind::Inside,
    );
    // The feed edge and the knife origin.
    painter.text(
        to(media.width_mm / 2.0, 0.0) - egui::vec2(0.0, 4.0),
        egui::Align2::CENTER_BOTTOM,
        format!(
            "{}  this edge goes into the cutter  ·  {} wide",
            ph::ARROW_UP,
            inch(media.width_mm)
        ),
        egui::FontId::proportional(12.0),
        ui.visuals().weak_text_color(),
    );
    let o = media.origin();
    painter.circle_filled(to(o.x, o.y), 5.0, RED);
    // The lines of each color, as the knife cuts them.
    let colors: Vec<Rgb> = app
        .open
        .as_ref()
        .map(|o| o.colors.iter().map(|c| c.rgb).collect())
        .unwrap_or_default();
    for c in colors {
        let Some((dc, _)) = app.for_color(c) else { continue };
        let job = job::build(
            &dc,
            &JobOptions {
                color: Some(c),
                only: None,
            },
        );
        let col = rgb(c);
        // A light color gets a dark edge so it shows on the backing.
        let light = u32::from(c.0) + u32::from(c.1) + u32::from(c.2) > 600;
        for p in &job.panels {
            for l in &p.lines {
                let pts: Vec<egui::Pos2> = l.points.iter().map(|q| to(q.x, q.y)).collect();
                if light {
                    painter.add(egui::Shape::line(pts.clone(), Stroke::new(3.0, Color32::from_gray(90))));
                }
                painter.add(egui::Shape::line(pts, Stroke::new(1.6, col)));
            }
        }
    }
    if let Some(b) = b {
        let r = egui::Rect::from_min_max(to(b.min.x, b.min.y), to(b.max.x, b.max.y));
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.0, GOLD.gamma_multiply(0.7)),
            egui::StrokeKind::Outside,
        );
        painter.text(
            r.left_bottom() + egui::vec2(0.0, 4.0),
            egui::Align2::LEFT_TOP,
            format!("{} × {}", inch(b.width()), inch(b.height())),
            egui::FontId::proportional(12.0),
            Color32::from_gray(60),
        );
        if !crate::part::fits(&d) {
            painter.text(
                rect.center_top() + egui::vec2(0.0, 40.0),
                egui::Align2::CENTER_TOP,
                format!("{}  The design does not fit on the vinyl", ph::WARNING),
                egui::FontId::proportional(18.0),
                RED,
            );
        }
    }
    // Move: drag, or the arrow keys.
    let mut moved = egui::Vec2::ZERO;
    if resp.dragged() {
        moved += resp.drag_delta() / k as f32;
    }
    if app.modal.is_none() {
        let step = if ui.input(|i| i.modifiers.shift) { 10.0 } else { 1.0 };
        ui.input(|i| {
            for (key, v) in [
                (egui::Key::ArrowLeft, egui::vec2(-step, 0.0)),
                (egui::Key::ArrowRight, egui::vec2(step, 0.0)),
                (egui::Key::ArrowUp, egui::vec2(0.0, -step)),
                (egui::Key::ArrowDown, egui::vec2(0.0, step)),
            ] {
                // Only while the key is down: a press moves once, the key
                // repeat moves on, and nothing moves after the key is up.
                if i.key_pressed(key) && i.key_down(key) {
                    moved += v;
                }
            }
        });
    }
    if moved != egui::Vec2::ZERO
        && let Some(o) = &mut app.open
    {
        o.adjust.dx_mm = (o.adjust.dx_mm + f64::from(moved.x)).max(0.0);
        o.adjust.dy_mm = (o.adjust.dy_mm + f64::from(moved.y)).max(0.0);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
}

/// The mockup of the part from Uji-Bridge (`mockup.png` in the part
/// folder): what the finished product looks like.
fn mockup(ui: &mut egui::Ui, app: &mut FlApp) {
    let Some(o) = &mut app.open else { return };
    if !o.mockup_read {
        o.mockup_read = true;
        let path = o.loaded.folder.join("mockup.png");
        if let Ok(img) = image::open(&path) {
            let img = img.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let c = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            o.mockup = Some(ui.ctx().load_texture("part-mockup", c, egui::TextureOptions::LINEAR));
        }
    }
    if let Some(t) = &o.mockup {
        egui::CollapsingHeader::new(RichText::new(format!("{}  Mockup", ph::T_SHIRT)).strong())
            .default_open(true)
            .show(ui, |ui| {
                let s = t.size_vec2();
                let w = ui.available_width().min(520.0);
                let h = (w * s.y / s.x.max(1.0)).min(260.0);
                let w = h * s.x / s.y.max(1.0);
                ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(w, h)));
            });
    }
}

fn cut_panel(ui: &mut egui::Ui, app: &mut FlApp) {
    ui.add_space(6.0);
    // The cutter.
    ui.label(RichText::new(format!("{}  Cutter", ph::SCISSORS)).strong().size(16.0));
    let names: Vec<String> = app.settings.cutters.iter().map(|c| c.name.clone()).collect();
    let mut cutter = app.settings.cutter;
    egui::ComboBox::from_id_salt("cutter")
        .width(ui.available_width() - 8.0)
        .selected_text(names.get(cutter).cloned().unwrap_or_default())
        .show_ui(ui, |ui| {
            for (i, n) in names.iter().enumerate() {
                ui.selectable_value(&mut cutter, i, n);
            }
        });
    if cutter != app.settings.cutter {
        app.set_cutter(cutter);
    }
    let c = app.settings.cutter();
    if c.port.trim().is_empty() {
        ui.label(RichText::new(format!("{}  No port: open Settings.", ph::WARNING)).color(ORANGE));
    }
    // The vinyl.
    let mut media = app.settings.media();
    ui.horizontal(|ui| {
        ui.label("Vinyl width");
        let mut w_in = media.width_mm / 25.4;
        if ui
            .add(
                egui::DragValue::new(&mut w_in)
                    .speed(0.1)
                    .range(2.0..=120.0)
                    .suffix(" in")
                    .max_decimals(2),
            )
            .changed()
        {
            media.width_mm = w_in * 25.4;
            app.settings.set_media(media.clone());
            settings::save(&app.settings);
        }
        ui.checkbox(&mut media.roll, "roll").changed().then(|| {
            app.settings.set_media(media.clone());
            settings::save(&app.settings);
        });
    });
    ui.separator();

    // Place: the light changes.
    ui.label(
        RichText::new(format!("{}  Place", ph::ARROWS_OUT_CARDINAL))
            .strong()
            .size(16.0),
    );
    let mut test = false;
    if let Some(o) = &mut app.open {
        let a = &mut o.adjust;
        ui.horizontal(|ui| {
            ui.label("From the corner");
            let mut x = a.dx_mm / 25.4;
            let mut y = a.dy_mm / 25.4;
            if ui
                .add(
                    egui::DragValue::new(&mut x)
                        .speed(0.05)
                        .range(0.0..=200.0)
                        .prefix("→ ")
                        .suffix(" in")
                        .max_decimals(2),
                )
                .changed()
            {
                a.dx_mm = x * 25.4;
            }
            if ui
                .add(
                    egui::DragValue::new(&mut y)
                        .speed(0.05)
                        .range(0.0..=2000.0)
                        .prefix("↓ ")
                        .suffix(" in")
                        .max_decimals(2),
                )
                .changed()
            {
                a.dy_mm = y * 25.4;
            }
            if ui.small_button("0").on_hover_text("Back to the corner").clicked() {
                a.dx_mm = 0.0;
                a.dy_mm = 0.0;
            }
        });
        ui.horizontal(|ui| {
            if ui
                .button(format!("{}  Turn", ph::ARROW_CLOCKWISE))
                .on_hover_text("A quarter turn")
                .clicked()
            {
                a.turns = (a.turns + 1) % 4;
            }
            ui.toggle_value(&mut a.mirror, format!("{}  Mirror", ph::FLIP_HORIZONTAL))
                .on_hover_text("For heat transfer vinyl (cut face down)");
            ui.label("Copies");
            ui.add(egui::DragValue::new(&mut a.copies).range(1..=500));
        });
        if a.copies > 1 {
            ui.horizontal(|ui| {
                ui.label("Space between copies");
                let mut g = a.gap_mm / 25.4;
                if ui
                    .add(
                        egui::DragValue::new(&mut g)
                            .speed(0.02)
                            .range(0.0..=20.0)
                            .suffix(" in")
                            .max_decimals(2),
                    )
                    .changed()
                {
                    a.gap_mm = g * 25.4;
                }
            });
        }
        ui.label(
            RichText::new("Drag the design on the vinyl, or use the arrow keys (Shift: 10 mm).")
                .small()
                .weak(),
        );
    }
    if let Some(d) = app.design()
        && let Some((w, h)) = crate::part::size(&d)
    {
        ui.label(RichText::new(format!("Size {} × {}", inch(w), inch(h))).weak());
    }
    ui.separator();

    // The colors.
    ui.label(
        RichText::new(format!("{}  Cut one color at a time", ph::PALETTE))
            .strong()
            .size(16.0),
    );
    ui.label(RichText::new("Load the vinyl of the color, then Cut.").small().weak());
    let fam = family(c.language);
    let colors = app.open.as_ref().map(|o| o.colors.clone()).unwrap_or_default();
    let materials: Vec<(String, String)> = app
        .settings
        .materials
        .iter()
        .map(|m| (m.id.clone(), m.label()))
        .collect();
    let mut cut: Option<(Rgb, usize)> = None;
    let mut set_material: Option<(usize, String)> = None;
    let mut save: Option<usize> = None;
    for (i, cc) in colors.iter().enumerate() {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 5.0, rgb(cc.rgb));
                ui.painter().rect_stroke(
                    r,
                    5.0,
                    Stroke::new(1.0, Color32::from_gray(120)),
                    egui::StrokeKind::Inside,
                );
                ui.label(RichText::new(cc.rgb.name()).size(17.0).strong());
                if cc.cuts > 0 {
                    ui.label(RichText::new(format!("{}  cut {}×", ph::CHECK, cc.cuts)).color(OK));
                }
            });
            let label = materials
                .iter()
                .find(|(id, _)| *id == cc.material)
                .map_or(cc.material.clone(), |(_, l)| l.clone());
            egui::ComboBox::from_id_salt(("mat", i))
                .width(ui.available_width() - 8.0)
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (id, l) in &materials {
                        if ui.selectable_label(*id == cc.material, l).clicked() {
                            set_material = Some((i, id.clone()));
                        }
                    }
                });
            ui.label(RichText::new(cc.preset.summary(fam)).small().weak());
            ui.horizontal(|ui| {
                let open = app.edit_color == Some(i);
                if ui
                    .small_button(if open {
                        format!("{}  Settings", ph::CARET_UP)
                    } else {
                        format!("{}  Settings", ph::SLIDERS_HORIZONTAL)
                    })
                    .clicked()
                {
                    app.edit_color = if open { None } else { Some(i) };
                }
                if cc.edited {
                    if ui
                        .small_button(format!("{}  Save for this material", ph::FLOPPY_DISK))
                        .on_hover_text("Use these settings each time for this material on this cutter")
                        .clicked()
                    {
                        save = Some(i);
                    }
                } else if cc.saved {
                    ui.label(RichText::new("your saved settings").small().weak());
                }
            });
            if app.edit_color == Some(i)
                && let Some(o) = &mut app.open
                && let Some(m) = o.colors.get_mut(i)
            {
                let p = &mut m.preset;
                let mut ch = false;
                egui::Grid::new(("preset", i))
                    .num_columns(2)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(format!("Force ({})", fam.force_unit().trim()));
                        ch |= ui.add(egui::DragValue::new(&mut p.force).range(0..=1000)).changed();
                        ui.end_row();
                        let su = fam.speed_unit();
                        ui.label(if su.is_empty() {
                            "Speed".to_string()
                        } else {
                            format!("Speed ({su})")
                        });
                        ch |= ui.add(egui::DragValue::new(&mut p.speed).range(0..=1000)).changed();
                        ui.end_row();
                        ui.label("Passes");
                        ch |= ui.add(egui::DragValue::new(&mut p.passes).range(1..=10)).changed();
                        ui.end_row();
                        ui.label("Blade offset (mm)");
                        ch |= ui
                            .add(
                                egui::DragValue::new(&mut p.blade_offset_mm)
                                    .speed(0.01)
                                    .range(0.0..=2.0)
                                    .max_decimals(2),
                            )
                            .changed();
                        ui.end_row();
                        ui.label("Overcut (mm)");
                        ch |= ui
                            .add(
                                egui::DragValue::new(&mut p.overcut_mm)
                                    .speed(0.05)
                                    .range(0.0..=5.0)
                                    .max_decimals(2),
                            )
                            .changed();
                        ui.end_row();
                        if fam == cut_model::materials::CutterFamily::Silhouette {
                            ui.label("Blade depth");
                            ch |= ui.add(egui::DragValue::new(&mut p.blade_depth).range(0..=10)).changed();
                            ui.end_row();
                        }
                    });
                if ch {
                    m.edited = true;
                }
            }
            let secs = app.color_seconds(cc.rgb);
            let tiles = app.color_bytes(cc.rgb).map_or(0, |t| t.len());
            ui.horizontal(|ui| {
                if tiles <= 1 {
                    if ui
                        .add_sized(
                            [170.0, 40.0],
                            egui::Button::new(
                                RichText::new(format!("{}  Cut {}", ph::PAPER_PLANE_TILT, cc.rgb.name()))
                                    .size(17.0)
                                    .strong()
                                    .color(Color32::BLACK),
                            )
                            .fill(GOLD),
                        )
                        .on_hover_text("Load this vinyl, then cut")
                        .clicked()
                    {
                        cut = Some((cc.rgb, 0));
                    }
                } else {
                    for t in 0..tiles {
                        if ui
                            .button(RichText::new(format!("{}  Tile {}", ph::PAPER_PLANE_TILT, t + 1)).strong())
                            .clicked()
                        {
                            cut = Some((cc.rgb, t));
                        }
                    }
                }
                ui.label(RichText::new(format!("about {}", time_text(secs))).weak());
            });
        });
    }
    ui.separator();
    if ui
        .button(format!("{}  Test Cut", ph::TEST_TUBE))
        .on_hover_text("A 1 in square with a triangle at the knife origin, with the settings of the first color")
        .clicked()
    {
        test = true;
    }
    if let Some((i, m)) = set_material {
        app.set_material(i, &m);
    }
    if let Some(i) = save {
        app.save_color_preset(i);
    }
    if let Some((c, t)) = cut {
        app.cut(c, t);
    }
    if test {
        app.test_cut(None);
    }
}

pub fn time_text(secs: f64) -> String {
    let s = secs.round() as u64;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {:02} s", s / 60, s % 60)
    }
}

/// What a button of a question does after the window is drawn.
type Action = Box<dyn FnOnce(&mut FlApp)>;

/// The questions and the note window.
pub fn modals(ctx: &egui::Context, app: &mut FlApp) {
    let Some(mut m) = app.modal.take() else { return };
    let mut keep = true;
    let mut action: Option<Action> = None;
    let code = app.open.as_ref().map(|o| o.loaded.code()).unwrap_or_default();
    let colors: Vec<String> = app
        .open
        .as_ref()
        .map(|o| o.colors.iter().map(|c| c.rgb.name().to_lowercase()).collect())
        .unwrap_or_default();
    let all_cut = app.open.as_ref().is_some_and(|o| o.colors.iter().all(|c| c.cuts > 0));
    let modal = egui::Modal::new(egui::Id::new("fl_modal")).show(ctx, |ui| {
        ui.set_width(520.0);
        match &mut m {
            Modal::AfterCut { color } => {
                ui.heading(format!("{}  How did {} cut?", ph::SCISSORS, color.name()));
                ui.label(RichText::new(format!("Part {code}. Weed it, then tell the office.")).size(15.0));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if all_cut {
                        if big_button(
                            ui,
                            ph::CHECK_FAT,
                            "All done",
                            OK,
                            "Every color is cut and weeded: the part is Done.",
                        ) {
                            action = Some(Box::new(|a| a.set_state(PartState::Done, "")));
                            keep = false;
                        }
                    } else if big_button(
                        ui,
                        ph::CHECK,
                        "Good, next color",
                        BLUE,
                        "This color is good; more colors to cut.",
                    ) {
                        keep = false;
                    }
                    let c = *color;
                    if big_button(
                        ui,
                        ph::ARROW_CLOCKWISE,
                        "Cut again",
                        Color32::from_gray(110),
                        "Cut this color again (load new vinyl first).",
                    ) {
                        action = Some(Box::new(move |a| a.cut(c, 0)));
                        keep = false;
                    }
                    if big_button(ui, ph::WARNING, "Problem", RED, "The cut is not right: say what.") {
                        action = Some(Box::new(|a| {
                            a.modal = Some(Modal::Note {
                                state: PartState::Problem,
                                part: true,
                                text: String::new(),
                                focus: true,
                            })
                        }));
                        keep = false;
                    }
                });
                if !all_cut {
                    ui.add_space(4.0);
                    if ui
                        .button(format!("{}  All done (no more colors)", ph::CHECK_FAT))
                        .clicked()
                    {
                        action = Some(Box::new(|a| a.set_state(PartState::Done, "")));
                        keep = false;
                    }
                }
            }
            Modal::Leave(then) => {
                let then = *then;
                ui.heading(format!("{}  Part {code} is in production", ph::QUESTION));
                ui.label(RichText::new("Before you go: is it done?").size(15.0));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if big_button(ui, ph::CHECK_FAT, "It is done", OK, "Mark the part Done.") {
                        action = Some(Box::new(move |a| {
                            a.set_state(PartState::Done, "");
                            a.go(then);
                        }));
                        keep = false;
                    }
                    if big_button(
                        ui,
                        ph::CLOCK,
                        "Not yet",
                        BLUE,
                        "It stays In production; I come back to it.",
                    ) {
                        action = Some(Box::new(move |a| {
                            if let Some(o) = &mut a.open {
                                o.cut_since_update = false;
                            }
                            a.go(then);
                        }));
                        keep = false;
                    }
                    if big_button(ui, ph::WARNING, "Problem", RED, "Something is wrong: say what.") {
                        action = Some(Box::new(|a| {
                            a.modal = Some(Modal::Note {
                                state: PartState::Problem,
                                part: true,
                                text: String::new(),
                                focus: true,
                            })
                        }));
                        keep = false;
                    }
                });
                ui.add_space(4.0);
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            }
            Modal::Note {
                state,
                part,
                text,
                focus,
            } => {
                let (icon, title, c) = if *state == PartState::Request {
                    (ph::HAND, "Request", ORANGE)
                } else {
                    (ph::WARNING, "Problem", RED)
                };
                let about = if *part && !code.is_empty() {
                    format!(" · {code}")
                } else {
                    String::new()
                };
                ui.heading(RichText::new(format!("{icon}  {title}{about}")).color(c));
                ui.label(if *state == PartState::Request {
                    "What do you need? The office sees it at once in Uji-Bridge."
                } else {
                    "What is wrong? The office sees it at once in Uji-Bridge."
                });
                if app.open.is_some() && *state == PartState::Request {
                    ui.checkbox(part, format!("About part {code}"));
                }
                // Quick notes.
                let mut quick: Vec<String> = Vec::new();
                if *state == PartState::Request {
                    for c in &colors {
                        quick.push(format!("Need more {c} vinyl"));
                    }
                    quick.extend(
                        [
                            "Need more vinyl",
                            "Need a new blade",
                            "Need transfer tape",
                            "Question about the art",
                            "Which size?",
                        ]
                        .map(String::from),
                    );
                } else {
                    quick.extend(
                        [
                            "Blade does not cut through",
                            "Vinyl moved / cut crooked",
                            "Art is wrong or missing",
                            "Cutter error",
                            "Not enough vinyl",
                        ]
                        .map(String::from),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    for q in quick {
                        if ui.button(&q).clicked() {
                            *text = q;
                        }
                    }
                });
                let r = ui.add(
                    egui::TextEdit::multiline(text)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Type or pick a note"),
                );
                if *focus {
                    r.request_focus();
                    *focus = false;
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok = !text.trim().is_empty();
                    if ui
                        .add_enabled(
                            ok,
                            egui::Button::new(
                                RichText::new(format!("{icon}  Send to the office"))
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(c),
                        )
                        .on_disabled_hover_text("Write what you need first.")
                        .clicked()
                    {
                        let (st, on_part, note) = (*state, *part, text.trim().to_string());
                        action = Some(Box::new(move |a| {
                            if on_part && a.open.is_some() {
                                a.set_state(st, &note);
                            } else {
                                a.request_machine(&note);
                            }
                        }));
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            }
            Modal::Operator { name } => {
                ui.heading(format!("{}  Who is working at this machine?", ph::USER));
                ui.label("Your name goes with each status and request, so the office knows who to ask.");
                let r = ui.add(
                    egui::TextEdit::singleline(name)
                        .desired_width(300.0)
                        .hint_text("First name"),
                );
                // Enter first: after request_focus, the lost focus is gone.
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                r.request_focus();
                if (ui
                    .add_enabled(!name.trim().is_empty(), egui::Button::new(RichText::new("OK").strong()))
                    .clicked()
                    || enter)
                    && !name.trim().is_empty()
                {
                    let n = name.trim().to_string();
                    action = Some(Box::new(move |a| {
                        a.settings.operator = n;
                        settings::save(&a.settings);
                    }));
                    keep = false;
                }
            }
        }
    });
    // The note and the operator windows close only with their buttons.
    if modal.should_close() && matches!(m, Modal::AfterCut { .. } | Modal::Leave(_)) {
        keep = false;
    }
    if keep {
        app.modal = Some(m);
    }
    if let Some(f) = action {
        f(app);
    }
}

/// A menu of the printers of this computer: a USB cutter that Windows sees
/// as a printer (the Vevor: "USB Printing Support") takes its printer name
/// as the port. The list is read only while the menu is open. True if the
/// port changed.
fn printer_menu(ui: &mut egui::Ui, port: &mut String) -> bool {
    let mut changed = false;
    ui.menu_button(format!("{}  Printer", ph::PRINTER), |ui| {
        let names = cut_formats::port::printer_names();
        if names.is_empty() {
            ui.label("No printers on this computer.");
        }
        for n in names {
            if ui.selectable_label(port.trim() == n, &n).clicked() {
                *port = n;
                changed = true;
                ui.close();
            }
        }
    });
    changed
}

/// The settings window: the job server, the cutter ports, the look.
pub fn settings_window(ctx: &egui::Context, app: &mut FlApp) {
    if !app.show_settings {
        return;
    }
    let mut open = true;
    let mut changed = false;
    egui::Window::new(format!("{}  Settings", ph::GEAR)).open(&mut open).collapsible(false).default_width(520.0).show(ctx, |ui| {
        ui.label(RichText::new("Job server").strong());
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut app.server_text).desired_width(360.0));
            if ui.button("Connect").clicked() {
                let p = std::path::PathBuf::from(app.server_text.trim());
                app.connect(&p);
            }
        });
        ui.separator();
        ui.label(RichText::new("Cutters").strong());
        ui.label(
            RichText::new("The port: COM3, or the printer of a USB cutter (choose it with Printer), or a file.")
                .small()
                .weak(),
        );
        egui::Grid::new("ports").num_columns(4).striped(true).show(ui, |ui| {
            for c in &mut app.settings.cutters {
                ui.label(&c.name);
                ui.label(RichText::new(c.language.name()).small().weak());
                changed |= ui.add(egui::TextEdit::singleline(&mut c.port).desired_width(160.0).hint_text("COM3")).changed();
                changed |= printer_menu(ui, &mut c.port);
                ui.end_row();
            }
        });
        if !app.settings.machine_map.is_empty() {
            ui.label(RichText::new("Machines of the job server").strong());
            let mut remove = None;
            for (i, (m, c)) in app.settings.machine_map.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{m}  →  {c}"));
                    if ui.small_button(ph::X).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                app.settings.machine_map.remove(i);
                changed = true;
            }
            ui.label(RichText::new("When a part opens, its machine chooses the cutter. Choose another cutter with a part open to change it.").small().weak());
        }
        ui.separator();
        ui.horizontal(|ui| {
            changed |= ui.checkbox(&mut app.settings.dark_mode, "Dark").changed();
            ui.label("Size");
            changed |= ui.add(egui::Slider::new(&mut app.settings.text_scale, 0.8..=1.8)).changed();
        });
    });
    if changed {
        settings::save(&app.settings);
    }
    if !open {
        app.show_settings = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::FlApp;
    use crate::part::tests::server_with_part;
    use crate::settings::Settings;

    fn frames(app: &mut FlApp, ctx: &egui::Context, n: usize) {
        for _ in 0..n {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                show(ui, app);
                modals(ui.ctx(), app);
                settings_window(ui.ctx(), app);
            });
            out.textures_delta.clear();
        }
    }

    /// One frame with these input events.
    fn frame_with(app: &mut FlApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            show(ui, app);
            modals(ui.ctx(), app);
        });
        out.textures_delta.clear();
    }

    fn enter() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// A USB scanner types the code and then Enter, as a keyboard does.
    /// The part must open (in 0.1.2 the code stayed in the field).
    #[test]
    fn a_scanned_code_and_enter_opens_the_part() {
        let ctx = egui::Context::default();
        let (_office, n, root) = server_with_part("scan-enter");
        let s = Settings {
            operator: "Ana".into(),
            ..Default::default()
        };
        let mut app = FlApp::new(s, Some(root.clone()));
        frames(&mut app, &ctx, 2);
        let code = format!("{n}-01");
        frame_with(&mut app, &ctx, vec![egui::Event::Text(code.clone())]);
        assert_eq!(app.scan_text, code);
        frame_with(&mut app, &ctx, vec![enter()]);
        assert!(app.scan_text.is_empty());
        assert_eq!(app.open.as_ref().map(|o| o.loaded.code()), Some(code));
        // The field has the focus again, for the next scan.
        frames(&mut app, &ctx, 2);
        frame_with(&mut app, &ctx, vec![egui::Event::Text("x".into())]);
        assert_eq!(app.scan_text, "x");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Enter in the name window saves the name (before, only OK did).
    #[test]
    fn enter_saves_the_operator_name() {
        let ctx = egui::Context::default();
        let mut app = FlApp::new(Settings::default(), None);
        frames(&mut app, &ctx, 2);
        assert!(matches!(app.modal, Some(Modal::Operator { .. })));
        frame_with(&mut app, &ctx, vec![egui::Event::Text("Ana".into())]);
        frame_with(&mut app, &ctx, vec![enter()]);
        frames(&mut app, &ctx, 1);
        assert!(app.modal.is_none());
        assert_eq!(app.settings.operator, "Ana");
    }

    /// The mockup of the part shows on the floor; "Low on" marks the
    /// material of the part low in the stock of the shop.
    #[test]
    fn the_mockup_and_low_vinyl() {
        let ctx = egui::Context::default();
        let (_office, n, root) = server_with_part("mockup-low");
        let s = Settings {
            operator: "Ana".into(),
            ..Default::default()
        };
        let mut app = FlApp::new(s, Some(root.clone()));
        frames(&mut app, &ctx, 2);
        app.open_part(n, 1);
        let folder = app.open.as_ref().unwrap().loaded.folder.clone();
        image::RgbaImage::from_pixel(80, 40, image::Rgba([20, 20, 20, 255]))
            .save(folder.join("mockup.png"))
            .unwrap();
        frames(&mut app, &ctx, 2);
        assert!(app.open.as_ref().unwrap().mockup.is_some(), "the mockup shows");
        app.mark_material_low();
        let items = shop_job::stock::load(app.server.as_ref().unwrap());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Oracal 651");
        assert!(items[0].marked_by.starts_with("Ana @ "), "{}", items[0].marked_by);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn every_screen_draws() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        ctx.set_fonts(fonts);
        // No job server, no operator.
        let mut app = FlApp::new(Settings::default(), None);
        frames(&mut app, &ctx, 2);
        assert!(matches!(app.modal, Some(Modal::Operator { .. })));
        app.modal = None;

        let (_office, n, root) = server_with_part("screens");
        let mut s = Settings {
            operator: "Ana".into(),
            ..Default::default()
        };
        s.cutters[0].port = root.join("cut.plt").to_string_lossy().to_string();
        let mut app = FlApp::new(s, Some(root.clone()));
        frames(&mut app, &ctx, 2);
        app.open_part(n, 1);
        app.edit_color = Some(0);
        if let Some(o) = &mut app.open {
            o.adjust.copies = 3;
        }
        frames(&mut app, &ctx, 3);
        let red = app.open.as_ref().unwrap().colors[0].rgb;
        app.cut(red, 0);
        frames(&mut app, &ctx, 2);
        for m in [
            Modal::Leave(Then::Close),
            Modal::Note {
                state: PartState::Request,
                part: true,
                text: String::new(),
                focus: true,
            },
            Modal::Note {
                state: PartState::Problem,
                part: true,
                text: "x".into(),
                focus: false,
            },
            Modal::Operator { name: "Ana".into() },
        ] {
            app.modal = Some(m);
            frames(&mut app, &ctx, 2);
        }
        app.modal = None;
        app.show_settings = true;
        app.show_queue_done = true;
        frames(&mut app, &ctx, 2);
        let _ = std::fs::remove_dir_all(&root);
    }
}
