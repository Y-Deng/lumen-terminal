//! Logical cell metrics are independent of image sampling density and window DPI.
//! Rust, Lua and TypeScript consume the same integrations/display-metrics.json.
include!(concat!(env!("OUT_DIR"), "/metrics.rs"));

use serde::{Deserialize, Serialize};

/// Application-neutral presentation negotiation inside OSC 777. The terminal
/// owns its grid; an adapter can request dense image reports and key passthrough.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresentationControl {
    pub control: String,
    pub event: String,
    #[serde(default)]
    pub capture_keys: bool,
    #[serde(default = "one")]
    pub pixel_ratio: f32,
}
fn one() -> f32 {
    1.
}
impl PresentationControl {
    pub fn start(capture_keys: bool, pixel_ratio: f32) -> Self {
        Self {
            control: "presentation".into(),
            event: "start".into(),
            capture_keys,
            pixel_ratio,
        }
    }
    pub fn stop() -> Self {
        Self {
            control: "presentation".into(),
            event: "stop".into(),
            capture_keys: false,
            pixel_ratio: 1.,
        }
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EditorNavigation {
    Jumped { origin: String, ticket: String },
    Return,
}

impl EditorNavigation {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        struct Packet {
            control: String,
            #[serde(flatten)]
            event: EditorNavigation,
        }
        if bytes.len() > 512 || bytes.first() != Some(&b'{') {
            return None;
        }
        let packet: Packet = serde_json::from_slice(bytes).ok()?;
        if packet.control != "editor-navigation" {
            return None;
        }
        if let Self::Jumped { origin, ticket } = &packet.event {
            let suffix = origin.strip_prefix("lumen-preview-")?;
            if !(1..=32).contains(&suffix.len())
                || !suffix.bytes().all(|b| b.is_ascii_alphanumeric())
                || ticket.len() != 32
                || !ticket
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return None;
            }
        }
        Some(packet.event)
    }
}
