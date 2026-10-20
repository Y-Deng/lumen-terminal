//! Isolated bundled Yazi; also usable by future non-Windows packages.
use std::{
    path::Path,
    process::{Command, ExitCode},
};

fn run() -> Result<i32, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("Launcher must be in package/bin")?;
    let tool = root
        .join("yazi")
        .join(lumen_iced::platform::executable("yazi"));
    if !tool.is_file() || !root.join("integrations/yazi/yazi.toml").is_file() {
        return Err("Incomplete bundled Yazi runtime; no system fallback".into());
    }
    let state = match std::env::var_os("LUMEN_YAZI_STATE") {
        Some(p) => p.into(),
        None => lumen_iced::platform::state_home()?.join("yazi"),
    };
    let config = state.join("config");
    std::fs::create_dir_all(&config).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(state.join("cache")).map_err(|e| e.to_string())?;
    for name in ["yazi.toml", "init.lua"] {
        let dest = config.join(name);
        if !dest.exists() {
            std::fs::copy(root.join("integrations/yazi").join(name), dest)
                .map_err(|e| e.to_string())?;
        }
    }
    let mut cmd = Command::new(tool);
    cmd.env("YAZI_CONFIG_HOME", config);
    cmd.env("YAZI_CACHE_HOME", state.join("cache"));
    cmd.env_remove("YAZI_FILE_ONE"); // Windows file.exe is not a Linux dependency.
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
