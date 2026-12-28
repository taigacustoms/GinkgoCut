//! The user settings: kept in `settings.json` in the GinkgoCut folder of
//! the configuration folder of the user.

use std::path::PathBuf;

use cut_formats::CutterProfile;
use cut_model::materials::{CutPreset, CutterFamily, Material, SavedPreset};
use cut_model::quote::Pricing;
use serde::{Deserialize, Serialize};

use crate::ribbon::RibbonTab;

/// Length units of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Units {
    #[default]
    Inch,
    Mm,
    Cm,
}

impl Units {
    pub const ALL: [Units; 3] = [Units::Inch, Units::Mm, Units::Cm];

    pub fn per_mm(self) -> f64 {
        match self {
            Units::Inch => 1.0 / 25.4,
            Units::Mm => 1.0,
            Units::Cm => 0.1,
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Units::Inch => "in",
            Units::Mm => "mm",
            Units::Cm => "cm",
        }
    }

    pub fn decimals(self) -> usize {
        match self {
            Units::Inch => 3,
            Units::Mm => 1,
            Units::Cm => 2,
        }
    }

    pub fn fmt(self, mm: f64) -> String {
        format!("{:.*} {}", self.decimals(), mm * self.per_mm(), self.suffix())
    }

    /// The step of the number fields, in the unit.
    pub fn step(self) -> f64 {
        match self {
            Units::Inch => 0.01,
            Units::Mm => 0.5,
            Units::Cm => 0.05,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark_mode: bool,
    pub units: Units,
    pub ribbon_tab: RibbonTab,
    pub ribbon_collapsed: bool,
    pub text_scale: f32,
    pub cutters: Vec<CutterProfile>,
    pub cutter: usize,
    /// The name of the current machine (see `upgrade`).
    pub cutter_name: String,
    pub recent: Vec<PathBuf>,
    pub show_grid: bool,
    pub snap_to_grid: bool,
    /// The grid spacing, mm.
    pub grid_mm: f64,
    pub show_properties: bool,
    pub show_layers: bool,
    /// The font of new text.
    pub last_font: String,
    pub show_rulers: bool,
    /// Moves and new shapes snap to guides and to the edges and centers of
    /// other objects.
    pub snap_guides: bool,
    /// The vinyl library: the built-in materials (with the user's changes,
    /// such as prices) and the user's own materials.
    pub materials: Vec<Material>,
    /// Cut settings saved for a material on a cutter.
    pub saved_presets: Vec<SavedPreset>,
    /// The material of a new design.
    pub default_material: String,
    pub pricing: Pricing,
    /// The fields of the job sheet (Job #, Customer and so on).
    pub job_fields: Vec<String>,
    /// The name of the shop, on the job sheets.
    pub shop_name: String,
    /// The job server of the last part opened from Uji-Bridge: GinkgoCut
    /// looks in its installers folder for a newer GinkgoCut.
    pub job_server: String,
    /// The media of the last new design (the New Design window starts
    /// with it).
    pub new_media: Option<cut_model::Media>,
    /// The machine of the last new design, by name (the list of machines
    /// can change between two new designs).
    pub new_cutter: String,
    /// The version of the settings file (for updates of older files). A
    /// file without it is from version 1 (0 here), not the newest.
    #[serde(default)]
    pub version: u32,
}

/// The version of the settings that this program writes.
const SETTINGS_VERSION: u32 = 2;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            dark_mode: true,
            units: Units::Inch,
            ribbon_tab: RibbonTab::Design,
            ribbon_collapsed: false,
            text_scale: 1.0,
            cutters: CutterProfile::builtin(),
            cutter: 0,
            cutter_name: String::new(),
            recent: Vec::new(),
            show_grid: true,
            snap_to_grid: false,
            grid_mm: 25.4,
            show_properties: true,
            show_layers: true,
            last_font: String::new(),
            show_rulers: true,
            snap_guides: true,
            materials: cut_model::materials::library(),
            saved_presets: Vec::new(),
            default_material: "oracal-651".into(),
            pricing: Pricing::default(),
            job_fields: ["Job #", "Customer", "Phone", "Due date", "Notes"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            shop_name: String::new(),
            job_server: String::new(),
            new_media: None,
            new_cutter: String::new(),
            version: SETTINGS_VERSION,
        }
    }
}

