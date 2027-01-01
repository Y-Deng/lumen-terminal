//! Frozen v1 wire spellings. No application code or file I/O here.
use super::{PresentationControl, RICH_PIXEL_RATIO};
pub const LEGACY_TERMINAL: &str = "LumenIced";
pub const LEGACY_EDITOR: &str = "nvim-editor.json";
pub const LEGACY_DRAFT: &str = "lcode-editor.json";
pub const LEGACY_RETURN: &str = "lcode-return.json";

pub enum Control {
    Other,
    Invalid,
    Valid(PresentationControl),
}
pub fn presentation(value: serde_json::Value) -> Control {
    // Compatibility with existing pinned launchers. New launchers send the
    // application-neutral control below; no product names reach the VT core.
    let control = if value["app"] == "opencode" {
        match value["event"].as_str() {
            Some("start") => PresentationControl::start(true, RICH_PIXEL_RATIO),
            Some("stop") => PresentationControl::stop(),
            _ => return Control::Invalid,
        }
    } else if value["control"] == "presentation" {
        let Ok(control) = serde_json::from_value::<PresentationControl>(value) else {
            return Control::Invalid;
        };
        control
    } else {
        return Control::Other;
    };
    Control::Valid(control)
}
