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
    #[cfg(target_os = "macos")]
    return crate::macos::state_home(home());
    #[cfg(not(target_os = "macos"))]
    unix_state_home(
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        home(),
    )
}

#[cfg(any(not(target_os = "macos"), test))]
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

pub fn runtime_root(executable: &Path) -> Result<PathBuf, String> {
    runtime_root_for(executable, cfg!(target_os = "macos"))
}
fn runtime_root_for(executable: &Path, macos: bool) -> Result<PathBuf, String> {
    let parent = executable.parent().ok_or("Executable has no parent")?;
    if macos && parent.file_name().is_some_and(|n| n == "MacOS") {
        if let Some(contents) = parent
            .parent()
            .filter(|p| p.file_name().is_some_and(|n| n == "Contents"))
        {
            return Ok(contents.join("Resources/lumen"));
        }
    }
    Ok(parent.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_bundle_and_portable_runtime_paths_are_distinct() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Lumen.app/Contents/MacOS/lumen-iced");
        assert_eq!(
            runtime_root_for(&app, true).unwrap(),
            dir.path().join("Lumen.app/Contents/Resources/lumen")
        );
        let portable = dir.path().join("lumen-iced");
        assert_eq!(runtime_root_for(&portable, true).unwrap(), dir.path());
        assert_eq!(runtime_root_for(&portable, false).unwrap(), dir.path());
    }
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
