use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub scale: f64,
    pub chinese_font: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            scale: 1.,
            chinese_font: String::new(),
        }
    }
}
impl Settings {
    pub fn read(path: &Path) -> Self {
        let data = std::fs::read(path).unwrap_or_default();
        let mut settings = serde_json::from_slice::<Self>(&data).unwrap_or_else(|_| Self {
            scale: serde_json::from_slice::<f64>(&data).unwrap_or(1.),
            ..Self::default()
        });
        settings.scale = if settings.scale.is_finite() {
            settings.scale.clamp(0.75, 2.5)
        } else {
            1.
        };
        settings
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_vec_pretty(self)?)
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn legacy_zoom_migrates_and_font_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("display.json");
        std::fs::write(&file, "1.3").unwrap();
        let mut settings = super::Settings::read(&file);
        assert_eq!(settings.scale, 1.3);
        settings.chinese_font = "Microsoft YaHei".into();
        settings.save(&file).unwrap();
        let reloaded = super::Settings::read(&file);
        assert_eq!(reloaded.scale, 1.3);
        assert_eq!(reloaded.chinese_font, "Microsoft YaHei");
    }
}
