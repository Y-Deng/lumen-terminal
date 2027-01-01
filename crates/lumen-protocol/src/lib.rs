//! Logical cell metrics are independent of image sampling density and window DPI.
//! Rust, Lua and TypeScript consume the same integrations/display-metrics.json.
include!(concat!(env!("OUT_DIR"), "/metrics.rs"));

use serde::{Deserialize, Serialize};

/// Passive data only. A source is a literal for copying, never a command or a
/// request to open a local path. Pixel transfer is separate from this record.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectKind {
    Math,
    Image,
    Pdf,
    Table,
    Plot,
    Code,
    Heading,
    Paragraph,
    Tikz,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ObjectInfo {
    pub kind: ObjectKind,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

impl ObjectInfo {
    pub fn valid(&self) -> bool {
        self.source.len() <= 65536
            && !self.source.contains(['\0', '\x1b'])
            && self.origin.as_ref().is_none_or(|s| s.len() <= 4096)
    }
}

/// The last reserved row is at the current cursor when the packet arrives.
/// Each asset is a single-use handoff inside the owning PTY's private directory.
#[derive(Serialize, Deserialize)]
pub struct ShowPacket {
    pub v: u8,
    pub asset: String,
    pub columns: u16,
    pub rows: u16,
    pub object: ObjectInfo,
}

pub const SHOW_PREFIX: &[u8] = b"show;";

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
        Self::decode(bytes, None)
    }
    /// Parsing a well-formed event never grants authority to switch panes.
    pub fn authorized(bytes: &[u8], expected: &str) -> Option<Self> {
        if expected.is_empty() {
            return None;
        }
        Self::decode(bytes, Some(expected))
    }
    fn decode(bytes: &[u8], expected: Option<&str>) -> Option<Self> {
        #[derive(Deserialize)]
        struct Packet {
            control: String,
            #[serde(rename = "navToken")]
            token: Option<String>,
            #[serde(flatten)]
            event: EditorNavigation,
        }
        if bytes.len() > 512 || bytes.first() != Some(&b'{') {
            return None;
        }
        let packet: Packet = serde_json::from_slice(bytes).ok()?;
        if packet.control != "editor-navigation"
            || expected.is_some_and(|s| packet.token.as_deref() != Some(s))
        {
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

/// Current identity and editor endpoint names. Old wire spellings are
/// accepted only by the compatibility decoder.
pub const TERMINAL_NAME: &str = "Lumen";
pub const EDITOR_DESCRIPTOR: &str = "editor.json";
pub const DRAFT_DESCRIPTOR: &str = "draft.json";
pub const RETURN_RECEIPT: &str = "return.json";
pub mod compat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewOwner {
    #[serde(alias = "nvim")]
    Editor,
    Plugin,
}

/// GUI descriptors never select files or commands. A session ID is the
/// complete variable part of the name under the terminal's private root.
pub fn view_session(bytes: &[u8], token: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "camelCase")]
    struct Open {
        control: String,
        nav_token: String,
        session: String,
    }
    if token.is_empty() || bytes.len() > 256 || !bytes.windows(8).any(|w| w == b"gui-view") {
        return None;
    }
    let m: Open = serde_json::from_slice(bytes).ok()?;
    (m.control == "gui-view"
        && m.nav_token == token
        && m.session.len() == 32
        && m.session.bytes().all(|b| b.is_ascii_hexdigit()))
    .then_some(m.session)
}
#[test]
fn reject_foreign_view_or_file_path() {
    let msg =
        br#"{"control":"gui-view","navToken":"a","session":"00112233445566778899aabbccddeeff"}"#;
    assert!(view_session(msg, "a").is_some());
    assert!(view_session(msg, "b").is_none());
    assert!(view_session(
        br#"{"control":"gui-view","navToken":"a","session":"../file"}"#,
        "a"
    )
    .is_none());
}
