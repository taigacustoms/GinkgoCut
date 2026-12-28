//! The state of GinkgoCutFL and what it does: connect to the job server,
//! open a part from a scan, cut each color, and keep the status of the part
//! right (the operator is asked after each cut and before leaving a part).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use cut_formats::CutterProfile;
use cut_model::job::{self, JobOptions};
use cut_model::materials::CutPreset;
use cut_model::{Design, Rgb};
use eframe::egui;
use shop_job::requests::FloorRequest;
use shop_job::{Catalog, JobServer, JobStatus, PartState, PartStatus, WorkType};

use crate::part::{self, Adjust, Loaded};
use crate::settings::{self, Settings};

pub const PROGRAM: &str = "GinkgoCutFL";
/// The same code scanned again within this time is one scan (a hands-free
/// scanner reads the sheet again while it lies under it).
const SCAN_REPEAT: Duration = Duration::from_secs(4);
const POLL: Duration = Duration::from_secs(2);

/// The cut settings of one color of the open part.
#[derive(Debug, Clone)]
pub struct ColorCut {
    pub rgb: Rgb,
    /// The material id (of the vinyl library), or empty.
    pub material: String,
    pub preset: CutPreset,
    /// The settings are saved for this material on this cutter.
    pub saved: bool,
    /// The operator changed the settings (not saved yet).
    pub edited: bool,
    /// How many times this color was sent.
    pub cuts: u32,
}

pub struct OpenPart {
    pub loaded: Loaded,
    pub adjust: Adjust,
    pub status: PartStatus,
    pub colors: Vec<ColorCut>,
    /// A cut was sent after the last status the operator set.
    pub cut_since_update: bool,
    /// The requests of this part (open and answered).
    pub requests: Vec<FloorRequest>,
    /// The mockup of the part (`mockup.png` from Uji-Bridge), read the
    /// first time it shows.
    pub mockup: Option<egui::TextureHandle>,
    pub mockup_read: bool,
}

/// What happens after the operator answers the Leave question.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then {
    Open(u32, u32),
    Close,
    Quit,
}

pub enum Modal {
    /// "How did the cut go?"
    AfterCut { color: Rgb },
    /// A note for Problem or Request (`part`: about the open part, else a
    /// request for the machine).
    Note {
        state: PartState,
        part: bool,
        text: String,
        focus: bool,
    },
    /// The part is in production: done before leaving it?
    Leave(Then),
    /// Who works at the machine.
    Operator { name: String },
}

/// A part in the queue of the vinyl machines.
#[derive(Debug, Clone)]
pub struct QueueItem {
    pub job: u32,
    pub part: u32,
    pub customer: String,
    pub title: String,
    pub description: String,
    pub machine: String,
    pub due: Option<chrono::NaiveDate>,
    pub rush: bool,
    pub state: PartState,
    pub note: String,
}

pub struct Message {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

pub struct FlApp {
    pub settings: Settings,
    pub server: Option<JobServer>,
    pub server_text: String,
    token: Option<String>,
    last_poll: Option<Instant>,
    pub catalog: Catalog,
    pub queue: Vec<QueueItem>,
    pub open: Option<OpenPart>,
    pub scan_text: String,
    last_scan: Option<(String, Instant)>,
    pub message: Option<Message>,
    pub modal: Option<Modal>,
    /// The requests of this computer (open and recently answered).
    pub my_requests: Vec<FloorRequest>,
    pub show_settings: bool,
    pub show_queue_done: bool,
    /// The color whose settings are open.
    pub edit_color: Option<usize>,
    /// Quit after the Leave question.
    pub quit: bool,
    /// A newer GinkgoCutFL in the installers folder of the job server.
    pub update: shop_job::update::Checker,
}

impl FlApp {
    pub fn new(settings: Settings, server_arg: Option<PathBuf>) -> Self {
        let mut app = FlApp {
            server_text: settings.server.clone(),
            settings,
            server: None,
            token: None,
            last_poll: None,
            catalog: Catalog::default(),
            queue: Vec::new(),
            open: None,
            scan_text: String::new(),
            last_scan: None,
            message: None,
            modal: None,
            my_requests: Vec::new(),
            show_settings: false,
            show_queue_done: false,
            edit_color: None,
            quit: false,
            update: Default::default(),
        };
        if let Some(p) = server_arg {
            app.server_text = p.to_string_lossy().to_string();
        }
        if !app.server_text.trim().is_empty() {
            let p = PathBuf::from(app.server_text.trim());
            app.connect(&p);
        }
        if app.settings.operator.trim().is_empty() {
            app.modal = Some(Modal::Operator { name: String::new() });
        }
        app
    }

