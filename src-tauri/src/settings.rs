//! Settings stored as JSON in the data directory.
use crate::types::Settings;
use std::path::Path;

pub fn load(dir: &Path) -> Settings {
    std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(dir: &Path, s: &Settings) -> Result<(), String> {
    let tmp = dir.join("settings.json.tmp");
    let json = serde_json::to_vec_pretty(s).map_err(|_| "Could not encode the settings.".to_string())?;
    std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, dir.join("settings.json"))).map_err(|e| format!("Could not save the settings: {e}."))
}
