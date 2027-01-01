//! Opt-in acceptance test, using only messages to this test window. No system
//! cursor moves, clipboard writes, global shortcuts, real prompts or accounts.
use super::*;
use crate::surface::{CH, CW};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::{
        EnumThreadWindows, GetClientRect, IsWindowVisible, PostMessageW, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE,
    },
};

pub(super) fn drag(size: (f32, f32), start: (f32, f32), end: (f32, f32)) {
    struct Gesture {
        size: (f32, f32),
        start: (f32, f32),
        end: (f32, f32),
        sent: bool,
    }
    unsafe extern "system" fn post(hwnd: HWND, param: LPARAM) -> i32 {
        // SAFETY: EnumThreadWindows runs synchronously, with the local Gesture below.
        let g = unsafe { &mut *(param as *mut Gesture) };
        let mut rect = RECT::default();
        if unsafe { IsWindowVisible(hwnd) == 0 || GetClientRect(hwnd, &mut rect) == 0 }
            || rect.right < 400
            || rect.bottom < 250
        {
            return 1;
        }
        let pack = |(x, y): (f32, f32)| {
            let x = (x * rect.right as f32 / g.size.0).round() as isize;
            let y = (y * rect.bottom as f32 / g.size.1).round() as isize;
            x | (y << 16)
        };
        let a = pack(g.start);
        let b = pack(g.end);
        g.sent = [
            (WM_MOUSEMOVE, 0, a),
            (WM_LBUTTONDOWN, 1, a),
            (WM_MOUSEMOVE, 1, b),
            (WM_LBUTTONUP, 0, b),
        ]
        .into_iter()
        .all(|(msg, mods, xy)| unsafe { PostMessageW(hwnd, msg, mods, xy) != 0 });
        0
    }
    let mut g = Gesture {
        size,
        start,
        end,
        sent: false,
    };
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(post),
            (&mut g as *mut Gesture) as LPARAM,
        );
    }
    assert!(g.sent);
}

fn reply_painted(t: &Terminal) -> bool {
    let visible: std::collections::BTreeSet<_> = t
        .core
        .term
        .grid()
        .display_iter()
        .filter_map(|cell| crate::paths::marker(&cell).map(|m| m.0))
        .collect();
    !visible.is_empty() && t.vector_counts().1 >= visible.len()
}

fn anchors(t: &Terminal) -> Value {
    // Native replies occupy marked grid cells. Check visible scene tickets
    // and source rows instead of the conversation title or hidden Markdown.
    let rows = t
        .core
        .term
        .grid()
        .display_iter()
        .filter_map(|cell| {
            let (ticket, x, y) = crate::paths::marker(&cell)?;
            (x == 0).then_some((cell.point.line.0, ticket, y))
        })
        .collect::<Vec<_>>();
    json!(rows)
}

fn clipboard_request(s: &mut State) -> String {
    // Drain the real shortcut's queued write without replacing the user's clipboard.
    let mut tx = Tx::default();
    hotkey(s, &mut tx, Key::Text("C".into()), true, true, false);
    let request = tx
        .take_cold(|cold| &mut cold.copy)
        .expect("Ctrl+Shift+C queued no text");
    request.content().text().to_owned()
}