    pub fn info(&mut self, t: impl Into<String>) {
        self.message = Some(Message {
            text: t.into(),
            error: false,
            at: Instant::now(),
        });
    }

    pub fn error(&mut self, t: impl Into<String>) {
        self.message = Some(Message {
            text: t.into(),
            error: true,
            at: Instant::now(),
        });
    }

    pub fn connect(&mut self, path: &std::path::Path) {
        match JobServer::open(path) {
            Ok(s) => {
                self.settings.server = path.to_string_lossy().to_string();
                settings::save(&self.settings);
                self.server = Some(s);
                self.token = None;
                self.refresh();
            }
            Err(e) => self.error(format!("The job server cannot be opened: {e}")),
        }
    }

    /// The server with the operator's name in "changed by".
    fn as_operator(&self) -> Option<JobServer> {
        let s = self.server.clone()?;
        let pc = s.computer().to_string();
        let op = self.settings.operator.trim();
        Some(if op.is_empty() {
            s
        } else {
            s.with_name(&format!("{op} @ {pc}"))
        })
    }

    /// The name of the machine for requests: the part's machine, else the
    /// cutter.
    fn machine_name(&self) -> String {
        self.open
            .as_ref()
            .map(|o| o.loaded.part.machine.clone())
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| self.settings.cutter().name)
    }

    // ---------- reading the job server ----------

    /// Reads the server again if it changed (every 2 seconds).
    pub fn poll(&mut self) {
        if self.last_poll.is_some_and(|t| t.elapsed() < POLL) {
            return;
        }
        self.last_poll = Some(Instant::now());
        let Some(s) = &self.server else { return };
        let token = s.change_token();
        if token != self.token {
            self.token = token;
            self.refresh();
        }
    }

    /// Reads the jobs, the queue, the open part and the requests.
    pub fn refresh(&mut self) {
        let Some(server) = self.server.clone() else {
            return;
        };
        self.catalog.refresh(&server);
        let mut queue = Vec::new();
        for j in self.catalog.jobs.values() {
            if !matches!(j.status, JobStatus::Approved | JobStatus::InProduction) {
                continue;
            }
            for p in j.parts.iter().filter(|p| p.work == WorkType::Vinyl) {
                let st = server.part_status(j.number, p);
                queue.push(QueueItem {
                    job: j.number,
                    part: p.number,
                    customer: self.catalog.customer_name(&j.customer),
                    title: j.title.clone(),
                    description: p.description.clone(),
                    machine: p.machine.clone(),
                    due: j.due,
                    rush: j.rush,
                    state: st.state,
                    note: st.note,
                });
            }
        }
        let rank = |s: PartState| match s {
            PartState::Problem | PartState::Request => 0,
            PartState::InProduction => 1,
            PartState::Waiting => 2,
            PartState::Done => 3,
        };
        queue.sort_by(|a, b| {
            rank(a.state)
                .cmp(&rank(b.state))
                .then(b.rush.cmp(&a.rush))
                .then(
                    a.due
                        .unwrap_or(chrono::NaiveDate::MAX)
                        .cmp(&b.due.unwrap_or(chrono::NaiveDate::MAX)),
                )
                .then(a.job.cmp(&b.job))
                .then(a.part.cmp(&b.part))
        });
        self.queue = queue;
        // The requests of this computer.
        let pc = server.computer().to_string();
        let all = server.requests(false);
        self.my_requests = all
            .iter()
            .filter(|r| r.by.ends_with(&pc) || r.by == pc)
            .filter(|r| {
                r.is_open()
                    || r.done_at
                        .is_some_and(|t| chrono::Utc::now() - t < chrono::Duration::hours(12))
            })
            .take(20)
            .cloned()
            .collect();
        // The open part: its status and its requests (the office may have
        // answered).
        if let Some(o) = &mut self.open {
            let n = o.loaded.job.number;
            o.status = server.part_status(n, &o.loaded.part);
            o.requests = all
                .into_iter()
                .filter(|r| r.job == Some(n) && r.part == Some(o.loaded.part.number))
                .collect();
            if let Ok(j) = server.load_job(n) {
                o.loaded.job = j;
            }
        }
    }

