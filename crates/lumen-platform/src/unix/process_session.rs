//! Hold the session leader waitable during cleanup so its SID cannot be reused.
use std::{io, sync::Mutex};

#[cfg(target_os = "linux")]
use crate::linux::process_session::kill_members;
#[cfg(target_os = "macos")]
use crate::macos::process_session::kill_members;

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
                kill_members(self.leader);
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
        kill_members(self.leader);
        let code = child.wait().ok().map(|s| s.exit_code());
        *reaped = true;
        code
    }
}
