use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::{Read, Write},
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};
use tauri::{
    ipc::{Channel, Response},
    State,
};

const MAX_SESSIONS: usize = 8;
const MAX_IN_FLIGHT: usize = 256 * 1024;

#[derive(Clone, Serialize)]
pub struct Profile {
    id: String,
    name: String,
    description: String,
    sixel: bool,
}

#[tauri::command]
pub fn profiles() -> Vec<Profile> {
    #[cfg(windows)]
    let items = [
        ("powershell", "PowerShell", "Windows · 本地终端"),
        ("nvim", "Neovim 原位示例", "真实 nvim · 公式与图片"),
        ("wsl", "WSL", "Linux · 默认发行版"),
        ("cmd", "Command Prompt", "Windows · 命令提示符"),
    ];
    #[cfg(not(windows))]
    let items = [
        ("default", "Shell", "本地登录 Shell"),
        ("nvim", "Neovim 原位示例", "真实 nvim · 公式与图片"),
    ];
    items
        .into_iter()
        .map(|(id, name, description)| Profile {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            // Explicit per-launch compatibility control; never mutate host TERM
            // or pretend SIXEL is available when its decoder is disabled.
            sixel: std::env::var("LUMEN_DISABLE_SIXEL").as_deref() != Ok("1"),
        })
        .collect()
}

fn nvim_command() -> Result<CommandBuilder, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let install = crate::nvim_launcher::installation(&executable)?;
    crate::nvim_launcher::editor_command(&install, std::env::var_os("LUMEN_NVIM"), [])?;
    let mut cmd = CommandBuilder::new(&install.launcher);
    cmd.arg(install.root.join("examples/inline.md"));
    Ok(cmd)
}

fn command_for(profile: &str) -> Result<CommandBuilder, String> {
    #[cfg(windows)]
    let mut command = match profile {
        "powershell" => {
            let mut cmd = CommandBuilder::new("powershell.exe");
            cmd.args(["-NoLogo", "-NoExit"]);
            cmd
        }
        "wsl" => {
            let mut cmd = CommandBuilder::new("wsl.exe");
            cmd.arg("~");
            cmd
        }
        "cmd" => CommandBuilder::new("cmd.exe"),
        "nvim" => nvim_command()?,
        _ => return Err("Unknown shell profile".into()),
    };
    #[cfg(not(windows))]
    let mut command = {
        if profile != "default" && profile != "nvim" {
            return Err("Unknown shell profile".into());
        }
        let mut cmd = if profile == "nvim" {
            nvim_command()?
        } else {
            CommandBuilder::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()))
        };
        if profile != "nvim" {
            cmd.arg("-l");
        }
        cmd
    };
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        command.cwd(home);
    }
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "Lumen");
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let install = crate::nvim_launcher::installation(&executable)?;
    command.env("LUMEN_HOME", &install.root);
    #[cfg(windows)]
    if profile != "wsl" {
        // Only this child sees the bundled launcher; never change the global PATH.
        let mut path =
            crate::nvim_launcher::shell_path(&install, std::env::var_os("PATH").as_deref())?;
        let zellij = install.root.join("zellij");
        if zellij.join("zellij.exe").is_file() {
            let mut paths: Vec<_> = std::env::split_paths(&path).collect();
            paths.insert(1, zellij.clone());
            path = std::env::join_paths(paths).map_err(|e| e.to_string())?;
            command.env("LUMEN_ZELLIJ", zellij.join("zellij.exe"));
        }
        command.env("PATH", path);
    }
    Ok(command)
}

#[derive(Default)]
struct FlowState {
    pending: usize,
    closed: bool,
}

#[derive(Default)]
struct Flow {
    state: Mutex<FlowState>,
    ready: Condvar,
}

impl Flow {
    fn reserve(&self, bytes: usize) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return false;
        };
        while !state.closed && state.pending.saturating_add(bytes) > MAX_IN_FLIGHT {
            let Ok((next, timeout)) = self.ready.wait_timeout(state, Duration::from_secs(30))
            else {
                return false;
            };
            state = next;
            // A suspended/minimized renderer must not kill a long-running job.
            // Explicit shutdown or a failed IPC send closes the flow instead.
            let _ = timeout;
        }
        if state.closed {
            return false;
        }
        state.pending += bytes;
        true
    }
    fn acknowledge(&self, bytes: usize) {
        if let Ok(mut state) = self.state.lock() {
            state.pending = state.pending.saturating_sub(bytes);
        }
        self.ready.notify_all();
    }
    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
        }
        self.ready.notify_all();
    }
}

struct Session {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    flow: Flow,
}