    // ---------- scanning and opening ----------

    /// A scanned (or typed) barcode: `1042-01`, or a job number.
    pub fn scan(&mut self, text: &str) {
        let code = text.trim().to_string();
        if code.is_empty() {
            return;
        }
        if self
            .last_scan
            .as_ref()
            .is_some_and(|(c, t)| *c == code && t.elapsed() < SCAN_REPEAT)
        {
            return;
        }
        self.last_scan = Some((code.clone(), Instant::now()));
        let Some((job, part)) = shop_job::text::parse_barcode(&code) else {
            self.error(format!("\"{code}\" is not a job barcode."));
            return;
        };
        if self
            .open
            .as_ref()
            .is_some_and(|o| o.loaded.job.number == job && (part == 0 || o.loaded.part.number == part))
        {
            self.info(format!("{code} is open."));
            return;
        }
        self.leave_then(Then::Open(job, part));
    }

    /// Leaves the open part: if it is in production after a cut, asks the
    /// operator first.
    pub fn leave_then(&mut self, then: Then) {
        let ask = self
            .open
            .as_ref()
            .is_some_and(|o| o.cut_since_update && o.status.state == PartState::InProduction);
        if ask {
            self.modal = Some(Modal::Leave(then));
        } else {
            self.go(then);
        }
    }

    pub fn go(&mut self, then: Then) {
        match then {
            Then::Open(j, p) => self.open_part(j, p),
            Then::Close => {
                self.open = None;
                self.edit_color = None;
            }
            Then::Quit => self.quit = true,
        }
    }

    pub fn open_part(&mut self, job: u32, part: u32) {
        let Some(server) = self.server.clone() else {
            self.error("Choose the job server first (Settings).");
            return;
        };
        // The cutter of the machine of the part, if this computer knows it.
        let machine = server
            .load_job(job)
            .ok()
            .and_then(|j| {
                j.parts
                    .iter()
                    .find(|p| p.number == part || part == 0)
                    .map(|p| p.machine.clone())
            })
            .unwrap_or_default();
        if let Some(i) = self.settings.cutter_for_machine(&machine) {
            self.settings.cutter = i;
        }
        let media = self.settings.media();
        match part::load(&server, job, part, &media) {
            Ok(loaded) => {
                let status = server.part_status(job, &loaded.part);
                let code = loaded.code();
                let warnings = loaded.warnings.join(" ");
                let requests = server
                    .requests(false)
                    .into_iter()
                    .filter(|r| r.job == Some(job) && r.part == Some(loaded.part.number))
                    .collect();
                let mut o = OpenPart {
                    adjust: Adjust::default(),
                    status,
                    colors: Vec::new(),
                    cut_since_update: false,
                    requests,
                    loaded,
                    mockup: None,
                    mockup_read: false,
                };
                self.init_colors(&mut o);
                let empty = o.loaded.base.objects.is_empty();
                self.open = Some(o);
                self.edit_color = None;
                if empty {
                    self.error(format!(
                        "{code} has nothing to cut. {warnings} Ask the designer to send it from GinkgoCut."
                    ));
                } else if warnings.is_empty() {
                    self.info(format!("{code} is open."));
                } else {
                    self.info(format!("{code} is open. {warnings}"));
                }
            }
            Err(e) => self.error(e),
        }
    }

    /// The material and the cut settings of each color of the open part.
    fn init_colors(&self, o: &mut OpenPart) {
        let d = &o.loaded.base;
        let part_material = self
            .settings
            .match_material(&o.loaded.part.material)
            .or_else(|| (!d.material.is_empty()).then(|| d.material.clone()))
            .unwrap_or_else(|| "oracal-651".into());
        let old = std::mem::take(&mut o.colors);
        for c in d.cut_colors() {
            let material = d
                .color_materials
                .iter()
                .find(|(x, _)| *x == c)
                .map(|(_, m)| m.clone())
                .unwrap_or_else(|| part_material.clone());
            let cuts = old.iter().find(|x| x.rgb == c).map_or(0, |x| x.cuts);
            let (preset, saved) = self
                .settings
                .preset(&material)
                .unwrap_or((cut_model::materials::library()[0].grams, false));
            o.colors.push(ColorCut {
                rgb: c,
                material,
                preset,
                saved,
                edited: false,
                cuts,
            });
        }
    }

