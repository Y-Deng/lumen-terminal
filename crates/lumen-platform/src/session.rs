//! GUI-independent PTY ownership. All blocking pipe I/O lives off the UI thread.
#[cfg(windows)]
use portable_pty::ChildKiller;
use portable_pty::{native_pty_system, PtySize};
use std::{
    io::{Read, Write},
    path::Path,
    sync::{mpsc, Arc, Mutex},
    thread,
};

pub enum Output<T = Vec<u8>> {
    Bytes(T),
    Exit(Option<u32>),
    Error(String),
}
enum Input {
    Bytes(Vec<u8>),
    ResizeReady,
}
#[derive(Default)]
struct PendingSize(Mutex<Option<(u16, u16)>>);
impl PendingSize {
    fn request(&self, input: &mpsc::SyncSender<Input>, cols: u16, rows: u16) -> Result<(), String> {
        let needs_wakeup = self
            .0
            .lock()
            .map_err(|e| e.to_string())?
            .replace((cols, rows))
            .is_none();
        if needs_wakeup {
            // A full queue already guarantees a wakeup. Its next receive also
            // consumes the latest size, before processing ordinary input.
            match input.try_send(Input::ResizeReady) {
                Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
                Err(mpsc::TrySendError::Disconnected(_)) => return Err("Session ended".into()),
            }
        }
        Ok(())
    }

    fn take(&self) -> Option<(u16, u16)> {
        self.0.lock().ok()?.take()
    }
}
/// The launch target comes from the desktop, never from parsed terminal output.
pub enum Program<'a> {
    Shell(&'a str),
    /// A caller-supplied executable and argv. Never interpreted by a shell.
    Child {
        executable: std::path::PathBuf,
        args: Vec<std::ffi::OsString>,
        environment: Vec<(std::ffi::OsString, std::ffi::OsString)>,
    },
}
impl<'a> From<&'a str> for Program<'a> {
    fn from(name: &'a str) -> Self {
        Self::Shell(name)
    }
}