impl Session {
    fn stop(&self) {
        self.flow.close();
        if let Ok(mut killer) = self.killer.lock() {
            let _ = killer.kill();
        }
    }
    // ClosePseudoConsole may wait for the output pipe to drain. Never do this
    // on the UI thread, and keep the independent reader alive until EOF.
    fn release_pty(&self) {
        if let Ok(mut writer) = self.writer.lock() {
            writer.take();
        }
        if let Ok(mut master) = self.master.lock() {
            master.take();
        }
    }
}

#[derive(Default)]
pub struct Sessions(Arc<Mutex<HashMap<String, Arc<Session>>>>);

impl Sessions {
    fn get(&self, id: &str) -> Result<Arc<Session>, String> {
        self.0
            .lock()
            .map_err(|_| "Session lock unavailable")?
            .get(id)
            .cloned()
            .ok_or("Session has ended".into())
    }
    pub fn shutdown(&self) {
        if let Ok(mut sessions) = self.0.lock() {
            for (_, session) in sessions.drain() {
                session.stop();
            }
        }
    }
}

impl Drop for Sessions {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SessionEvent {
    Exit { code: Option<u32> },
    Error { message: String },
}

fn size(rows: u16, cols: u16) -> Result<PtySize, String> {
    if !(2..=300).contains(&rows) || !(2..=500).contains(&cols) {
        return Err("Terminal size must be 2–300 rows and 2–500 columns".into());
    }
    Ok(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })
}

