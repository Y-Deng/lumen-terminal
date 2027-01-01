//! Opt-in Windows acceptance run. Match the dev.22 Iced workload in
//! apps/lumen-desktop/src/acceptance/performance.rs. Never run on the user's shell.
use super::*;
#[cfg(windows)]
mod controls;
#[cfg(windows)]
mod guards;
#[cfg(windows)]
mod interactions;
#[cfg(windows)]
mod plugin;
// Isolated test window only. Send the real WM_DPICHANGED on its owning
// thread. Windows keeps both physical monitors at their original scaling.
#[cfg(windows)]
pub(super) fn dpi_change(dpi: u32) {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, RECT},
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::{
            EnumThreadWindows, GetWindowRect, IsWindowVisible, SendMessageW, WM_DPICHANGED,
        },
    };
    unsafe extern "system" fn apply(hwnd: HWND, dpi: LPARAM) -> i32 {
        let mut rect = RECT::default();
        // SAFETY: EnumThreadWindows supplied a window on this thread.
        if unsafe { IsWindowVisible(hwnd) == 0 || GetWindowRect(hwnd, &mut rect) == 0 }
            || rect.right - rect.left < 480
            || rect.bottom - rect.top < 320
        {
            return 1;
        }
        let packed = (dpi as usize) * 0x10001;
        // SAFETY: synchronous delivery keeps the suggested RECT alive until
        // the same process and thread have finished reading it.
        unsafe {
            SendMessageW(
                hwnd,
                WM_DPICHANGED,
                packed,
                (&rect as *const RECT) as LPARAM,
            );
        }
        0
    }
    // SAFETY: no cross-process pointers or global display settings involved.
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), Some(apply), dpi as LPARAM);
    }
}
use alacritty_terminal::grid::Scroll;
use serde_json::{Value, json};
use std::{
    fs,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Probe {
    #[cfg(windows)]
    pub size: std::cell::Cell<(f32, f32)>,
    stage: u8,
    since: Option<Instant>,
    sent: Option<Instant>,
    frame: u64,
    echo: Vec<u64>,
    intervals: Vec<u64>,
    scroll: Value,
    idle: u64,
    native_ime: Vec<&'static str>,
}

const CHINESE: &str = "中文输入，测试！";
fn compose(s: &mut State, tx: &mut Tx) {
    ime::handle(s, &rune::Ime::Enabled, tx);
    for text in ["z", "zhong", "zhong'wen"] {
        ime::handle(
            s,
            &rune::Ime::Preedit(text.into(), Some((text.len(), text.len())), vec![]),
            tx,
        );
    }
}
fn commit(s: &mut State, tx: &mut Tx) {
    ime::handle(s, &rune::Ime::Preedit(String::new(), None, vec![]), tx);
    ime::handle(s, &rune::Ime::Commit(CHINESE.into()), tx);
    ime::handle(s, &rune::Ime::Disabled, tx);
}
// Only the opt-in acceptance session. Query the current UI thread's own
// context, then exercise Rune's real window dispatch without global keys.
#[cfg(windows)]
fn native_ime_probe() -> Value {
    use windows_sys::Win32::UI::{
        Input::{Ime::*, KeyboardAndMouse::GetFocus},
        WindowsAndMessaging::{
            GetSystemMetrics, PostMessageW, SM_IMMENABLED, WM_IME_ENDCOMPOSITION,
            WM_IME_STARTCOMPOSITION,
        },
    };
    // SAFETY: GetFocus is scoped to this thread. No borrowed pointers in
    // posted messages. Release each context before dispatching anything.
    unsafe {
        let hwnd = GetFocus();
        if hwnd.is_null() {
            return json!({"focused":false});
        }
        let ctx = ImmGetContext(hwnd);
        let mut point = None;
        let mut open = false;
        if !ctx.is_null() {
            let mut form = COMPOSITIONFORM::default();
            if ImmGetCompositionWindow(ctx, &mut form) != 0 {
                point = Some([form.ptCurrentPos.x, form.ptCurrentPos.y]);
            }
            open = ImmGetOpenStatus(ctx) != 0;
            ImmReleaseContext(hwnd, ctx);
        }
        let posted = PostMessageW(hwnd, WM_IME_STARTCOMPOSITION, 0, 0) != 0
            && PostMessageW(hwnd, WM_IME_ENDCOMPOSITION, 0, 0) != 0;
        json!({"focused":true,"imm":GetSystemMetrics(SM_IMMENABLED)!=0,
            "defaultWindow":!ImmGetDefaultIMEWnd(hwnd).is_null(),"context":!ctx.is_null(),
            "composition":point,"open":open,"posted":posted})
    }
}

fn summary(series: &[u64]) -> Value {
    let mut a = series.to_vec();
    a.sort_unstable();
    json!({"n":a.len(),"medianUs":a[a.len()/2],"p95Us":a[a.len()*95/100],
        "p99Us":a[a.len()*99/100],"maxUs":a.last()})
}
fn capture(tx: &mut Tx, file: &'static str) {
    tx.capture_subtree("screen", move |s: &mut State, result, _| {
        match result.and_then(|pixels| pixels.to_png().map_err(|e| e.to_string())) {
            Ok(bytes) => fs::write(s.conf.cwd.join(file), bytes).unwrap(),
            Err(err) => {
                let _ = fs::write(s.conf.cwd.join("capture-error.txt"), err);
            }
        }
    });
}
fn hotkey(s: &mut State, tx: &mut Tx, k: Key, ctrl: bool, shift: bool, alt: bool) {
    let mut mods = rune::Mods::NONE;
    mods.ctrl = ctrl;
    mods.cmd = ctrl;
    mods.shift = shift;
    mods.alt = alt;
    on_key(s, &KeyEvent { key: k, mods }, tx);
}
fn alt(s: &mut State, tx: &mut Tx, k: &str) {
    hotkey(s, tx, Key::Text(k.into()), false, false, true)
}
impl Probe {
    pub fn observe_ime(&mut self, e: &rune::Ime) {
        if self.stage == 60 {
            self.native_ime.push(match e {
                rune::Ime::Enabled => "enabled",
                rune::Ime::Disabled => "disabled",
                rune::Ime::Commit(_) => "commit",
                rune::Ime::Preedit(..) => "preedit",
                rune::Ime::Select(_) => "select",
            });
        }
    }
    fn next(&mut self) {
        self.since = Some(Instant::now());
        self.stage += 1;
    }
    pub fn step(&mut self, s: &mut State, tx: &mut Tx) -> bool {
        let age = self.since.get_or_insert_with(Instant::now).elapsed();
        let d = s.conf.cwd.clone();
        if age > Duration::from_secs(23) {
            let msg = format!(
                "stalled stage {}: {}",
                self.stage,
                s.active().unwrap().core.plain_text()
            );
            fs::write(d.join("failure.txt"), msg).unwrap();
            tx.quit();
            return false;
        }
        #[cfg(windows)]
        if std::env::var_os("LUMEN_RUNE_GUI_PROBE").is_some() {
            return self.gui_probe(s, tx, age.as_millis());
        }
        #[cfg(windows)]
        if std::env::var_os("LUMEN_RUNE_PLUGIN_PROBE").is_some() {
            return self.plugin(s, tx, age.as_millis());
        }
        #[cfg(windows)]
        if std::env::var_os("LUMEN_RUNE_INTERACTIONS").is_some()
            && std::env::var_os("LUMEN_RUNE_TYPESET_PROBE").is_some()
        {
            return self.interactions(s, tx, age.as_millis());
        }
        #[cfg(windows)]
        if let Ok(scenario) = std::env::var("LUMEN_RUNE_GUARDS") {
            return self.guards(s, tx, age.as_millis(), &scenario);
        }
        let draws = s.draws.get();
        let scale = s.prefs.display.scale;
        let fonts_ready = s.prefs.fonts.is_some();
        let pending = s.reader.pending;
        let t = s.active().unwrap();
        if matches!(self.stage, 2 | 7 | 20 | 22) {
            t.invalidate();
        }
        let ms = age.as_millis();
        if std::env::var_os("LUMEN_RUNE_TYPESET_PROBE").is_some() && self.stage == 0 {
            assert!(d.join("fixture.md").is_file());
            assert!(std::env::var_os("LUMEN_LCODE_FIXTURE").is_some());
            self.stage = 80;
        }
        // Capturing during a swapchain resize can drop a request. Wait for
        // an actual file before sending the next key, with a bounded retry.
        if ms > 3500 && ms / 3500 > self.frame as u128 && (80..=117).contains(&self.stage) {
            let file = match self.stage {
                82 => Some("preview.png"),
                84 => Some("editing.png"),
                86 => Some("large.png"),
                91 => Some("lcode.png"),
                93 => Some("lcode-large.png"),
                95 => Some("menu.png"),
                99 => Some("returned.png"),
                101 => Some("latex.png"),
                103 => Some("tex-insert.png"),
                105 => Some("tex-restored.png"),
                107 => Some("tex-split.png"),
                109 => Some("tex-wrapped.png"),
                111 => Some("tex-mixed.png"),
                113 => Some("tex-formula.png"),
                115 => Some("pdf-1.png"),
                117 => Some("pdf-2.png"),
                _ => None,
            };
            if let Some(file) = file
                && !d.join(file).exists()
            {
                self.frame = (ms / 3500) as u64;
                t.invalidate();
                capture(tx, file);
                tx.wake_after(Duration::from_millis(100));
                return true;
            }
        }
        if self.stage >= 80 && ms < 3500 {
            self.frame = 0;
        }
        match self.stage {
            80 if ms > 1100 && t.core.plain_text().contains('>') => {
                t.send(b"nvim +2 fixture.md\r".to_vec());
                self.next();
            }
            81 if ms > 3300
                && t.alt_screen()
                && (t.core.formulas.overlays.len() >= 5 || ms > 9500) =>
            {
                t.invalidate();
                fs::write(d.join("nvim-layout.json"),json!({"overlays":t.core.formulas.overlays.len(),"vectors":t.vector_counts().0}).to_string()).unwrap();
                capture(tx, "preview.png");
                self.next();
            }
            82 if d.join("preview.png").exists() => {
                t.send(b"\x1b:4\r".to_vec());
                self.next();
            }
            83 if ms > 600 => {
                fs::write(d.join("md-mixed.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "editing.png");
                self.next();
            }
            84 if d.join("editing.png").exists() => {
                t.send(b"gg".to_vec());
                for _ in 0..5 {
                    s.zoom(1)
                }
                self.next();
            }
            85 if ms > 1500 => {
                t.invalidate();
                capture(tx, "large.png");
                self.next();
            }
            86 if d.join("large.png").exists() => {
                t.send(b"\x1b:set clipboard=\r:edit fixture.tex\r".to_vec());
                s.zoom(0);
                self.stage = 99;
                self.next();
            }
            100 if ms > 2000 && t.alt_screen() && (t.vector_counts().0 == 8 || ms > 8000) => {
                fs::write(d.join("latex-layout.json"),json!({"overlays":t.core.formulas.overlays.len(),"vectors":t.vector_counts().0}).to_string()).unwrap();
                t.invalidate();
                capture(tx, "latex.png");
                self.next();
            }
            101 if d.join("latex.png").exists() => {
                // Insert on a plain line, then move beside and into the first
                // of two inline formulas. Only the targeted one should open.
                t.send(b"4G08li".to_vec());
                self.next();
            }
            102 if ms > 650 => {
                fs::write(d.join("tex-insert.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "tex-insert.png");
                self.next();
            }
            103 if d.join("tex-insert.png").exists() => {
                t.send(b"\x1b2G08l".to_vec());
                self.stage = 109;
                self.next();
            }
            110 if ms > 650 => {
                fs::write(d.join("tex-mixed.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "tex-mixed.png");
                self.next();
            }
            111 if d.join("tex-mixed.png").exists() => {
                // Avoid the user's 'f' mapping and its temporary search tint.
                t.send(b":call cursor(2,match(getline(2),'J=1')+1)\r".to_vec());
                self.next();
            }
            112 if ms > 650 => {
                fs::write(d.join("tex-formula.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "tex-formula.png");
                self.next();
            }
            113 if d.join("tex-formula.png").exists() => {
                t.send(b"0".to_vec());
                self.stage = 103;
                self.next();
            }
            104 if ms > 650 => {
                fs::write(d.join("tex-restored.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "tex-restored.png");
                self.next();
            }
            105 if d.join("tex-restored.png").exists() => {
                t.send(b"\x1b:vsplit\r4G0".to_vec());
                self.next();
            }
            106 if ms > 1350 => {
                fs::write(d.join("tex-split.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "tex-split.png");
                self.next();
            }
            107 if d.join("tex-split.png").exists() => {
                t.send(b":windo setlocal wrap linebreak\r9G^".to_vec());
                self.next();
            }
            108 if ms > 1100 => {
                fs::write(d.join("tex-wrapped.txt"), t.vector_counts().0.to_string()).unwrap();
                t.invalidate();
                capture(tx, "tex-wrapped.png");
                self.next();
            }
            109 if d.join("tex-wrapped.png").exists() => {
                t.send(b"\x1b:qa!\r".to_vec());
                self.stage = 86;
                self.next();
            }
            114 | 116 if ms > 500 && t.alt_screen() => {
                let first = self.stage == 114;
                let text = t.core.plain_text();
                if text.contains(if first { "Page 1/2" } else { "Page 2/2" })
                    && !text.contains("Loading...")
                    && t.core.formulas.overlays.iter().any(|o| o.item.viewer)
                {
                    t.invalidate();
                    capture(tx, if first { "pdf-1.png" } else { "pdf-2.png" });
                    self.next();
                } else {
                    tx.wake_after(Duration::from_millis(50));
                    return false;
                }
            }
            115 if d.join("pdf-1.png").exists() => {
                t.send(b"\x1b[6~".to_vec());
                self.next();
            }
            117 if d.join("pdf-2.png").exists() => {
                t.send(b"\x1b:qa!\r".to_vec());
                self.next();
            }
            87 | 118
                if ms > 500
                    && !t.alt_screen()
                    && t.core.formulas.overlays.is_empty()
                    && t.vector_counts() == (0, 0) =>
            {
                if std::env::var_os("LUMEN_RUNE_EDITOR_ONLY").is_some() {
                    if self.stage == 87 && d.join("preview.pdf").is_file() {
                        t.send(b"nvim preview.pdf\r".to_vec());
                        self.stage = 113;
                        self.next();
                        tx.wake_after(Duration::from_millis(50));
                        return true;
                    }
                    fs::write(
                        d.join("returned.txt"),
                        "Neovim exited and no vector placement remains",
                    )
                    .unwrap();
                    tx.quit();
                    return false;
                }
                t.send(b"lcode --standalone\r".to_vec());
                self.next();
            }
            88 if ms > 2800
                && t.alt_screen()
                && t.core.presentation.capture_keys
                && t.core.plain_text().contains("Fixture") =>
            {
                t.send(b"LUMEN_RICH_ACCEPTANCE".to_vec());
                self.next();
            }
            89 if ms > 400 && t.core.plain_text().contains("LUMEN_RICH_ACCEPTANCE") => {
                t.send(vec![13]);
                self.next();
            }
            90 if ms > 6500 => {
                t.invalidate();
                let (previews, replies) = t.vector_counts();
                fs::write(d.join("lcode-layout.json"),json!({"previews":previews,"regions":replies,"keys":t.core.presentation.capture_keys,
                 "markers": t.core.term.grid().display_iter().filter(|c|crate::paths::marker(c).is_some()).count()}).to_string()).unwrap();
                capture(tx, "lcode.png");
                self.next();
            }
            91 if d.join("lcode.png").exists() => {
                for _ in 0..4 {
                    s.zoom(1)
                }
                self.next();
            }
            92 if ms > 1700 => {
                t.invalidate();
                capture(tx, "lcode-large.png");
                self.next();
            }
            93 if d.join("lcode-large.png").exists() => {
                t.send(vec![16]);
                self.next();
            }
            94 if ms > 650 => {
                t.invalidate();
                capture(tx, "menu.png");
                self.next();
            }
            95 if d.join("menu.png").exists() => {
                t.send(vec![27]);
                self.next();
            }
            96 if ms > 400 => {
                t.send(vec![3]);
                self.next();
            }
            97 if ms > 160 => {
                if t.alt_screen() {
                    t.send(vec![3]);
                }
                self.next();
            }
            98 if ms > 500
                && !t.alt_screen()
                && !t.core.presentation.capture_keys
                && t.vector_counts() == (0, 0)
                && t.core.plain_text().contains("PS ") =>
            {
                t.invalidate();
                capture(tx, "returned.png");
                self.next();
            }
            99 if d.join("returned.png").exists() => {
                fs::write(
                    d.join("returned.txt"),
                    "Both TUIs exited and no vector placement remains",
                )
                .unwrap();
                tx.quit();
                return false;
            }
            0 if ms >= 1100 && t.core.plain_text().contains('>') => {
                self.sent = Some(Instant::now());
                t.send(vec![b'x']);
                self.next();
            }
            1 if t
                .core
                .plain_text()
                .contains(&"x".repeat(self.echo.len() + 1)) =>
            {
                self.echo
                    .push(self.sent.unwrap().elapsed().as_micros() as u64);
                if self.echo.len() < 40 {
                    self.sent = Some(Instant::now());
                    t.send(vec![b'x']);
                } else {
                    self.next();
                }
            }
            2 if ms >= 300 => {
                let mut payload = String::from("\x1b[?25l\x1b[2J\x1b[H");
                let n = t.core.cols.saturating_sub(15) as usize / 10;
                let body = "Lumen abc ".repeat(n);
                for i in 0..500 {
                    payload.push_str(&format!("\x1b[48;2;35;39;54m{i:04} \x1b[38;2;181;204;235m{body} \x1b[1m中文e\u{301}\x1b[0m\r\n"));
                }
                t.core.feed(payload.as_bytes());
                self.next();
            }
            3 if ms >= 250 => {
                capture(tx, "grid.png");
                self.next();
            }
            4 if ms >= 300 && d.join("grid.png").exists() => {
                self.idle = draws;
                self.next();
            }
            5 if ms >= 1800 => {
                self.idle = draws - self.idle;
                self.sent = None;
                self.next();
            }
            6 | 7 => {
                // Never count two polls of the same commit as separate draws.
                tx.wake_after(Duration::ZERO);
                if self.frame == draws {
                    return false;
                }
                self.frame = draws;
                let now = Instant::now();
                if let Some(previous) = self.sent.replace(now) {
                    self.intervals.push((now - previous).as_micros() as u64);
                }
                let n = self.intervals.len();
                if n == 120 {
                    let report = json!({"interval":summary(&self.intervals[8..])});
                    if self.stage == 6 {
                        assert_eq!(t.core.term.grid().display_offset(), 0);
                        self.scroll = report;
                        self.sent = None;
                        self.intervals.clear();
                    } else {
                        let perf = json!({"grid":[t.core.cols,t.core.rows],"echo":summary(&self.echo[3..]),
                            "scroll":self.scroll,"singleCell":report,"idleViewCommits":self.idle});
                        fs::write(
                            d.join("performance.json"),
                            serde_json::to_vec_pretty(&perf).unwrap(),
                        )
                        .unwrap();
                        t.send(vec![3]);
                        t.core.feed(b"\x1b[?25h");
                    }
                    self.next();
                } else if self.stage == 6 {
                    if n == 60 {
                        assert_eq!(t.core.term.grid().display_offset(), 180);
                    }
                    t.scroll_history(Scroll::Delta(if n < 60 { 3 } else { -3 }));
                } else {
                    t.core.feed(format!("\x1b[1;1H{}", n % 10).as_bytes());
                }
                return true;
            }
            8 if ms >= 500 => {
                if std::env::var_os("LUMEN_RUNE_PERF_ONLY").is_some() {
                    tx.quit();
                    return false;
                }
                hotkey(s, tx, Key::Command('m'), true, true, false);
                assert!(s.reading);
                self.next();
            }
            9 if ms >= 1800 => {
                assert_eq!(s.reader.title, "当前终端画面");
                assert!(!s.reader.pages[0].contains("从一个积分开始"));
                capture(tx, "reader.png");
                self.next();
            }
            10 if d.join("reader.png").exists() => {
                hotkey(s, tx, Key::Escape, false, false, false);
                let start = Instant::now();
                alt(s, tx, "n");
                let elapsed = start.elapsed().as_micros();
                // This is the handler duration. The shell is not ready yet.
                assert!(s.active().unwrap().starting());
                fs::write(d.join("split-handler-us.txt"), elapsed.to_string()).unwrap();
                self.next();
            }
            11 if ms > 1000 && t.core.plain_text().contains("PS ") => {
                #[cfg(windows)]
                fs::write(d.join("ime-window.json"), native_ime_probe().to_string()).unwrap();
                self.stage = 59;
                self.next();
            }
            60 if ms >= 400 => {
                fs::write(d.join("ime-route.json"), json!(self.native_ime).to_string()).unwrap();
                t.send(b"Set-Content ime-ps.txt -NoNewline -Encoding UTF8 -Value '".to_vec());
                self.next();
            }
            61 if ms >= 400 => {
                compose(s, tx);
                self.next();
            }
            62 if ms >= 250 => {
                assert!(!t.core.plain_text().contains("zhong"));
                capture(tx, "ime-preedit.png");
                self.next();
            }
            63 if d.join("ime-preedit.png").exists() => {
                ime::handle(s, &rune::Ime::Disabled, tx);
                compose(s, tx);
                commit(s, tx);
                self.next();
            }
            64 if ms >= 350 && t.core.plain_text().contains('测') => {
                capture(tx, "ime-shell.png");
                self.next();
            }
            65 if d.join("ime-shell.png").exists() => {
                t.send(b"'\r".to_vec());
                self.next();
            }
            66 if ms > 250 && d.join("ime-ps.txt").exists() => {
                assert_eq!(
                    fs::read_to_string(d.join("ime-ps.txt"))
                        .unwrap()
                        .trim_start_matches('\u{feff}'),
                    CHINESE
                );
                t.send(b"Write-Output ('SPLIT_'+'OK')\r".to_vec());
                self.stage = 11;
                self.next();
            }
            12 if t.core.plain_text().contains("SPLIT_OK") => {
                assert_eq!(s.tabs[0].ws.tree.as_ref().unwrap().leaves().len(), 2);
                capture(tx, "split.png");
                self.next();
            }
            13 if d.join("split.png").exists() => {
                alt(s, tx, "f");
                alt(s, tx, "n");
                alt(s, tx, "n");
                alt(s, tx, "h");
                alt(s, tx, "h");
                assert_eq!(s.tabs[0].ws.floats.len(), 3);
                assert_eq!(s.active().unwrap().id, 3);
                self.next();
            }
            14 if ms >= 1300 && t.core.plain_text().contains("PS ") => {
                capture(tx, "floating.png");
                self.next();
            }
            15 if d.join("floating.png").exists() => {
                for id in [4, 5, 3] {
                    alt(s, tx, "l");
                    assert_eq!(s.tabs[0].ws.floats.last().unwrap().id, id);
                    assert_eq!(s.active().unwrap().id, id);
                }
                for (key, id) in [("k", 5), ("k", 4), ("j", 5), ("h", 4), ("l", 5), ("j", 3)] {
                    alt(s, tx, key);
                    assert_eq!(s.id(), Some(id));
                    assert_eq!(s.tabs[0].ws.floats.last().unwrap().id, id);
                }
                compose(s, tx);
                s.focus(5);
                // Discard every late result, including per-character commits.
                ime::handle(s, &rune::Ime::Commit("迟".into()), tx);
                commit(s, tx);
                for (key, id) in [("h", 3), ("k", 4), ("l", 3)] {
                    alt(s, tx, key);
                    assert_eq!(s.id(), Some(id));
                }
                alt(s, tx, "f");
                assert_eq!(s.active().unwrap().id, 2);
                self.stage = 40;
                self.since = Some(Instant::now());
            }
            40 if ms >= 40 => {
                capture(tx, "uncovered.png");
                self.next();
            }
            41 if d.join("uncovered.png").exists() => {
                alt(s, tx, "f");
                assert_eq!(s.active().unwrap().id, 3);
                alt(s, tx, "f");
                assert_eq!(s.active().unwrap().id, 2);
                self.stage = 15;
                hotkey(s, tx, Key::Command('t'), true, false, false);
                hotkey(s, tx, Key::Text("n".into()), false, false, false);
                self.next();
            }
            16 if ms > 1000 && t.core.plain_text().contains("PS ") => {
                t.send(b"exit\r".to_vec());
                self.next();
            }
            17 if t.id == 2 => {
                use std::io::Write;
                fs::File::create_new(d.join("sample.md"))
                    .unwrap()
                    .write_all(include_bytes!("../sample.md"))
                    .unwrap();
                t.send(b"nvim sample.md\r".to_vec());
                self.next();
            }
            18 if ms > 1800 && !t.core.formulas.overlays.is_empty() => {
                fs::write(
                    d.join("overlay-count.txt"),
                    t.core.formulas.overlays.len().to_string(),
                )
                .unwrap();
                capture(tx, "neovim.png");
                self.next();
            }
            19 if d.join("neovim.png").exists() => {
                t.send(b"\x1b:enew\ri".to_vec());
                self.stage = 69;
                self.next();
            }
            70 if ms > 600 => {
                compose(s, tx);
                self.next();
            }
            71 if ms > 250 => {
                commit(s, tx);
                self.next();
            }
            72 if ms > 350 && t.core.plain_text().contains('测') => {
                capture(tx, "ime-nvim.png");
                self.next();
            }
            73 if d.join("ime-nvim.png").exists() => {
                t.send(b"\x1b:call writefile(getline(1,'$'),'ime-nvim.txt')\r".to_vec());
                self.next();
            }
            74 if ms >= 300 && d.join("ime-nvim.txt").exists() => {
                assert_eq!(
                    fs::read_to_string(d.join("ime-nvim.txt"))
                        .unwrap()
                        .trim_end_matches(['\r', '\n']),
                    CHINESE
                );
                t.send(b"\x1b:edit! reader-note.md\r".to_vec());
                self.stage = 49;
                self.next();
            }
            50 if ms >= 1200 && t.core.formulas.overlays.len() >= 2 => {
                t.send(b":call append(0, '# Unsaved changes')\r".to_vec());
                self.next();
            }
            51 if ms > 750 => {
                hotkey(s, tx, Key::Command('m'), true, true, false);
                self.next();
            }
            52 if ms > 1150 && !pending => {
                assert!(
                    s.reader.title.contains("reader-note.md") && s.reader.title.contains("未保存"),
                    "reader title {:?}",
                    s.reader.title
                );
                assert!(s.reader.pages[0].contains("# Unsaved changes"));
                assert!(s.reader.pictures.contains_key("diagram.png"));
                assert!(
                    !fs::read_to_string(d.join("reader-note.md"))
                        .unwrap()
                        .contains("Unsaved changes")
                );
                capture(tx, "reader-note.png");
                self.next();
            }
            53 if d.join("reader-note.png").exists() => {
                hotkey(s, tx, Key::Escape, false, false, false);
                s.active().unwrap().send(b":edit! diagram.png\r".to_vec());
                self.next();
            }
            54 if ms > 1000 && t.core.formulas.overlays.iter().any(|o| o.item.viewer) => {
                s.toggle_reading();
                self.next();
            }
            55 if ms > 700 && !pending => {
                assert!(s.reader.title.contains("diagram.png"));
                assert!(s.reader.pictures.contains_key("current"));
                capture(tx, "reader-image.png");
                self.next();
            }
            56 if d.join("reader-image.png").exists() => {
                s.toggle_reading();
                s.active().unwrap().send(b":edit! notes.tex\r".to_vec());
                self.next();
            }
            57 if ms > 1100 => {
                s.toggle_reading();
                self.next();
            }
            58 if ms > 1100 && !pending => {
                assert_eq!(s.reader.title, "notes.tex");
                assert!(
                    s.reader.pages[0].contains("# Measurement") && s.reader.pictures.is_empty()
                );
                capture(tx, "reader-tex.png");
                self.next();
            }
            59 if d.join("reader-tex.png").exists() => {
                s.toggle_reading();
                let t = s.active().unwrap();
                t.send(b"\x1b:qa!\r".to_vec());
                self.stage = 19;
                self.next();
            }
            20 if ms > 1000
                && t.core.formulas.overlays.is_empty()
                && !t.alt_screen()
                && t.core.plain_text().contains("PS ") =>
            {
                t.core.feed(b"\x1b[?25l\x1b[2J\x1b[10;3HKitty RGB\x1b[12;3H\x1b_Ga=T,f=24,s=1,v=1,c=12,r=5,C=1,q=2;/wAA\x1b\\\x1b[10;20HSIXEL\x1b[12;20H\x1bPq#1;2;0;100;0!96~-!96~-!96~-!96~-!96~-!96~-!96~-!96~\x1b\\");
                assert_eq!(t.core.graphics.pictures.len(), 2);
                self.next();
            }
            21 if ms > 200 => {
                capture(tx, "graphics.png");
                self.next();
            }
            22 if d.join("graphics.png").exists() => {
                t.core
                    .feed(b"\x1b_Ga=d,d=A,q=2;\x1b\\\x1b[2J\x1b[H\x1b[?25h");
                assert!(t.core.graphics.pictures.is_empty());
                hotkey(s, tx, Key::Command('='), true, false, false);
                self.next();
            }
            23 if ms > 150 && scale > 1. => {
                hotkey(s, tx, Key::Command('0'), true, false, false);
                self.next();
            }
            24 if ms > 200 && scale == 1. => {
                capture(tx, "cleared.png");
                self.next();
            }
            25 if d.join("cleared.png").exists() => {
                use std::io::Write;
                fs::File::create_new(d.join("readable.md")).unwrap()
                    .write_all(b"# Readable inline operators\n\nFraction $\\frac{a+b}{c}$ and integral $\\int_0^1 x\\,dx$ end\nFollowing text stays below both formulas.\n").unwrap();
                t.send(b"nvim readable.md\r".to_vec());
                self.next();
            }
            26 if ms > 1500 && t.core.formulas.overlays.len() >= 2 => {
                capture(tx, "readable.png");
                self.next();
            }
            27 if d.join("readable.png").exists() => {
                let dir = d.join("figure-test");
                fs::create_dir(&dir).unwrap();
                for name in ["data", "figures", "appendices"] {
                    fs::create_dir(dir.join(name)).unwrap();
                }
                for name in ["README.md", "main.pdf", "main.tex", "figure.png"] {
                    fs::File::create_new(dir.join(name)).unwrap();
                }
                t.send(
                    b"\x1b:lua Snacks.explorer({cwd=vim.fn.getcwd()..'/figure-test'})\r".to_vec(),
                );
                self.next();
                self.stage = 38;
            }
            38 if ms >= 900 && t.core.plain_text().contains("main.pdf") => {
                let icons: std::collections::BTreeSet<_> = t
                    .core
                    .term
                    .grid()
                    .display_iter()
                    .map(|cell| cell.c)
                    .filter(|&c| crate::surface::is_private(c))
                    .collect();
                assert!(icons.len() >= 4);
                fs::write(
                    d.join("explorer-glyphs.txt"),
                    icons
                        .iter()
                        .map(|c| format!("U+{:04X} {c}\n", *c as u32))
                        .collect::<String>(),
                )
                .unwrap();
                capture(tx, "explorer.png");
                self.next();
            }
            39 if d.join("explorer.png").exists() => {
                t.send(b"\x1b:qa!\r".to_vec());
                self.next();
                self.stage = 28;
            }
            28 if ms > 800
                && t.core.formulas.overlays.is_empty()
                && !t.alt_screen()
                && t.core.plain_text().contains("PS ") =>
            {
                hotkey(s, tx, Key::Command(','), true, false, false);
                assert!(s.panel == Panel::Display);
                self.next();
            }
            29 if ms > 300 => {
                capture(tx, "settings.png");
                self.next();
            }
            30 if d.join("settings.png").exists() => {
                hotkey(s, tx, Key::Tab, false, false, false);
                assert!(s.panel == Panel::Layout);
                s.save_layout();
                self.next();
            }
            31 if ms > 250 => {
                capture(tx, "layout.png");
                self.next();
            }
            32 if d.join("layout.png").exists() && fonts_ready => {
                s.open(Panel::Fonts);
                self.next();
            }
            33 if ms > 200 => {
                capture(tx, "fonts.png");
                self.next();
            }
            34 if d.join("fonts.png").exists() => {
                s.prefs.display.accent = 1;
                s.prefs.display.scale = 1.1;
                s.prefs.display.chinese_font = s
                    .prefs
                    .fonts
                    .unwrap()
                    .first()
                    .copied()
                    .unwrap_or_default()
                    .into();
                s.prefs.save();
                assert_eq!(Preferences::new(&s.conf).display, s.prefs.display);
                s.prefs.display = Default::default();
                s.prefs.save();
                s.open(Panel::Closed);
                let id = s.id();
                s.move_layer();
                assert!(s.tabs[s.current].ws.focused_float());
                s.move_layer();
                assert!(s.id() == id && !s.tabs[s.current].ws.focused_float());
                alt(s, tx, "d");
                self.next();
            }
            35 if ms > 800 && t.core.plain_text().contains("PS ") => {
                capture(tx, "nested.png");
                self.next();
            }
            36 if d.join("nested.png").exists() => {
                s.load_layout();
                assert_eq!(s.tabs.len(), 2);
                assert_eq!(s.panes.get_mut().len(), 11);
                self.next();
            }
            37 if ms > 500 && t.core.plain_text().contains("PS ") => {
                fs::write(d.join("smoke-ok.txt"),"PowerShell, split, 3 floats, focus, tab exit, Neovim overlays and exit cleanup, Kitty/SIXEL, zoom reset, fractions and integrals, settings, font list, persistence, dock, nested split, layout restore, Chinese composition and commit via Rune callbacks in PowerShell and Neovim").unwrap();
                tx.quit();
                return false;
            }
            _ => {
                tx.wake_after(Duration::from_millis(if self.stage == 1 {
                    100
                } else {
                    50
                }));
                return false;
            }
        }
        tx.wake_after(Duration::from_millis(10));
        true
    }
}

#[cfg(windows)]
impl Probe {
    fn gui_probe(&mut self, s: &mut State, tx: &mut Tx, ms: u128) -> bool {
        let d = s.conf.cwd.clone();
        tx.wake_after(Duration::from_millis(40));
        // Force actual frame damage for retained rendering, and retry if a
        // resize dropped the pending capture before the next presentation.
        let pending = match self.stage {
            3 => Some("panel.png"),
            5 => Some("filter.png"),
            7 => Some("page.png"),
            _ => None,
        };
        if let Some(name) = pending
            && !d.join(name).exists()
            && ms >= 500
            && ms / 1500 >= self.frame as u128
        {
            let _ = fs::write(
                d.join("frame.txt"),
                format!(
                    "stage={} size={:?} draws={} frame={}",
                    self.stage,
                    self.size.get(),
                    s.draws.get(),
                    self.frame
                ),
            );
            self.frame = (ms / 1500) as u64 + 1;
            tx.instant();
            capture_gui(tx, name);
            return true;
        }
        let t = s.active().unwrap();
        match self.stage {
            0 if ms > 700 && t.core.plain_text().contains("PS ") => {
                self.scroll = json!({"pane":t.id});
                t.send(b"lumen plugin run labboard\r".to_vec());
            }
            1 if t.guest.as_ref().is_some_and(|g| g.doc.is_some()) => {
                let g = t.guest.as_ref().unwrap();
                self.scroll["title"] = json!(g.doc.as_ref().unwrap().title);
                self.scroll["images"] = json!(g.images.len());
                self.scroll["all"] = json!(g.count());
            }
            2 if ms >= 1400 => {
                capture_gui(tx, "panel.png");
            }
            3 if d.join("panel.png").is_file() => {
                hotkey(s, tx, Key::Text("Muon".into()), false, false, false);
            }
            4 if ms >= 300 => {
                let g = t.guest.as_ref().unwrap();
                self.scroll["query"] = json!(g.query);
                self.scroll["matched"] = json!(g.count());
                capture_gui(tx, "filter.png");
            }
            5 if d.join("filter.png").is_file() => hotkey(s, tx, Key::Tab, false, false, false),
            6 if ms >= 600 => {
                let g = t.guest.as_ref().unwrap();
                self.scroll["page"] = json!(g.page);
                self.scroll["reset"] = json!(g.query.is_empty());
                capture_gui(tx, "page.png");
            }
            7 if d.join("page.png").is_file() => hotkey(s, tx, Key::Escape, false, false, false),
            8 if t.guest.is_none() && !t.alt_screen() && t.core.plain_text().contains("PS ") => {
                self.scroll["shell"] = json!(t.id);
                fs::write(d.join("gui.json"), self.scroll.to_string()).unwrap();
                t.send(b"exit\r".to_vec());
            }
            _ => return false,
        }
        self.frame = 0;
        self.next();
        true
    }
}

#[cfg(windows)]
fn capture_gui(tx: &mut Tx, name: &'static str) {
    tx.capture_frame(move |s: &mut State, result, _| match result {
        Ok(pixels) if pixels.width > 0 && pixels.height > 0 => {
            if let Some(data) = pixels.to_png()
                && let Ok(mut output) = fs::File::create_new(s.conf.cwd.join(name))
            {
                use std::io::Write;
                output.write_all(&data).unwrap();
            }
        }
        other => {
            let _ = fs::write(
                s.conf.cwd.join("capture-gui-error.txt"),
                format!("{:?}", other.err()),
            );
        }
    });
}
