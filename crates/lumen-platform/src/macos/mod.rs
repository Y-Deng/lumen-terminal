//! Darwin platform adapters.
mod pdf;
pub(crate) mod process_session;
pub use pdf::render as render_pdf;
use std::path::{Path, PathBuf};
pub const DEFAULT_SHELL: &str = "default";
pub fn state_home(home: Option<PathBuf>) -> Result<PathBuf, String> {
    home.filter(|p| p.is_absolute())
        .map(|p| p.join("Library/Application Support/LumenIced"))
        .ok_or("HOME unavailable; cannot create isolated state".into())
}
pub fn process_running(pid: u32) -> bool {
    // Read-only probe, not process-tree ownership or cancellation.
    unsafe {
        libc::kill(pid as libc::pid_t, 0) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

pub const MONOSPACE_FONT: &str = "Menlo";
pub const POSIX_SHELL: &str = "/bin/zsh";

pub(crate) fn configure_zsh(cmd: &mut portable_pty::CommandBuilder, root: &Path) {
    let integration = root.join("integrations/zsh");
    if cmd
        .get_argv()
        .first()
        .and_then(|program| Path::new(program).file_name())
        != Some("zsh".as_ref())
        || !integration.join(".zshenv").is_file()
    {
        return;
    }
    if let Some(original) = cmd.get_env("ZDOTDIR").map(|p| p.to_owned()) {
        cmd.env("LUMEN_USER_ZDOTDIR", original);
    } else {
        cmd.env_remove("LUMEN_USER_ZDOTDIR");
    }
    cmd.env("ZDOTDIR", integration);
}

pub(crate) fn set_default_ctype(cmd: &mut portable_pty::CommandBuilder) {
    // Finder can launch without a locale. Darwin then treats each UTF-8 byte
    // as a separate character in zsh's line editor and in BSD tools like ls.
    if ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .all(|key| cmd.get_env(key).is_none_or(|value| value.is_empty()))
    {
        cmd.env("LC_CTYPE", "en_US.UTF-8");
    }
}

// Darwin rejects the Linux-style RLIMIT_AS cap. Bound the disposable worker's
// physical footprint alongside its CPU/file limits and wall-clock watchdog.
fn footprint() -> Result<u64, String> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::uninit();
    // SAFETY: RUSAGE_INFO_V0 writes one rusage_info_v0 into this buffer.
    unsafe {
        if libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V0,
            usage.as_mut_ptr().cast(),
        ) != 0
        {
            return Err(format!(
                "Cannot monitor decoder memory: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(usage.assume_init().ri_phys_footprint)
    }
}

pub(crate) fn watch_decoder_memory() -> Result<(), String> {
    footprint()?;
    std::thread::Builder::new()
        .name("decoder-memory".into())
        .spawn(|| loop {
            if !footprint().is_ok_and(|bytes| bytes <= 768 * 1024 * 1024) {
                std::process::exit(125);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::set_default_ctype;
    use portable_pty::CommandBuilder;
    use std::ffi::OsStr;

    #[test]
    fn finder_shell_defaults_to_utf8_and_respects_explicit_locales() {
        let mut cmd = CommandBuilder::new("/bin/zsh");
        cmd.env_clear();
        cmd.env("LANG", "");
        set_default_ctype(&mut cmd);
        assert_eq!(cmd.get_env("LC_CTYPE"), Some(OsStr::new("en_US.UTF-8")));

        for (key, value) in [
            ("LC_ALL", "C"),
            ("LC_CTYPE", "UTF-8"),
            ("LANG", "zh_TW.UTF-8"),
        ] {
            cmd.env_clear();
            cmd.env(key, value);
            set_default_ctype(&mut cmd);
            assert_eq!(cmd.get_env(key), Some(OsStr::new(value)));
            if key != "LC_CTYPE" {
                assert!(cmd.get_env("LC_CTYPE").is_none());
            }
        }
    }
}