// Raw byte channels preserve partial UTF-8 and control sequences across reads.
#[tauri::command]
pub async fn create_session(
    state: State<'_, Sessions>,
    profile: String,
    rows: u16,
    cols: u16,
    on_data: Channel<Response>,
    on_event: Channel<SessionEvent>,
) -> Result<String, String> {
    let registry = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut map = registry.lock().map_err(|_| "Session lock unavailable")?;
        if map.len() >= MAX_SESSIONS {
            return Err("最多同时打开 8 个终端".into());
        }
        #[cfg(windows)]
        crate::conpty_runtime::runtime().map_err(|e| e.to_string())?;
        let pair = native_pty_system()
            .openpty(size(rows, cols)?)
            .map_err(|e| e.to_string())?;
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
        let mut child = pair
            .slave
            .spawn_command(command_for(&profile)?)
            .map_err(|e| e.to_string())?;
        drop(pair.slave);
        let id = uuid::Uuid::new_v4().to_string();
        let session = Arc::new(Session {
            master: Mutex::new(Some(pair.master)),
            writer: Mutex::new(Some(writer)),
            killer: Mutex::new(child.clone_killer()),
            flow: Flow::default(),
        });
        map.insert(id.clone(), session.clone());
        drop(map);
        let session_id = id.clone();
        let read_session = session.clone();
        let read_event = on_event.clone();
        let (drained_tx, drained_rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if !read_session.flow.reserve(n) {
                            read_session.stop();
                            // Drain on shutdown so ClosePseudoConsole cannot deadlock.
                            continue;
                        }
                        if on_data.send(Response::new(buf[..n].to_vec())).is_err() {
                            read_session.stop();
                        }
                    }
                    // ConPTY can report a broken pipe instead of EOF on normal exit.
                    Err(error) => {
                        if error.kind() != std::io::ErrorKind::BrokenPipe {
                            let _ = read_event.send(SessionEvent::Error {
                                message: error.to_string(),
                            });
                        }
                        break;
                    }
                }
            }
            read_session.stop();
            let _ = drained_tx.send(());
        });
        std::thread::spawn(move || {
            let code = child.wait().ok().map(|s| s.exit_code());
            session.release_pty();
            let _ = drained_rx.recv_timeout(Duration::from_secs(5));
            session.flow.close();
            if let Ok(mut map) = registry.lock() {
                map.remove(&session_id);
            }
            let _ = on_event.send(SessionEvent::Exit { code });
        });
        Ok(id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn write_session(
    state: State<'_, Sessions>,
    id: String,
    data: String,
    binary: Option<bool>,
) -> Result<(), String> {
    if data.len() > 64 * 1024 {
        return Err("Input chunk is too large".into());
    }
    let session = state.get(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut lock = session
            .writer
            .lock()
            .map_err(|_| "Writer lock unavailable")?;
        let writer = lock.as_mut().ok_or("Session has ended")?;
        let bytes = if binary.unwrap_or(false) {
            data.chars()
                .map(|c| u8::try_from(c as u32).map_err(|_| "Invalid binary input"))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            data.into_bytes()
        };
        writer.write_all(&bytes).map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn resize_session(
    state: State<'_, Sessions>,
    id: String,
    rows: u16,
    cols: u16,
) -> Result<(), String> {
    state
        .get(&id)?
        .master
        .lock()
        .map_err(|_| "PTY lock unavailable")?
        .as_ref()
        .ok_or("Session has ended")?
        .resize(size(rows, cols)?)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ack_output(state: State<'_, Sessions>, id: String, bytes: usize) -> Result<(), String> {
    state.get(&id)?.flow.acknowledge(bytes.min(MAX_IN_FLIGHT));
    Ok(())
}

#[tauri::command]
pub fn close_session(state: State<'_, Sessions>, id: String) -> Result<(), String> {
    let session = state
        .0
        .lock()
        .map_err(|_| "Session lock unavailable")?
        .remove(&id);
    if let Some(session) = session {
        session.stop();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(windows)]
    fn conpty_preserves_graphics_protocols() {
        crate::conpty_runtime::runtime().unwrap();
        let pair = native_pty_system().openpty(size(24, 80).unwrap()).unwrap();
        let mut cmd = CommandBuilder::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[Console]::Write([char]27 + ']777;LUMEN-PROBE' + [char]7); [Console]::Write([char]27 + '_Ga=q,i=31,s=1,v=1,f=24;AAAA' + [char]27 + '\\'); [Console]::Write([char]27 + 'Pq#0;2;100;0;0~' + [char]27 + '\\'); Write-Output 'DONE'",
        ]);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let mut writer = pair.master.take_writer().unwrap();
        let mut child = pair.slave.spawn_command(cmd).unwrap();
        drop(pair.slave);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut output = Vec::new();
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                output.extend_from_slice(&buf[..n]);
                if output.windows(4).any(|w| w == b"\x1b[6n") {
                    let _ = writer.write_all(b"\x1b[1;1R");
                }
                if String::from_utf8_lossy(&output).contains("DONE") {
                    break;
                }
            }
            let _ = tx.send(output);
        });
        let output = rx.recv_timeout(Duration::from_secs(15)).unwrap();
        let _ = child.kill();
        let _ = child.wait();
        assert!(
            String::from_utf8_lossy(&output).contains("\x1b]777;LUMEN-PROBE\x07"),
            "{:?}",
            String::from_utf8_lossy(&output)
        );
        let output = String::from_utf8_lossy(&output);
        assert!(
            output.contains("\x1b_Ga=q,i=31,s=1,v=1,f=24;AAAA\x1b\\"),
            "{output:?}"
        );
        assert!(output.contains("\x1bPq#0;2;100;0;0~\x1b\\"), "{output:?}");
    }
    #[test]
    fn rejects_invalid_dimensions_and_profiles() {
        assert!(size(0, 80).is_err());
        assert!(size(25, 501).is_err());
        assert!(size(24, 80).is_ok());
        assert!(command_for("arbitrary-executable").is_err());
    }
    #[test]
    fn closed_flow_unblocks_producer() {
        let flow = Arc::new(Flow::default());
        assert!(flow.reserve(MAX_IN_FLIGHT));
        let copy = flow.clone();
        let waiter = std::thread::spawn(move || copy.reserve(1));
        flow.close();
        assert!(!waiter.join().unwrap());
    }
    #[test]
    fn acknowledges_without_underflow() {
        let flow = Flow::default();
        flow.reserve(12);
        flow.acknowledge(100);
        assert_eq!(flow.state.lock().unwrap().pending, 0);
    }
    #[test]
    fn native_pty_round_trip() {
        #[cfg(windows)]
        crate::conpty_runtime::runtime().unwrap();
        let pair = native_pty_system().openpty(size(24, 80).unwrap()).unwrap();
        #[cfg(windows)]
        let mut cmd = CommandBuilder::new("cmd.exe");
        #[cfg(windows)]
        cmd.args(["/c", "echo LUMEN_PTY_OK"]);
        #[cfg(not(windows))]
        let mut cmd = CommandBuilder::new("/bin/sh");
        #[cfg(not(windows))]
        cmd.args(["-c", "printf 'LUMEN_PTY_OK\\n'"]);
        let mut reader = pair.master.try_clone_reader().unwrap();
        let mut writer = pair.master.take_writer().unwrap();
        let mut child = pair.slave.spawn_command(cmd).unwrap();
        drop(pair.slave);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut output = Vec::new();
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                output.extend_from_slice(&buf[..n]);
                // Reply to ConPTY's startup cursor-position request.
                if output.windows(4).any(|w| w == b"\x1b[6n") {
                    let _ = writer.write_all(b"\x1b[1;1R");
                }
                if String::from_utf8_lossy(&output).contains("LUMEN_PTY_OK") {
                    let _ = tx.send(true);
                    break;
                }
            }
        });
        let result = rx.recv_timeout(Duration::from_secs(15));
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(result, Ok(true), "PTY did not deliver output within 15s");
    }
}
