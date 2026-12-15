//! Opt-in Windows probe. Runs only in --self-test. No OS key injector or remote service.
use super::*;
use crate::diagnostics::{GLYPH_UPLOADS, GPU_BYTES, ROW_UPLOADS};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static DRAWS: AtomicU64 = AtomicU64::new(0);
static DRAW_US: AtomicU64 = AtomicU64::new(0);
pub(crate) fn record_draw(dt: Duration) {
    DRAWS.fetch_add(1, Relaxed);
    DRAW_US.fetch_add(dt.as_micros() as u64, Relaxed);
}

#[derive(Default)]
pub(super) struct Probe {
    resized: bool,
    echo: Vec<u64>,
    intervals: Vec<u64>,
    sent: Option<Instant>,
    idle: (u64, u128),
    scroll: serde_json::Value,
}
fn summary(series: &[u64]) -> serde_json::Value {
    let mut samples = series.to_vec();
    samples.sort_unstable();
    serde_json::json!({"n": samples.len(), "medianUs": samples[samples.len()/2],
        "p95Us": samples[samples.len()*95/100], "p99Us": samples[samples.len()*99/100], "maxUs":samples.last()})
}
fn toggle_meter(app: &mut App) {
    use iced::keyboard::{key, Event, Key, Location, Modifiers};
    let _ = app.update(Message::Key(Event::KeyPressed {
        key: Key::Named(key::Named::F12),
        modified_key: Key::Named(key::Named::F12),
        physical_key: key::Physical::Code(key::Code::F12),
        location: Location::Standard,
        modifiers: Modifiers::CTRL | Modifiers::SHIFT,
        text: None,
        repeat: false,
    }));
}
impl Smoke {
    pub(crate) fn benchmark_frames(&self) -> bool {
        self.perf.is_some() && matches!(self.stage, 5 | 6)
    }
    pub(super) fn performance_step(&mut self, app: &mut App) -> Task<Message> {
        if self.since.elapsed() > Duration::from_secs(20) || !app.panes.contains_key(&1) {
            return self.finish(
                app,
                Some(format!("performance probe stalled at {}", self.stage)),
            );
        }
        let p = self.perf.as_mut().unwrap();
        let core = &mut app.panes.get_mut(&1).unwrap().core;
        let dense = std::env::var("LUMEN_PERF_CHECK").as_deref() == Ok("dense");
        match self.stage {
            0 if dense && !p.resized => {
                p.resized = true;
                return window::oldest().and_then(|id| window::resize(id, Size::new(2400., 1320.)));
            }
            0 if self.since.elapsed() >= Duration::from_millis(1100)
                && core.plain_text().contains('>') =>
            {
                p.sent = Some(Instant::now());
                let _ = app.update(Message::Write(1, b"x".to_vec()));
                self.next();
            }
            1 if core.plain_text().contains(&"x".repeat(p.echo.len() + 1)) => {
                p.echo.push(p.sent.unwrap().elapsed().as_micros() as u64);
                if p.echo.len() < 40 {
                    p.sent = Some(Instant::now());
                    let _ = app.update(Message::Write(1, b"x".to_vec()));
                } else {
                    self.pass("40 sequential writes echoed by ConPTY");
                    self.next();
                }
            }
            2 if self.since.elapsed() >= Duration::from_millis(300) => {
                let mut payload = String::from("\x1b[?25l\x1b[2J\x1b[H");
                let n = (core.cols.saturating_sub(15) as usize) / 10;
                for i in 0..500 {
                    let body = if dense {
                        (0..n / 2)
                            .map(|j| format!("终端输出样本 {i:04} {j:02} "))
                            .collect()
                    } else {
                        "Lumen abc ".repeat(n)
                    };
                    payload.push_str(&format!("\x1b[48;2;35;39;54m{i:04} \x1b[38;2;181;204;235m{body} \x1b[1m中文e\u{301}\x1b[0m\r\n"));
                }
                core.feed(payload.as_bytes());
                self.next();
                return self.capture("grid.png");
            }
            3 if self.since.elapsed() >= Duration::from_millis(250)
                && self.dir.join("grid.png").is_file() =>
            {
                DRAWS.store(0, Relaxed);
                DRAW_US.store(0, Relaxed);
                p.sent = None;
                self.next();
            }
            4 if self.since.elapsed() >= Duration::from_millis(1800) => {
                p.idle = (DRAWS.swap(0, Relaxed), self.since.elapsed().as_millis());
                ROW_UPLOADS.store(0, Relaxed);
                GLYPH_UPLOADS.store(0, Relaxed);
                DRAW_US.store(0, Relaxed);
                self.next();
            }
            5 | 6 => {
                let now = Instant::now();
                if let Some(previous) = p.sent.replace(now) {
                    p.intervals.push((now - previous).as_micros() as u64);
                }
                if p.intervals.len() >= 120 {
                    let frames = DRAWS.swap(0, Relaxed);
                    let draw_us = DRAW_US.swap(0, Relaxed);
                    if frames < 100 {
                        return self.finish(app, Some(format!("only {frames} terminal draws")));
                    }
                    // Exclude the initial eight frames while caches warm up.
                    let uploads = ROW_UPLOADS.swap(0, Relaxed);
                    let report = serde_json::json!({"interval":summary(&p.intervals[8..]),"draws":frames,"drawMeanUs":draw_us/frames,
                        "rowUploads":uploads,"newGlyphs":GLYPH_UPLOADS.swap(0,Relaxed),"gridGpuBytes":GPU_BYTES.load(Relaxed)});
                    if crate::widget::retained::enabled()
                        && (uploads == 0 || uploads > frames * if self.stage == 5 { 5 } else { 2 })
                    {
                        return self.finish(
                            app,
                            Some(format!(
                                "unexpected row upload count {uploads} for {frames} draws"
                            )),
                        );
                    }
                    if self.stage == 5 {
                        if core.term.grid().display_offset() != 0 {
                            return self
                                .finish(app, Some("scroll did not return to the bottom".into()));
                        }
                        p.scroll = report;
                        p.sent = None;
                        p.intervals.clear();
                        self.next();
                    } else {
                        let report = serde_json::json!({"grid":[core.cols,core.rows],"echo":summary(&p.echo[3..]), "idleDraws":p.idle.0,"idleMs":p.idle.1,"scroll":p.scroll,"singleCell":report});
                        std::fs::write(
                            self.dir.join("performance.json"),
                            serde_json::to_vec_pretty(&report).unwrap(),
                        )
                        .unwrap();
                        self.pass("Real wgpu scrolling and single-cell updates");
                        toggle_meter(app);
                        self.next();
                    }
                } else if self.stage == 5 {
                    if p.intervals.len() == 60 && core.term.grid().display_offset() != 180 {
                        return self
                            .finish(app, Some("scroll midpoint did not reach 180 lines".into()));
                    }
                    let lines = if p.intervals.len() < 60 { 1 } else { -1 };
                    let _ = app.update(Message::MouseWheel(
                        1,
                        1,
                        1,
                        lines,
                        iced::keyboard::Modifiers::empty(),
                    ));
                } else {
                    core.feed(format!("\x1b[1;1H{}", p.intervals.len() % 10).as_bytes());
                }
            }
            7 if self.since.elapsed() > Duration::from_millis(800) => {
                self.next();
                return self.capture("meter.png");
            }
            8 if self.dir.join("meter.png").is_file() => {
                if app.meter.as_ref().is_none_or(|m| !m.label.contains("FPS")) {
                    return self.finish(app, Some("missing diagnostics".into()));
                }
                toggle_meter(app);
                if app.meter.is_some() {
                    return self.finish(app, Some("diagnostics did not close".into()));
                }
                self.pass("Captured the diagnostics layer after Ctrl+Shift+F12");
                return self.finish(app, None);
            }
            _ => {}
        }
        Task::none()
    }
}
