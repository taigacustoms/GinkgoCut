//! The settings of GinkgoCutFL on this computer (`%APPDATA%\GinkgoCutFL\
//! settings.json`): the job server, the operator, the cutters and their
//! ports, the cut settings saved for each material, and which cutter runs
//! each machine name of the job server.
//!
//! On the first start the cutters, the materials and the saved cut settings
//! come from GinkgoCut on the same computer (if it is installed), so the
//! cutter setup is done once.

use std::path::PathBuf;

use cut_formats::CutterProfile;
use cut_model::Media;
use cut_model::materials::{CutPreset, CutterFamily, Material, SavedPreset};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The job server folder (for example `\\nas\jobs`).
    pub server: String,
    /// The name of the operator, on each status and request.
    pub operator: String,
    pub cutters: Vec<CutterProfile>,
    /// The cutter now (an index of `cutters`).
    pub cutter: usize,
    /// The cutter profile for each machine name of the job server
    /// (`Vevor 56"` → `Generic HPGL cutter…`), learned when the operator
    /// chooses a cutter for a part.
    pub machine_map: Vec<(String, String)>,
    pub materials: Vec<Material>,
    pub saved_presets: Vec<SavedPreset>,
    /// The vinyl on each cutter: cutter name → media.
    pub media: Vec<(String, Media)>,
    pub dark_mode: bool,
    pub text_scale: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            server: String::new(),
            operator: String::new(),
            cutters: CutterProfile::builtin(),
            cutter: 0,
            machine_map: Vec::new(),
            materials: cut_model::materials::library(),
            saved_presets: Vec::new(),
            media: Vec::new(),
            dark_mode: true,
            text_scale: 1.15,
        }
    }
}

/// The family of a cutter language (the units of its force and speed), as
/// in GinkgoCut.
pub fn family(l: cut_formats::Language) -> CutterFamily {
    match l {
        cut_formats::Language::Hpgl | cut_formats::Language::CammGl | cut_formats::Language::Cricut => {
            CutterFamily::Grams
        }
        cut_formats::Language::GpGl => CutterFamily::Graphtec,
        cut_formats::Language::Silhouette => CutterFamily::Silhouette,
    }
}

impl Settings {
    pub fn cutter(&self) -> CutterProfile {
        self.cutters
            .get(self.cutter)
            .cloned()
            .unwrap_or_else(|| CutterProfile::builtin()[0].clone())
    }

    pub fn material(&self, id: &str) -> Option<&Material> {
        cut_model::materials::find(&self.materials, id)
    }

    /// The settings saved for `material` on the cutter now.
    pub fn saved_preset(&self, material: &str) -> Option<CutPreset> {
        let cutter = self.cutter().name;
        self.saved_presets
            .iter()
            .find(|s| s.cutter == cutter && s.material == material)
            .map(|s| s.preset)
    }

    /// The cut settings of `material` on the cutter now: the saved ones,
    /// else the library values. True if saved.
    pub fn preset(&self, material: &str) -> Option<(CutPreset, bool)> {
        if let Some(p) = self.saved_preset(material) {
            return Some((p, true));
        }
        let fam = family(self.cutter().language);
        self.material(material).map(|m| (m.preset(fam), false))
    }

    /// Saves `preset` for `material` on the cutter now.
    pub fn save_preset(&mut self, material: &str, preset: CutPreset) {
        let cutter = self.cutter().name;
        self.saved_presets
            .retain(|s| !(s.cutter == cutter && s.material == material));
        self.saved_presets.push(SavedPreset {
            cutter,
            material: material.to_string(),
            preset,
        });
    }

    /// The cutter of a machine name of the job server, if known.
    pub fn cutter_for_machine(&self, machine: &str) -> Option<usize> {
        let name = &self.machine_map.iter().find(|(m, _)| m == machine)?.1;
        self.cutters.iter().position(|c| &c.name == name)
    }

    pub fn remember_machine(&mut self, machine: &str) {
        if machine.trim().is_empty() {
            return;
        }
        let cutter = self.cutter().name;
        self.machine_map.retain(|(m, _)| m != machine);
        self.machine_map.push((machine.to_string(), cutter));
    }