    /// Another cutter: the settings of the colors come from it.
    pub fn set_cutter(&mut self, i: usize) {
        self.settings.cutter = i.min(self.settings.cutters.len().saturating_sub(1));
        let machine = self.machine_name();
        if self.open.is_some() {
            self.settings.remember_machine(&machine);
        }
        settings::save(&self.settings);
        if let Some(mut o) = self.open.take() {
            self.init_colors(&mut o);
            self.open = Some(o);
        }
    }

    pub fn set_material(&mut self, color: usize, material: &str) {
        let Some(o) = &mut self.open else { return };
        let Some(c) = o.colors.get_mut(color) else {
            return;
        };
        c.material = material.to_string();
        if let Some((p, saved)) = self.settings.preset(material) {
            c.preset = p;
            c.saved = saved;
            c.edited = false;
        }
    }

    /// Saves the settings of a color for its material on this cutter.
    pub fn save_color_preset(&mut self, color: usize) {
        let Some(c) = self.open.as_ref().and_then(|o| o.colors.get(color)).cloned() else {
            return;
        };
        self.settings.save_preset(&c.material, c.preset);
        settings::save(&self.settings);
        if let Some(cc) = self.open.as_mut().and_then(|o| o.colors.get_mut(color)) {
            cc.saved = true;
            cc.edited = false;
        }
        let label = self
            .settings
            .material(&c.material)
            .map_or(c.material.clone(), |m| m.label());
        self.info(format!(
            "The settings of {label} on {} are saved.",
            self.settings.cutter().name
        ));
    }

    // ---------- cutting ----------

    /// The design with the operator's changes, on the vinyl of the cutter.
    pub fn design(&self) -> Option<Design> {
        let o = self.open.as_ref()?;
        Some(part::apply(&o.loaded.base, &o.adjust, Some(&self.settings.media())))
    }

    /// The design and the cutter with the settings of one color.
    pub fn for_color(&self, color: Rgb) -> Option<(Design, CutterProfile)> {
        let o = self.open.as_ref()?;
        let mut d = self.design()?;
        let mut cutter = self.settings.cutter();
        if let Some(c) = o.colors.iter().find(|c| c.rgb == color) {
            d.settings.blade_offset_mm = c.preset.blade_offset_mm;
            d.settings.overcut_mm = c.preset.overcut_mm;
            d.settings.passes = c.preset.passes.max(1);
            if self.settings.material(&c.material).is_some_and(|m| m.mirror()) {
                d.settings.mirror = true;
            }
            cutter.force = c.preset.force;
            cutter.speed = c.preset.speed;
        }
        Some((d, cutter))
    }

    /// The cutter data of each tile of one color.
    pub fn color_bytes(&self, color: Rgb) -> Option<Vec<Vec<u8>>> {
        let (d, cutter) = self.for_color(color)?;
        let job = job::build(
            &d,
            &JobOptions {
                color: Some(color),
                only: None,
            },
        );
        if job.is_empty() {
            return None;
        }
        Some(
            job.panels
                .iter()
                .map(|p| cutter.write(&p.knife_lines(&d.settings)))
                .collect(),
        )
    }

    /// About how long one color takes, seconds.
    pub fn color_seconds(&self, color: Rgb) -> f64 {
        let Some((d, cutter)) = self.for_color(color) else {
            return 0.0;
        };
        job::build(
            &d,
            &JobOptions {
                color: Some(color),
                only: None,
            },
        )
        .seconds(cutter.estimate_speed_cm_s, d.settings.passes)
    }

