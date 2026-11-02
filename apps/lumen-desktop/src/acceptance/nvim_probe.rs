//! Opt-in real TUI runner for scratch-only Neovim layout regressions.
#[test]
#[ignore = "requires LUMEN_PROBE_RUNTIME, LUMEN_PROBE_DIR, LUMEN_NVIM_PROBE_SCRIPT"]
fn isolated_nvim_layout() {
    use crate::{
        backend::{Output, Session},
        core::Core,
    };
    use std::{
        path::PathBuf,
        time::{Duration, Instant},
    };
    let env = |key| PathBuf::from(std::env::var_os(key).expect(key));
    let root = env("LUMEN_PROBE_RUNTIME");
    let dir = env("LUMEN_PROBE_DIR");
    let script = env("LUMEN_NVIM_PROBE_SCRIPT");
    std::fs::create_dir_all(dir.join("temp")).unwrap();
    let report = dir.join("report.json");
    assert!(!report.exists(), "Use a fresh evidence directory");
    let cols = std::env::var("LUMEN_NVIM_PROBE_COLS")
        .ok()
        .map(|s| s.parse().unwrap())
        .unwrap_or(100);
    let session = Session::spawn(&root, "powershell", &dir, cols, 43, true).unwrap();
    let mut core = Core::new(cols, 43);
    let pump = |core: &mut Core, duration: Duration| {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            while let Ok(output) = session.output.try_recv() {
                if let Output::Bytes(bytes) = output {
                    for reply in core.feed(&bytes) {
                        session.write(reply).unwrap();
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    pump(&mut core, Duration::from_secs(3));
    session.write(b"\r".to_vec()).unwrap();
    pump(&mut core, Duration::from_secs(2));
    let quote = |p: PathBuf| p.to_string_lossy().replace('\\', "/").replace('\'', "''");
    let lazy = std::env::var_os("LUMEN_NVIM_PROBE_LAZY").is_some();
    let (exe, args) = if lazy {
        (root.join("bin/nvim.exe"), "-n -i NONE")
    } else {
        (root.join("nvim/bin/nvim.exe"), "-u NONE -n -i NONE")
    };
    session.write(format!("$env:LUMEN_NVIM_STATE='{}'; $env:LUMEN_NVIM_PROBE_REPORT='{}'; & '{}' {args} -c \"lua dofile([[{}]])\"\r",
        quote(dir.join("lazyvim")),quote(report.clone()),quote(exe),quote(script)).into_bytes()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(35);
    while !report.exists() && Instant::now() < deadline {
        pump(&mut core, Duration::from_millis(50));
    }
    pump(&mut core, Duration::from_millis(300));
    std::fs::write(dir.join("screen.txt"), core.plain_text()).unwrap();
    let result: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&report).expect("No report; inspect screen.txt"))
            .unwrap();
    session.write(b"\x1b:qa!\r".to_vec()).unwrap();
    pump(&mut core, Duration::from_millis(300));
    assert!(result["error"].is_null(), "{result}");
    println!(
        "PASS: real ConPTY Neovim layout; report={}",
        report.display()
    );
}
