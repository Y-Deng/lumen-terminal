//! Package paths and isolated state locations. Never fall back to host editor data.
use std::path::{Path, PathBuf};

pub fn executable(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.into()
    }
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}

pub fn state_home() -> Result<PathBuf, String> {
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA")
            .filter(|p| !p.is_empty())
            .map(|p| PathBuf::from(p).join("LumenIced"))
            .ok_or("LOCALAPPDATA unavailable; cannot create isolated state".into());
    }
    unix_state_home(
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        home(),
    )
}

fn unix_state_home(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Result<PathBuf, String> {
    xdg.filter(|p| p.is_absolute())
        .or_else(|| {
            home.filter(|p| p.is_absolute())
                .map(|p| p.join(".local/state"))
        })
        .map(|p| p.join("lumen-iced"))
        .ok_or("HOME/XDG_STATE_HOME unavailable; cannot create isolated state".into())
}

pub fn editor_state() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("LUMEN_NVIM_STATE").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(p));
    }
    Ok(state_home()?.join("nvim-0.6"))
}

pub fn tool(root: &Path, name: &str) -> PathBuf {
    root.join("bin").join(executable(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unix_state_ignores_relative_xdg_and_never_uses_host_nvim() {
        // Absolute paths are platform-dependent even in this platform-independent test.
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().to_path_buf();
        assert_eq!(
            unix_state_home(Some("relative".into()), Some(home.clone())).unwrap(),
            home.join(".local/state/lumen-iced")
        );
        assert_eq!(
            unix_state_home(Some(home.clone()), None).unwrap(),
            home.join("lumen-iced")
        );
        assert!(unix_state_home(Some("relative".into()), None).is_err());
    }
}