    /// The vinyl on the cutter now (a roll as wide as the cutter takes, or
    /// a 15 in roll).
    pub fn media(&self) -> Media {
        let c = self.cutter();
        if let Some((_, m)) = self.media.iter().find(|(n, _)| *n == c.name) {
            return m.clone();
        }
        let mut m = cut_model::design::presets_for(c.media == cut_formats::MediaKind::Mat && !c.roll_feeder)
            .into_iter()
            .rfind(|m| c.max_width_mm <= 0.0 || m.width_mm <= c.max_width_mm + 0.5)
            .unwrap_or_default();
        if c.max_width_mm <= 0.0 && m.roll {
            m = cut_model::design::presets_for(false)
                .into_iter()
                .find(|x| (x.width_mm - 381.0).abs() < 1.0)
                .unwrap_or(m);
        }
        m
    }

    pub fn set_media(&mut self, m: Media) {
        let c = self.cutter().name;
        self.media.retain(|(n, _)| *n != c);
        self.media.push((c, m));
    }

    /// The materials that match a text of the job ("Oracal 651 white"):
    /// the best first.
    pub fn match_material(&self, text: &str) -> Option<String> {
        let t = text.to_lowercase();
        if t.trim().is_empty() {
            return None;
        }
        self.materials
            .iter()
            .map(|m| {
                let words = format!("{} {}", m.brand, m.name).to_lowercase();
                let score = words
                    .split_whitespace()
                    .filter(|w| w.len() > 1 && t.contains(w))
                    .count();
                (score, m.id.clone())
            })
            .filter(|(s, _)| *s > 0)
            .max_by_key(|(s, _)| *s)
            .map(|(_, id)| id)
    }
}

fn base_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

pub fn folder() -> Option<PathBuf> {
    Some(base_folder()?.join("GinkgoCutFL"))
}

/// The cutters, materials and saved cut settings of GinkgoCut on this
/// computer, if it has a settings file.
fn from_ginkgocut(s: &mut Settings) {
    let Some(f) = base_folder().map(|b| b.join("GinkgoCut").join("settings.json")) else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(f) else {
        return;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    if let Some(c) = v
        .get("cutters")
        .and_then(|c| serde_json::from_value::<Vec<CutterProfile>>(c.clone()).ok())
        .filter(|c| !c.is_empty())
    {
        s.cutters = c;
        s.cutter = v
            .get("cutter")
            .and_then(|x| x.as_u64())
            .map_or(0, |x| x as usize)
            .min(s.cutters.len() - 1);
    }
    if let Some(m) = v
        .get("materials")
        .and_then(|m| serde_json::from_value::<Vec<Material>>(m.clone()).ok())
        .filter(|m| !m.is_empty())
    {
        s.materials = m;
    }
    if let Some(p) = v
        .get("saved_presets")
        .and_then(|p| serde_json::from_value::<Vec<SavedPreset>>(p.clone()).ok())
    {
        s.saved_presets = p;
    }
}

pub fn load() -> Settings {
    if cfg!(test) {
        return Settings::default();
    }
    let file = folder().map(|f| f.join("settings.json"));
    match file.and_then(|f| std::fs::read_to_string(f).ok()) {
        Some(text) => serde_json::from_str(&text).unwrap_or_default(),
        None => {
            let mut s = Settings::default();
            from_ginkgocut(&mut s);
            s
        }
    }
}

pub fn save(s: &Settings) {
    if cfg!(test) {
        return;
    }
    let Some(f) = folder() else { return };
    let _ = std::fs::create_dir_all(&f);
    if let Ok(text) = serde_json::to_string_pretty(s) {
        let tmp = f.join(".settings.json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, f.join("settings.json"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_machines_and_materials() {
        let mut s = Settings::default();
        assert_eq!(s.match_material("Oracal 651 white").as_deref(), Some("oracal-651"));
        assert!(s.match_material("").is_none());
        let (p, saved) = s.preset("oracal-651").unwrap();
        assert!(!saved);
        let mut mine = p;
        mine.force += 10;
        s.save_preset("oracal-651", mine);
        assert_eq!(s.preset("oracal-651").unwrap(), (mine, true));

        s.cutter = 3;
        s.remember_machine("Silhouette Portrait");
        s.cutter = 0;
        assert_eq!(s.cutter_for_machine("Silhouette Portrait"), Some(3));
        assert_eq!(s.cutter_for_machine("Vevor 56\""), None);

        let m = s.media();
        assert!(m.roll && m.width_mm > 300.0);
        let mut narrow = m.clone();
        narrow.width_mm = 300.0;
        s.set_media(narrow);
        assert_eq!(s.media().width_mm, 300.0);
    }
}
