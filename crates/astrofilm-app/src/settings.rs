//! Ajustes de la aplicación (solo en tu equipo: `~/.config/astrofilm/ajustes.json`).

use astrofilm_ai::ProviderConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub provider: ProviderConfig,
    #[serde(default)]
    pub recent: Vec<PathBuf>,
    #[serde(default = "yes")]
    pub snapping: bool,
    #[serde(default)]
    pub use_proxies: bool,
    #[serde(default = "yes")]
    pub autosave: bool,
    #[serde(default)]
    pub export_dir: Option<PathBuf>,
    /// Idioma de transcripción (vacío = automático).
    #[serde(default)]
    pub language: String,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: ProviderConfig::default(),
            recent: vec![],
            snapping: true,
            use_proxies: false,
            autosave: true,
            export_dir: None,
            language: String::new(),
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("astrofilm").join("ajustes.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = Self::path() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(p, serde_json::to_string_pretty(self).unwrap_or_default());
        }
    }

    pub fn push_recent(&mut self, p: PathBuf) {
        self.recent.retain(|x| x != &p);
        self.recent.insert(0, p);
        self.recent.truncate(8);
    }
}