    /// Sends one color (tile `tile`) to the cutter. Then the part is in
    /// production, and the operator is asked how the cut went.
    pub fn cut(&mut self, color: Rgb, tile: usize) {
        let cutter = self.settings.cutter();
        if !cutter.language.sends() {
            self.error("This machine takes no commands from GinkgoCutFL (Cricut): cut it in Design Space.");
            return;
        }
        if self.design().is_some_and(|d| !part::fits(&d)) {
            self.error("The design is wider than the vinyl or outside it. Move it, turn it or use wider vinyl.");
            return;
        }
        let Some(data) = self.color_bytes(color) else {
            self.error("Nothing to cut in this color.");
            return;
        };
        let Some(bytes) = data.get(tile) else { return };
        if let Err(e) = send_bytes(&cutter.port, bytes) {
            self.error(format!("Cannot send to the cutter: {e}"));
            return;
        }
        if let Some(c) = self
            .open
            .as_mut()
            .and_then(|o| o.colors.iter_mut().find(|c| c.rgb == color))
        {
            c.cuts += 1;
        }
        // The part is in production now.
        let waiting = self
            .open
            .as_ref()
            .is_some_and(|o| matches!(o.status.state, PartState::Waiting | PartState::Done));
        if waiting {
            self.set_state(PartState::InProduction, "");
        }
        if let Some(o) = &mut self.open {
            o.cut_since_update = true;
        }
        self.info(format!("{} sent to {} ({}).", color.name(), cutter.name, cutter.port));
        self.modal = Some(Modal::AfterCut { color });
    }

    /// The test cut (a 1 in square with a triangle) at the knife origin,
    /// with the settings of `color` (or of the first color).
    pub fn test_cut(&mut self, color: Option<Rgb>) {
        let cutter0 = self.settings.cutter();
        if !cutter0.language.sends() {
            self.error("A Cricut machine takes no test cut from GinkgoCutFL.");
            return;
        }
        let color = color.or_else(|| self.open.as_ref().and_then(|o| o.colors.first().map(|c| c.rgb)));
        let (d, cutter) = match color.and_then(|c| self.for_color(c)) {
            Some(x) => x,
            None => {
                let mut d = Design::default();
                d.media = self.settings.media();
                (d, cutter0)
            }
        };
        let panel = job::test_cut(d.media.cut_area().min, &d.settings);
        let bytes = cutter.write(&panel.knife_lines(&d.settings));
        match send_bytes(&cutter.port, &bytes) {
            Ok(()) => {
                self.info("Test cut sent: a 1 in square with a triangle. Weed it and check the corners and the depth.")
            }
            Err(e) => self.error(format!("Cannot send the test cut: {e}")),
        }
    }

    // ---------- status and requests ----------

    /// Marks the material of the open part low in the stock of the shop
    /// (Uji-Bridge shows "Stock (n low)").
    pub fn mark_material_low(&mut self) {
        let Some(server) = self.as_operator() else { return };
        let material = self
            .open
            .as_ref()
            .map(|o| o.loaded.part.material.trim().to_string())
            .unwrap_or_default();
        if material.is_empty() {
            self.error("This part has no material name. Use Request to tell the office what is low.");
            return;
        }
        match shop_job::stock::mark_low(&server, &material) {
            Ok(()) => {
                self.info(format!("{material} is marked low for the office."));
                self.token = None;
            }
            Err(e) => self.error(format!("Not saved: {e}")),
        }
    }

    /// Sets the state of the open part (with the operator's name).
    pub fn set_state(&mut self, state: PartState, note: &str) {
        let Some(server) = self.as_operator() else { return };
        let Some((job, p)) = self.open.as_ref().map(|o| (o.loaded.job.number, o.loaded.part.clone())) else {
            return;
        };
        let result = if state == PartState::Request {
            server.request_part(job, &p, PROGRAM, note).map(|_| ())
        } else {
            server.set_part_status(job, &p, state, note).map(|_| ())
        };
        match result {
            Ok(()) => {
                if let Some(o) = &mut self.open {
                    o.status = server.part_status(job, &p);
                    o.cut_since_update = false;
                }
                let code = p.barcode(job);
                self.info(match state {
                    PartState::Request => format!("{code}: the request is sent to the office."),
                    s => format!("{code}: {}.", s.name()),
                });
                self.token = None;
                self.refresh();
            }
            Err(e) => self.error(format!("The status is not saved: {e}")),
        }
    }

    /// A request for the machine (no part): "need more red vinyl".
    pub fn request_machine(&mut self, note: &str) {
        let Some(server) = self.as_operator() else { return };
        let machine = self.machine_name();
        match server.add_request(PROGRAM, &machine, None, None, note) {
            Ok(_) => {
                self.info("The request is sent to the office.");
                self.token = None;
                self.refresh();
            }
            Err(e) => self.error(format!("The request is not sent: {e}")),
        }
    }

