//! Start the pinned OpenCode TUI in the caller's PTY, then return to that shell.
use std::{
    io::Write,
    path::Path,
    process::{Command, ExitCode},
};

fn command(root: &Path, runtime: &Path) -> Result<Command, String> {
    let cli = root
        .join("opencode")
        .join(lumen_platform::paths::executable("opencode"));
    let renderer = runtime
        .join("bin")
        .join(lumen_platform::paths::executable("lumen-rich"));
    for file in [&cli, &renderer] {
        if !file.is_file() {
            return Err(format!("Missing bundled component: {}", file.display()));
        }
    }
    let mut cmd = Command::new(cli);
    cmd.env("LUMEN_RICH_RENDERER", renderer);
    // The fork is pinned by this package. Never let an upstream self-update replace it.
    cmd.env("OPENCODE_DISABLE_AUTOUPDATE", "true");
    Ok(cmd)
}
fn marker(active: bool) {
    let control = if active {
        lumen_protocol::PresentationControl::start(true, lumen_protocol::RICH_PIXEL_RATIO)
    } else {
        lumen_protocol::PresentationControl::stop()
    };
    print!(
        "\x1b]777;lumen;{}\x07",
        serde_json::to_string(&control).unwrap()
    );
    let _ = std::io::stdout().flush();
}
#[cfg(windows)]
fn run_owned(cmd: &mut Command) -> Result<i32, String> {
    use std::time::{Duration, Instant};
    let state = tempfile::tempdir().map_err(|e| e.to_string())?;
    let receipt = state.path().join("tui-ended");
    cmd.env("LUMEN_OPENCODE_EXIT_FILE", &receipt);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let job = match lumen_platform::ProcessJob::attach_child(&child) {
        Ok(job) => job,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.to_string());
        }
    };
    let mut ended = None;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(status.code().unwrap_or(1));
        }
        // Receipt is written only after the TUI's scoped resources and session
        // epilogue finish. Never time out a live session/model operation.
        if ended.is_none() && std::fs::read(&receipt).is_ok_and(|b| b == b"normal-tui-exit") {
            ended = Some(Instant::now());
        }
        if ended.is_some_and(|t| t.elapsed() >= Duration::from_millis(1500)) {
            drop(job); // Kill only this invocation's owned process tree.
            let _ = child.wait();
            if let Some(dir) = std::env::var_os("LUMEN_LCODE_FIXTURE") {
                let _ = std::fs::write(
                    std::path::PathBuf::from(dir).join("bounded-exit.json"),
                    "{\"tuiEnded\":true,\"cleanupDeadlineMs\":1500,\"ownedJobClosed\":true}",
                );
            }
            return Ok(0);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
fn run() -> Result<i32, String> {
    if !matches!(
        std::env::var("TERM_PROGRAM").as_deref(),
        Ok(lumen_protocol::TERMINAL_NAME | lumen_protocol::compat::LEGACY_TERMINAL)
    ) || std::env::var_os("LUMEN_MEDIA_DIR").is_none()
    {
        return Err("Run lcode inside a Lumen terminal pane".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("Launcher must be in package/bin")?;
    let runtime = std::env::var_os("LUMEN_HOME").map(std::path::PathBuf::from);
    let mut cmd = command(root, runtime.as_deref().unwrap_or(root))?;
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    // The presentation fork discovers the normal OpenCode service and shares
    // its data. Only an explicit --standalone requests a separate backend.
    // The pinned upstream adapter still negotiates the previous terminal identity.
    cmd.env("TERM_PROGRAM", lumen_protocol::compat::LEGACY_TERMINAL);
    cmd.args(args);
    marker(true);
    #[cfg(windows)]
    let result = run_owned(&mut cmd);
    #[cfg(not(windows))]
    let result = cmd
        .status()
        .map(|s| s.code().unwrap_or(1))
        .map_err(|e| e.to_string());
    marker(false);
    result
}
fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            eprintln!("Lumen OpenCode: {e}");
            ExitCode::FAILURE
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn normal_ui_exit_deadline_reaps_only_the_owned_child_tree() {
        let state = tempfile::tempdir().unwrap();
        let pid_file = state.path().join("child-pid");
        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", "$child = Start-Process powershell.exe -WindowStyle Hidden -ArgumentList '-NoProfile -NonInteractive -Command Start-Sleep -Seconds 8' -PassThru; [IO.File]::WriteAllText($env:LUMEN_TEST_CHILD_PID, [string]$child.Id); [IO.File]::WriteAllText($env:LUMEN_OPENCODE_EXIT_FILE, 'normal-tui-exit'); Start-Sleep -Seconds 8; exit 24"]);
        cmd.env("LUMEN_TEST_CHILD_PID", &pid_file);
        // PowerShell cold start on a busy runner can itself exceed six seconds.
        // The PID file is closed immediately before the normal-exit receipt.
        // Count from there, and reject a natural timeout (exit 24) as well as
        // a launcher that tears down the job before the cleanup grace period.
        assert_eq!(run_owned(&mut cmd).unwrap(), 0);
        let after_pid = std::fs::metadata(&pid_file)
            .unwrap()
            .modified()
            .unwrap()
            .elapsed()
            .unwrap();
        assert!(
            (std::time::Duration::from_millis(1400)..std::time::Duration::from_secs(6))
                .contains(&after_pid),
            "unexpected exit latency after PID file: {after_pid:?}"
        );
        let pid: u32 = std::fs::read_to_string(pid_file).unwrap().parse().unwrap();
        // The job closes asynchronously; give the kernel a short bounded reap window.
        for _ in 0..50 {
            if !lumen_platform::process_running(pid) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("Owned child survived the launcher job");
    }
    #[test]
    fn launcher_uses_bundled_absolute_tools_without_overwriting_user_config() {
        let dir = tempfile::tempdir().unwrap();
        assert!(command(dir.path(), dir.path()).is_err());
        for p in [
            dir.path()
                .join("opencode")
                .join(lumen_platform::paths::executable("opencode")),
            dir.path()
                .join("bin")
                .join(lumen_platform::paths::executable("lumen-rich")),
        ] {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "fixture").unwrap();
        }
        let cmd = command(dir.path(), dir.path()).unwrap();
        assert!(Path::new(cmd.get_program()).is_absolute());
        assert!(!cmd.get_envs().any(
            |(name, _)| name.to_string_lossy().starts_with("XDG_") || name == "OPENCODE_CONFIG"
        ));
    }
}
