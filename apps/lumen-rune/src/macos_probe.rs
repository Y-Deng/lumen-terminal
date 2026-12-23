//! Opt-in macOS acceptance run. verify.py prepares a fresh cwd and zsh profile.
use super::*;
use std::{
    fs,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Probe {
    stage: u8,
    since: Option<Instant>,
}

impl Probe {
    pub fn observe_ime(&mut self, _: &rune::Ime) {}

    pub fn step(&mut self, s: &mut State, tx: &mut Tx) -> bool {
        let elapsed = self.since.get_or_insert_with(Instant::now).elapsed();
        let dir = s.conf.cwd.clone();
        let t = s.active().unwrap();
        let text = t.core.plain_text();
        let prompt = text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .next_back()
            .is_some_and(|l| l.trim_end() == "ZSH>");
        let capture = |tx: &mut Tx, name: &'static str| {
            tx.capture_subtree("screen", move |s: &mut State, result, _| {
                let bytes = result.unwrap().to_png().unwrap();
                fs::write(s.conf.cwd.join(name), bytes).unwrap();
            });
        };
        if elapsed > Duration::from_secs(30) {
            fs::write(
                dir.join("failure.txt"),
                format!("Stage {}: {text}", self.stage),
            )
            .unwrap();
            tx.quit();
            return false;
        }
        match self.stage {
            0 if prompt => t.send(
                "echo 中文日月\r/bin/ls -1q *.txt\r/usr/bin/locale charmap\r"
                    .as_bytes()
                    .to_vec(),
            ),
            1 if prompt
                && text.contains("中 文 日 月 .txt")
                && text.lines().any(|l| l.trim_end() == "UTF-8") =>
            {
                capture(tx, "chinese-shell.png")
            }
            2 if dir.join("chinese-shell.png").is_file() => t.send(b"nvim preview.pdf\r".to_vec()),
            3 | 5
                if elapsed.as_millis() > 500
                    && text.contains(if self.stage == 3 {
                        "Page 1/2"
                    } else {
                        "Page 2/2"
                    })
                    && !text.contains("Loading...")
                    && t.core.formulas.overlays.iter().any(|o| o.item.viewer) =>
            {
                capture(
                    tx,
                    if self.stage == 3 {
                        "page-1.png"
                    } else {
                        "page-2.png"
                    },
                );
            }
            4 if dir.join("page-1.png").is_file() => t.send(b"\x1b[6~".to_vec()),
            6 if dir.join("page-2.png").is_file() => t.send(b":qa!\r".to_vec()),
            7 if !t.alt_screen() && prompt => t.send(b"nvim inline.md\r".to_vec()),
            8 if elapsed.as_millis() > 600
                && t.alt_screen()
                && t.vector_counts().0 > 0
                && t.core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.vector().is_some()) =>
            {
                capture(tx, "chinese-editor.png")
            }
            9 if dir.join("chinese-editor.png").is_file() => s.spawn(false, Axis::Vertical),
            10 if prompt => t.send(b"yazi .\r".to_vec()),
            11 if t.alt_screen() && text.contains("inline.md") => {
                let panes: Vec<_> = s.panes.get_mut().values().map(|p| {
                    serde_json::json!({"shellPid":p.shell_pid(),"vectors":p.vector_counts().0})
                }).collect();
                assert_eq!(panes.len(), 2);
                fs::write(
                    dir.join("result.json"),
                    serde_json::json!({"passed":true,"panes":panes}).to_string(),
                )
                .unwrap();
                tx.quit();
                return false;
            }
            _ => {
                tx.wake_after(Duration::from_millis(80));
                return false;
            }
        }
        self.stage += 1;
        self.since = Some(Instant::now());
        tx.wake_after(Duration::from_millis(50));
        true
    }
}
