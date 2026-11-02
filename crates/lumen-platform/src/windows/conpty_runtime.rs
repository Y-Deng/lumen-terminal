//! Pin the chosen runtime's ConPTY before portable-pty resolves its exports.
use std::{
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryExW,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    },
};

pub fn pin(root: &Path) -> io::Result<()> {
    static PINNED: Mutex<Option<PathBuf>> = Mutex::new(None);
    let dir = root.join("conpty");
    let path = dir.join("conpty.dll").canonicalize().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("Missing ConPTY in {}: {e}", dir.display()),
        )
    })?;
    if !dir.join("OpenConsole.exe").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Missing bundled conpty/OpenConsole.exe",
        ));
    }
    let mut pinned = PINNED
        .lock()
        .map_err(|_| io::Error::other("ConPTY lock poisoned"))?;
    if let Some(previous) = pinned.as_ref() {
        return if previous == &path {
            Ok(())
        } else {
            Err(io::Error::other(
                "A different ConPTY runtime is already pinned",
            ))
        };
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: named UTF-16 inputs are NUL terminated. On success keep a loader
    // reference for the lifetime of the process, even when all panes close.
    unsafe {
        let name: Vec<u16> = "conpty.dll\0".encode_utf16().collect();
        let existing = GetModuleHandleW(name.as_ptr());
        if !existing.is_null() {
            let mut buf = vec![0u16; 32768];
            let n = GetModuleFileNameW(existing, buf.as_mut_ptr(), buf.len() as u32) as usize;
            if n == 0
                || n >= buf.len()
                || PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])).canonicalize()? != path
            {
                return Err(io::Error::other("A different conpty.dll is already loaded"));
            }
        }
        let module = LoadLibraryExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        for export in [
            c"CreatePseudoConsole",
            c"ResizePseudoConsole",
            c"ClosePseudoConsole",
        ] {
            if GetProcAddress(module, export.as_ptr().cast()).is_none() {
                FreeLibrary(module);
                return Err(io::Error::other(format!(
                    "ConPTY export {export:?} is missing"
                )));
            }
        }
    }
    *pinned = Some(path);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_runtime_is_an_error_not_a_system_fallback() {
        let dir = tempfile::tempdir().unwrap();
        assert!(pin(dir.path()).is_err());
    }
}
