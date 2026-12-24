use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerSettings {
    pub theme: String,
    pub stretch: String,
    pub ledge_height: f64,
    pub volume: f64,
    pub muted: bool,
    pub loop_media: bool,
    pub show_exif: bool,
    pub capture_with_margin: bool,
    pub slideshow: bool,
    pub slideshow_seconds: u64,
    pub always_on_top: bool,
    pub width: f64,
    pub height: f64,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub last_file: Option<String>,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            theme: "polaroid".to_string(),
            stretch: "fit".to_string(),
            ledge_height: 68.0,
            volume: 0.7,
            muted: false,
            loop_media: true,
            show_exif: true,
            capture_with_margin: true,
            slideshow: false,
            slideshow_seconds: 8,
            always_on_top: false,
            width: 820.0,
            height: 520.0,
            x: None,
            y: None,
            last_file: None,
        }
    }
}

impl PlayerSettings {
    fn settings_path() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(appdata).join("MascotPlayer").join("settings.json"))
    }

    pub fn load() -> Self {
        if let Some(path) = Self::settings_path()
            && let Ok(text) = fs::read_to_string(path)
            && let Ok(parsed) = serde_json::from_str::<Self>(&text)
        {
            return parsed;
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Some(path) = Self::settings_path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = fs::write(path, json);
            }
        }
    }
}
