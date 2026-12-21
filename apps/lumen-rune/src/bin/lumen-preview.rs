//! Private, sequential Neovim preview worker. Read one bounded JSON line per
//! request. Dropping the parent's pipe ends the process. No network listener.
use lumen_media::preview::render_file;
use lumen_rune::vector;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

const LIMIT: u64 = 100_000;

fn main() -> Result<(), String> {
    let _limit = lumen_platform::memory_limit()?;
    let root =
        PathBuf::from(std::env::var_os("LUMEN_MEDIA_DIR").ok_or("Missing preview directory")?);
    let mode = match std::env::args().nth(1).as_deref() {
        Some("--math") => 1,
        Some("--compose") => 2,
        Some("--image") => 0,
        _ => return Err("Invalid request type".into()),
    };
    // Bound each rendering operation even if a native decoder never returns.
    let (notify, watchdog) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(()) = watchdog.recv() {
            if watchdog.recv_timeout(Duration::from_secs(20)).is_err() {
                std::process::exit(124);
            }
        }
    });
    // Overlap the fixed part of layout startup with Neovim plugin loading.
    if mode == 1 {
        lumen_media::math::prime_math();
    }
    let mut input = io::stdin().lock();
    let mut line = Vec::new();
    let mut out = io::stdout().lock();
    loop {
        line.clear();
        let n = input
            .by_ref()
            .take(LIMIT + 1)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if line.pop() != Some(b'\n') {
            return Err("Invalid preview request".into());
        }
        notify.send(()).map_err(|e| e.to_string())?;
        let result = if mode == 2 {
            vector::reply(&root, &line)
        } else if mode == 1 {
            vector::nvim(&root, &line)
        } else {
            serde_json::from_slice::<(PathBuf, u32)>(&line)
                .map_err(|e| e.to_string())
                .and_then(|(path, page)| {
                    if !path.is_absolute() || page == 0 {
                        return Err("Invalid local file or page".into());
                    }
                    render_file(&root, &path, page)
                })
        };
        notify.send(()).map_err(|e| e.to_string())?;
        let response = result.unwrap_or_else(|error| serde_json::json!({"error":error}));
        writeln!(out, "{response}")
            .and_then(|_| out.flush())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
