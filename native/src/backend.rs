//! GUI-independent PTY ownership. All blocking pipe I/O lives off the UI thread.
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, PtySize};
use std::{
    io::{Read, Write},
    path::Path,
    sync::{mpsc, Arc, Mutex},
    thread,
};

pub enum Output {
    Bytes(Vec<u8>),
    Exit(Option<u32>),
    Error(String),
}
enum Input {
    Bytes(Vec<u8>),
    Resize(u16, u16),
}
pub struct Session {
    pub media_dir: Arc<tempfile::TempDir>,
    #[cfg(windows)]
    _job: crate::process_job::ProcessJob,
    pub pid: Option<u32>,
    pub output: mpsc::Receiver<Output>,
    // Normal exit must not queue behind PTY bytes or wait for ConPTY EOF.
    pub closed: mpsc::Receiver<()>,
    input: Option<mpsc::SyncSender<Input>>,
    killer: Arc<Mutex<Box<dyn ChildKiller + Send + Sync>>>,
}
impl Session {
    pub fn spawn(
        root: &Path,
        shell: &str,
        cwd: &Path,
        cols: u16,
        rows: u16,
        testing: bool,
    ) -> Result<Self, String> {
        #[cfg(windows)]
        crate::conpty_runtime::runtime().map_err(|e| e.to_string())?;
        if !lumen_iced::platform::tool(root, "nvim").is_file()
            || !lumen_iced::platform::tool(root, "yazi").is_file()
        {
            return Err(
                "Bundled nvim/yazi launchers missing. Keep the complete native portable directory."
                    .into(),
            );
        }
        if !std::fs::read_to_string(root.join("integrations/nvim/bootstrap.lua"))
            .is_ok_and(|s| s.contains("LumenIced"))
        {
            return Err("Native Neovim integration missing. Use the complete Iced 0.6 portable package, not the stable runtime directory.".into());
        }
        let mut cmd = shell_command(shell, testing)?;
        let media_dir = Arc::new(
            tempfile::Builder::new()
                .prefix("lumen-preview-")
                .tempdir()
                .map_err(|e| e.to_string())?,
        );
        cmd.env("LUMEN_MEDIA_DIR", media_dir.path());
        cmd.cwd(cwd);
        if testing {
            cmd.env("TEMP", cwd.join("temp"));
            cmd.env("TMP", cwd.join("temp"));
            cmd.env("TMPDIR", cwd.join("temp"));
            cmd.env("LUMEN_NVIM_STATE", cwd.join("editor-state"));
            cmd.env("LUMEN_YAZI_STATE", cwd.join("yazi-state"));
        }
        let mut paths = vec![root.join("bin")];
        if let Some(path) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&path));
        }
        cmd.env(
            "PATH",
            std::env::join_paths(paths).map_err(|e| e.to_string())?,
        );
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        // Distinct identity activates only our bundled native Neovim integration.
        cmd.env("TERM_PROGRAM", "LumenIced");
        cmd.env("LUMEN_HOME", root);
        let pair = native_pty_system()
            .openpty(size(cols, rows))
            .map_err(|e| e.to_string())?;
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let mut writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        let job = match child
            .as_raw_handle()
            .ok_or_else(|| "Child process handle unavailable".to_string())
            .and_then(|handle| {
                crate::process_job::ProcessJob::attach(handle)
                    .map_err(|e| format!("Cannot contain Shell process tree: {e}"))
            }) {
            Ok(job) => job,
            Err(e) => {
                let _ = child.kill();
                return Err(e);
            }
        };
        drop(pair.slave);
        let pid = child.process_id();
        let mut trace = testing
            .then(|| std::fs::File::create(cwd.join(format!("pty-{}.bin", pid.unwrap_or(0)))).ok())
            .flatten();
        let killer = Arc::new(Mutex::new(child.clone_killer()));
        // Bounded output provides backpressure and preserves raw bytes across UTF-8/APC splits.
        let (output_tx, output) = mpsc::sync_channel(16);
        let (input, input_rx) = mpsc::sync_channel(128);
        let (drained_tx, drained_rx) = mpsc::channel();
        let (closed_tx, closed) = mpsc::channel();
        let error_tx = output_tx.clone();
        thread::spawn(move || {
            let mut buf = [0; 16384];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Some(file) = &mut trace {
                            let _ = file.write_all(&buf[..n]);
                        }
                        if output_tx.send(Output::Bytes(buf[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        // Linux PTY masters return EIO when the last slave closes.
                        let eof = e.kind() == std::io::ErrorKind::BrokenPipe
                            || (cfg!(unix) && e.raw_os_error() == Some(5));
                        if !eof {
                            let _ = output_tx.send(Output::Error(e.to_string()));
                        }
                        break;
                    }
                }
            }
            let _ = drained_tx.send(());
        });
        thread::spawn(move || {
            while let Ok(message) = input_rx.recv() {
                let result = match message {
                    Input::Bytes(bytes) => writer.write_all(&bytes).and_then(|_| writer.flush()),
                    Input::Resize(cols, rows) => pair
                        .master
                        .resize(size(cols, rows))
                        .map_err(std::io::Error::other),
                };
                if result.is_err() {
                    break;
                }
            }
            // ClosePseudoConsole may block while draining: never drop it on the UI thread.
            drop(writer);
            drop(pair.master);
        });
        thread::spawn(move || {
            let code = child.wait().ok().map(|s| s.exit_code());
            report_exit(code, drained_rx, error_tx, closed_tx);
        });
        Ok(Self {
            media_dir,
            #[cfg(windows)]
            _job: job,
            pid,
            output,
            closed,
            input: Some(input),
            killer,
        })
    }
    pub fn write(&self, bytes: Vec<u8>) -> Result<(), String> {
        if bytes.len() > 65536 {
            return Err("Input exceeds 64 KiB".into());
        }
        self.send(Input::Bytes(bytes))
    }
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        self.send(Input::Resize(cols, rows))
    }
    fn send(&self, message: Input) -> Result<(), String> {
        self.input
            .as_ref()
            .ok_or("Session ended")?
            .try_send(message)
            .map_err(|e| e.to_string())
    }
}
fn shell_command(shell: &str, testing: bool) -> Result<CommandBuilder, String> {
    #[cfg(windows)]
    {
        Ok(match shell {
            "default" | "powershell" => {
                let mut c = CommandBuilder::new("powershell.exe");
                c.args(["-NoLogo", "-NoExit"]);
                if testing {
                    // Test fixtures never load the user's profile or persist command history.
                    c.args(["-NoProfile", "-Command", "Import-Module PSReadLine; Set-PSReadLineOption -HistorySaveStyle SaveNothing"]);
                }
                c
            }
            "cmd" => CommandBuilder::new("cmd.exe"),
            _ => return Err("Unsupported Windows shell profile".into()),
        })
    }
    #[cfg(unix)]
    {
        let program = if testing {
            std::path::PathBuf::from("/bin/bash")
        } else if shell == "default" {
            std::env::var_os("SHELL")
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_absolute() && p.is_file())
                .unwrap_or_else(|| "/bin/bash".into())
        } else {
            let p = std::path::PathBuf::from(shell);
            if !p.is_absolute() || !p.is_file() {
                return Err("Shell must be an absolute executable path".into());
            }
            p
        };
        let mut cmd = CommandBuilder::new(program);
        if testing {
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
}
fn report_exit(
    code: Option<u32>,
    drained: mpsc::Receiver<()>,
    output: mpsc::SyncSender<Output>,
    closed: mpsc::Sender<()>,
) {
    if code == Some(0) {
        // EOF may require dropping the pseudo-console, which follows pane removal.
        // Waiting for EOF here created a two-second shutdown dependency cycle.
        let _ = closed.send(());
    } else {
        // Failed sessions remain visible with their final diagnostic output.
        let _ = drained.recv_timeout(std::time::Duration::from_secs(2));
        let _ = output.send(Output::Exit(code));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.input.take();
        let killer = self.killer.clone();
        thread::spawn(move || {
            if let Ok(mut k) = killer.lock() {
                let _ = k.kill();
            }
        });
    }
}
fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.clamp(2, 300),
        cols: cols.clamp(2, 500),
        pixel_width: cols.clamp(2, 500) * 9,
        pixel_height: rows.clamp(2, 300) * 20,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn successful_exit_bypasses_full_output_queue_and_open_reader() {
        let (output_tx, output) = mpsc::sync_channel(1);
        output_tx
            .send(Output::Bytes(b"pending output".to_vec()))
            .unwrap();
        let (_reader_still_open, drained) = mpsc::channel();
        let (closed_tx, closed) = mpsc::channel();
        let worker = thread::spawn(move || report_exit(Some(0), drained, output_tx, closed_tx));
        closed
            .recv_timeout(Duration::from_millis(250))
            .expect("Exit waited for output/EOF");
        assert!(matches!(output.try_recv(), Ok(Output::Bytes(_))));
        worker.join().unwrap();
    }

    #[test]
    fn failed_exit_preserves_final_output_and_never_signals_auto_close() {
        for code in [Some(7), None] {
            let (output_tx, output) = mpsc::sync_channel(1);
            output_tx
                .send(Output::Bytes(b"final diagnostic".to_vec()))
                .unwrap();
            let (reader, drained) = mpsc::channel();
            let (closed_tx, closed) = mpsc::channel();
            reader.send(()).unwrap();
            let worker = thread::spawn(move || report_exit(code, drained, output_tx, closed_tx));
            assert!(
                matches!(output.recv().unwrap(), Output::Bytes(bytes) if bytes == b"final diagnostic")
            );
            assert!(
                matches!(output.recv_timeout(Duration::from_secs(1)).unwrap(), Output::Exit(value) if value == code)
            );
            worker.join().unwrap();
            assert!(closed.try_recv().is_err());
        }
    }
}
