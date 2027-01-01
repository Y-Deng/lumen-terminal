//! Block off the UI thread on registry publication, not on terminal activity.
//! Watch only file names in this one directory. Package extraction, lock files,
//! editor requests and last-exit updates live in subdirectories.
use std::{os::windows::ffi::OsStrExt, time::Duration};
use windows_sys::Win32::{
    Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
        FILE_NOTIFY_CHANGE_FILE_NAME,
    },
    System::Threading::WaitForSingleObject,
};

pub fn watch_registry(mut refresh: impl FnMut() -> bool, alive: impl Fn() -> bool) {
    let Ok(path) = crate::plugins::state_dir() else {
        return;
    };
    if std::fs::create_dir_all(&path).is_err() {
        refresh();
        return;
    }
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: wide is NUL terminated. A valid handle is used and closed only
    // by this thread, including when the sender goes away.
    let handle =
        unsafe { FindFirstChangeNotificationW(wide.as_ptr(), 0, FILE_NOTIFY_CHANGE_FILE_NAME) };
    if handle == INVALID_HANDLE_VALUE {
        refresh();
        return;
    }
    let mut dirty = true;
    while alive() {
        if dirty && !refresh() {
            break;
        }
        dirty = false;
        // A timeout only checks window lifetime. No timer wakes the GUI.
        match unsafe { WaitForSingleObject(handle, 60_000) } {
            WAIT_TIMEOUT => continue,
            WAIT_OBJECT_0 => {
                std::thread::sleep(Duration::from_millis(24));
                if unsafe { FindNextChangeNotification(handle) } == 0 {
                    break;
                }
                dirty = true;
            }
            _ => break,
        }
    }
    unsafe {
        FindCloseChangeNotification(handle);
    }
}
