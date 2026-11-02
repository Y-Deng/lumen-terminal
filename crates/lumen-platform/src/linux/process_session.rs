//! Linux PTY session ownership, including jobs in other process groups.
//! Keep the leader waitable until cleanup finishes, so its session ID cannot
//! be reused. Each signal uses a pidfd, never a recycled numeric child PID.
use std::{
    fs, io,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    sync::Mutex,
};

pub struct ProcessSession {
    leader: libc::pid_t,
    reaped: Mutex<bool>,
}

impl ProcessSession {
    pub fn new(pid: u32) -> io::Result<Self> {
        let leader = pid as libc::pid_t;
        if unsafe { libc::getsid(leader) } != leader {
            return Err(io::Error::other("PTY child is not its own session leader"));
        }
        Ok(Self {
            leader,
            reaped: Mutex::new(false),
        })
    }

    pub fn stop(&self) {
        if let Ok(reaped) = self.reaped.lock() {
            if !*reaped {
                self.kill_members();
            }
        }
    }

    pub fn wait(&self, child: &mut dyn portable_pty::Child) -> Option<u32> {
        // portable-pty's wait reaps the leader. Wait non-destructively first.
        loop {
            let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::zeroed();
            let result = unsafe {
                libc::waitid(
                    libc::P_PID,
                    self.leader as u32,
                    info.as_mut_ptr(),
                    libc::WEXITED | libc::WNOWAIT,
                )
            };
            if result == 0 {
                break;
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                // Unexpected external reap: no longer own the numeric SID.
                *self.reaped.lock().unwrap_or_else(|p| p.into_inner()) = true;
                return child.wait().ok().map(|s| s.exit_code());
            }
        }
        let mut reaped = self.reaped.lock().unwrap_or_else(|p| p.into_inner());
        self.kill_members();
        let code = child.wait().ok().map(|s| s.exit_code());
        *reaped = true;
        code
    }

    fn kill_members(&self) {
        // Foreground and background shell jobs have distinct PGIDs but the
        // same SID. Deliberately detached (setsid) daemons are outside this
        // boundary; this is session cleanup, not a cgroup/security sandbox.
        let Ok(entries) = fs::read_dir("/proc") else {
            return;
        };
        let mut members = Vec::new();
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<libc::pid_t>().ok())
            else {
                continue;
            };
            if unsafe { libc::getsid(pid) } != self.leader {
                continue;
            }
            let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
            if raw < 0 {
                continue;
            }
            let fd = unsafe { OwnedFd::from_raw_fd(raw) };
            if unsafe { libc::getsid(pid) } == self.leader {
                members.push(fd);
            }
        }
        for fd in members {
            unsafe {
                libc::syscall(
                    libc::SYS_pidfd_send_signal,
                    fd.as_raw_fd(),
                    libc::SIGKILL,
                    std::ptr::null::<libc::siginfo_t>(),
                    0,
                );
            }
        }
    }
}

pub fn running(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|s| {
            s.rsplit_once(") ")
                .map(|(_, rest)| !rest.starts_with(['Z', 'X']))
        })
        .unwrap_or(false)
}
