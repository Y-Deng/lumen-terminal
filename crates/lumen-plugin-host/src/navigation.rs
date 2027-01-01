//! Pane-scoped endpoints. Receipt names and v1 routing never reach the GUI.
use lumen_protocol::{compat, DRAFT_DESCRIPTOR, EDITOR_DESCRIPTOR, RETURN_RECEIPT};
use std::{io, path::Path};

pub fn is_editor(dir: &Path) -> bool {
    [EDITOR_DESCRIPTOR, compat::LEGACY_EDITOR]
        .iter()
        .any(|file| dir.join(file).symlink_metadata().is_ok_and(|m| m.is_file()))
}

pub fn notify_return(dir: &Path, ticket: &str) -> io::Result<()> {
    // v1 clients announce their own draft receiver. Never publish the same
    // ticket to two clients, and never follow a link at the target pathname.
    let legacy = !dir.join(DRAFT_DESCRIPTOR).exists() && dir.join(compat::LEGACY_DRAFT).is_file();
    let file = if legacy {
        compat::LEGACY_RETURN
    } else {
        RETURN_RECEIPT
    };
    let tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(tmp.as_file(), &serde_json::json!({"ticket":ticket}))?;
    tmp.persist(dir.join(file)).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn receipts_follow_only_the_active_protocol() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for (legacy, current, expected) in [
            (false, false, RETURN_RECEIPT),
            (true, false, compat::LEGACY_RETURN),
            (true, true, RETURN_RECEIPT),
        ] {
            if legacy {
                fs::write(dir.join(compat::LEGACY_DRAFT), "{}").unwrap();
            }
            if current {
                fs::write(dir.join(DRAFT_DESCRIPTOR), "{}").unwrap();
            }
            notify_return(dir, "first").unwrap();
            notify_return(dir, "next").unwrap();
            assert_eq!(
                fs::read_to_string(dir.join(expected)).unwrap(),
                r#"{"ticket":"next"}"#
            );
            fs::remove_file(dir.join(expected)).unwrap();
            assert!(
                !dir.join(RETURN_RECEIPT).exists() && !dir.join(compat::LEGACY_RETURN).exists()
            );
        }
    }
}
