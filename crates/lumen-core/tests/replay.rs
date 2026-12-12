//! Repeatable release benchmark. Never assert absolute timings on a shared host.
use lumen_core::core::Core;
use std::time::Instant;

#[test]
#[ignore = "manual: cargo test --release -p lumen-core --test replay -- --ignored --nocapture"]
fn performance_replay() {
    let lines = "Text: abcdefghijklmnopqrstuvwxyz 0123456789 正文 1234567890 \r\n".repeat(2400);
    for scenario in ["text", "history", "cursor"] {
        let mut samples = vec![];
        for _ in 0..8 {
            let mut core = Core::new(160, 44);
            if scenario == "cursor" {
                core.feed(lines.as_bytes());
            }
            if scenario != "text" {
                for _ in 0..8 {
                    core.feed(b"\x1bPq#1;2;100;0;0~\x1b\\\r\n\r\n");
                }
                assert_eq!(core.graphics.pictures.len(), 8);
            }
            let start = Instant::now();
            if scenario == "cursor" {
                for _ in 0..32 {
                    core.feed(b"\x1b[?25lshell\r\x1b[?25h");
                }
            } else {
                for chunk in lines.as_bytes().chunks(4096) {
                    core.feed(chunk);
                }
            }
            samples.push(start.elapsed().as_micros());
            assert!(core.plain_text().contains(if scenario == "cursor" {
                "shell"
            } else {
                "Text: abc"
            }));
            if scenario != "text" {
                assert_eq!(core.graphics.pictures.len(), 8);
            }
        }
        samples.remove(0);
        samples.sort_unstable();
        println!("{scenario} median {} us; samples {samples:?}", samples[3]);
    }
}
