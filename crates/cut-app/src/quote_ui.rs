//! The Quote window: the price of the job from the vinyl, the tape, the cut
//! and weeding time and the shop prices (`cut_model::quote`).

use cut_model::quote::{Pricing, Quote, money, quote};
use eframe::egui::{self, RichText};
use egui_phosphor::regular as ph;

use crate::state::AppState;

/// The quote of the design now.
pub fn compute(st: &AppState) -> Quote {
    let runs = st.quote_runs.max(1);
    quote(st.design(), &st.settings.materials, &st.settings.pricing, runs, |c| {
        let d = crate::cutwin::effective_design(st, Some(c));
        let cut = crate::cutwin::effective_cutter(st, Some(c));
        let job = cut_model::job::build(
            &d,
            &cut_model::job::JobOptions {
                color: Some(c),
                only: None,
            },
        );
        job.seconds(cut.estimate_speed_cm_s, d.settings.passes)
    })
}

/// The quote as text (to paste in an email).
pub fn text(st: &AppState, q: &Quote) -> String {
    let p = &st.settings.pricing;
    let mut s = String::new();
    for c in &q.colors {
        s.push_str(&format!("{} ({}): {:.2} sq ft\n", c.color.name(), c.material, c.sqft));
    }
    s.push_str(&format!(
        "{} run(s) of {} piece(s)\nTotal: {}\nEach piece: {}\n",
        q.runs,
        q.pieces,
        money(p, q.total),
        money(p, q.per_piece)
    ));
    s
}

pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.windows.quote {
        return;
    }
    let mut open = true;
    let id = egui::Id::new("quote_window");
    let w = egui::Window::new(format!("{}  Quote", ph::CURRENCY_DOLLAR))
        .id(id)
        .open(&mut open)
        .resizable(false);
    crate::dock::docked(w, ctx, id, st.canvas_rect).show(ctx, |ui| {
        ui.set_width(360.0);
        if st.design().objects.is_empty() {
            ui.label("Make a design first.");
            return;
        }
        ui.horizontal(|ui| {
            ui.label("Runs of this layout");
            ui.add(egui::DragValue::new(&mut st.quote_runs).range(1..=10_000));
        });
        let q = compute(st);
        let p = st.settings.pricing.clone();
        egui::Grid::new("quote_colors")
            .num_columns(4)
            .striped(true)
            .show(ui, |ui| {
                ui.label(RichText::new("Color").strong());
                ui.label(RichText::new("Vinyl").strong());
                ui.label(RichText::new("Time").strong());
                ui.label(RichText::new("Material").strong());
                ui.end_row();
                for c in &q.colors {
                    ui.horizontal(|ui| {
                        crate::ribbon::swatch(ui, c.color, 14.0, false);
                        ui.label(c.color.name());
                    });
                    ui.label(format!("{:.2} sq ft", c.sqft));
                    ui.label(format!("{:.1} min", c.cut_min + c.weed_min))
                        .on_hover_text(format!("Cut {:.1} min, weed {:.1} min", c.cut_min, c.weed_min));
                    ui.label(RichText::new(&c.material).small());
                    ui.end_row();
                }
            });
        ui.separator();
        egui::Grid::new("quote_total").num_columns(2).show(ui, |ui| {
            ui.label("Materials (vinyl and tape)");
            ui.label(money(&p, q.materials));
            ui.end_row();
            ui.label("Work (cut and weed)");
            ui.label(money(&p, q.labor));
            ui.end_row();
            ui.label("Setup");
            ui.label(money(&p, q.setup));
            ui.end_row();
            ui.label(format!("Markup {:.0} %", p.markup_pct));
            ui.label(money(&p, q.cost * p.markup_pct / 100.0));
            ui.end_row();
            ui.label(RichText::new("Total").strong());
            ui.label(RichText::new(money(&p, q.total)).strong());
            ui.end_row();
            ui.label(format!("Each piece ({} × {})", q.runs, q.pieces));
            ui.label(money(&p, q.per_piece));
            ui.end_row();
        });
        if q.total <= p.min_charge + 1e-9 {
            ui.label(
                RichText::new(format!("The minimum charge ({}) applies.", money(&p, p.min_charge)))
                    .small()
                    .weak(),
            );
        }
        ui.horizontal(|ui| {
            if ui
                .button(format!("{} Copy", ph::COPY))
                .on_hover_text("Copy the quote as text")
                .clicked()
            {
                ui.ctx().copy_text(text(st, &q));
                st.message = "The quote is on the clipboard.".into();
            }
            ui.checkbox(&mut st.quote_on_sheet, "On the job sheet");
        });
        ui.collapsing("Shop prices", |ui| {
            let mut pr = st.settings.pricing.clone();
            pricing_fields(ui, &mut pr);
            ui.label(RichText::new("Vinyl prices are in the Material window.").small().weak());
            if pr != st.settings.pricing {
                let mut s = st.settings.clone();
                s.pricing = pr;
                st.set_settings(s);
            }
        });
    });
    if !open {
        st.windows.quote = false;
    }
}

fn pricing_fields(ui: &mut egui::Ui, p: &mut Pricing) {
    let cur = p.currency.clone();
    egui::Grid::new("pricing").num_columns(2).show(ui, |ui| {
        ui.label("Currency");
        ui.add(egui::TextEdit::singleline(&mut p.currency).desired_width(40.0));
        ui.end_row();
        ui.label("Shop rate");
        ui.add(
            egui::DragValue::new(&mut p.labor_per_hour)
                .range(0.0..=1000.0)
                .prefix(cur.clone())
                .suffix(" / h"),
        );
        ui.end_row();
        ui.label("Setup fee");
        ui.add(
            egui::DragValue::new(&mut p.setup_fee)
                .range(0.0..=10_000.0)
                .prefix(cur.clone()),
        );
        ui.end_row();
        ui.label("Transfer tape");
        ui.add(
            egui::DragValue::new(&mut p.tape_per_sqft)
                .range(0.0..=20.0)
                .speed(0.01)
                .prefix(cur.clone())
                .suffix(" / sq ft"),
        );
        ui.end_row();
        ui.label("Weeding")
            .on_hover_text("Minutes of weeding for each meter of cut line");
        ui.add(
            egui::DragValue::new(&mut p.weed_min_per_m)
                .range(0.0..=60.0)
                .speed(0.05)
                .suffix(" min / m"),
        );
        ui.end_row();
        ui.label("Waste");
        ui.add(egui::DragValue::new(&mut p.waste_pct).range(0.0..=200.0).suffix(" %"));
        ui.end_row();
        ui.label("Markup");
        ui.add(egui::DragValue::new(&mut p.markup_pct).range(0.0..=1000.0).suffix(" %"));
        ui.end_row();
        ui.label("Minimum charge");
        ui.add(
            egui::DragValue::new(&mut p.min_charge)
                .range(0.0..=10_000.0)
                .prefix(cur),
        );
        ui.end_row();
    });
    ui.checkbox(&mut p.full_width, "Charge the full roll width");
}