pub struct Session<T = Vec<u8>> {
    pub navigation_token: String,
    pub media_dir: Arc<tempfile::TempDir>,
    #[cfg(windows)]
    _job: crate::windows::process_job::ProcessJob,
    #[cfg(unix)]
    process_session: Arc<crate::unix::process_session::ProcessSession>,
    pub pid: Option<u32>,
    pub output: mpsc::Receiver<Output<T>>,
    // Normal exit must not queue behind PTY bytes or wait for ConPTY EOF.
    pub closed: mpsc::Receiver<()>,
    input: Option<Arc<mpsc::SyncSender<Input>>>,
    pending_size: Arc<PendingSize>,
    #[cfg(windows)]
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
        Self::spawn_with_wake(root, shell, cwd, cols, rows, testing, Arc::new(|| {}))
    }
    /// Notify after enqueue, never before. No GUI dependency on the PTY threads.
    pub fn spawn_with_wake(
        root: &Path,
        shell: &str,
        cwd: &Path,
        cols: u16,
        rows: u16,
        testing: bool,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        Self::spawn_mapped(
            root,
            shell,
            cwd,
            (cols, rows),
            testing,
            wake,
            std::convert::identity,
        )
    }
}
impl<T: Send + 'static> Session<T> {
    /// Transform reads on the existing reader thread, before notifying the GUI.
    /// The bounded FIFO preserves protocol ordering and applies backpressure.
    pub fn spawn_mapped<'a>(
        root: &Path,
        program: impl Into<Program<'a>>,
        cwd: &Path,
        (cols, rows): (u16, u16),
        testing: bool,
        wake: Arc<dyn Fn() + Send + Sync>,
        mut prepare: impl FnMut(Vec<u8>) -> T + Send + 'static,
    ) -> Result<Self, String> {
        #[cfg(windows)]
        crate::windows::conpty_runtime::pin(root).map_err(|e| e.to_string())?;
        let mut cmd = match program.into() {
            Program::Shell(shell) => crate::shell::shell_command(shell, testing)?,
            Program::Child {
                executable,
                args,
                environment,
            } => {
                if !executable.is_absolute() {
                    return Err("PTY executable must be absolute".into());
                }
                let mut cmd = portable_pty::CommandBuilder::new(executable);
                cmd.args(args);
                for (key, value) in environment {
                    cmd.env(key, value);
                }
                cmd
            }
        };
        let media_dir = Arc::new(
            tempfile::Builder::new()
                .prefix("lumen-preview-")
                .tempdir()
                .map_err(|e| e.to_string())?,
        );
        let navigation_token = crate::nonce()?;
        std::fs::write(media_dir.path().join(".navigation"), &navigation_token)
            .map_err(|e| e.to_string())?;
        cmd.env("LUMEN_MEDIA_DIR", media_dir.path());
        cmd.env("LUMEN_EDITOR_SCOPE", std::process::id().to_string());
        cmd.cwd(cwd);
        if testing {
            #[cfg(target_os = "macos")]
            cmd.env("ZDOTDIR", cwd.join("zsh"));
            cmd.env("TEMP", cwd.join("temp"));
            cmd.env("TMP", cwd.join("temp"));
            cmd.env("TMPDIR", cwd.join("temp"));
            cmd.env("LUMEN_NVIM_STATE", cwd.join("editor-state"));
            if std::env::var_os("LUMEN_PLUGIN_STATE").is_none() {
                cmd.env("LUMEN_PLUGIN_STATE", cwd.join("plugin-state"));
            }
            cmd.env("LUMEN_TEST_STATE", cwd);
        }
        #[cfg(target_os = "macos")]
        crate::macos::configure_zsh(&mut cmd, root);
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
        cmd.env("TERM_PROGRAM", lumen_protocol::TERMINAL_NAME);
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
                crate::windows::process_job::ProcessJob::attach(handle)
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
        #[cfg(unix)]
        let process_session = match pid
            .ok_or_else(|| "PTY child PID unavailable".to_string())
            .and_then(|pid| {
                crate::unix::process_session::ProcessSession::new(pid).map_err(|e| e.to_string())
            }) {
            Ok(session) => Arc::new(session),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let mut trace = testing
            .then(|| std::fs::File::create(cwd.join(format!("pty-{}.bin", pid.unwrap_or(0)))).ok())
            .flatten();
        let mut input_trace = testing
            .then(|| {
                std::fs::File::create(cwd.join(format!("pty-input-{}.jsonl", pid.unwrap_or(0))))
                    .ok()
            })
            .flatten();
        #[cfg(windows)]
        let killer = Arc::new(Mutex::new(child.clone_killer()));
        // Bounded output provides backpressure and preserves raw bytes across UTF-8/APC splits.
        let (output_tx, output) = mpsc::sync_channel(16);
        let (input, input_rx) = mpsc::sync_channel(128);
        let input = Arc::new(input);
        let pending_size = Arc::<PendingSize>::default();
        let writer_size = pending_size.clone();
        let (drained_tx, drained_rx) = mpsc::channel();
        let (closed_tx, closed) = mpsc::channel();
        let error_tx = output_tx.clone();
        let writer_errors = output_tx.clone();
        let output_ready = wake.clone();
        let writer_ready = wake.clone();
        #[cfg(windows)]
        let startup_input = Arc::downgrade(&input);
        thread::spawn(move || {
            let mut buf = [0; 16384];
            #[cfg(windows)]
            let mut startup = crate::windows::handshake::Startup::default();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Some(file) = &mut trace {
                            let _ = file.write_all(&buf[..n]);
                        }
                        #[cfg(windows)]
                        let bytes = {
                            let (bytes, reply) = startup.feed(&buf[..n]);
                            if reply {
                                if let Some(input) = startup_input.upgrade() {
                                    let _ = input.send(Input::Bytes(
                                        crate::windows::handshake::REPLY.to_vec(),
                                    ));
                                }
                            }
                            bytes
                        };
                        #[cfg(not(windows))]
                        let bytes = buf[..n].to_vec();
                        if !bytes.is_empty() {
                            if output_tx.send(Output::Bytes(prepare(bytes))).is_err() {
                                break;
                            }
                            output_ready();
                        }
                    }
                    Err(e) => {
                        // Linux PTY masters return EIO when the last slave closes.
                        let eof = e.kind() == std::io::ErrorKind::BrokenPipe
                            || (cfg!(unix) && e.raw_os_error() == Some(5));
                        if !eof {
                            let _ = output_tx.send(Output::Error(e.to_string()));
                            output_ready();
                        }
                        break;
                    }
                }
            }
            let _ = drained_tx.send(());
        });
        thread::spawn(move || {
            while let Ok(message) = input_rx.recv() {
                if let Some((cols, rows)) = writer_size.take() {
                    if let Err(error) = pair.master.resize(size(cols, rows)) {
                        let _ =
                            writer_errors.try_send(Output::Error(format!("PTY resize: {error}")));
                        writer_ready();
                    }
                }
                if let Input::Bytes(bytes) = message {
                    if let Some(file) = &mut input_trace {
                        let _ = writeln!(file, "{}", serde_json::json!({"bytes": bytes}));
                    }
                    if writer
                        .write_all(&bytes)
                        .and_then(|_| writer.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            }
            // ClosePseudoConsole may block while draining: never drop it on the UI thread.
            drop(writer);
            drop(pair.master);
        });
        #[cfg(unix)]
        let wait_session = process_session.clone();
        thread::spawn(move || {
            #[cfg(unix)]
            let code = wait_session.wait(child.as_mut());
            #[cfg(windows)]
            let code = child.wait().ok().map(|s| s.exit_code());
            report_exit(code, drained_rx, error_tx, closed_tx);
            wake();
        });
        Ok(Self {
            navigation_token,
            media_dir,
            #[cfg(windows)]
            _job: job,
            #[cfg(unix)]
            process_session,
            pid,
            output,
            closed,
            input: Some(input),
            pending_size,
            #[cfg(windows)]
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
        self.pending_size
            .request(self.input.as_ref().ok_or("Session ended")?, cols, rows)
    }
    fn send(&self, message: Input) -> Result<(), String> {
        self.input
            .as_ref()
            .ok_or("Session ended")?
            .try_send(message)
            .map_err(|e| e.to_string())
    }
}
fn report_exit<T>(
    code: Option<u32>,
    drained: mpsc::Receiver<()>,
    output: mpsc::SyncSender<Output<T>>,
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

impl<T> Drop for Session<T> {
    fn drop(&mut self) {
        self.input.take();
        // Pane removal drops Session on its cleanup thread. Finish signaling
        // here so the application's exit barrier also covers Unix jobs.
        #[cfg(unix)]
        self.process_session.stop();
        #[cfg(windows)]
        {
            let killer = self.killer.clone();
            thread::spawn(move || {
                if let Ok(mut k) = killer.lock() {
                    let _ = k.kill();
                }
            });
        }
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

pub fn test_prompt() -> &'static str {
    if cfg!(windows) {
        "PS "
    } else {
        "LUMEN$ "
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_resize_survives_a_full_input_queue_without_dropping_input() {
        let size = PendingSize::default();
        let (input, queue) = mpsc::sync_channel(1);
        input.try_send(Input::Bytes(b"keep".to_vec())).unwrap();
        size.request(&input, 81, 24).unwrap();
        size.request(&input, 119, 37).unwrap();
        assert!(matches!(queue.try_recv(), Ok(Input::Bytes(bytes)) if bytes == b"keep"));
        assert_eq!(size.take(), Some((119, 37)));
        assert!(queue.try_recv().is_err());
        size.request(&input, 120, 38).unwrap();
        size.request(&input, 121, 39).unwrap();
        assert!(matches!(queue.try_recv(), Ok(Input::ResizeReady)));
        assert!(queue.try_recv().is_err());
        assert_eq!(size.take(), Some((121, 39)));
    }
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

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn unix_fixture() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        for name in ["bin/nvim", "bin/yazi", "integrations/nvim/bootstrap.lua"] {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "LumenIced").unwrap();
        }
        std::fs::create_dir(dir.path().join("temp")).unwrap();
        let session = Session::spawn(dir.path(), "default", dir.path(), 80, 24, true).unwrap();
        wait_output(&session, "LUMEN$ ");
        (dir, session)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn wait_output(session: &Session, marker: &str) -> Vec<u8> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        let mut bytes = Vec::new();
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "PTY timed out: {:?}",
                String::from_utf8_lossy(&bytes)
            );
            match session.output.recv_timeout(Duration::from_millis(50)) {
                Ok(Output::Bytes(data)) => bytes.extend(data),
                Ok(Output::Error(error)) => panic!("{error}"),
                _ => {}
            }
            if String::from_utf8_lossy(&bytes).contains(marker) {
                return bytes;
            }
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn unix_pty_resize_unicode_protocol_and_interrupt() {
        let (_dir, session) = unix_fixture();
        session.resize(100, 37).unwrap();
        session.write(b"stty size\r".to_vec()).unwrap();
        wait_output(&session, "37 100");
        session
            .write(
                "printf '\\033_Ga=q;AAAA\\033\\\\'; printf '\\344\\270\\255\\346\\226\\207\\n'\r"
                    .as_bytes()
                    .to_vec(),
            )
            .unwrap();
        let bytes = wait_output(&session, "中文");
        assert!(bytes.windows(13).any(|b| b == b"\x1b_Ga=q;AAAA\x1b\\"));
        session.write(b"sleep 120\r".to_vec()).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        session.write(vec![3]).unwrap();
        wait_output(&session, "LUMEN$ ");
        assert!(crate::process_running(session.pid.unwrap()));
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn unix_close_and_normal_exit_remove_background_jobs_and_private_cache() {
        for normal in [false, true] {
            let (dir, session) = unix_fixture();
            session
                .write(b"(trap '' HUP; exec sleep 120) & echo -n $! > child.pid\r".to_vec())
                .unwrap();
            wait_output(&session, test_prompt());
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            let pid: u32 = std::fs::read_to_string(dir.path().join("child.pid"))
                .unwrap()
                .parse()
                .unwrap();
            assert!(crate::process_running(pid));
            let mut unrelated = std::process::Command::new("/bin/sleep")
                .arg("120")
                .spawn()
                .unwrap();
            let cache = session.media_dir.path().to_path_buf();
            if normal {
                session.write(b"exit\r".to_vec()).unwrap();
                session
                    .closed
                    .recv_timeout(Duration::from_millis(750))
                    .expect("Successful shell exit was not reported");
            }
            drop(session);
            while crate::process_running(pid) || cache.exists() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "Owned job or cache survived close"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
            let survived = unrelated.try_wait().unwrap().is_none();
            let _ = unrelated.kill();
            let _ = unrelated.wait();
            assert!(survived, "Cleanup affected an unrelated process");
        }
    }
}