impl Settings {
    pub fn cutter(&self) -> CutterProfile {
        self.cutters
            .get(self.cutter)
            .cloned()
            .unwrap_or_else(|| CutterProfile::builtin()[0].clone())
    }

    /// The material `id`.
    pub fn material(&self, id: &str) -> Option<&Material> {
        cut_model::materials::find(&self.materials, id)
    }

    /// The settings saved for `material` on the current cutter.
    pub fn saved_preset(&self, material: &str) -> Option<CutPreset> {
        let cutter = self.cutter().name;
        self.saved_presets
            .iter()
            .find(|s| s.cutter == cutter && s.material == material)
            .map(|s| s.preset)
    }

    /// Adds the materials of the library that a settings file from an older
    /// version does not have.
    fn add_new_materials(&mut self) {
        for m in cut_model::materials::library() {
            if self.material(&m.id).is_none() {
                self.materials.push(m);
            }
        }
        // Machines that a newer version added (Cricut).
        for c in CutterProfile::builtin() {
            if !self.cutters.iter().any(|x| x.name == c.name) {
                self.cutters.push(c);
            }
        }
        // Version 2: the media of the machines (a file of version 1 has none,
        // so its built-in machines get the values of the library).
        if self.version < 2 {
            for c in &mut self.cutters {
                if let Some(b) = CutterProfile::builtin().into_iter().find(|b| b.name == c.name) {
                    c.media = b.media;
                    c.max_width_mm = b.max_width_mm;
                    c.roll_feeder = b.roll_feeder;
                }
            }
            self.version = SETTINGS_VERSION;
        }
    }
}

/// The family of a cutter language (the units of its force and speed).
pub fn family(l: cut_formats::Language) -> CutterFamily {
    match l {
        cut_formats::Language::Hpgl | cut_formats::Language::CammGl | cut_formats::Language::Cricut => {
            CutterFamily::Grams
        }
        cut_formats::Language::GpGl => CutterFamily::Graphtec,
        cut_formats::Language::Silhouette => CutterFamily::Silhouette,
    }
}

/// The GinkgoCut folder of the user's configuration folder.
pub fn folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("GinkgoCut"))
}

/// Updates settings read from an older file.
pub fn upgrade(mut s: Settings) -> Settings {
    s.add_new_materials();
    // The current machine by its name, if the list changed.
    if let Some(i) = s
        .cutters
        .iter()
        .position(|c| !s.cutter_name.is_empty() && c.name == s.cutter_name)
    {
        s.cutter = i;
    }
    s.cutter = s.cutter.min(s.cutters.len().saturating_sub(1));
    s
}

pub fn load() -> Settings {
    // Tests never read or write the settings of the user.
    if cfg!(test) {
        return Settings::default();
    }
    let Some(f) = folder() else {
        return Settings::default();
    };
    let s: Settings = std::fs::read_to_string(f.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    upgrade(s)
}

pub fn save(s: &Settings) {
    if cfg!(test) {
        return;
    }
    let Some(f) = folder() else {
        return;
    };
    let _ = std::fs::create_dir_all(&f);
    if let Ok(text) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(f.join("settings.json"), text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_settings_file_gets_the_media_of_the_machines() {
        // A file of version 1: no media of the machines, no version.
        let mut old = Settings::default();
        for c in &mut old.cutters {
            c.media = cut_formats::MediaKind::Roll;
            c.roll_feeder = false;
        }
        old.cutters.retain(|c| c.language != cut_formats::Language::Cricut);
        let mut json: serde_json::Value = serde_json::to_value(&old).unwrap();
        json.as_object_mut().unwrap().remove("version");
        let read: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(read.version, 0);
        let s = upgrade(read);
        let cameo = s
            .cutters
            .iter()
            .find(|c| c.language == cut_formats::Language::Silhouette)
            .unwrap();
        assert_eq!(cameo.media, cut_formats::MediaKind::Mat);
        assert!(cameo.roll_feeder);
        assert!(
            s.cutters.iter().any(|c| c.language == cut_formats::Language::Cricut),
            "Cricut added"
        );
        assert_eq!(s.version, SETTINGS_VERSION);
    }
}
