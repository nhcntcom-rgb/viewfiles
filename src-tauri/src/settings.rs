//! Settings: one JSON file in the app config folder. Nothing here talks to the network.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folders kept in the name index. Empty means the user's home folder.
    pub index_roots: Vec<String>,
    pub show_hidden: bool,
    /// Pinned folders in the sidebar (NAS shares, projects).
    pub pinned: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { index_roots: Vec::new(), show_hidden: false, pinned: Vec::new() }
    }
}

fn file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("viewfiles").join("settings.json"))
}

pub fn load() -> Settings {
    file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(s: &Settings) -> Result<(), String> {
    let f = file().ok_or("no config folder")?;
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    std::fs::write(f, serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

impl Settings {
    pub fn roots(&self) -> Vec<PathBuf> {
        if self.index_roots.is_empty() {
            dirs::home_dir().into_iter().collect()
        } else {
            self.index_roots.iter().map(PathBuf::from).collect()
        }
    }
}
