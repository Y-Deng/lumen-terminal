//! Local-only Yazi launcher: pinned binary, private config and image cache.
use crate::nvim_launcher::Installation;
use std::{ffi::OsString, fs, path::Path, process::Command};

pub struct YaziLaunch {
    pub command: Command,
    // Must outlive the child. Normal return removes only this owned temp tree.
    pub profile: tempfile::TempDir,
}

pub fn command(
    install: &Installation,
    args: impl IntoIterator<Item = OsString>,
) -> Result<YaziLaunch, String> {
    let runtime = install.root.join(if install.development {
        "runtime/yazi"
    } else {
        "yazi"
    });
    let config = install.root.join("integrations/yazi");
    let plugin = install.root.join(if install.development {
        "runtime/yazi-mime"
    } else {
        "integrations/yazi/plugins/mime-ext.yazi"
    });
    for path in [
        runtime.join("yazi.exe"),
        runtime.join("ya.exe"),
        config.join("yazi.toml"),
        config.join("init.lua"),
        plugin.join("main.lua"),
        plugin.join("local.lua"),
    ] {
        if !path.is_file() {
            return Err(format!(
                "Yazi 组件缺失：{}。请重新解压完整 Lumen 便携包；不会回退到系统 Yazi。",
                path.display()
            ));
        }
    }
    let template = fs::read_to_string(config.join("yazi.toml")).map_err(|e| e.to_string())?;
    if template.matches("@CACHE_DIR@").count() != 1 {
        return Err("Lumen Yazi 配置损坏：缺少唯一的缓存路径占位符".into());
    }
    let profile = tempfile::Builder::new()
        .prefix("lumen-yazi-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    prepare_profile(profile.path(), &config, &plugin, &template).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(runtime.join("yazi.exe"));
    cmd.args(args); // Preserve Unicode, spaces and shell metacharacters as OsString.
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("YAZI_")
        {
            cmd.env_remove(key);
        }
    }
    // Explicit removals also document/test the common inherited overrides.
    for key in ["YAZI_CONFIG_HOME", "YAZI_FILE_ONE", "YAZI_ID", "YAZI_LEVEL"] {
        cmd.env_remove(key);
    }
    cmd.env("YAZI_CONFIG_HOME", profile.path());
    let mut paths = vec![
        install
            .launcher
            .parent()
            .ok_or("Invalid launcher directory")?
            .to_path_buf(),
        runtime,
    ];
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path));
    }
    cmd.env(
        "PATH",
        std::env::join_paths(paths).map_err(|e| e.to_string())?,
    );
    // TERM/TERM_PROGRAM remain untouched; use the actual terminal negotiation.
    Ok(YaziLaunch {
        command: cmd,
        profile,
    })
}

fn prepare_profile(
    target: &Path,
    config: &Path,
    plugin: &Path,
    template: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let cache = target.join("cache");
    let destination = target.join("plugins/mime-ext.yazi");
    fs::create_dir_all(&cache)?;
    fs::create_dir_all(&destination)?;
    // JSON string escaping is compatible with TOML basic strings for Windows paths.
    fs::write(
        target.join("yazi.toml"),
        template.replace(
            "@CACHE_DIR@",
            &serde_json::to_string(&cache.to_string_lossy())?,
        ),
    )?;
    fs::copy(config.join("init.lua"), target.join("init.lua"))?;
    for file in ["main.lua", "local.lua"] {
        fs::copy(plugin.join(file), destination.join(file))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Installation) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("中文 portable & 100%");
        let install = crate::nvim_launcher::installation(&root.join("Lumen.exe")).unwrap();
        for file in [
            "bin/yazi.exe",
            "yazi/yazi.exe",
            "yazi/ya.exe",
            "integrations/yazi/init.lua",
            "integrations/yazi/plugins/mime-ext.yazi/main.lua",
            "integrations/yazi/plugins/mime-ext.yazi/local.lua",
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "fixture").unwrap();
        }
        fs::write(
            root.join("integrations/yazi/yazi.toml"),
            "[preview]\ncache_dir = @CACHE_DIR@\n",
        )
        .unwrap();
        (temp, install)
    }
    #[test]
    fn portable_shim_root_and_arguments_are_exact() {
        let (_temp, install) = fixture();
        assert_eq!(
            crate::nvim_launcher::installation(&install.root.join("bin/yazi.exe"))
                .unwrap()
                .root,
            install.root
        );
        let args = ["中文 folder & 100%", "--cwd-file", "result.txt"].map(OsString::from);
        let launch = command(&install, args.clone()).unwrap();
        assert_eq!(
            launch.command.get_program(),
            install.root.join("yazi/yazi.exe")
        );
        assert_eq!(launch.command.get_args().collect::<Vec<_>>(), args);
        assert!(launch.command.get_current_dir().is_none());
    }
    #[test]
    fn config_and_cache_are_private_and_removed_after_use() {
        let (_temp, install) = fixture();
        let launch = command(&install, []).unwrap();
        let other = command(&install, []).unwrap();
        assert_ne!(launch.profile.path(), other.profile.path());
        let env: std::collections::HashMap<_, _> = launch.command.get_envs().collect();
        assert_eq!(
            env[std::ffi::OsStr::new("YAZI_CONFIG_HOME")],
            Some(launch.profile.path().as_os_str())
        );
        assert_eq!(env[std::ffi::OsStr::new("YAZI_FILE_ONE")], None);
        assert!(!env.contains_key(std::ffi::OsStr::new("TERM")));
        assert!(!env.contains_key(std::ffi::OsStr::new("TERM_PROGRAM")));
        let config = fs::read_to_string(launch.profile.path().join("yazi.toml")).unwrap();
        assert!(!config.contains("@CACHE_DIR@"));
        assert!(launch.profile.path().join("cache").is_dir());
        assert!(launch
            .profile
            .path()
            .join("plugins/mime-ext.yazi/local.lua")
            .is_file());
        let path = launch.profile.path().to_path_buf();
        drop(launch);
        assert!(!path.exists());
    }
    #[test]
    fn missing_assets_fail_without_host_fallback() {
        for file in [
            "yazi/yazi.exe",
            "yazi/ya.exe",
            "integrations/yazi/yazi.toml",
            "integrations/yazi/init.lua",
            "integrations/yazi/plugins/mime-ext.yazi/main.lua",
            "integrations/yazi/plugins/mime-ext.yazi/local.lua",
        ] {
            let (_temp, install) = fixture();
            fs::remove_file(install.root.join(file)).unwrap();
            assert!(command(&install, []).is_err());
        }
    }
    #[test]
    fn invalid_template_is_not_silently_accepted() {
        let (_temp, install) = fixture();
        fs::write(
            install.root.join("integrations/yazi/yazi.toml"),
            "[preview]",
        )
        .unwrap();
        assert!(command(&install, []).is_err());
    }
}