    /// The window is closing: true if it can close now.
    pub fn can_quit(&mut self) -> bool {
        if self.quit {
            return true;
        }
        let ask = self
            .open
            .as_ref()
            .is_some_and(|o| o.cut_since_update && o.status.state == PartState::InProduction);
        if ask {
            if !matches!(self.modal, Some(Modal::Leave(_))) {
                self.modal = Some(Modal::Leave(Then::Quit));
            }
            false
        } else {
            true
        }
    }

    /// Reads the installers folder of the job server: at the start, then
    /// every 10 minutes.
    pub fn check_update(&mut self) {
        if let Some(server) = &self.server {
            self.update
                .poll(server.root(), "GinkgoCutFL", env!("CARGO_PKG_VERSION"));
        }
    }

    /// Starts the installer and quits (the installer starts GinkgoCutFL
    /// again). Not while a part is in production after a cut.
    pub fn start_update(&mut self) {
        let Some(u) = self.update.update.clone() else { return };
        let busy = self
            .open
            .as_ref()
            .is_some_and(|o| o.cut_since_update && o.status.state == PartState::InProduction);
        if busy {
            self.error("Finish the part first (Done, Problem or Request), then update.");
            return;
        }
        match shop_job::update::run_installer(&u.installer) {
            Ok(()) => self.quit = true,
            Err(e) => self.error(format!("The update cannot start: {}: {e}", u.installer.display())),
        }
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        self.check_update();
        self.poll();
        ctx.request_repaint_after(POLL);
        if self
            .message
            .as_ref()
            .is_some_and(|m| !m.error && m.at.elapsed() > Duration::from_secs(10))
        {
            self.message = None;
        }
    }
}

