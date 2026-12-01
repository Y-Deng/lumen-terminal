#![cfg(windows)]

use lumen_platform::session::{Output, Session};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

fn wait_output(session: &Session, needle: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut output = Vec::new();
    while Instant::now() < deadline {
        match session.output.recv_timeout(Duration::from_millis(50)) {
            Ok(Output::Bytes(bytes)) => output.extend(bytes),
            Ok(Output::Error(error)) => panic!("PTY: {error}"),
            Ok(Output::Exit(code)) => panic!("Unexpected shell exit: {code:?}"),
            Err(_) => {}
        }
        if String::from_utf8_lossy(&output).contains(needle) {
            return;
        }
    }
    panic!(
        "Timed out waiting for {needle:?}: {}",
        String::from_utf8_lossy(&output)
    );
}

#[test]
#[ignore = "Requires complete Windows runtime in LUMEN_TEST_RUNTIME; real ConPTY/Yazi"]
fn q_changes_parent_shell_directory_and_uppercase_q_keeps_it() {
    let runtime =
        std::path::PathBuf::from(std::env::var_os("LUMEN_TEST_RUNTIME").expect("runtime"));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../integrations/shell/yazi.ps1");
    for key in [b'q', b'Q'] {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let browse = base.join("browse");
        let child = browse.join("01 child 中文 [x] & 'quoted'");
        std::fs::create_dir_all(&child).unwrap();
        std::fs::create_dir(base.join("temp")).unwrap();
        std::fs::write(
            child.join("READY_INSIDE.txt"),
            "directory navigation fixture",
        )
        .unwrap();
        let result = base.join("result.json");
        let session = Session::spawn(&runtime, "powershell", base, 140, 36, true).unwrap();
        wait_output(&session, "PS ");
        // Inject only our owned function text: the restricted test account cannot
        // read execution-policy registry keys. Never load the user's profile.
        session.write(format!(
            "$ErrorActionPreference='Stop'; . ([ScriptBlock]::Create([IO.File]::ReadAllText({}))); yazi {}; [IO.File]::WriteAllText({}, (@{{cwd=(Get-Location).Path;code=$LASTEXITCODE;kind=(Get-Command yazi).CommandType.ToString()}} | ConvertTo-Json))\r",
            quote(&script), quote(&browse), quote(&result)
        ).into_bytes()).unwrap();
        wait_output(&session, "READY_INSIDE.txt");
        session.write(b"l".to_vec()).unwrap();
        // Drain redraws while the actual Yazi directory change settles.
        let settle = Instant::now() + Duration::from_millis(600);
        while Instant::now() < settle {
            let _ = session.output.recv_timeout(Duration::from_millis(40));
        }
        session.write(vec![key]).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        while !result.is_file() && Instant::now() < deadline {
            if let Ok(Output::Error(error)) = session.output.recv_timeout(Duration::from_millis(50))
            {
                panic!("{error}");
            }
        }
        let state: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&result).expect("Shell did not resume")).unwrap();
        assert_eq!(state["kind"], "Function");
        assert_eq!(state["code"], 0);
        let expected = if key == b'q' { &child } else { base };
        assert_eq!(
            std::fs::canonicalize(state["cwd"].as_str().unwrap()).unwrap(),
            std::fs::canonicalize(expected).unwrap()
        );
        let leftover: Vec<_> = std::fs::read_dir(base.join("temp"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover.is_empty(), "cwd temporary files survived");
        println!("PASS: {} with real Yazi, parent Shell cwd, Unicode/literal paths, exit status and temporary-file cleanup", key as char);
        drop(session);
    }
}
