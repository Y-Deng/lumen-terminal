//! Linux PTY session ownership, including jobs in other process groups.
//! Keep the leader waitable until cleanup finishes, so its session ID cannot
//! be reused. Each signal uses a pidfd, never a recycled numeric child PID.
use std::{
    fs,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
};

pub(crate) fn kill_members(leader: libc::pid_t) {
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
        if unsafe { libc::getsid(pid) } != leader {
            continue;
        }
        let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) } as i32;
        if raw < 0 {
            continue;
        }
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        if unsafe { libc::getsid(pid) } == leader {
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

pub fn running(pid: u32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|s| {
            s.rsplit_once(") ")
                .map(|(_, rest)| !rest.starts_with(['Z', 'X']))
        })
        .unwrap_or(false)
}
