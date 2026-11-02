//! Isolated bundled Yazi; also usable by future non-Windows packages.
use std::{
    path::Path,
    process::{Command, ExitCode},
};

fn command(root: &Path, state: &Path) -> Result<Command, String> {
    let tool = root
        .join("yazi")
        .join(lumen_platform::paths::executable("yazi"));
    let source = root.join("integrations/yazi");
    for file in [
        tool.clone(),
        root.join("yazi")
            .join(lumen_platform::paths::executable("ya")),
        source.join("yazi.toml"),
        source.join("init.lua"),
        source.join("plugins/mime-ext.yazi/main.lua"),
        source.join("plugins/mime-ext.yazi/local.lua"),
    ] {
        if !file.is_file() {
            return Err(format!(
                "Incomplete bundled Yazi runtime: {}. No system fallback.",
                file.display()
            ));
        }
    }
    if !state.is_absolute() {
        return Err("Yazi state must be an absolute directory".into());
    }
    let template = std::fs::read_to_string(source.join("yazi.toml")).map_err(|e| e.to_string())?;
    if template.matches("@CACHE_DIR@").count() != 1 {
        return Err("Invalid bundled Yazi cache template".into());
    }
    let config = state.join("config");
    let cache = state.join("cache");
    std::fs::create_dir_all(config.join("plugins/mime-ext.yazi")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    for name in [
        "yazi.toml",
        "init.lua",
        "plugins/mime-ext.yazi/main.lua",
        "plugins/mime-ext.yazi/local.lua",
    ] {
        let dest = config.join(name);
        let bytes = if name == "yazi.toml" {
            template
                .replace(
                    "@CACHE_DIR@",
                    &serde_json::to_string(&cache.to_string_lossy()).map_err(|e| e.to_string())?,
                )
                .into_bytes()
        } else {
            std::fs::read(source.join(name)).map_err(|e| e.to_string())?
        };
        // Publish complete files atomically; concurrent first launches must
        // never observe a partially written config or truncate user edits.
        use std::io::Write;
        let mut file =
            tempfile::NamedTempFile::new_in(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        // Close the writer before publishing, including on Windows filesystems.
        match file.into_temp_path().persist_noclobber(&dest) {
            Ok(_) => {}
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Cannot publish {}: {}", dest.display(), e.error)),
        }
    }
    let mut cmd = Command::new(tool);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("YAZI_") {
            cmd.env_remove(key);
        }
    }
    cmd.env("YAZI_CONFIG_HOME", config);
    cmd.env("YAZI_CACHE_HOME", cache);
    cmd.env_remove("YAZI_FILE_ONE"); // Windows file.exe is not a Linux dependency.
    let mut paths = vec![root.join("bin"), root.join("yazi")];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    cmd.env(
        "PATH",
        std::env::join_paths(paths).map_err(|e| e.to_string())?,
    );
    Ok(cmd)
}

fn run() -> Result<i32, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("Launcher must be in package/bin")?;
    let state = match std::env::var_os("LUMEN_YAZI_STATE") {
        Some(p) => p.into(),
        None => lumen_platform::paths::state_home()?.join("yazi"),
    };
    let mut cmd = command(root, &state)?;
    cmd.args(std::env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec().to_string())
    }
    #[cfg(windows)]
    Ok(cmd.status().map_err(|e| e.to_string())?.code().unwrap_or(1))
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("Lumen Yazi: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_config_is_complete_and_user_edits_survive() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("package 中文");
        let source = root.join("integrations/yazi");
        for path in [
            root.join("yazi")
                .join(lumen_platform::paths::executable("yazi")),
            root.join("yazi")
                .join(lumen_platform::paths::executable("ya")),
            source.join("init.lua"),
            source.join("plugins/mime-ext.yazi/main.lua"),
            source.join("plugins/mime-ext.yazi/local.lua"),
        ] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "fixture").unwrap();
        }
        std::fs::write(
            source.join("yazi.toml"),
            "[preview]\ncache_dir = @CACHE_DIR@\n",
        )
        .unwrap();
        let state = temp.path().join("private state");
        let cmd = command(&root, &state).unwrap();
        assert_eq!(
            cmd.get_program(),
            root.join("yazi")
                .join(lumen_platform::paths::executable("yazi"))
        );
        let config = state.join("config/yazi.toml");
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(!text.contains("@CACHE_DIR@"));
        assert!(text.contains("private state"));
        assert!(state
            .join("config/plugins/mime-ext.yazi/local.lua")
            .is_file());
        std::fs::write(&config, "user edits").unwrap();
        command(&root, &state).unwrap();
        assert_eq!(std::fs::read_to_string(config).unwrap(), "user edits");
        std::fs::remove_file(source.join("plugins/mime-ext.yazi/main.lua")).unwrap();
        let fresh = temp.path().join("must-not-create");
        assert!(command(&root, &fresh).is_err());
        assert!(!fresh.exists());
    }
}
