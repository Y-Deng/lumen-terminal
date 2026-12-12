use serde::{Deserialize, Serialize};
use std::path::Path;

pub fn version_label(root: &Path) -> String {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Manifest {
        version: String,
        source_commit: Option<String>,
    }
    let manifest = std::fs::read(root.join("manifest.json"))
        .ok()
        .and_then(|data| serde_json::from_slice::<Manifest>(&data).ok());
    let runtime = manifest.map_or_else(
        || "未标记".into(),
        |manifest| match manifest.source_commit.as_deref().and_then(|s| s.get(..8)) {
            Some(commit) => format!("{} ({commit})", manifest.version),
            None => manifest.version,
        },
    );
    format!("程序 {} · 运行时 {runtime}", env!("CARGO_PKG_VERSION"))
}

/// Move only the glyph origin to physical pixels. Keep the terminal grid, font
/// size, hit testing and formula geometry unchanged, including fractional zoom.
pub fn snap_text_origin(position: iced::Point, pixel_scale: f32) -> iced::Point {
    if !pixel_scale.is_finite() || pixel_scale <= 0. {
        return position;
    }
    iced::Point::new(
        (position.x * pixel_scale).round() / pixel_scale,
        (position.y * pixel_scale).round() / pixel_scale,
    )
}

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
    fn ui_renderer_preserves_srgb_coverage_and_snaps_borders() {
        let gray = iced::advanced::graphics::color::pack(iced::Color::from_rgb(0.5, 0.5, 0.5));
        assert_eq!(gray.components(), [0.5, 0.5, 0.5, 1.]);
        assert!(iced::advanced::renderer::Quad::default().snap);
    }
    #[test]
    fn text_origin_uses_physical_pixels_without_accumulated_grid_drift() {
        for scale in [0.75, 1., 1.2, 1.25, 1.5, 1.8, 2., 2.5, 3.75] {
            for col in 0..400 {
                let original = iced::Point::new(3.25 + col as f32 * 9., 21.75);
                let snapped = super::snap_text_origin(original, scale);
                for (source, result) in [(original.x, snapped.x), (original.y, snapped.y)] {
                    let physical = result * scale;
                    assert!((physical - physical.round()).abs() < 0.002);
                    assert!(((result - source) * scale).abs() <= 0.501);
                }
            }
        }
        assert_eq!(
            super::snap_text_origin(iced::Point::ORIGIN, f32::NAN),
            iced::Point::ORIGIN
        );
    }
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
