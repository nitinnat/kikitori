//! Settings that survive a restart, kept as JSON in the app's config directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// Text sizes offered in the menu, as a scale of the default.
pub const SIZES: [(&str, f64); 4] = [
    ("Small", 0.75),
    ("Medium", 1.0),
    ("Large", 1.25),
    ("Extra large", 1.5),
];

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub captions: bool,
    pub readings: bool,
    pub roman: bool,
    pub translation: bool,
    /// Index into `SIZES`.
    pub size: usize,
    /// The caption window's position and size in physical pixels.
    pub frame: Option<(i32, i32, u32, u32)>,
    /// The id of the installed pack last chosen.
    pub pack: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            captions: true,
            readings: true,
            roman: true,
            translation: true,
            size: 1,
            frame: None,
            pack: None,
        }
    }
}

fn path(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("settings.json"))
}

impl Settings {
    /// The saved settings, or the defaults if there are none or they cannot be read.
    pub fn load(app: &AppHandle) -> Self {
        let saved = path(app)
            .ok()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|json| serde_json::from_slice::<Self>(&json).ok())
            .unwrap_or_default();
        Self {
            size: saved.size.min(SIZES.len() - 1),
            ..saved
        }
    }

    pub fn save(&self, app: &AppHandle) {
        let save = || -> Result<(), Box<dyn std::error::Error>> {
            let path = path(app)?;
            std::fs::create_dir_all(path.parent().unwrap())?;
            Ok(std::fs::write(path, serde_json::to_vec_pretty(self)?)?)
        };
        if let Err(e) = save() {
            eprintln!("saving settings: {e}");
        }
    }
}
