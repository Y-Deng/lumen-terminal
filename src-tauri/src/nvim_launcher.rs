//! Shared location/launch contract for the desktop profile and the native nvim shim.
//! No registry, global PATH, user init.lua, or shell profile changes.
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

pub struct Installation {
    pub root: PathBuf,
    pub launcher: PathBuf,
    pub development: bool,
}

pub fn installation(executable: &Path) -> Result<Installation, String> {
    let dir = executable.parent().ok_or("Missing application directory")?;
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let build = ["debug", "release"]
        .into_iter()
        .map(|profile| manifest.join("target").join(profile))
        .find(|folder| dir == folder || dir == folder.join("deps"));
    if let Some(folder) = build {
        return Ok(Installation {
            root: manifest
                .parent()
                .ok_or("Missing source directory")?
                .to_path_buf(),
            launcher: folder.join(if cfg!(windows) { "nvim.exe" } else { "nvim" }),
            development: true,
        });
    }
    // Do not fall back to the developer checkout when a portable file is missing.
    let is_shim = executable.file_stem().is_some_and(|name| {
        ["nvim", "yazi"]
            .iter()
            .any(|shim| name.to_string_lossy().eq_ignore_ascii_case(shim))
    });
    let root = if is_shim
        && dir
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("bin"))
    {
        dir.parent().ok_or("Missing portable directory")?
    } else {
        dir
    };
    Ok(Installation {
        root: root.to_path_buf(),
        launcher: root.join(if cfg!(windows) {
            "bin/nvim.exe"
        } else {
            "bin/nvim"
        }),
        development: false,
    })
}

pub fn shell_path(
    install: &Installation,
    existing: Option<&std::ffi::OsStr>,
) -> Result<OsString, String> {
    if !install.launcher.is_file() {
        return Err(
            "Lumen 的 nvim 启动器缺失，请保留完整便携目录（开发模式请先构建 nvim binary）".into(),
        );
    }
    let mut paths = vec![install.launcher.parent().unwrap().to_path_buf()];
    if let Some(value) = existing {
        paths.extend(std::env::split_paths(value));
    }
    std::env::join_paths(paths).map_err(|e| e.to_string())
}

pub fn editor_command(
    install: &Installation,
    override_path: Option<OsString>,
    args: impl IntoIterator<Item = OsString>,
) -> Result<Command, String> {
    // An explicit runtime override exists only for source-tree development/tests.
    // Portable builds always use their bundled runtime, even with a host override.
    let bundled = install.root.join(if cfg!(windows) {
        "nvim/bin/nvim.exe"
    } else {
        "nvim/bin/nvim"
    });
    let executable = if install.development {
        override_path.map(PathBuf::from).unwrap_or(bundled)
    } else {
        bundled
    };
    let plugin = install.root.join("integrations/nvim/lumen.lua");
    let bootstrap = install.root.join("integrations/nvim/bootstrap.lua");
    let runtime = executable
        .parent()
        .and_then(Path::parent)
        .ok_or("Invalid Neovim path")?
        .join("share/nvim/runtime");
    for (name, path) in [
        ("Neovim", &executable),
        ("Neovim runtime", &runtime.join("doc/options.txt")),
        ("Lumen plugin", &plugin),
        ("Lumen bootstrap", &bootstrap),
    ] {
        if !path.is_file() {
            return Err(format!(
                "{name} 缺失，请重新解压完整 Lumen 便携包；不会回退到系统 Neovim。"
            ));
        }
    }
    if executable.canonicalize().ok() == install.launcher.canonicalize().ok() {
        return Err("Neovim runtime cannot be the Lumen launcher itself".into());
    }
    let mut cmd = Command::new(executable);
    cmd.args([
        "--clean",
        "-n",
        "-i",
        "NONE",
        "--cmd",
        "lua dofile(vim.env.LUMEN_NVIM_BOOTSTRAP)",
    ]);
    cmd.args(args); // OsString arguments, never re-parsed by cmd.exe or PowerShell.
    cmd.env("LUMEN_NVIM_PLUGIN", plugin)
        .env("LUMEN_NVIM_BOOTSTRAP", bootstrap);
    cmd.env("VIMRUNTIME", runtime)
        .env("NVIM_APPNAME", "lumen-nvim");
    for key in [
        "VIM",
        "VIMINIT",
        "EXINIT",
        "NVIM_LISTEN_ADDRESS",
        "NVIM_LOG_FILE",
        "LUA_INIT",
        "LUA_PATH",
        "LUA_CPATH",
    ] {
        cmd.env_remove(key);
    }
    Ok(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Installation) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Portable 中文 & space");
        let install = installation(&root.join("Lumen.exe")).unwrap();
        for name in [
            "bin/nvim.exe",
            "nvim/bin/nvim.exe",
            "nvim/share/nvim/runtime/doc/options.txt",
            "integrations/nvim/lumen.lua",
            "integrations/nvim/bootstrap.lua",
        ] {
            let file = root.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "fixture").unwrap();
        }
        (temp, install)
    }
    #[test]
    #[cfg(windows)]
    fn portable_shim_and_desktop_resolve_the_same_root() {
        let (_temp, install) = fixture();
        assert!(!install.development);
        assert_eq!(installation(&install.launcher).unwrap().root, install.root);
        // A user may name the entire portable folder `bin`; the GUI is not a shim.
        let folder = install.root.join("bin");
        assert_eq!(
            installation(&folder.join("Lumen.exe")).unwrap().root,
            folder
        );
    }
    #[test]
    #[cfg(windows)]
    fn clean_bootstrap_preserves_unicode_arguments_and_ignores_host_override() {
        let (_temp, install) = fixture();
        let args = ["中文 空格 & 100%.md", "--", "-second.md"].map(OsString::from);
        let cmd = editor_command(&install, Some("host-nvim.exe".into()), args.clone()).unwrap();
        assert_eq!(cmd.get_program(), install.root.join("nvim/bin/nvim.exe"));
        let actual: Vec<_> = cmd.get_args().collect();
        assert_eq!(actual[0], "--clean");
        assert_eq!(&actual[6..], args);
        let env: std::collections::HashMap<_, _> = cmd.get_envs().collect();
        assert_eq!(env[std::ffi::OsStr::new("VIMINIT")], None);
        assert_eq!(
            Path::new(env[std::ffi::OsStr::new("VIMRUNTIME")].unwrap()),
            install.root.join("nvim/share/nvim/runtime")
        );
    }
    #[test]
    #[cfg(windows)]
    fn missing_resources_fail_instead_of_using_host_nvim() {
        for name in [
            "nvim/bin/nvim.exe",
            "nvim/share/nvim/runtime/doc/options.txt",
            "integrations/nvim/lumen.lua",
            "integrations/nvim/bootstrap.lua",
        ] {
            let (_temp, install) = fixture();
            std::fs::remove_file(install.root.join(name)).unwrap();
            assert!(editor_command(&install, Some("host.exe".into()), []).is_err());
        }
    }
    #[test]
    #[cfg(windows)]
    fn local_path_is_prepended_without_mutating_parent_environment() {
        let (_temp, install) = fixture();
        let parent = std::env::var_os("PATH");
        let path = shell_path(&install, parent.as_deref()).unwrap();
        assert_eq!(
            std::env::split_paths(&path).next().unwrap(),
            install.root.join("bin")
        );
        assert_eq!(std::env::var_os("PATH"), parent);
        std::fs::remove_file(&install.launcher).unwrap();
        assert!(shell_path(&install, parent.as_deref()).is_err());
    }
}
