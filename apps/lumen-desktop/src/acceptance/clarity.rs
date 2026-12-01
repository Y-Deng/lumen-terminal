//! Deterministic native text at fractional zoom. Enabled only with --self-test.
use super::*;

impl Smoke {
    pub(super) fn clarity_step(&mut self, app: &mut App) -> Task<Message> {
        if self.since.elapsed() > Duration::from_secs(15) {
            return self.finish(app, Some("Clarity capture timed out".into()));
        }
        if self.stage == 0 {
            if !app.panes[&1].core.plain_text().contains("PS ") {
                return Task::none();
            }
            self.stage = 1;
            self.since = Instant::now();
        }
        if self.since.elapsed() < Duration::from_millis(1000) {
            return Task::none();
        }
        match self.stage {
            1 | 3 | 5 | 7 => {
                let scale = [1., 1.2, 1.5, 2.][(self.stage as usize - 1) / 2];
                app.display_scale = scale;
                self.next();
            }
            2 | 4 | 6 | 8 => {
                let text = concat!(
                    "\x1b[0m\x1b[2J\x1b[H\x1b[?25l",
                    "Lumen display clarity / same font size and cell geometry\r\n\r\n",
                    "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz\r\n",
                    "0123456789  ilI1 | () [] {} / \\ <> = + - _ .,;:\r\n",
                    "The quick brown fox jumps over the lazy dog.\r\n",
                    "\x1b[1mBold: English terminal text 0123456789\x1b[0m\r\n",
                    "中文终端显示：数学公式、文件预览、分屏和浮动窗口。\r\n",
                    "\x1b[38;2;128;128;128mMuted text: readable edges without changing the theme\x1b[0m\r\n",
                    "\x1b[38;2;154;194;176mColored text: 中文 ABC abc 0123456789\x1b[0m\r\n",
                    "\x1b[4mUnderline: same baseline and spacing\x1b[0m\r\n"
                );
                app.panes.get_mut(&1).unwrap().core.feed(text.as_bytes());
                let metrics = serde_json::json!({
                    "monitorScale": app.monitor_scale,
                    "interfaceScale": app.display_scale,
                    "pixelScale": app.monitor_scale as f64 * app.display_scale,
                    "logicalFontSize": lumen_protocol::FONT_SIZE,
                    "cellWidth": CELL_W, "cellHeight": CELL_H,
                    "scope": "Actual window DPI and Iced zoom; no simulated monitor DPI"
                });
                std::fs::write(
                    self.dir.join(format!(
                        "clarity-{}.json",
                        (app.display_scale * 100.).round() as u32
                    )),
                    serde_json::to_vec_pretty(&metrics).unwrap(),
                )
                .unwrap();
                self.pass(&format!(
                    "Native text captured at {:.0}% interface zoom",
                    app.display_scale * 100.
                ));
                let file = format!("clarity-{}.png", (app.display_scale * 100.).round() as u32);
                self.next();
                return self.capture(&file);
            }
            9 => return self.finish(app, None),
            _ => {}
        }
        Task::none()
    }
}
