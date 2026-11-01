//! Explicit local diagnostic only: no host OpenCode config or chat history.
#[test]
#[ignore = "requires LUMEN_PROBE_RUNTIME, LUMEN_PROBE_DIR and LUMEN_PROBE_OPENCODE"]
fn isolated_opencode_input() {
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
    let executable = env("LUMEN_PROBE_OPENCODE");
    std::fs::create_dir_all(dir.join("temp")).unwrap();
    let transcript = serde_json::json!({"info":{
        "id":"ses_lumen_spaces_fixture","projectID":"global","title":"Lumen spacing fixture",
        "cost":0,"tokens":{"input":0,"output":0,"reasoning":0,"cache":{"read":0,"write":0}},
        "time":{"created":1,"updated":2},"location":{"directory":dir}},
        "messages":[{"id":"msg_fixture_user","type":"user","text":"Offline display fixture; do not send to a model","time":{"created":1}},
        {"id":"msg_fixture_answer","type":"assistant","agent":"build","model":{"id":"big-pickle","providerID":"opencode"},"time":{"created":2,"completed":3},"finish":"stop",
        "content":[{"type":"text","text":(1..=80).map(|n|format!("Line {n:02}: {}\n\n", "The quick brown fox jumps over the lazy dog. English paragraphs preserve every space between words. ".repeat(4))).collect::<String>()}]}]});
    std::fs::write(
        dir.join("fixture.json"),
        serde_json::to_vec_pretty(&transcript).unwrap(),
    )
    .unwrap();
    let session = Session::spawn(&root, "powershell", &dir, 120, 40, true).unwrap();
    let mut core = Core::new(120, 40);
    let pump = |core: &mut Core, duration: Duration| {
        let until = Instant::now() + duration;
        while Instant::now() < until {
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
    assert!(core.plain_text().contains("PS "));
    let quote = |path: PathBuf| path.to_string_lossy().replace('\'', "''");
    let mut command = String::new();
    for (key, sub) in [
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CACHE_HOME", "cache"),
    ] {
        command += &format!("$env:{key}='{}'; ", quote(dir.join(sub)));
    }
    command += &format!(
        "& '{}' session import '{}' --standalone\r",
        quote(executable.clone()),
        quote(dir.join("fixture.json"))
    );
    session.write(command.into_bytes()).unwrap();
    let import_deadline = Instant::now() + Duration::from_secs(25);
    while !core.plain_text().contains("Imported session:") && Instant::now() < import_deadline {
        pump(&mut core, Duration::from_millis(100));
    }
    assert!(
        core.plain_text().contains("Imported session:"),
        "Fixture import failed"
    );
    // v2.2.1 standalone CLI keeps its service alive after reporting success.
    session.write(b"\x03\x03".to_vec()).unwrap();
    pump(&mut core, Duration::from_secs(12));
    session
        .write(
            format!(
                "& '{}' --standalone --session ses_lumen_spaces_fixture\r",
                quote(executable)
            )
            .into_bytes(),
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(45);
    while !core
        .term
        .mode()
        .contains(alacritty_terminal::term::TermMode::ALT_SCREEN)
        && Instant::now() < deadline
    {
        pump(&mut core, Duration::from_millis(100));
    }
    pump(&mut core, Duration::from_secs(2));
    std::fs::write(dir.join("before.txt"), core.plain_text()).unwrap();
    std::fs::write(dir.join("modes.txt"), format!("{:?}", core.term.mode())).unwrap();
    assert!(
        core.term
            .mode()
            .contains(alacritty_terminal::term::TermMode::ALT_SCREEN),
        "OpenCode TUI did not start; inspect before.txt and isolated logs"
    );
    session.write(b"alpha beta gamma".to_vec()).unwrap();
    session
        .write(
            crate::input::encode(
                &iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
                None,
                iced::keyboard::Modifiers::SHIFT,
                false,
            )
            .unwrap(),
        )
        .unwrap();
    session.write(b"delta epsilon".to_vec()).unwrap();
    pump(&mut core, Duration::from_secs(2));
    std::fs::write(dir.join("after.txt"), core.plain_text()).unwrap();
    let after = core.plain_text();
    assert!(
        after.contains("alpha beta gamma") && after.contains("delta epsilon"),
        "Modified Enter did not preserve both input lines"
    );
    assert_ne!(
        after.lines().position(|s| s.contains("alpha beta gamma")),
        after.lines().position(|s| s.contains("delta epsilon")),
        "Shift+Enter did not create a new row"
    );
    session
        .write(
            crate::input::wheel(
                *core.term.mode(),
                30,
                10,
                8,
                iced::keyboard::Modifiers::empty(),
            )
            .expect("OpenCode mouse tracking"),
        )
        .unwrap();
    pump(&mut core, Duration::from_secs(2));
    std::fs::write(dir.join("scrolled.txt"), core.plain_text()).unwrap();
    let scrolled = core.plain_text();
    let body = |s: &str| s.lines().take(25).collect::<Vec<_>>().join("\n");
    assert_ne!(
        body(&scrolled),
        body(&after),
        "Wheel did not move reply content"
    );
    assert!(
        scrolled != after
            && scrolled.contains("alpha beta gamma")
            && scrolled.contains("delta epsilon"),
        "Output wheel changed input or did not scroll"
    );
    let check_words = |text: &str| {
        let allowed = [
            "Line",
            "The",
            "quick",
            "brown",
            "fox",
            "jumps",
            "over",
            "the",
            "lazy",
            "dog",
            "English",
            "paragraphs",
            "preserve",
            "every",
            "space",
            "between",
            "words",
            "Lumen",
            "spacing",
            "fixture",
        ];
        let mut rows = 0;
        for row in text.lines().skip(2).take(20) {
            let words: Vec<_> = row
                .split(|c: char| !c.is_ascii_alphabetic())
                .filter(|s| !s.is_empty())
                .collect();
            if words.len() < 5 {
                continue;
            }
            for word in words {
                assert!(
                    allowed.contains(&word),
                    "Paragraph lost a word boundary: {word}"
                );
            }
            rows += 1;
        }
        assert!(rows >= 5, "Insufficient visible paragraph text");
    };
    check_words(&scrolled);
    session.resize(64, 40).unwrap();
    core.resize(64, 40);
    pump(&mut core, Duration::from_secs(2));
    std::fs::write(dir.join("narrow.txt"), core.plain_text()).unwrap();
    check_words(&core.plain_text());
    session.resize(160, 40).unwrap();
    core.resize(160, 40);
    pump(&mut core, Duration::from_secs(2));
    std::fs::write(dir.join("wide.txt"), core.plain_text()).unwrap();
    check_words(&core.plain_text());
    println!("PASS: real isolated OpenCode 2.x imported reply; 120/64/160 columns preserve paragraph word boundaries; positioned wheel moves reply and preserves input; encoded Shift+Enter adds a row; no model request sent");
    session.write(b"\x03\x03".to_vec()).unwrap();
    pump(&mut core, Duration::from_millis(500));
}
