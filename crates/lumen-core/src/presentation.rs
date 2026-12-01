//! Normalize application adapters at the stream boundary. Neither key capture
//! nor image sampling density implies the other.
use lumen_protocol::{PresentationControl, CELL_H, CELL_W, RICH_PIXEL_RATIO};

#[derive(Debug, Clone, Copy)]
pub struct Presentation {
    pub capture_keys: bool,
    pixel_ratio: f32,
}
impl Default for Presentation {
    fn default() -> Self {
        Self {
            capture_keys: false,
            pixel_ratio: 1.,
        }
    }
}
impl Presentation {
    pub fn receive(&mut self, bytes: &[u8]) -> bool {
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            return false;
        };
        // Compatibility with existing pinned launchers. New launchers send the
        // application-neutral control below; no product names reach the VT core.
        let control = if value["app"] == "opencode" {
            match value["event"].as_str() {
                Some("start") => PresentationControl::start(true, RICH_PIXEL_RATIO),
                Some("stop") => PresentationControl::stop(),
                _ => return true,
            }
        } else if value["control"] == "presentation" {
            let Ok(control) = serde_json::from_value::<PresentationControl>(value) else {
                return true;
            };
            control
        } else {
            return false;
        };
        match control.event.as_str() {
            "stop" => *self = Self::default(),
            "start"
                if control.pixel_ratio.is_finite() && (1. ..=4.).contains(&control.pixel_ratio) =>
            {
                self.capture_keys = control.capture_keys;
                self.pixel_ratio = control.pixel_ratio;
            }
            _ => {}
        }
        true
    }
    pub fn cell_pixels(&self) -> (u16, u16) {
        (
            (CELL_W * self.pixel_ratio).round() as u16,
            (CELL_H * self.pixel_ratio).round() as u16,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn density_and_key_capture_are_independent_and_reset_together() {
        let mut mode = Presentation::default();
        for (keys, ratio) in [(true, 1.), (false, 3.), (true, 2.)] {
            assert!(mode
                .receive(&serde_json::to_vec(&PresentationControl::start(keys, ratio)).unwrap()));
            assert_eq!(mode.capture_keys, keys);
            assert_eq!(
                mode.cell_pixels(),
                ((CELL_W * ratio) as u16, (CELL_H * ratio) as u16)
            );
        }
        let previous = mode.cell_pixels();
        assert!(mode.receive(br#"{"control":"presentation","event":"start","pixel_ratio":999}"#));
        assert_eq!(mode.cell_pixels(), previous);
        assert!(!mode.receive(br#"{"v":3,"owner":"nvim"}"#));
        mode.receive(&serde_json::to_vec(&PresentationControl::stop()).unwrap());
        assert_eq!(mode.cell_pixels(), (9, 20));
        assert!(!mode.capture_keys);
    }
}
