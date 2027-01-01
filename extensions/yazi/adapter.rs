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
        // Most launches already have a complete private configuration. Skip
        // the read/write/rename cycle (and its Windows file scans) entirely.
        // A concurrent first launch is still protected by persist_noclobber.
        if dest.is_file() {
            continue;
        }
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
    #[cfg(windows)]
    if exe.file_name().is_some_and(|name| name == "pdftoppm.exe") {
        return pdf::run();
    }
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("Launcher must be in package/bin")?;
    let state = match std::env::var_os("LUMEN_TEST_STATE")
        .map(|p| {
            std::path::PathBuf::from(p)
                .join("yazi-state")
                .into_os_string()
        })
        .or_else(|| std::env::var_os("LUMEN_YAZI_STATE"))
    {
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

// Yazi 26.9's built-in PDF previewer launches pdftoppm for one page.
// Only the plugin-local bin directory fronts PATH. Reuse the bounded WinRT
// decoder in this disposable process instead of installing system Poppler.
#[cfg(windows)]
mod pdf {
    use std::{
        ffi::OsString,
        io::{Read, Write},
        path::Path,
    };

    fn page(args: &[OsString]) -> Result<(u32, u8), String> {
        if args.len() != 10
            || args[0] != "-f"
            || args[2] != "-l"
            || args[1] != args[3]
            || args[4] != "-singlefile"
            || args[5] != "-jpeg"
            || args[6] != "-jpegopt"
        {
            return Err("Unsupported Yazi PDF invocation".into());
        }
        let page = args[1]
            .to_str()
            .and_then(|p| p.parse::<u32>().ok())
            .filter(|n| *n > 0)
            .ok_or("Invalid page")?;
        let quality = args[7]
            .to_str()
            .and_then(|s| s.strip_prefix("quality="))
            .and_then(|p| p.parse::<u8>().ok())
            .filter(|n| (1..=100).contains(n))
            .ok_or("Invalid JPEG quality")?;
        Ok((page, quality))
    }

    fn render(args: &[OsString]) -> Result<(), String> {
        let (page, quality) = page(args)?;
        let cache = std::env::var_os("YAZI_CACHE_HOME").ok_or("Missing Yazi preview cache")?;
        let source = Path::new(&args[8]);
        let prefix = Path::new(&args[9]);
        if !source.is_absolute()
            || source.to_string_lossy().starts_with(r"\\")
            || !prefix.is_absolute()
            || prefix.parent() != Some(Path::new(&cache))
            || !prefix
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| {
                    !s.is_empty()
                        && s.len() <= 128
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                })
        {
            return Err("Invalid Yazi PDF path".into());
        }
        let mut bytes = Vec::new();
        let file = std::fs::File::open(source).map_err(|e| e.to_string())?;
        if !file.metadata().is_ok_and(|m| m.is_file()) {
            return Err("Not a local file".into());
        }
        const MAX: u64 = 64 * 1024 * 1024;
        file.take(MAX + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > MAX as usize || !bytes.starts_with(b"%PDF-") {
            return Err("Invalid PDF or larger than 64 MiB".into());
        }
        let image = image::DynamicImage::ImageRgba8(lumen_platform::render_pdf(&bytes, page)?.rgba)
            .into_rgb8();
        let mut temp = tempfile::NamedTempFile::new_in(cache).map_err(|e| e.to_string())?;
        {
            let mut out = std::io::BufWriter::new(&mut temp);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                .encode_image(&image)
                .map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
        temp.into_temp_path()
            .persist_noclobber(prefix.with_extension("jpg"))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn run() -> Result<i32, String> {
        let _limit = lumen_platform::memory_limit()?;
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(20));
            std::process::exit(124);
        });
        render(&std::env::args_os().skip(1).collect::<Vec<_>>())?;
        Ok(0)
    }
    #[test]
    fn only_one_well_formed_page_at_a_time() {
        let mut args = "-f 3 -l 3 -singlefile -jpeg -jpegopt quality=85 page.pdf output"
            .split(' ')
            .map(OsString::from)
            .collect::<Vec<_>>();
        assert_eq!(page(&args), Ok((3, 85)));
        for (i, bad) in [(1, "2"), (3, "0"), (5, "-png"), (7, "quality=500")] {
            let old = std::mem::replace(&mut args[i], bad.into());
            assert!(page(&args).is_err());
            args[i] = old;
        }
        assert!(page(&args[..7]).is_err());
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
        let restored = state.join("config/init.lua");
        std::fs::remove_file(&restored).unwrap();
        command(&root, &state).unwrap();
        assert_eq!(std::fs::read_to_string(config).unwrap(), "user edits");
        assert_eq!(std::fs::read_to_string(restored).unwrap(), "fixture");
        std::fs::remove_file(source.join("plugins/mime-ext.yazi/main.lua")).unwrap();
        let fresh = temp.path().join("must-not-create");
        assert!(command(&root, &fresh).is_err());
        assert!(!fresh.exists());
    }
}
