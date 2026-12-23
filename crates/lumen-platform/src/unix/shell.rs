use portable_pty::CommandBuilder;
pub fn command(shell: &str, testing: bool) -> Result<CommandBuilder, String> {
    let program = if testing {
        std::path::PathBuf::from(crate::POSIX_SHELL)
    } else if shell == "default" {
        std::env::var_os("SHELL")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_file())
            .unwrap_or_else(|| crate::POSIX_SHELL.into())
    } else {
        let p = std::path::PathBuf::from(shell);
        if !p.is_absolute() || !p.is_file() {
            return Err("Shell must be an absolute executable path".into());
        }
        p
    };
    let mut cmd = CommandBuilder::new(program);
    #[cfg(target_os = "macos")]
    crate::macos::set_default_ctype(&mut cmd);
    if testing {
        #[cfg(target_os = "macos")]
        cmd.args(["-d", "+o", "checkjobs"]); // Session supplies an isolated ZDOTDIR.
        #[cfg(not(target_os = "macos"))]
        cmd.args(["--noprofile", "--norc"]);
        cmd.env("PS1", "LUMEN$ ");
        cmd.env("HISTFILE", "/dev/null");
        cmd.env("HISTSIZE", "0");
        cmd.env_remove("PROMPT_COMMAND");
        cmd.env_remove("BASH_ENV");
        cmd.env_remove("ENV");
    }
    cmd.arg("-i");
    Ok(cmd)
}
