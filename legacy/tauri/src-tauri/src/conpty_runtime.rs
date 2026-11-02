//! Pin an app-local Microsoft ConPTY for the lifetime of this process.
//! Shared verbatim with the Zellij Windows compatibility patch.
use std::{io, os::windows::ffi::OsStrExt, path::Path, sync::OnceLock};
use windows_sys::Win32::{
    Foundation::HANDLE,
    System::{
        Console::{COORD, HPCON},
        LibraryLoader::{
            GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LoadLibraryExW,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        },
    },
};

pub struct Runtime {
    pub create: unsafe extern "system" fn(COORD, HANDLE, HANDLE, u32, *mut HPCON) -> i32,
    pub resize: unsafe extern "system" fn(HPCON, COORD) -> i32,
    pub close: unsafe extern "system" fn(HPCON),
}

fn load(directory: &Path) -> io::Result<Runtime> {
    let path = directory.join("conpty.dll").canonicalize()?;
    // Microsoft's DLL otherwise silently falls back to the system conhost.
    if !directory.join("OpenConsole.exe").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Missing bundled ConPTY/OpenConsole.exe",
        ));
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        // portable-pty 0.9 resolves by module name. Fail closed if an unrelated
        // module was loaded first; never let PATH select a different runtime.
        let name: Vec<u16> = "conpty.dll\0".encode_utf16().collect();
        let existing = GetModuleHandleW(name.as_ptr());
        if !existing.is_null() {
            let mut buf = vec![0u16; 32768];
            let n = GetModuleFileNameW(existing, buf.as_mut_ptr(), buf.len() as u32);
            let loaded = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n as usize]));
            if n == 0 || loaded.canonicalize()? != path {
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
        // Keep the module reference pinned: PTYs can outlive individual sessions.
        // Legacy names are also needed by portable-pty; these are official aliases.
        let create = GetProcAddress(module, c"CreatePseudoConsole".as_ptr().cast())
            .ok_or_else(|| io::Error::other("ConPTY create export missing"))?;
        let resize = GetProcAddress(module, c"ResizePseudoConsole".as_ptr().cast())
            .ok_or_else(|| io::Error::other("ConPTY resize export missing"))?;
        let close = GetProcAddress(module, c"ClosePseudoConsole".as_ptr().cast())
            .ok_or_else(|| io::Error::other("ConPTY close export missing"))?;
        Ok(Runtime {
            create: std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(COORD, HANDLE, HANDLE, u32, *mut HPCON) -> i32,
            >(create),
            resize: std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(HPCON, COORD) -> i32,
            >(resize),
            close: std::mem::transmute::<
                unsafe extern "system" fn() -> isize,
                unsafe extern "system" fn(HPCON),
            >(close),
        })
    }
}

pub fn runtime() -> io::Result<&'static Runtime> {
    static RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let directory = exe
                .parent()
                .ok_or("Missing executable directory")?
                .join("conpty");
            load(&directory).map_err(|e| {
                format!(
                    "Bundled ConPTY is missing or damaged ({}): {e}",
                    directory.display()
                )
            })
        })
        .as_ref()
        .map_err(|e| io::Error::other(e.clone()))
}

// Zellij calls the same table for create, resize and close. Mixing kernel32
// and redistributable APIs on one HPCON is not supported.
#[allow(non_snake_case, dead_code)]
pub unsafe fn CreatePseudoConsole(
    size: COORD,
    input: HANDLE,
    output: HANDLE,
    flags: u32,
    hpcon: *mut HPCON,
) -> i32 {
    match runtime() {
        Ok(api) => (api.create)(size, input, output, flags, hpcon),
        Err(error) => {
            eprintln!("{error}");
            0x80070002u32 as i32
        }
    }
}
#[allow(non_snake_case, dead_code)]
pub unsafe fn ResizePseudoConsole(hpcon: HPCON, size: COORD) -> i32 {
    (runtime().expect("runtime retained after creation").resize)(hpcon, size)
}
#[allow(non_snake_case, dead_code)]
pub unsafe fn ClosePseudoConsole(hpcon: HPCON) {
    (runtime().expect("runtime retained after creation").close)(hpcon)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_runtime_is_an_error_not_a_system_fallback() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path()).is_err());
    }
}
