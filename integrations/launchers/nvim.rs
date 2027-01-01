//! Versioned LazyVim copy and editor data: never the host Neovim profile.
use std::{
    path::Path,
    process::{Command, ExitCode},
};
fn editor_state() -> Result<std::path::PathBuf, String> {
    if let Some(p) = std::env::var_os("LUMEN_NVIM_STATE").filter(|p| !p.is_empty()) {
        return Ok(std::path::PathBuf::from(p));
    }
    Ok(lumen_platform::paths::state_home()?.join("nvim-0.6"))
}

fn copy_profile(source: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(std::io::Error::other("Profile symlinks are not supported"));
        }
        let target = dest.join(entry.file_name());
        if kind.is_dir() {
            copy_profile(&entry.path(), &target)?;
        } else if !target.exists() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
fn command(root: &Path, state: &Path) -> Result<Command, String> {
    let nvim = root
        .join("nvim/bin")
        .join(lumen_platform::paths::executable("nvim"));
    let helper = lumen_platform::paths::tool(root, "lumen-media");
    for file in [&nvim, &helper] {
        if !file.is_file() {
            return Err(format!(
                "Incomplete Lumen package: {}. No host fallback.",
                file.display()
            ));
        }
    }
    for file in [
        "nvim/share/nvim/runtime/filetype.lua",
        "integrations/nvim/bootstrap.lua",
        "integrations/nvim/lumen.lua",
        "integrations/nvim/media.lua",
        "integrations/nvim/math.lua",
        "integrations/nvim/profile/init.lua",
        "plugins/lazy.nvim/lua/lazy/init.lua",
        "plugins/LazyVim/lua/lazyvim/init.lua",
    ] {
        if !root.join(file).is_file() {
            return Err(format!("Incomplete Lumen package: {file}. Extract the complete archive; no system config fallback."));
        }
    }
    let profile = state.join("config/lumen-iced");
    copy_profile(&root.join("integrations/nvim/profile"), &profile).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(nvim);
    for name in [
        "VIM",
        "VIMINIT",
        "EXINIT",
        "GVIMINIT",
        "MYVIMRC",
        "NVIM",
        "NVIM_LISTEN_ADDRESS",
        "NVIM_LOG_FILE",
        "LUA_INIT",
        "LUA_INIT_5_1",
        "LUA_PATH",
        "LUA_CPATH",
        "XDG_CONFIG_DIRS",
        "XDG_DATA_DIRS",
    ] {
        cmd.env_remove(name);
    }
    for (key, dir) in [
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
    ] {
        cmd.env(key, state.join(dir));
    }
    cmd.env("NVIM_APPNAME", "lumen-iced");
    cmd.env("VIMRUNTIME", root.join("nvim/share/nvim/runtime"));
    cmd.env("LUMEN_NVIM_PROFILE", &profile);
    cmd.env("LUMEN_NVIM_PLUGINS", root.join("plugins"));
    cmd.env(
        "LUMEN_NVIM_PLUGIN",
        root.join("integrations/nvim/lumen.lua"),
    );
    cmd.env(
        "LUMEN_NVIM_BOOTSTRAP",
        root.join("integrations/nvim/bootstrap.lua"),
    );
    cmd.env("LUMEN_HOME", root);
    cmd.env_remove("LUMEN_NAV_TOKEN");
    if let Some(media) = std::env::var_os("LUMEN_MEDIA_DIR") {
        let file = Path::new(&media).join(".navigation");
        if file
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() == 32)
        {
            if let Ok(token) = std::fs::read_to_string(file) {
                cmd.env("LUMEN_NAV_TOKEN", token);
            }
        }
    }
    cmd.env("TERM_PROGRAM", "LumenIced");
    let mut paths = vec![root.join("nvim/bin")];
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path));
    }
    cmd.env(
        "PATH",
        std::env::join_paths(paths).map_err(|e| e.to_string())?,
    );
    cmd.args([
        "-n",
        "--cmd",
        "lua dofile(vim.env.LUMEN_NVIM_BOOTSTRAP)",
        "-u",
    ]);
    cmd.arg(profile.join("init.lua"));
    Ok(cmd)
}
fn main() -> ExitCode {
    let result = (|| -> Result<i32, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let root = exe
            .parent()
            .and_then(Path::parent)
            .ok_or("Launcher must be in package/bin")?;
        let state = editor_state()?;
        let mut cmd = command(root, &state)?;
        cmd.args(std::env::args_os().skip(1));
        #[cfg(unix)]
        {
            // Preserve job control and signal delivery: no intermediary launcher PID.
            use std::os::unix::process::CommandExt;
            Err(cmd.exec().to_string())
        }
        #[cfg(windows)]
        Ok(cmd.status().map_err(|e| e.to_string())?.code().unwrap_or(1))
    })();
    match result {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("Lumen Neovim: {e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_runtime_fails_closed_without_creating_profile() {
        let temp = tempfile::tempdir().unwrap();
        let state = temp.path().join("state");
        assert!(command(temp.path(), &state).is_err());
        assert!(!state.exists());
    }
    #[test]
    fn profile_copy_preserves_existing_user_changes() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let target = temp.path().join("target");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("init.lua"), "original").unwrap();
        copy_profile(&source, &target).unwrap();
        std::fs::write(target.join("init.lua"), "user change").unwrap();
        copy_profile(&source, &target).unwrap();
        assert_eq!(
            std::fs::read_to_string(target.join("init.lua")).unwrap(),
            "user change"
        );
    }
}
