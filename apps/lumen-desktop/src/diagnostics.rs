//! Opt-in frame sampling. No timers or forced redraws in normal mode.
use crate::layout::Id;
use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::Instant,
};

pub(crate) static GPU_BYTES: AtomicU64 = AtomicU64::new(0);
pub(crate) static ROW_UPLOADS: AtomicU64 = AtomicU64::new(0);
pub(crate) static GLYPH_UPLOADS: AtomicU64 = AtomicU64::new(0);
pub(crate) static DRAW_US: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub(crate) struct Meter {
    last: Option<Instant>,
    pending: Option<(Id, Instant)>,
    echo: Option<f32>,
    samples: Vec<f32>,
    elapsed: f32,
    cpu: f32,
    uploads: u64,
    pub label: String,
}

impl Meter {
    pub fn sent(&mut self, id: Id) {
        self.pending = Some((id, Instant::now()));
    }
    pub fn output(&mut self, id: Id) {
        if let Some((_, time)) = self.pending.take_if(|(pane, _)| *pane == id) {
            self.echo = Some(time.elapsed().as_secs_f32() * 1000.);
        }
    }
    pub fn frame(&mut self) {
        let now = Instant::now();
        let cpu = DRAW_US.swap(0, Relaxed) as f32 / 1000.;
        let Some(last) = self.last.replace(now) else {
            self.uploads = ROW_UPLOADS.load(Relaxed);
            return;
        };
        let dt = (now - last).as_secs_f32() * 1000.;
        self.cpu += cpu;
        self.elapsed += dt;
        self.samples.push(dt);
        if self.elapsed < 500. {
            return;
        }
        self.samples.sort_unstable_by(f32::total_cmp);
        let p95 = self.samples[self.samples.len() * 95 / 100];
        let n = self.samples.len() as f32;
        let rate = 1000. * n / self.elapsed;
        let memory = GPU_BYTES.load(Relaxed) as f32 / 1048576.;
        let echo = self
            .echo
            .map_or_else(|| "—".to_string(), |ms| format!("{ms:.1} ms"));
        let uploads = ROW_UPLOADS.load(Relaxed);
        let rows = uploads.saturating_sub(self.uploads) as f32 / n;
        let mode = if crate::widget::retained::enabled() {
            "GPU"
        } else {
            "Classic"
        };
        self.label=format!("{mode}   {rate:.0} FPS    P95  {p95:.1} ms\n绘制准备  {:.2} ms    PTY  {echo}\n字形与行缓存  {memory:.1} MiB    上传  {rows:.1} 行/帧",self.cpu/n);
        self.uploads = uploads;
        self.samples.clear();
        self.elapsed = 0.;
        self.cpu = 0.;
    }
}