impl Probe {
    pub(super) fn interactions(&mut self, s: &mut State, tx: &mut Tx, ms: u128) -> bool {
        let d = s.conf.cwd.clone();
        let size = self.size.get();
        let (w, h) = (
            size.0,
            size.1 - ui::BAR - if s.prefs.display.status { ui::FOOT } else { 0. },
        );
        let scale = s.prefs.display.scale;
        let plugin = std::env::var_os("LUMEN_RUNE_PI_PROBE").is_some();
        let tabs = std::env::var("LUMEN_RUNE_INTERACTIONS").as_deref() == Ok("tabs");
        let t = s.active().unwrap();
        tx.wake_after(Duration::from_millis(50));
        match self.stage {
            0 if ms > 900 && t.core.plain_text().contains('>') => {
                assert!(d.join(".lumen-root").is_file());
                t.send(b"Write-Output ('SELECTION_'+'PROBE')\r".to_vec());
            }
            1 if ms > 300 && t.core.plain_text().contains("SELECTION_PROBE") => {
                let text = t.core.plain_text();
                let (y, x) = text
                    .lines()
                    .enumerate()
                    .find_map(|(i, l)| l.find("SELECTION_PROBE").map(|x| (i, x)))
                    .unwrap();
                let xy = |i: usize| {
                    (
                        6. + (i as f32 + 0.5) * CW * scale,
                        ui::BAR + 6. + (y as f32 + 0.5) * CH * scale,
                    )
                };
                drag(size, xy(x + 14), xy(x + 10));
            }
            2 if ms > 250 && t.copy_text().as_deref() == Some("PROBE") => {
                let selected = clipboard_request(s);
                assert_eq!(selected, "PROBE");
                self.scroll = json!({"selection":selected,"window":size});
                capture(tx, "selection.png");
            }
            3 if d.join("selection.png").exists() => {
                hotkey(s, tx, Key::Escape, false, false, false);
                assert!(s.active().unwrap().core.term.selection.is_none());
                alt(s, tx, "n");
            }
            4 if ms > 550 && !t.starting() => {
                let y = ui::BAR + h * 0.25;
                drag(size, (w * 0.5, y), (w * 0.63, y));
            }
            5 if ms > 300 && (t.core.cols as f32) < w * 0.41 / (CW * scale) => {
                let panes = s.panes.borrow();
                self.scroll["columns"] = json!([panes[&1].core.cols, panes[&2].core.cols]);
                drop(panes);
                alt(s, tx, "d");
            }
            6 if ms > 550 && !t.starting() => {
                drag(
                    size,
                    (w * 0.78, ui::BAR + h * 0.5),
                    (w * 0.78, ui::BAR + h * 0.32),
                );
            }
            7 if ms > 400 && (t.core.rows as f32) > h * 0.6 / (CH * scale) => {
                let panes = s.panes.borrow();
                self.scroll["rows"] = json!([panes[&2].core.rows, panes[&3].core.rows]);
                capture(tx, "resize.png");
            }
            8 if d.join("resize.png").exists() => {
                // T layout, including the post-drag ratios. No diagonal wrap.
                for (key, id) in [(Key::Left, 1), (Key::Up, 1), (Key::Right, 3), (Key::Up, 2)] {
                    hotkey(s, tx, key, false, false, true);
                    assert_eq!(s.id(), Some(id));
                }
                for (key, id) in [("j", 3), ("l", 3), ("h", 1)] {
                    alt(s, tx, key);
                    assert_eq!(s.id(), Some(id));
                }
                self.scroll["directions"] = json!(true);
                s.close(3);
                s.close(2);
                s.active()
                    .unwrap()
                    .send(b"cd edit; nvim report.md\r".to_vec());
            }
            9 if ms > 2400 && t.alt_screen() && t.core.plain_text().contains("SELECTION_BODY") => {
                let text = t.core.plain_text();
                let (y, x) = text
                    .lines()
                    .enumerate()
                    .find_map(|(row, line)| {
                        line.find("Second line")
                            .map(|x| (row, line[..x].chars().count()))
                    })
                    .unwrap();
                let click = (
                    6. + (x as f32 + 2.5) * CW * scale,
                    ui::BAR + 6. + (y as f32 + 0.5) * CH * scale,
                );
                drag(size, click, click);
            }
            10 if ms > 350 => {
                t.send(
                    b":call writefile([string(line('.')), string(col('.'))],'click.txt')\r"
                        .to_vec(),
                );
            }
            11 if ms > 250 && d.join("edit/click.txt").is_file() => {
                let at = fs::read_to_string(d.join("edit/click.txt")).unwrap();
                assert_eq!(at.lines().collect::<Vec<_>>(), ["2", "3"]);
                self.scroll["mouse"] = json!(at);
                t.send(b":call setline(1,'UNSAVED_BUFFER')\r".to_vec());
            }
            12 if ms > 300 && t.core.plain_text().contains("UNSAVED_BUFFER") => {
                if tabs {
                    hotkey(s, tx, Key::Text("t".into()), true, true, false);
                    alt(s, tx, "z");
                } else {
                    alt(s, tx, "f");
                }
                let command = if plugin {
                    "cd chat; lumen plugin run pi --no-session --model lumen-fixture/fixture\r"
                } else {
                    "cd chat; lcode --standalone\r"
                };
                s.active().unwrap().send(command.as_bytes().to_vec());
            }
            13 if ms > 2500
                && t.core.presentation.capture_keys
                && t.core.plain_text().contains("Fixture") =>
            {
                t.send(b"LUMEN_RICH_ACCEPTANCE".to_vec());
            }
            14 if ms > 400 && t.core.plain_text().contains("LUMEN_RICH_ACCEPTANCE") => {
                t.send(vec![13]);
            }
            15 if plugin
                && ms > 5500
                && t.vector_counts().1 > 0
                && self.scroll["scrollFrom"].is_null() =>
            {
                self.scroll["scrollFrom"] = anchors(t);
                hotkey(s, tx, Key::PageUp, false, false, false);
                return false;
            }
            15 if plugin
                && !self.scroll["scrollFrom"].is_null()
                && self.scroll["image"].is_null() =>
            {
                if t.core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.kind == "image")
                    && reply_painted(t)
                {
                    self.scroll["image"] = anchors(t);
                    assert_ne!(self.scroll["image"], self.scroll["scrollFrom"]);
                    capture(tx, "image.png");
                }
                return false;
            }
            15 if plugin && !self.scroll["image"].is_null() && self.scroll["down"].is_null() => {
                if d.join("image.png").exists() {
                    self.scroll["down"] = json!(true);
                    hotkey(s, tx, Key::PageDown, false, false, false);
                }
                return false;
            }
            15 if ms > 5500
                && t.vector_counts().1 > 0
                && (!plugin
                    || (t.core.formulas.overlays.is_empty()
                        && anchors(t) == self.scroll["scrollFrom"])) =>
            {
                assert!(t.core.presentation.capture_keys);
                hotkey(s, tx, Key::Command('p'), true, true, false);
                assert_eq!(s.mode, Mode::Pane);
                hotkey(s, tx, Key::Escape, false, false, false);
                hotkey(s, tx, Key::Command('t'), true, false, false);
                assert_eq!(s.mode, Mode::Tab);
                hotkey(s, tx, Key::Escape, false, false, false);
                assert_eq!(s.id(), Some(4));
                self.scroll["client"] = json!(if plugin { "pi" } else { "lcode" });
                self.scroll["clientModes"] = json!(true);
                s.active().unwrap().send(b"KEEP_DRAFT".to_vec());
            }
            16 if ms > 650 && t.core.plain_text().contains("KEEP_DRAFT") => {
                use alacritty_terminal::{
                    index::Side,
                    selection::{Selection, SelectionType},
                };
                let cell = t
                    .core
                    .term
                    .grid()
                    .display_iter()
                    .filter_map(|c| crate::paths::marker(&c).map(|_| c.point))
                    .last()
                    .unwrap();
                let mut selection = Selection::new(SelectionType::Simple, cell, Side::Left);
                selection.update(cell, Side::Right);
                t.core.term.selection = Some(selection);
                let copied = clipboard_request(s);
                assert_eq!(copied, "LUMEN_NAV_END");
                self.scroll["copiedReply"] = json!(copied);
                // Clear both in-memory caches. Copy again before the next paint
                // to require recovery from the client's actual ticket.
                s.active().unwrap().clear_probe_vectors();
                let recovered = clipboard_request(s);
                assert_eq!(recovered, "LUMEN_NAV_END");
                self.scroll["recoveredReply"] = json!(recovered);
                s.active().unwrap().core.term.selection = None;
                let mixed = clipboard_request(s);
                for expected in [
                    r"中文分式 $\frac{a}{b}$ 保留在行内。",
                    "| LUMEN_ROW | 3.14159 |",
                    "LUMEN_NAV_END",
                ] {
                    assert_eq!(mixed.matches(expected).count(), 1, "{mixed:?}");
                }
                self.scroll["mixedCopy"] = json!(true);
                let rows = anchors(s.active().unwrap());
                assert!(rows.as_array().unwrap().len() > 3);
                self.scroll["before"] = rows;
            }
            17 if self.scroll["captured"].is_null() => {
                // Cache eviction above deliberately empties the scene. Only
                // capture after the async loader has restored the reply.
                if reply_painted(t) && ms > 400 {
                    self.scroll["captured"] = json!(true);
                    capture(tx, "before.png");
                }
                return false;
            }
            17 if d.join("before.png").exists() => {
                s.editor_navigation(
                    1,
                    lumen_core::core::EditorNavigation::Jumped {
                        origin: "lumen-preview-wrong".into(),
                        ticket: "f".repeat(32),
                    },
                );
                assert_eq!(s.id(), Some(4));
                assert!(s.editor_returns.is_empty());
                alt(s, tx, "o");
            }
            18 if ms > 300 && t.core.plain_text().contains("Jump to Neovim") => t.send(vec![13]),
            19 if ms > 500 && t.id == 1 && t.alt_screen() => {
                t.send(b":call writefile([expand('%:t'), string(line('.')), string(col('.')), getline(1), string(&modified)],'jump.txt')\r".to_vec());
            }
            20 if ms > 300 && d.join("edit/jump.txt").is_file() => {
                let at = fs::read_to_string(d.join("edit/jump.txt")).unwrap();
                assert_eq!(
                    at.lines().collect::<Vec<_>>(),
                    ["report.md", "3", "5", "UNSAVED_BUFFER", "1"]
                );
                self.scroll["jump"] = json!(at);
                capture(tx, "jump.png");
            }
            21 if d.join("jump.png").exists() => t.send(b" cor".to_vec()),
            22 if ms > 800
                && t.id == 4
                && t.core.plain_text().contains("KEEP_DRAFT")
                && !t.media_dir().unwrap().join("lcode-return.json").exists()
                && !t.media_dir().unwrap().join("return.json").exists() =>
            {
                self.scroll["after"] = anchors(t);
                assert_eq!(self.scroll["after"], self.scroll["before"]);
                assert_eq!(s.tabs[s.current].ws.focused_float(), !tabs);
                assert_eq!(s.tabs[s.current].zoom, tabs);
                self.scroll["tabs"] = json!(tabs);
                capture(tx, "return.png");
            }
            23 if d.join("return.png").exists() => {
                if tabs {
                    s.change(-1);
                } else {
                    alt(s, tx, "f");
                }
            }
            24 if ms > 350 && t.id == 1 => t.send(b"v$ coc".to_vec()),
            25 if ms > 1400 => {
                if tabs {
                    s.change(1);
                } else {
                    alt(s, tx, "f");
                }
            }
            26 if ms > 500
                && t.id == 4
                && t.core.plain_text().contains("SELECTION_BODY")
                && t.core.plain_text().contains("L3:C5")
                && t.core.plain_text().contains("report.md") =>
            {
                capture(tx, "draft.png");
            }
            27 if d.join("draft.png").exists() => {
                // Scroll within the draft to see the earlier, still unsubmitted input.
                hotkey(s, tx, Key::Home, true, false, false);
            }
            28 if ms > 450 && t.core.plain_text().contains("KEEP_DRAFT") => {
                self.scroll["draft"] = json!("KEEP_DRAFT + selection + path");
                capture(tx, "original-draft.png");
            }
            28 if ms > 750 => {
                t.send(b"\x1b[A".to_vec());
                tx.wake_after(Duration::from_millis(100));
                return false;
            }
            29 if plugin && d.join("original-draft.png").exists() => {
                // Explicitly discard the fixture draft and close, without submitting.
                t.send(b"\x15/quit\r".to_vec());
            }
            29 | 30
                if d.join("original-draft.png").exists()
                    && (!plugin
                        || (!t.alt_screen()
                            && !t.core.presentation.capture_keys
                            && !t.media_dir().unwrap().join("lcode-editor.json").exists()
                            && !t.media_dir().unwrap().join("draft.json").exists()
                            && t.core.formulas.overlays.is_empty()
                            && t.vector_counts().1 == 0
                            && !fs::read_dir(t.media_dir().unwrap()).unwrap().flatten().any(
                                |entry| entry.file_name().to_string_lossy().starts_with("asset-"),
                            ))) =>
            {
                fs::write(d.join("interactions.json"), self.scroll.to_string()).unwrap();
                fs::write(
                    d.join("returned.txt"),
                    "Selection, two split axes, Neovim jump, return to AI client and append passed",
                )
                .unwrap();
                tx.quit();
                return false;
            }
            _ => return false,
        }
        fs::write(
            d.join("stage.txt"),
            format!("{} {:?}", self.stage, self.scroll),
        )
        .unwrap();
        self.next();
        true
    }
}
