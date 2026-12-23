//! Darwin has no pidfd. A task's audit token identifies a particular process
//! generation even if it exits and the kernel reuses the numeric PID.
use libc::{kern_return_t, mach_port_t, pid_t};
use std::mem::size_of_val;

unsafe extern "C" {
    fn task_name_for_pid(task: mach_port_t, pid: pid_t, name: *mut mach_port_t) -> kern_return_t;
    fn mach_port_deallocate(task: mach_port_t, name: mach_port_t) -> kern_return_t;
    fn proc_signal_with_audittoken(token: *mut [u32; 8], signal: i32) -> i32;
}

fn kill_member(leader: pid_t, pid: pid_t) {
    // SAFETY: each out pointer references writable storage of the declared
    // type. A successful name-port acquisition owns exactly one send right.
    unsafe {
        if pid <= 0 || libc::getsid(pid) != leader {
            return;
        }
        #[allow(deprecated)]
        let task = libc::mach_task_self();
        let mut name = 0;
        if task_name_for_pid(task, pid, &mut name) != 0 {
            return;
        }
        // <mach/task_info.h> TASK_AUDIT_TOKEN returns eight natural_t words.
        const TASK_AUDIT_TOKEN: u32 = 15;
        let mut token = [0u32; 8];
        let mut count = token.len() as u32;
        let status = libc::task_info(
            name,
            TASK_AUDIT_TOKEN,
            token.as_mut_ptr().cast(),
            &mut count,
        );
        mach_port_deallocate(task, name);
        if status == 0 && count == 8 && libc::getsid(pid) == leader {
            proc_signal_with_audittoken(&mut token, libc::SIGKILL);
        }
    }
}

pub(crate) fn kill_members(leader: pid_t) {
    // The shared guard holds the leader waitable. Signaling that PID is safe
    // even if system policy prevents querying Mach task ports.
    unsafe { libc::kill(leader, libc::SIGKILL) };
    let estimate = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if estimate <= 0 {
        return;
    }
    let mut pids = vec![0; estimate as usize + 64];
    loop {
        let count = unsafe {
            libc::proc_listallpids(
                pids.as_mut_ptr().cast(),
                size_of_val(pids.as_slice()) as i32,
            )
        };
        if count < pids.len() as i32 {
            for &pid in &pids[..count.max(0) as usize] {
                if pid != leader {
                    kill_member(leader, pid);
                }
            }
            break;
        }
        pids.resize(pids.len() * 2, 0);
    }
}