/// Writes the bytes to the port of the cutter: a COM port, a printer of
/// Windows by its name (a RAW job, for a USB cutter that Windows sees as a
/// printer), a shared printer or a file (`cut_formats::port`, as GinkgoCut).
pub fn send_bytes(port: &str, data: &[u8]) -> std::io::Result<()> {
    cut_formats::port::send_bytes(port, "GinkgoCutFL", data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::tests::server_with_part;

    fn app_on(server_root: &std::path::Path, port: &std::path::Path) -> FlApp {
        let mut s = Settings {
            operator: "Ana".into(),
            cutter: 0,
            ..Default::default()
        };
        s.cutters[0].port = port.to_string_lossy().to_string();
        let mut app = FlApp::new(s, Some(server_root.to_path_buf()));
        app.server = app.server.take().map(|s| s.with_name("VINYL-PC"));
        app
    }

    /// A port that starts with `\\` but is not a device (a shared printer
    /// such as `\\localhost\Cutter`) is made, like a print job. Before, it
    /// was opened like a COM port and failed with "cannot find the file
    /// specified" (os error 2) at the shop. `\\?\C:\…` starts with `\\` too
    /// and shows the same thing without a printer. (The rules are tested in
    /// `cut_formats::port`.)
    #[test]
    fn a_shared_printer_port_is_made_not_opened() {
        assert!(send_bytes("", b"IN;").is_err());
        if cfg!(windows) {
            let dir = crate::part::tests::temp_folder("unc-port");
            let new = format!(r"\\?\{}", dir.join("new.plt").display());
            send_bytes(&new, b"IN;").unwrap();
            assert_eq!(std::fs::read(dir.join("new.plt")).unwrap(), b"IN;");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// A newer GinkgoCutFL in the installers folder of the job server shows
    /// the update bar (GinkgoCut's does not); Later hides it; no update
    /// starts while a part is in production after a cut.
    #[test]
    fn a_newer_floor_program_on_the_server() {
        let (_office, n, root) = server_with_part("update");
        let dir = root.join(shop_job::update::INSTALLERS);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("GinkgoCut-99.0.0-setup.exe"), b"x").unwrap();
        let mut app = app_on(&root, &root.join("cut.plt"));
        app.check_update();
        assert!(app.update.update.is_none(), "GinkgoCut is not GinkgoCutFL");
        std::fs::write(dir.join("GinkgoCutFL-99.0.0-setup.exe"), b"x").unwrap();
        app.update.reset();
        app.check_update();
        assert_eq!(
            app.update.update.as_ref().map(|u| u.version.to_string()),
            Some("99.0.0".into())
        );
        // A part in production after a cut: the update waits.
        app.open_part(n, 1);
        if let Some(o) = &mut app.open {
            o.cut_since_update = true;
            o.status.state = PartState::InProduction;
        }
        app.start_update();
        assert!(!app.quit, "no update while a part is in production");
        assert!(
            app.message
                .as_ref()
                .is_some_and(|m| m.text.contains("Finish the part first"))
        );
        app.update.later();
        assert!(app.update.update.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn uji_bridge_sends_the_floor_cuts_and_reports() {
        let (office, n, root) = server_with_part("flow");
        let port = root.join("cutter.plt");
        let mut app = app_on(&root, &port);
        assert!(app.server.is_some());
        assert!(app.modal.is_none(), "the operator is known");

        // The queue of the vinyl machines has the part (the job must be
        // approved).
        let mut job = office.load_job(n).unwrap();
        job.status = JobStatus::Approved;
        office.save_job(&job).unwrap();
        app.refresh();
        assert_eq!(app.queue.len(), 1);
        assert_eq!(app.queue[0].state, PartState::Waiting);

        // Scan the sheet; a second read of the same sheet does nothing.
        app.scan(&format!("{n}-01"));
        let o = app.open.as_ref().expect("the part is open");
        assert_eq!(o.colors.len(), 2);
        assert_eq!(o.colors[0].material, "oracal-651", "from the part material");
        app.scan(&format!("{n}-01"));
        assert!(app.modal.is_none());

        // Cut the first color: the cutter gets HPGL, the part is in
        // production, and the operator is asked how it went.
        let red = app.open.as_ref().unwrap().colors[0].rgb;
        app.cut(red, 0);
        let sent = std::fs::read_to_string(&port).unwrap();
        assert!(sent.starts_with("IN;"), "{sent}");
        assert!(sent.contains("PD"));
        assert!(matches!(app.modal, Some(Modal::AfterCut { .. })));
        let p = office.load_job(n).unwrap().parts[0].clone();
        let st = office.part_status(n, &p);
        assert_eq!(st.state, PartState::InProduction);
        assert_eq!(st.by, "Ana @ VINYL-PC");

        // Scanning another sheet now asks first.
        app.modal = None;
        app.scan(&format!("{n}-02"));
        assert!(matches!(app.modal, Some(Modal::Leave(Then::Open(_, 2)))));
        app.modal = None;
        assert!(!app.can_quit(), "closing asks too");
        app.modal = None;

        // A request: the part shows Request and the office sees it.
        app.set_state(PartState::Request, "Need more red vinyl");
        assert_eq!(office.part_status(n, &p).state, PartState::Request);
        let open = office.requests(true);
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].note, "Need more red vinyl");
        assert_eq!(app.my_requests.len(), 1);
        // The office answers; the floor shows it.
        office.answer_request(&open[0].id, "On the shelf by the door").unwrap();
        app.token = None;
        app.last_poll = None;
        app.poll();
        let r = &app.open.as_ref().unwrap().requests[0];
        assert_eq!(r.answer, "On the shelf by the door");

        // Done: the queue shows it, and leaving asks nothing.
        app.set_state(PartState::Done, "");
        assert_eq!(office.part_status(n, &p).state, PartState::Done);
        assert!(app.can_quit());
        assert_eq!(app.queue[0].state, PartState::Done);

        // A request for the machine, with no part.
        app.request_machine("New blade for the Vevor");
        assert_eq!(office.requests(true)[0].job, None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn settings_of_a_color_and_the_test_cut() {
        let (_office, n, root) = server_with_part("colors");
        let port = root.join("cutter.plt");
        let mut app = app_on(&root, &port);
        app.open_part(n, 1);
        // Another force for this color, saved for the material.
        if let Some(o) = &mut app.open {
            o.colors[0].preset.force = 123;
            o.colors[0].edited = true;
        }
        let red = app.open.as_ref().unwrap().colors[0].rgb;
        let (_, cutter) = app.for_color(red).unwrap();
        assert_eq!(cutter.force, 123);
        app.save_color_preset(0);
        assert_eq!(app.settings.preset("oracal-651").unwrap().0.force, 123);
        assert!(app.color_seconds(red) > 0.0);

        app.test_cut(None);
        let sent = std::fs::read_to_string(&port).unwrap();
        assert!(sent.contains("FS123;"), "{sent}");

        // No port: a clear message, nothing is sent.
        app.settings.cutters[0].port.clear();
        app.cut(red, 0);
        assert!(app.message.as_ref().unwrap().error);
        assert!(app.modal.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
