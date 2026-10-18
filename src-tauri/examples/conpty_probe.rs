//! Standalone byte-path diagnostic. No Zellij or renderer, no global settings.
#[cfg(windows)]
mod windows {
    use std::{
        ffi::c_void,
        fs::File,
        io::{Read, Write},
        mem,
        os::windows::io::FromRawHandle,
        ptr,
        sync::mpsc,
        time::Duration,
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Console::{ClosePseudoConsole, CreatePseudoConsole, COORD},
            Pipes::CreatePipe,
            Threading::{
                CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList,
                TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
                EXTENDED_STARTUPINFO_PRESENT, PROCESS_INFORMATION, STARTF_USESTDHANDLES,
                STARTUPINFOEXW,
            },
        },
    };

    fn pipe() -> (HANDLE, HANDLE) {
        let (mut read, mut write) = (ptr::null_mut(), ptr::null_mut());
        assert_ne!(
            unsafe { CreatePipe(&mut read, &mut write, ptr::null(), 0) },
            0
        );
        (read, write)
    }
    pub fn run() {
        type Create = unsafe extern "system" fn(COORD, HANDLE, HANDLE, u32, *mut isize) -> i32;
        type Close = unsafe extern "system" fn(isize);
        let path = std::env::args().nth(1);
        let (create, close): (Create, Close) = if let Some(path) = &path {
            use windows_sys::Win32::System::LibraryLoader::{
                GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            };
            let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
            let module = unsafe {
                LoadLibraryExW(
                    wide.as_ptr(),
                    ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            };
            assert!(
                !module.is_null(),
                "DLL load failed: {}",
                std::io::Error::last_os_error()
            );
            unsafe {
                (
                    mem::transmute::<unsafe extern "system" fn() -> isize, Create>(
                        GetProcAddress(module, c"CreatePseudoConsole".as_ptr().cast())
                            .or_else(|| {
                                GetProcAddress(module, c"ConptyCreatePseudoConsole".as_ptr().cast())
                            })
                            .expect("create export"),
                    ),
                    mem::transmute::<unsafe extern "system" fn() -> isize, Close>(
                        GetProcAddress(module, c"ClosePseudoConsole".as_ptr().cast())
                            .or_else(|| {
                                GetProcAddress(module, c"ConptyClosePseudoConsole".as_ptr().cast())
                            })
                            .expect("close export"),
                    ),
                )
            }
        } else {
            (CreatePseudoConsole, ClosePseudoConsole)
        };
        for flags in [0, 1, 2, 4, 7, 8] {
            let (input_read, input_write) = pipe();
            let (output_read, output_write) = pipe();
            let mut hpcon = 0;
            assert_eq!(
                unsafe {
                    create(
                        COORD { X: 80, Y: 24 },
                        input_read,
                        output_write,
                        flags,
                        &mut hpcon,
                    )
                },
                0
            );
            unsafe {
                CloseHandle(input_read);
                CloseHandle(output_write);
            }
            let mut reader = unsafe { File::from_raw_handle(output_read) };
            let mut writer = unsafe { File::from_raw_handle(input_write) };
            let (tx, rx) = mpsc::channel();
            let reader_thread = std::thread::spawn(move || {
                let mut out = Vec::new();
                let mut buf = [0u8; 4096];
                while let Ok(n) = reader.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    out.extend_from_slice(&buf[..n]);
                    if out.windows(4).any(|s| s == b"\x1b[6n") {
                        let _ = writer.write_all(b"\x1b[1;1R");
                    }
                    if out.windows(10).any(|s| s == b"PROBE-DONE") {
                        break;
                    }
                }
                let _ = tx.send(out);
            });
            let mut bytes = 0;
            unsafe {
                InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &mut bytes);
            }
            // usize alignment is sufficient for the opaque SDK attribute list.
            let mut storage = vec![0usize; bytes.div_ceil(mem::size_of::<usize>())];
            let attrs = storage.as_mut_ptr().cast();
            assert_ne!(
                unsafe { InitializeProcThreadAttributeList(attrs, 1, 0, &mut bytes) },
                0
            );
            assert_ne!(
                unsafe {
                    UpdateProcThreadAttribute(
                        attrs,
                        0,
                        0x20016,
                        hpcon as *const c_void,
                        mem::size_of::<isize>(),
                        ptr::null_mut(),
                        ptr::null(),
                    )
                },
                0
            );
            let mut start: STARTUPINFOEXW = unsafe { mem::zeroed() };
            start.StartupInfo.cb = mem::size_of::<STARTUPINFOEXW>() as u32;
            start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            start.StartupInfo.hStdInput = INVALID_HANDLE_VALUE;
            start.StartupInfo.hStdOutput = INVALID_HANDLE_VALUE;
            start.StartupInfo.hStdError = INVALID_HANDLE_VALUE;
            start.lpAttributeList = attrs;
            let mut process: PROCESS_INFORMATION = unsafe { mem::zeroed() };
            let command = r#"powershell.exe -NoLogo -NoProfile -NonInteractive -Command "[Console]::Write([char]27 + '_Ga=T,i=99,f=24,s=1,v=1,q=2;/wAA' + [char]27 + '\'); [Console]::Write([char]27 + 'P0;1q#0;2;100;0;0~' + [char]27 + '\'); [Console]::Write('PROBE-DONE'); Start-Sleep -Milliseconds 250""#;
            let mut wide: Vec<u16> = command.encode_utf16().chain([0]).collect();
            assert_ne!(
                unsafe {
                    CreateProcessW(
                        ptr::null(),
                        wide.as_mut_ptr(),
                        ptr::null(),
                        ptr::null(),
                        0,
                        EXTENDED_STARTUPINFO_PRESENT,
                        ptr::null(),
                        ptr::null(),
                        &start.StartupInfo,
                        &mut process,
                    )
                },
                0
            );
            unsafe {
                DeleteProcThreadAttributeList(attrs);
                CloseHandle(process.hThread);
            }
            let out = rx.recv_timeout(Duration::from_secs(10)).unwrap_or_default();
            unsafe {
                TerminateProcess(process.hProcess, 0);
                WaitForSingleObject(process.hProcess, 5000);
                CloseHandle(process.hProcess);
                close(hpcon);
            }
            let _ = reader_thread.join();
            let text = String::from_utf8_lossy(&out);
            println!(
                "{}",
                serde_json::json!({"runtime":path.as_deref().unwrap_or("system"),"flags":flags,"bytes":out.len(),"kitty":text.contains("\x1b_Ga=T,i=99,f=24,s=1,v=1,q=2;/wAA\x1b\\"),"sixel":text.contains("\x1bP0;1q#0;2;100;0;0~\x1b\\"),"done":text.contains("PROBE-DONE"),"output":text})
            );
        }
    }
}
fn main() {
    #[cfg(windows)]
    windows::run();
    #[cfg(not(windows))]
    eprintln!("This diagnostic requires Windows");
}
