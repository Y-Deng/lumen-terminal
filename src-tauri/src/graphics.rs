//! Bounded Kitty file transport. Never return filesystem details to terminal clients.
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use tauri::ipc::Response;

const LIMIT: u64 = 32 * 1024 * 1024;
const BAD_FILE: &str = "EBADF:Failed to read image file";

fn safe_path(path: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    #[cfg(windows)]
    {
        let text = path.to_string_lossy().replace('/', "\\");
        // No UNC/network, device namespaces, named pipes or NTFS alternate streams.
        if text.starts_with("\\") || text.get(2..).is_none_or(|s| s.contains(':')) {
            return false;
        }
    }
    #[cfg(not(windows))]
    {
        if ["/proc", "/sys", "/dev"]
            .iter()
            .any(|s| path.starts_with(s))
        {
            return false;
        }
    }
    true
}

fn canonical(path: &Path) -> std::io::Result<PathBuf> {
    let result = fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        // std uses a verbatim prefix for canonical local paths.
        Ok(PathBuf::from(
            result
                .to_string_lossy()
                .strip_prefix("\\\\?\\")
                .unwrap_or(&result.to_string_lossy()),
        ))
    }
    #[cfg(not(windows))]
    {
        Ok(result)
    }
}

fn read_image(path: &Path, temporary: bool, offset: u64, size: u64) -> Result<Vec<u8>, String> {
    let read = || -> Option<Vec<u8>> {
        if !safe_path(path) || size > LIMIT {
            return None;
        }
        let resolved = canonical(path).ok()?;
        if !safe_path(&resolved) || !fs::metadata(&resolved).ok()?.is_file() {
            return None;
        }
        // Temporary-file deletion is restricted to the OS temp directory and
        // the protocol's required marker; never delete an arbitrary client path.
        if temporary {
            let temp = canonical(&std::env::temp_dir()).ok()?;
            if !resolved.starts_with(&temp)
                || !resolved
                    .file_name()?
                    .to_string_lossy()
                    .contains("tty-graphics-protocol")
            {
                return None;
            }
        }
        let mut file = fs::File::open(&resolved).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        let remaining = meta.len().checked_sub(offset)?;
        let length = if size == 0 { remaining } else { size };
        if length == 0 || length > LIMIT || length > remaining {
            return None;
        }
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0; length as usize];
        file.read_exact(&mut bytes).ok()?;
        drop(file);
        // Re-check canonical identity before deletion to reduce path-swap risk.
        if temporary && canonical(path).ok()? == resolved {
            fs::remove_file(&resolved).ok()?;
        }
        Some(bytes)
    };
    read().ok_or_else(|| BAD_FILE.into())
}

#[cfg(windows)]
fn read_shared(name: &str, offset: u64, size: u64) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ},
    };
    let length = offset
        .checked_add(size)
        .filter(|v| *v <= LIMIT)
        .ok_or(BAD_FILE)?;
    if size == 0 || name.is_empty() || name.len() > 512 || name.contains('\0') {
        return Err(BAD_FILE.into());
    }
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    // Read-only view, bounded before mapping. Both the view and handle are closed
    // on every path; no arbitrary handles or pointers come from the client.
    unsafe {
        let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide.as_ptr());
        if handle.is_null() {
            return Err(BAD_FILE.into());
        }
        let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, length as usize);
        if view.Value.is_null() {
            CloseHandle(handle);
            return Err(BAD_FILE.into());
        }
        let result = std::slice::from_raw_parts(
            (view.Value as *const u8).add(offset as usize),
            size as usize,
        )
        .to_vec();
        UnmapViewOfFile(view);
        CloseHandle(handle);
        Ok(result)
    }
}

#[cfg(unix)]
fn read_shared(name: &str, offset: u64, size: u64) -> Result<Vec<u8>, String> {
    use std::os::fd::FromRawFd;
    if !name.starts_with('/')
        || name.len() < 2
        || name.len() > 255
        || name[1..].contains('/')
        || size == 0
        || size > LIMIT
    {
        return Err(BAD_FILE.into());
    }
    let name = std::ffi::CString::new(name).map_err(|_| BAD_FILE)?;
    let fd = unsafe { libc::shm_open(name.as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC, 0) };
    if fd < 0 {
        return Err(BAD_FILE.into());
    }
    let mut file = unsafe { fs::File::from_raw_fd(fd) };
    let result = (|| -> std::io::Result<Vec<u8>> {
        if offset
            .checked_add(size)
            .is_none_or(|end| end > file.metadata().map(|m| m.len()).unwrap_or(0))
        {
            return Err(std::io::Error::other("size"));
        }
        file.seek(SeekFrom::Start(offset))?;
        let mut bytes = vec![0; size as usize];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    })();
    unsafe {
        libc::shm_unlink(name.as_ptr());
    }
    result.map_err(|_| BAD_FILE.into())
}

#[tauri::command]
pub async fn read_graphics_resource(
    path: String,
    medium: String,
    offset: u64,
    size: u64,
) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = match medium.as_str() {
            "f" | "t" => read_image(Path::new(&path), medium == "t", offset, size),
            "s" => read_shared(&path, offset, size),
            _ => Err("ENOTSUP:transmission medium not supported".into()),
        }?;
        Ok(Response::new(bytes))
    })
    .await
    .map_err(|_| BAD_FILE.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_file_and_offset() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("image.bin");
        fs::write(&p, b"012345").unwrap();
        assert_eq!(read_image(&p, false, 2, 3).unwrap(), b"234");
        assert!(read_image(&p, false, 7, 0).is_err());
        assert!(read_image(&p, false, 0, LIMIT + 1).is_err());
    }
    #[test]
    fn file_errors_are_indistinguishable_and_no_arbitrary_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("ordinary.bin");
        fs::write(&p, b"image").unwrap();
        let failures = [
            read_image(&p, true, 0, 0),
            read_image(dir.path(), false, 0, 0),
            read_image(&dir.path().join("missing"), false, 0, 0),
            read_image(Path::new("relative"), false, 0, 0),
        ];
        assert!(failures.iter().all(|r| r.as_ref().unwrap_err() == BAD_FILE));
        assert!(p.exists());
    }
    #[test]
    fn temporary_protocol_file_is_removed_after_read() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("tty-graphics-protocol-test");
        fs::write(&p, b"image").unwrap();
        assert_eq!(read_image(&p, true, 0, 0).unwrap(), b"image");
        assert!(!p.exists());
    }
    #[test]
    #[cfg(windows)]
    fn rejects_device_network_and_alternate_stream_paths() {
        for path in [
            r"\\.\pipe\test",
            r"\\server\share\image",
            r"C:\test.png:secret",
            r"\\?\GLOBALROOT\Device\test",
        ] {
            assert!(!safe_path(Path::new(path)));
        }
    }
    #[test]
    #[cfg(windows)]
    fn shared_memory_round_trip() {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
            System::Memory::{
                CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_WRITE, PAGE_READWRITE,
            },
        };
        let name = format!("lumen-graphics-test-{}", uuid::Uuid::new_v4());
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let handle = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                0,
                4096,
                wide.as_ptr(),
            );
            assert!(!handle.is_null());
            let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, 4096);
            assert!(!view.Value.is_null());
            std::ptr::copy_nonoverlapping(b"test-data".as_ptr(), view.Value as *mut u8, 9);
            assert_eq!(read_shared(&name, 5, 4).unwrap(), b"data");
            assert!(read_shared(&name, 0, LIMIT + 1).is_err());
            UnmapViewOfFile(view);
            CloseHandle(handle);
        }
    }
}
